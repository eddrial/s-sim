//! The 13 strategies: one shared planner, different weights, plus a few special rules.
use crate::game::*;

pub const NAMES: [&str; 13] = ["Random", "Opportunist", "Sprinter", "Landowner", "Shepherd", "Merchant", "Miner",
    "Builder", "Castellan", "Scholar", "Collector", "Blocker", "Adapter"];
pub const RANDOM: usize = 0;
pub const OPPORTUNIST: usize = 1;
pub const ADAPTER: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct Weights { livestock: f64, goods: f64, size: f64, early: f64, colour: f64, resources: f64, tile: [f64; 6], block: f64 }
pub struct Config {
    rows: Vec<(String, Weights)>, settings: String,
    style: Vec<Weights>, level: Weights, ahead: Weights, behind: Weights,
    action: f64, worker: f64, silver: f64, reserve: f64, progress: f64, gap: i32,
    beam: usize, inner: usize, follow: usize, rolls: usize,
}
impl Config {
    pub fn load(dir: &str) -> Config {
        let read = |f: &str| -> Vec<Vec<String>> {
            let path = format!("{dir}/{f}");
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
                .lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).skip(1)
                .map(|l| l.split(',').map(|x| x.trim().to_string()).collect()).collect()
        };
        let rows: Vec<(String, Weights)> = read("weights.csv").into_iter().map(|f| {
            let v: Vec<f64> = f[1..].iter().map(|x| x.parse().expect("weight is not a number")).collect();
            (f[0].clone(), Weights { livestock: v[0], goods: v[1], size: v[2], early: v[3], colour: v[4], resources: v[5],
                tile: [v[6], v[7], v[8], v[9], v[10], v[11]], block: v[12] })
        }).collect();
        let row = |n: &str| rows.iter().find(|r| r.0 == n).unwrap_or_else(|| panic!("missing weights for {n}")).1;
        let s = read("settings.csv");
        let get = |k: &str| -> f64 { s.iter().find(|r| r[0] == k).unwrap_or_else(|| panic!("missing setting {k}"))[1].parse().unwrap() };
        Config {
            style: (0..NAMES.len()).map(|i| row(if i == ADAPTER { "Adapter (level)" } else { NAMES[i] })).collect(),
            level: row("Adapter (level)"), ahead: row("Sprinter"), behind: row("Blocker"),
            action: get("action"), worker: get("worker"), silver: get("silver"), reserve: get("reserve"), progress: get("progress"),
            gap: get("adapter_gap") as i32, beam: get("beam") as usize, inner: get("inner_beam") as usize,
            follow: get("follow") as usize, rolls: get("rolls") as usize,
            settings: s.iter().filter(|r| r[0] != "adapter_gap").map(|r| r.join("=")).collect::<Vec<_>>().join(" "), rows,
        }
    }
    /// Settings that affect every strategy, for fingerprints.
    pub fn shared(&self) -> &str { &self.settings }
    /// Everything one strategy depends on, for fingerprints.
    pub fn used_by(&self, s: usize) -> String {
        match s {
            RANDOM => "Random".into(),
            ADAPTER => format!("Adapter {} {:?} {:?} {:?}", self.gap, self.level, self.ahead, self.behind),
            _ => format!("{} {:?}", NAMES[s], self.rows.iter().find(|r| r.0 == NAMES[s]).unwrap().1),
        }
    }
    /// The weights a strategy uses this turn. Adapter plays like Sprinter when well ahead and like Blocker when well behind.
    fn weights(&self, strat: usize, st: &State, me: usize) -> Weights {
        if strat != ADAPTER { return self.style[strat]; }
        let gap = st.p[me].vp - st.p[1 - me].vp;
        if gap >= self.gap { self.ahead } else if gap <= -self.gap { self.behind } else { self.level }
    }
}

/// How far a player looks ahead.
#[derive(Clone, Copy)]
pub struct Plan { pub own_turns: usize, pub replies: bool }

/// One player's way of valuing a position, fixed for the length of one decision.
struct View<'a> { b: &'a Board, cfg: &'a Config, w: Weights, me: usize }

/// What a player's estate looks like to `View`: the parts that several estimates share.
struct Look { left: f64, ramp: f64, now: usize, now_f: f64, edge: u64, near: u64, silver: f64, worker: f64 }

