//! The 13 strategies: one shared planner, different weights, plus a few special rules.
use crate::game::*;

pub const NAMES: [&str; 13] = ["Random", "Opportunist", "Engine", "Rush", "Noble hunter", "Reserver",
    "Blocker", "Colour chain", "Middle game", "Adapter", "Dragon", "Gambler", "Magpie"];
pub const RANDOM: usize = 0;
pub const OPPORTUNIST: usize = 1;
const ENGINE: usize = 2;
const CHAIN: usize = 7;
pub const ADAPTER: usize = 9;
const GAMBLER: usize = 11;
const MAGPIE: usize = 12;
const WIN: f64 = 100.0;

#[derive(Clone, Copy, Debug)]
pub struct Weights {
    points: f64, discount: f64, noble: f64, reserve: f64, block: f64,
    own_colour: f64, mult: [f64; 3], starve: f64,
}
pub struct Config {
    rows: Vec<(String, Weights)>,
    decay: f64, engine_switch: u8, adapter_gap: i8, beam: usize, breadth: f64,
    pub max_rounds: u32,
}
impl Config {
    pub fn load(dir: &str) -> Config {
        let read = |f: &str| -> Vec<Vec<String>> {
            let path = format!("{dir}/{f}");
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
                .lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).skip(1)
                .map(|l| l.split(',').map(|x| x.trim().to_string()).collect()).collect()
        };
        let rows = read("weights.csv").into_iter().map(|f| {
            let v: Vec<f64> = f[1..].iter().map(|x| x.parse().expect("weight is not a number")).collect();
            (f[0].clone(), Weights { points: v[0], discount: v[1], noble: v[2], reserve: v[3], block: v[4],
                own_colour: v[5], mult: [v[6], v[7], v[8]], starve: v[9] })
        }).collect();
        let s = read("settings.csv");
        let get = |k: &str| -> f64 {
            s.iter().find(|r| r[0] == k).unwrap_or_else(|| panic!("missing setting {k}"))[1].parse().unwrap()
        };
        Config { rows, decay: get("decay"), engine_switch: get("engine_switch") as u8,
            adapter_gap: get("adapter_gap") as i8, beam: get("beam") as usize,
            breadth: get("breadth"), max_rounds: get("max_rounds") as u32 }
    }
    /// Settings that affect every strategy, for fingerprints.
    pub fn shared(&self) -> String { format!("{:?} {:?} {:?} {:?}", self.decay, self.beam, self.breadth, self.max_rounds) }
    /// Everything one strategy depends on, for fingerprints.
    pub fn used_by(&self, s: usize) -> String {
        match s {
            RANDOM => "Random".into(),
            ENGINE => format!("Engine {} {:?} {:?}", self.engine_switch, self.row("Engine (early)"), self.row("Engine (late)")),
            ADAPTER => format!("Adapter {} {:?} {:?} {:?}", self.adapter_gap, self.row("Rush"), self.row("Blocker"), self.row("Adapter (level)")),
            _ => format!("{} {:?}", NAMES[s], self.row(NAMES[s])),
        }
    }
    fn row(&self, n: &str) -> Weights {
        self.rows.iter().find(|r| r.0 == n).unwrap_or_else(|| panic!("missing weights for {n}")).1
    }
    /// The weights a strategy uses right now. Engine and Adapter change theirs during a game.
    fn weights(&self, s: usize, st: &State, me: usize) -> Weights {
        match s {
            ENGINE if st.ncards[me] < self.engine_switch => self.row("Engine (early)"),
            ENGINE => self.row("Engine (late)"),
            ADAPTER => {
                let best = (0..st.n).filter(|&p| p != me).map(|p| st.pts[p]).max().unwrap();
                let gap = st.pts[me] - best;
                self.row(if gap >= self.adapter_gap { "Rush" }
                    else if gap <= -self.adapter_gap { "Blocker" } else { "Adapter (level)" })
            }
            _ => self.row(NAMES[s]),
        }
    }
}

/// How far a player looks ahead.
#[derive(Clone, Copy)]
pub struct Plan { pub own_turns: usize, pub replies: bool }

/// One seat at the table.
pub struct Player { pub strat: usize, own: [bool; 5] }
impl Player {
    pub fn new(strat: usize, d: &Data, st: &State, rng: &mut Rng) -> Player {
        let mut own = [false; 5];
        if strat == MAGPIE { own[rng.below(5)] = true; }
        if strat == CHAIN {
            // The neighbouring pair (white-blue-green-red-black-white) that pays for most points on the table.
            let worth = |i: usize| -> i32 {
                st.board.iter().filter(|&&c| c < UNK).map(|&c| {
                    let c = &d.cards[c as usize];
                    c.pts as i32 * (c.cost[i] + c.cost[(i + 1) % 5]) as i32
                }).sum()
            };
            let best = (0..5).max_by_key(|&i| worth(i)).unwrap();
            own[best] = true;
            own[(best + 1) % 5] = true;
        }
        Player { strat, own }
    }
    pub fn favourites(&self) -> Vec<&'static str> { (0..5).filter(|&i| self.own[i]).map(|i| COL[i]).collect() }
}

/// One player's way of valuing cards, fixed for the length of one decision.
struct View<'a> {
    d: &'a Data, cfg: &'a Config, w: Weights, me: usize,
    colour: [f64; 5],     // worth of one discount in each colour
    sees_hidden: bool,    // may this view read `me`'s blind reserves?
}
struct Option_ { score: f64, gain: f64, fixed: f64, mv: Move, st: State }