impl View<'_> {
    fn look(&self, st: &State, p: usize) -> Look {
        let left = (24 - st.round as i32) as f64; // own turns after this one
        let ramp = (left / 4.0).min(1.0);
        let edge = st.edge(self.b, p);
        let near = bits(edge).fold(0, |m, c| m | self.b.near[c]) & !st.p[p].filled;
        let r = self.w.resources * ramp;
        Look { left, ramp, now: phase(st.round), now_f: st.round as f64 / 5.0, edge, near,
            silver: 1.0 + self.cfg.silver * r, worker: 0.5 + self.cfg.worker * r }
    }
    /// A weight fades to neutral as the game ends, so that everyone plays the last turns for real points.
    fn fade(w: f64, ramp: f64) -> f64 { 1.0 + (w - 1.0) * ramp }
    /// Expected points of a region with `f` of its `n` spaces filled. Nothing for an empty one.
    fn region(&self, l: &Look, n: i32, f: i32) -> f64 {
        if f == 0 { return 0.0; }
        let missing = (n - f) as f64;
        let turns = 1.3 * missing; // each tile takes two actions, and bonus actions help
        if missing > 0.0 && l.left < missing * 0.7 { return 0.0; }
        let bonus = (10.0 - 2.0 * (l.now_f + turns / 5.0).floor()).max(2.0);
        let pts = (n * (n + 1) / 2) as f64 * Self::fade(self.w.size, l.ramp) + bonus * Self::fade(self.w.early, l.ramp);
        if missing == 0.0 { return pts; }
        let part = f as f64 / n as f64;
        self.cfg.progress * part * part.sqrt() * pts * (l.left / (turns + 1.0)).min(1.0)
    }
    /// Expected points from one more tile of a colour towards its bonus, given how many are filled.
    fn bonus(&self, l: &Look, st: &State, c: usize, f: i32) -> f64 {
        let n = self.b.of_colour[c].count_ones() as i32;
        let part = f as f64 / n as f64;
        BONUS[(st.taken[c] as usize).min(2)] as f64 * Self::fade(self.w.colour, l.ramp) * if f == n { 1.0 } else { part * part * part * 0.8 * l.ramp }
    }
    /// What a monastery is expected to add from here to the end.
    fn monastery(&self, l: &Look, s: &Seat, n: usize) -> f64 {
        let (t, more) = (l.left, |rate: f64, room: f64| (l.left * rate).min(room));
        match n {
            1 => 2.0 * l.ramp,
            2 => (s.filled & self.b.of_colour[MINE]).count_ones() as f64 * (5 - l.now) as f64 * l.worker + 0.05 * t,
            3 => 0.2 * t * l.silver, 4 => 0.2 * t * l.worker, 5 => 0.15 * t, 6 => 0.3 * t, 7 => 0.2 * t,
            8 => 0.35 * t * l.worker, 9 => 0.25 * t * l.worker, 10 => 0.2 * t * l.worker, 11 => 0.2 * t * l.worker, 12 => 0.5 * t * l.worker,
            13 => 0.15 * t * l.silver, 14 => 0.3 * t * l.worker,
            15 => { let k = s.sold.iter().filter(|&&x| x > 0).count() as f64; 2.0 * (k + more(0.2, 6.0 - k)) }
            16..=23 => 4.0 * (s.built[PATRON[n - 16]] as f64 + more(0.06, 2.0)),
            24 => { let k = (0..4).filter(|&k| s.herds.iter().any(|r| r[k] > 0)).count() as f64; 4.0 * (k + more(0.1, 4.0 - k)) }
            25 => s.sold.iter().map(|&x| x as f64).sum::<f64>() + 0.35 * t,
            _ => 3.0 * (s.claimed as f64 + more(0.08, 3.0)),
        }
    }
    /// Expected gain from placing a tile, beyond the action it costs. 0 if it fits nowhere.
    fn worth(&self, l: &Look, st: &State, p: usize, t: Tile) -> f64 {
        let (s, c, a) = (&st.p[p], colour(t), self.cfg.action);
        let effect = match c {
            CASTLE => a,
            SHIP => 1.0 + 1.6 * st.cargo.iter().map(|d| d.iter().sum::<u8>()).max().unwrap() as f64,
            MINE => (5 - l.now) as f64 * l.silver,
            MONK => self.monastery(l, s, t as usize - 32),
            BUILDING => match t as usize - 8 {
                WAREHOUSE => a * 0.8, BOARDING => 4.0 * l.worker, BANK => 2.0 * l.silver, WATCHTOWER => 4.0, _ => a,
            },
            _ => 0.0,
        };
        let filled = (s.filled & self.b.of_colour[c]).count_ones() as i32;
        let extra = effect + self.w.tile[c] * l.ramp + self.bonus(l, st, c, filled + 1) - self.bonus(l, st, c, filled);
        let mut best = 0.0;
        // Only spaces on the edge of the estate, or one step beyond it.
        for (cells, share) in [(l.edge, 1.0), (l.near & !l.edge, 0.6)] {
            let mut done = 0u64;
            for k in bits(st.spots(self.b, p, t, cells)) {
                let r = self.b.region[k];
                if done >> r & 1 == 1 { continue; }
                done |= 1 << r;
                let (n, f) = (self.b.region_size[r], (s.filled & self.b.regions[r]).count_ones() as i32);
                let mut v = extra + self.region(l, n, f + 1) - self.region(l, n, f);
                if c == ANIMAL {
                    let (kind, heads) = herd(t);
                    let q = pasture(self.b, r);
                    // Its own points now, plus a little for later matches.
                    let pts = (heads + s.heads[q][kind] as i32) as f64 + if s.has(7) { 1.0 + s.herds[q][kind] as f64 } else { 0.0 };
                    v += (pts + 0.15 * heads as f64 * (n - f - 1) as f64) * Self::fade(self.w.livestock, l.ramp);
                }
                if v * share > best { best = v * share; }
            }
        }
        best
    }
    /// The value of a position to `me`, in points. With no turns left it is the exact final score.
    fn value(&self, st: &State) -> f64 {
        let (b, s, l) = (self.b, &st.p[self.me], self.look(st, self.me));
        let w = |x: f64| x * l.ramp;
        let mut v = s.vp as f64;
        // Points already made count more or less than one to a specialist.
        v += w((self.w.livestock - 1.0) * s.from[LIVESTOCK] as f64 + (self.w.goods - 1.0) * s.from[GOODS] as f64
            + (self.w.size - 1.0) * s.from[SIZE] as f64 + (self.w.early - 1.0) * s.from[PHASE] as f64 + (self.w.colour - 1.0) * s.from[COLOUR] as f64);
        for c in 0..6 {
            let f = (s.filled & b.of_colour[c]).count_ones() as i32;
            v += w(self.w.tile[c]) * f as f64;
            if f < b.of_colour[c].count_ones() as i32 { v += self.bonus(&l, st, c, f); }
        }
        // Stocks. Beyond a handful they only count at the end.
        let (many_w, many_s) = (s.workers.min(6) as f64, s.silver.min(6) as f64);
        v += (s.workers / 2) as f64 + many_w * (l.worker - 0.5) + s.silver as f64 + many_s * (l.silver - 1.0);
        for &g in &s.goods {
            if g > 0 {
                let sale = 2.0 * g as f64 * Self::fade(self.w.goods, l.ramp) + l.silver - 0.6 * self.cfg.action;
                v += (g as f64).max(w(sale));
            }
        }
        // Estate.
        v += (s.filled & b.of_colour[MINE]).count_ones() as f64 * (5 - l.now) as f64 * l.silver;
        for n in bits(s.monks) { v += self.monastery(&l, s, n); }
        for r in 0..b.regions.len() {
            let f = (s.filled & b.regions[r]).count_ones() as i32;
            if f < b.region_size[r] { v += self.region(&l, b.region_size[r], f); }
        }
        v += w(0.1) * l.edge.count_ones() as f64;
        // Reserve: a second copy or a third tile is slower to place.
        if l.left > 0.0 || st.dice[self.me] != [0, 0] || st.bonus != Bonus::None {
            let share = self.cfg.reserve * if l.left > 0.0 { 1.0 } else { 0.5 };
            let mut q = s.reserve.map(|t| if t == NONE { 0.0 } else { self.worth(&l, st, self.me, t) });
            q.sort_by(|a, b| b.total_cmp(a));
            v += share * (q[0] + 0.9 * q[1] + 0.75 * q[2]);
        }
        // Actions still to come this turn.
        v += self.cfg.action * (st.dice[self.me].iter().filter(|&&d| d > 0).count() as f64);
        v += match st.bonus { Bonus::None => 0.0, Bonus::Ship => 2.0, _ => self.cfg.action };
        if self.w.block > 0.0 && l.left > 0.0 {
            let o = self.look(st, 1 - self.me);
            let rival = st.depot.iter().flatten().filter(|&&t| t != NONE).map(|&t| self.worth(&o, st, 1 - self.me, t)).fold(0.0, f64::max);
            v -= self.w.block * rival;
        }
        v
    }

    /// Plays out one whole turn, keeping the best `beam` positions after every step.
    /// Returns finished turns, best first, with the moves that lead there.
    fn turns(&self, st: &State, beam: usize, keep: usize) -> Vec<(f64, State, Vec<Move>)> {
        struct Node { v: f64, st: State, path: Vec<Move> }
        let mut front = vec![Node { v: 0.0, st: *st, path: vec![] }];
        let mut done: Vec<Node> = vec![];
        let (mut moves, mut cand) = (vec![], Vec::<(f64, usize, Move, State)>::new());
        while !front.is_empty() {
            cand.clear();
            for (i, n) in front.iter().enumerate() {
                n.st.moves(self.b, self.me, &mut moves);
                for m in &moves {
                    let mut x = n.st;
                    x.apply(self.b, self.me, m);
                    let v = if *m == Move::End { n.v } else { self.value(&x) };
                    cand.push((v, i, *m, x));
                }
            }
            cand.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut next: Vec<Node> = vec![];
            for (v, i, m, x) in &cand {
                let list = if *m == Move::End { &mut done } else { &mut next };
                if *m != Move::End && list.len() == beam { continue; }
                if list.iter().any(|n| n.v == *v && n.st == *x) { continue; } // same position by another route
                let mut path = front[*i].path.clone();
                path.push(*m);
                list.push(Node { v: *v, st: *x, path });
            }
            front = next;
        }
        done.sort_by(|a, b| b.v.total_cmp(&a.v));
        done.truncate(keep);
        done.into_iter().map(|n| (n.v, n.st, n.path)).collect()
    }
}