impl<'a> View<'a> {
    fn new(d: &'a Data, cfg: &'a Config, w: Weights, st: &State, me: usize, own: &[bool; 5], sees_hidden: bool) -> Self {
        // A discount is worth more in colours that visible cards still demand; 1 = an average colour at the start.
        let (mut need, mut all) = ([0.0; 5], 0.0);
        for slot in 0..15 {
            let c = st.card_at(me, slot);
            if c >= UNK || (slot >= 12 && st.hidden[me][slot - 12] && !sees_hidden) { continue; }
            for i in 0..5 {
                let k = d.cards[c as usize].cost[i];
                all += k as f64;
                need[i] += (k - st.bon[me][i]).max(0) as f64;
            }
        }
        let mut colour = [0.0; 5];
        for i in 0..5 {
            colour[i] = w.discount * 5.0 * need[i] / f64::max(all, 1.0) + if own[i] { w.own_colour } else { 0.0 };
        }
        View { d, cfg, w, me, colour, sees_hidden }
    }
    /// Per colour: value of one more card towards the nobles, and whether it would win one.
    fn nobles(&self, st: &State) -> ([f64; 5], [bool; 5]) {
        let (mut v, mut done) = ([0.0; 5], [false; 5]);
        for &n in st.nobles.iter().filter(|&&n| n != NONE) {
            let req = &self.d.nobles[n as usize].req;
            let left: i8 = (0..5).map(|i| (req[i] - st.bon[self.me][i]).max(0)).sum();
            for i in 0..5 {
                if req[i] > st.bon[self.me][i] {
                    if left == 1 { if !done[i] { v[i] += 3.0 * self.w.points; } done[i] = true; }
                    else { v[i] += self.w.noble * 3.0 / left as f64; }
                }
            }
        }
        (v, done)
    }
    fn card(&self, st: &State, c: &Card, nb: &([f64; 5], [bool; 5])) -> f64 {
        let v = self.w.mult[c.level - 1] * (self.w.points * c.pts as f64 + self.colour[c.bonus]) + nb.0[c.bonus];
        let after = st.pts[self.me] + c.pts + if nb.1[c.bonus] { 3 } else { 0 };
        if after >= 15 { v + WIN } else { v }
    }
    /// Estimated number of token turns before `c` can be bought (0 = now).
    fn turns(&self, st: &State, c: &Card) -> i32 {
        let (t, b) = (&st.tok[self.me], &st.bon[self.me]);
        let mut short = [0i32; 5];
        let (mut need, mut sum) = (0, 0);
        for i in 0..5 {
            let n = (c.cost[i] - b[i]).max(0) as i32;
            need += n;
            short[i] = (n - t[i] as i32).max(0);
            sum += short[i];
        }
        let mut gold = t[5] as i32;
        if sum <= gold { return 0; }
        while gold > 0 { // gold goes where most is missing
            let i = (0..5).max_by_key(|&i| short[i]).unwrap();
            short[i] -= 1; sum -= 1; gold -= 1;
        }
        let (mut longest, mut missing) = (0, 0);
        for i in 0..5 {
            let s = st.sup[i] as i32;
            missing += (short[i] - s).max(0);
            longest = longest.max(if short[i] >= 2 && s >= 4 { short[i] - 1 } else { short[i] });
        }
        // Tokens not in the supply, or beyond the 10-token limit, need other cards first.
        longest.max((sum + 2) / 3) + 2 * missing + 2 * (need - 10).max(0)
    }
    fn each_card(&self, st: &State, mut f: impl FnMut(usize, &Card)) {
        for slot in 0..15 {
            let c = st.card_at(self.me, slot);
            if c >= UNK || (slot >= 12 && st.hidden[self.me][slot - 12] && !self.sees_hidden) { continue; }
            f(slot, &self.d.cards[c as usize]);
        }
    }
    /// Value of a position to `me`: the best card in reach, faded per turn of waiting, plus a little for the rest.
    fn prospects(&self, st: &State) -> f64 {
        let nb = self.nobles(st);
        let (mut best, mut best_plain, mut sum) = (0.0, 0.0, 0.0);
        self.each_card(st, |_, c| {
            let (v, fade) = (self.card(st, c, &nb), self.cfg.decay.powi(self.turns(st, c)));
            // Only one win counts: several winning cards in reach must not outweigh winning now.
            let plain = if v >= WIN { v - WIN } else { v } * fade;
            sum += plain;
            if v * fade > best { best = v * fade; best_plain = plain; }
        });
        let mut v = best + self.cfg.breadth * (sum - best_plain);
        if self.w.starve > 0.0 {
            // Dragon: colours that are gone from the supply because we hold them.
            v += self.w.starve * (0..5).filter(|&i| st.sup[i] == 0 && st.tok[self.me][i] >= 2).count() as f64;
        }
        v
    }
    /// Brings tokens back to 10 by giving up whatever hurts the position least.
    fn trim(&self, st: &mut State) -> [i8; 6] {
        let mut ret = [0; 6];
        while total(&st.tok[self.me]) > 10 {
            let (mut bi, mut bv) = (0, f64::MIN);
            for i in 0..6 {
                if st.tok[self.me][i] == 0 { continue; }
                st.tok[self.me][i] -= 1; st.sup[i] += 1;
                let v = self.prospects(st) - if i == 5 { 0.01 } else { 0.0 };
                st.tok[self.me][i] += 1; st.sup[i] -= 1;
                if v > bv { bv = v; bi = i; }
            }
            st.tok[self.me][bi] -= 1; st.sup[bi] += 1; ret[bi] += 1;
        }
        ret
    }
    /// All sensible moves, scored one turn deep. `rivals` matter only to strategies that block.
    fn options(&self, st: &State, rivals: &[View]) -> Vec<Option_> {
        let mut out: Vec<Option_> = Vec::with_capacity(40);
        let nb = self.nobles(st);
        let rnb: Vec<_> = if self.w.block > 0.0 { rivals.iter().map(|r| r.nobles(st)).collect() } else { vec![] };
        let block = |slot: usize, c: &Card| -> f64 {
            // Worth of the card to whichever rival wants it most and can buy it now.
            if slot >= 12 { return 0.0; }
            rivals.iter().zip(&rnb).filter(|(r, _)| r.turns(st, c) == 0)
                .map(|(r, n)| self.w.block * r.card(st, c, n)).fold(0.0, f64::max)
        };
        let mut push = |gain: f64, fixed: f64, mv: Move, s: State| {
            // A win can also come from a noble left over from last turn, which `card` does not see.
            let gain = if s.pts[self.me] >= 15 && gain < WIN { gain + WIN } else { gain };
            // A won game has no future: without this, a planner puts off winning to 'win' again later.
            let future = if s.pts[self.me] >= 15 { 0.0 } else { self.cfg.decay * self.prospects(&s) };
            let score = gain + fixed + future;
            out.push(Option_ { score, gain, fixed, mv, st: s });
        };
        let free = st.free_reserve(self.me).is_some();
        self.each_card(st, |slot, c| {
            if st.can_afford(self.me, c) {
                let mut s = *st;
                let mv = Move::Buy(slot);
                s.apply(self.d, self.me, &mv);
                push(self.card(st, c, &nb), block(slot, c), mv, s);
            }
            if slot < 12 && free {
                let mut s = *st;
                s.apply(self.d, self.me, &Move::Reserve { slot, ret: [0; 6] });
                let ret = self.trim(&mut s);
                push(self.w.reserve * c.pts as f64 / 5.0, block(slot, c), Move::Reserve { slot, ret }, s);
            }
        });
        let mut takes = Vec::with_capacity(15);
        st.takes(&mut takes);
        for take in takes {
            let mut s = *st;
            s.apply(self.d, self.me, &Move::Take { take, ret: [0; 6] });
            let ret = self.trim(&mut s);
            push(0.0, 0.0, Move::Take { take, ret }, s);
        }
        // If a win is on the table, nothing else is considered (not even blocking).
        if out.iter().any(|x| x.gain >= WIN) { out.retain(|x| x.gain >= WIN); }
        out
    }
    /// Value of the best line from here, `turns` own turns deep.
    fn search(&self, st: &State, turns: usize, rivals: &[View], replies: bool) -> f64 {
        let mut o = self.options(st, rivals);
        if turns == 1 { return o.iter().map(|x| x.score).fold(f64::MIN, f64::max).max(0.0); }
        sort(&mut o);
        o.iter().take(self.cfg.beam).map(|x| self.follow(x, turns, rivals, replies)).fold(0.0, f64::max)
    }
    fn follow(&self, o: &Option_, turns: usize, rivals: &[View], replies: bool) -> f64 {
        if o.st.pts[self.me] >= 15 { return o.gain; }
        let mut st = o.st;
        let mut v = o.gain;
        if replies {
            // Each rival's best reply, in turn order. The biggest gain counts against us, if we care about blocking.
            let mut worst: f64 = 0.0;
            for r in rivals {
                if let Some(b) = r.options(&st, &[]).into_iter().max_by(|a, b| a.score.total_cmp(&b.score)) {
                    worst = worst.max(b.gain);
                    st = b.st;
                }
            }
            v -= self.w.block * worst;
        } else {
            v += o.fixed;
        }
        v + self.cfg.decay * self.search(&st, turns - 1, rivals, replies)
    }
}
fn sort(o: &mut [Option_]) { o.sort_by(|a, b| b.score.total_cmp(&a.score)); }

pub fn random_trim(st: &mut State, p: usize, rng: &mut Rng) -> [i8; 6] {
    let mut ret = [0; 6];
    while total(&st.tok[p]) > 10 {
        let mut k = rng.below(total(&st.tok[p]) as usize) as i8;
        let i = (0..6).find(|&i| { k -= st.tok[p][i]; k < 0 }).unwrap();
        st.tok[p][i] -= 1; st.sup[i] += 1; ret[i] += 1;
    }
    ret
}

fn random_move(d: &Data, t: &Table, me: usize, rng: &mut Rng) -> Move {
    let st = &t.st;
    let mut m: Vec<Move> = Vec::with_capacity(48);
    for slot in 0..15 {
        let c = st.card_at(me, slot);
        if c != NONE && st.can_afford(me, &d.cards[c as usize]) { m.push(Move::Buy(slot)); }
    }
    if st.free_reserve(me).is_some() {
        for slot in 0..12 { if st.board[slot] != NONE { m.push(Move::Reserve { slot, ret: [0; 6] }); } }
        for level in 0..3 { if !t.decks[level].is_empty() { m.push(Move::Blind { level, ret: [0; 6] }); } }
    }
    let mut takes = Vec::new();
    st.takes(&mut takes);
    m.extend(takes.into_iter().map(|take| Move::Take { take, ret: [0; 6] }));
    if m.is_empty() { return Move::Pass; }
    let mut s = *st;
    match m[rng.below(m.len())] {
        Move::Take { take, .. } => { s.grab(me, &take); Move::Take { take, ret: random_trim(&mut s, me, rng) } }
        Move::Reserve { slot, .. } => { s.grab_gold(me); Move::Reserve { slot, ret: random_trim(&mut s, me, rng) } }
        Move::Blind { level, .. } => { s.grab_gold(me); Move::Blind { level, ret: random_trim(&mut s, me, rng) } }
        x => x,
    }
}