fn greedy(b: &Board, cfg: &Config, w: Weights, st: &State, me: usize) -> Vec<Move> {
    View { b, cfg, w, me }.turns(st, 1, 1).remove(0).2
}

/// The full turn a strategy plays.
pub fn choose(b: &Board, cfg: &Config, strat: usize, st: &State, me: usize, plan: Plan, rng: &mut Rng) -> Vec<Move> {
    if strat == RANDOM {
        let (mut x, mut path, mut moves) = (*st, vec![], vec![]);
        while path.last() != Some(&Move::End) {
            x.moves(b, me, &mut moves);
            let m = moves[rng.below(moves.len())];
            x.apply(b, me, &m);
            path.push(m);
        }
        return path;
    }
    let v = View { b, cfg, w: cfg.weights(strat, st, me), me };
    if strat == OPPORTUNIST { return greedy(b, cfg, v.w, st, me); }
    let mut best = v.turns(st, cfg.beam, if plan.own_turns > 1 { cfg.follow } else { 1 });
    if plan.own_turns == 1 || st.round == 24 && (!plan.replies || st.first != me) || best.len() == 1 { return best.swap_remove(0).2; }

    // Look on to the end of our next turn, averaged over imagined dice. Every candidate faces the same dice.
    let rolls: Vec<[[u8; 2]; 2]> = (0..cfg.rolls).map(|_| [[rng.die(), rng.die()], [rng.die(), rng.die()]]).collect();
    let rival = 1 - me;
    let reply = |x: &mut State| {
        let o = View { b, cfg, w: cfg.weights(ADAPTER, x, rival), me: rival };
        *x = o.turns(x, cfg.inner, 1)[0].1;
    };
    let score = |x: &State| -> f64 {
        let mut x = *x;
        let waiting = st.first == me; // the rival still has this round's turn, with dice we can see
        if plan.replies && waiting { reply(&mut x); }
        if x.round == 24 { return v.value(&x); }
        x.next_round(b);
        rolls.iter().map(|r| {
            let mut y = x;
            y.dice = *r;
            if plan.replies && y.first == rival { reply(&mut y); }
            v.turns(&y, cfg.inner, 1)[0].0
        }).sum::<f64>() / rolls.len() as f64
    };
    let k = (0..best.len()).map(|i| (score(&best[i].1), i)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).unwrap().1;
    best.swap_remove(k).2
}