pub fn choose(d: &Data, cfg: &Config, pl: &Player, t: &Table, me: usize, plan: Plan, rng: &mut Rng) -> Move {
    if pl.strat == RANDOM { return random_move(d, t, me, rng); }
    let st = &t.st;
    let view = View::new(d, cfg, cfg.weights(pl.strat, st, me), st, me, &pl.own, true);
    // Everyone assumes the rivals play like Adapter. Blind reserves stay hidden from these views.
    let rivals: Vec<View> = (1..st.n).map(|k| (me + k) % st.n)
        .map(|p| View::new(d, cfg, cfg.weights(ADAPTER, st, p), st, p, &[false; 5], false)).collect();

    if pl.strat == GAMBLER && st.free_reserve(me).is_some() && st.sup[5] > 0 && !t.decks[2].is_empty() {
        // Blind level 3 reserve while gold lasts, unless a card with points is affordable now.
        let mut scoring = false;
        view.each_card(st, |_, c| scoring |= c.pts > 0 && st.can_afford(me, c));
        if !scoring {
            let mut s = *st;
            s.grab_gold(me);
            let mv = Move::Blind { level: 2, ret: view.trim(&mut s) };
            // ... or unless some other move wins on the spot.
            if !view.options(st, &[]).iter().any(|x| x.gain >= WIN) { return mv; }
        }
    }
    let mut o = view.options(st, &rivals);
    if o.is_empty() { return Move::Pass; }
    for x in o.iter_mut() { x.score += rng.unit() * 1e-6; } // break ties at random, not by colour order
    // Our last turn: someone earlier in the round already has 15, so only points now can help.
    if st.pts[..me].iter().any(|&x| x >= 15) {
        for x in o.iter_mut() { x.score += 1000.0 * x.st.pts[me] as f64; }
        sort(&mut o);
        return o[0].mv;
    }
    if pl.strat == OPPORTUNIST {
        // Best card affordable now; otherwise tokens towards the card that is nearest.
        let near = |s: &State| -> f64 {
            let mut best = f64::MIN;
            view.each_card(s, |_, c| {
                let owed: i8 = (0..5).map(|i| (c.cost[i] - s.bon[me][i] - s.tok[me][i]).max(0)).sum();
                best = best.max(-(view.turns(s, c) as f64) - 0.1 * (owed - s.tok[me][5]) as f64);
            });
            best
        };
        for x in o.iter_mut() {
            x.score = 1e-3 * x.score + match x.mv {
                Move::Buy(_) => 1000.0 + x.gain,
                _ if x.gain >= WIN => 1000.0 + x.gain,
                Move::Take { .. } => near(&x.st),
                _ => -1000.0,
            };
        }
        sort(&mut o);
        return o[0].mv;
    }
    sort(&mut o);
    if plan.own_turns == 1 { return o[0].mv; }
    let (mut best, mut mv) = (f64::MIN, o[0].mv);
    for x in o.iter().take(cfg.beam) {
        let v = view.follow(x, plan.own_turns, &rivals, plan.replies);
        if v > best { best = v; mv = x.mv; }
    }
    mv
}