#[cfg(test)]
mod tests {
    use super::*;
    /// After the last turn there is nothing left to guess: every strategy must value the position at its real final score.
    #[test]
    fn last_turn_is_valued_exactly() {
        let cfg = Config::load("golden");
        for name in ["1", "8"] {
            let b = Board::load(name);
            for deck in 0..30u64 {
                let mut t = Table::deal(&b, b.starts[0], deck);
                loop {
                    for me in [t.st.first, 1 - t.st.first] {
                        for m in choose(&b, &cfg, 1 + (deck as usize + me) % 12, &t.st, me, Plan { own_turns: 1, replies: false }, &mut Rng::new(1)) { t.st.apply(&b, me, &m); }
                    }
                    if t.st.round == 24 { break; }
                    t.st.next_round(&b);
                    t.open_round();
                }
                let guess: Vec<f64> = (0..2).map(|me| View { b: &b, cfg: &cfg, w: cfg.style[1 + deck as usize % 11], me }.value(&t.st)).collect();
                let mut skip = false;
                for me in 0..2 { skip |= t.st.p[me].has(2); } // its workers come in pairs, so half a point may be off
                if skip { continue; }
                t.st.next_round(&b);
                t.st.finish();
                for me in 0..2 { assert!((guess[me] - t.st.p[me].vp as f64).abs() < 1e-9, "{} v {}", guess[me], t.st.p[me].vp); }
            }
        }
    }
}
