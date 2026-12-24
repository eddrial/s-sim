mod four;
mod game;
mod strategy;
use game::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use strategy::*;

/// What one seat did in one game.
#[derive(Clone, Copy, Default)]
struct Print { levels: [u32; 3], reserves: u32, blind: u32, nobles: u32, pts: u32, turns: u32 }
struct Outcome { winner: Option<usize>, stalled: bool, rounds: u32, print: [Print; 4], key: [i32; 4] }

fn audit(d: &Data, t: &Table, bought: &[Vec<u8>; 4]) {
    let s = &t.st;
    for i in 0..6 {
        assert_eq!(s.sup[i] + s.tok.iter().map(|t| t[i]).sum::<i8>(), if i == 5 { 5 } else { pile(s.n) }, "tokens of {} do not add up", COL[i]);
        assert!(s.sup[i] >= 0 && s.tok.iter().all(|t| t[i] >= 0));
    }
    let mut seen = vec![0; 90];
    let table = s.board.iter().chain(s.res.iter().flatten()).filter(|&&c| c != NONE);
    for &c in table.chain(t.decks.iter().flatten()).chain(bought.iter().flatten()) { seen[c as usize] += 1; }
    assert!(seen.iter().all(|&n| n == 1), "a card is lost or duplicated");
    let gone = s.nobles.iter().filter(|&&n| n == NONE).count() as i32 - (4 - s.n as i32);
    let mut noble_pts = 0;
    for p in 0..4 {
        assert!(total(&s.tok[p]) <= 10, "more than 10 tokens");
        let (mut bon, mut pts) = ([0; 5], 0);
        for &c in &bought[p] { bon[d.cards[c as usize].bonus] += 1; pts += d.cards[c as usize].pts as i32; }
        assert_eq!(bon, s.bon[p]);
        assert_eq!(bought[p].len(), s.ncards[p] as usize);
        noble_pts += s.pts[p] as i32 - pts;
    }
    assert_eq!(noble_pts, 3 * gone, "noble points do not add up");
}

fn name(d: &Data, c: u8) -> String {
    let c = &d.cards[c as usize];
    let cost: Vec<String> = (0..5).filter(|&i| c.cost[i] > 0).map(|i| format!("{} {}", c.cost[i], COL[i])).collect();
    format!("L{} {} {}pt [{}]", c.level, COL[c.bonus], c.pts, cost.join(", "))
}
fn gems(t: &[i8]) -> String {
    let v: Vec<String> = t.iter().enumerate().filter(|x| *x.1 > 0).map(|(i, n)| format!("{} {}", n, COL[i])).collect();
    if v.is_empty() { "nothing".into() } else { v.join(", ") }
}

fn play(d: &Data, cfg: &Config, strat: &[usize], plan: Plan, deck: u64, salt: u64, check: bool, mut log: Option<&mut String>) -> Outcome {
    let n = strat.len();
    let mut t = Table::deal(d, n, &mut Rng::new(deck));
    let mut rng = Rng::new(deck.wrapping_mul(1_000_003) ^ salt.wrapping_mul(0xA24B_AED4_963E_E407));
    let players: Vec<Player> = strat.iter().map(|&s| Player::new(s, d, &t.st, &mut rng)).collect();
    let mut pr = [Print::default(); 4];
    let mut bought: [Vec<u8>; 4] = Default::default();
    macro_rules! say { ($($a:tt)*) => { if let Some(l) = log.as_deref_mut() { l.push_str(&format!($($a)*)); l.push('\n'); } } }
    for p in 0..n {
        let f = players[p].favourites();
        say!("- {}: **{}**{}", ["First", "Second", "Third", "Fourth"][p], NAMES[strat[p]],
            if f.is_empty() { String::new() } else { format!(" (colours: {})", f.join(" + ")) });
    }
    say!("\n**Nobles**\n");
    for &n in t.st.nobles.iter().filter(|&&x| x != NONE) { let n = &d.nobles[n as usize]; say!("- {}: {}", n.name, gems(&n.req)); }
    say!("\n**Opening table**\n");
    for &c in &t.st.board { say!("- {}", name(d, c)); }
    let (mut round, mut stalled) = (0, false);
    loop {
        round += 1;
        if round > cfg.max_rounds { stalled = true; round -= 1; break; }
        say!("\n### Round {round}\n");
        let mut passes = 0;
        for p in 0..n {
            let m = choose(d, cfg, &players[p], &t, p, plan, &mut rng);
            let id = match m { Move::Buy(s) => t.st.card_at(p, s), Move::Reserve { slot, .. } => t.st.board[slot], _ => NONE };
            let could_win = check && strat[p] != RANDOM && (0..15).any(|s| {
                let c = t.st.card_at(p, s);
                c != NONE && t.st.can_afford(p, &d.cards[c as usize]) && {
                    let mut x = t.st;
                    x.apply(d, p, &Move::Buy(s));
                    x.pts[p] >= 15
                }
            });
            let e = t.play(d, p, &m);
            assert!(!could_win || t.st.pts[p] >= 15, "{} missed a win in deck {deck}, round {round}", NAMES[strat[p]]);
            pr[p].turns += 1;
            let back = |r: &[i8; 6]| if total(r) > 0 { format!(", returns {}", gems(r)) } else { String::new() };
            let text = match &m {
                Move::Pass => { passes += 1; "passes".to_string() }
                Move::Take { take, ret } => format!("takes {}{}", gems(take), back(ret)),
                Move::Buy(s) => {
                    pr[p].levels[d.cards[id as usize].level - 1] += 1;
                    bought[p].push(id);
                    format!("**buys** {}{} for {}", name(d, id), if *s >= 12 { " from reserve" } else { "" }, gems(&e.paid))
                }
                Move::Reserve { ret, .. } => { pr[p].reserves += 1; format!("**reserves** {}{}", name(d, id), back(ret)) }
                Move::Blind { level, ret } => {
                    pr[p].reserves += 1; pr[p].blind += 1;
                    format!("**reserves blind** from level {}{}", level + 1, back(ret))
                }
            };
            if let Some(n) = e.noble { pr[p].nobles += 1; say!("- **{}** visits {}: +3", d.nobles[n as usize].name, NAMES[strat[p]]); }
            say!("- {} {}. Now {} pts; holds {}; discounts {}.", NAMES[strat[p]], text, t.st.pts[p], gems(&t.st.tok[p]), gems(&t.st.bon[p]));
            if check { audit(d, &t, &bought); }
        }
        if t.st.pts.iter().any(|&x| x >= 15) { break; }
        if passes == n { stalled = true; break; }
    }
    let s = &t.st;
    for p in 0..n { pr[p].pts = s.pts[p] as u32; }
    // Most points; then fewest cards; then a draw.
    let mut key = [i32::MIN; 4];
    for p in 0..n { key[p] = s.pts[p] as i32 * 1000 - s.ncards[p] as i32; }
    let top = *key.iter().max().unwrap();
    let winner = if stalled || key.iter().filter(|&&k| k == top).count() > 1 { None } else { key.iter().position(|&k| k == top) };
    let score: Vec<String> = (0..n).map(|p| format!("{} {}", NAMES[strat[p]], s.pts[p])).collect();
    say!("\n**Result:** {}: {} after {} rounds.", score.join(", "),
        match winner { Some(w) => format!("{} (seat {}) wins", NAMES[strat[w]], w + 1), None => if stalled { "stalled: draw".into() } else { "draw".into() } }, round);
    Outcome { winner, stalled, rounds: round, print: pr, key }
}

/// Running totals for one pairing (a, b) with a <= b.
#[derive(Clone, Copy, Default)]
struct Cell { games: u64, win: [u64; 2], first_wins: u64, draws: u64, stalls: u64, rounds: u64, sum: [[u64; 8]; 2] }
impl Cell {
    fn add(&mut self, o: &Outcome, seat_of_a: usize) {
        self.games += 1;
        self.rounds += o.rounds as u64;
        match o.winner {
            Some(w) => { self.win[(w != seat_of_a) as usize] += 1; self.first_wins += (w == 0) as u64; }
            None => self.draws += 1,
        }
        self.stalls += o.stalled as u64;
        for k in 0..2 {
            let p = &o.print[if k == 0 { seat_of_a } else { 1 - seat_of_a }];
            let v = [p.levels[0], p.levels[1], p.levels[2], p.reserves, p.blind, p.nobles, p.pts, p.turns];
            for i in 0..8 { self.sum[k][i] += v[i] as u64; }
        }
    }
    fn nums(&self) -> Vec<u64> {
        let mut v = vec![self.games, self.win[0], self.win[1], self.first_wins, self.draws, self.stalls, self.rounds];
        v.extend(self.sum[0]); v.extend(self.sum[1]);
        v
    }
    fn from(v: &[u64]) -> Cell {
        let mut c = Cell { games: v[0], win: [v[1], v[2]], first_wins: v[3], draws: v[4], stalls: v[5], rounds: v[6], ..Default::default() };
        c.sum[0].copy_from_slice(&v[7..15]); c.sum[1].copy_from_slice(&v[15..23]);
        c
    }
    fn merge(&mut self, o: &Cell) {
        let v: Vec<u64> = self.nums().iter().zip(o.nums()).map(|(a, b)| a + b).collect();
        *self = Cell::from(&v);
    }
}
const HEAD: &str = "a,b,games,a_wins,b_wins,first_player_wins,draws,stalls,rounds,\
a_l1,a_l2,a_l3,a_reserves,a_blind,a_nobles,a_points,a_turns,b_l1,b_l2,b_l3,b_reserves,b_blind,b_nobles,b_points,b_turns";

fn plan_of(set: &str) -> Plan {
    match set {
        "S1" => Plan { own_turns: 1, replies: false },
        "S2" => Plan { own_turns: 2, replies: false },
        "S3" => Plan { own_turns: 3, replies: false },
        "R1" => Plan { own_turns: 2, replies: true },
        "R2" => Plan { own_turns: 3, replies: true },
        _ => panic!("unknown set {set}: use S1, S2, S3, R1 or R2"),
    }
}

/// Every pairing, in rotation, 20 games at a time: 10 decks, each played from both seats.
fn run(d: &Data, cfg: &Config, set: &str, games: u64, out: &str, every: u64, check: bool) {
    let plan = plan_of(set);
    let pairs: Vec<(usize, usize)> = (0..13).flat_map(|a| (a..13).map(move |b| (a, b))).collect();
    let mut cells = vec![Cell::default(); pairs.len()];
    if let Ok(old) = std::fs::read_to_string(out) { // resume
        for (c, l) in cells.iter_mut().zip(old.lines().skip(1)) {
            let v: Vec<u64> = l.split(',').skip(2).map(|x| x.parse().unwrap()).collect();
            *c = Cell::from(&v);
        }
        assert!(cells.iter().all(|c| c.games == cells[0].games && c.games % 20 == 0), "saved results are uneven");
        println!("resuming at {} games per pairing", cells[0].games);
    }
    let save = |cells: &[Cell]| {
        let mut s = String::from(HEAD);
        for (c, (a, b)) in cells.iter().zip(&pairs) {
            let n: Vec<String> = c.nums().iter().map(|x| x.to_string()).collect();
            s.push_str(&format!("\n{},{},{}", NAMES[*a], NAMES[*b], n.join(",")));
        }
        s.push('\n');
        std::fs::write(format!("{out}.tmp"), s).unwrap();
        std::fs::rename(format!("{out}.tmp"), out).unwrap(); // never leaves a half-written file
    };
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let (start, mut last) = (Instant::now(), Instant::now());
    while cells[0].games < games {
        let batch = cells[0].games / 20;
        let next = AtomicUsize::new(0);
        let fresh = Mutex::new(vec![Cell::default(); pairs.len()]);
        std::thread::scope(|sc| for _ in 0..threads { sc.spawn(|| loop {
            let k = next.fetch_add(1, Ordering::Relaxed);
            if k >= pairs.len() { break; }
            let (a, b) = pairs[k];
            let mut c = Cell::default();
            for g in 0..10 {
                let deck = batch * 10 + g; // the same decks for every pairing and every set
                for seat in 0..2 {
                    let s = if seat == 0 { [a, b] } else { [b, a] };
                    c.add(&play(d, cfg, &s, plan, deck, (k * 2 + seat) as u64 + 1, check, None), seat);
                }
            }
            fresh.lock().unwrap()[k] = c;
        }); });
        for (c, f) in cells.iter_mut().zip(fresh.into_inner().unwrap()) { c.merge(&f); }
        if last.elapsed().as_secs() >= every { save(&cells); last = Instant::now();
            println!("{set}: {} of {games} games per pairing after {} s", cells[0].games, start.elapsed().as_secs()); }
    }
    save(&cells);
    println!("{set}: finished, {} games per pairing, {:.1} s", cells[0].games, start.elapsed().as_secs_f64());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt: HashMap<&str, &str> = args.iter().skip(1).filter_map(|a| a.strip_prefix("--")?.split_once('=')).collect();
    let get = |k: &str, default: &'static str| -> String { opt.get(k).copied().unwrap_or(default).to_string() };
    let d = Data::load();
    let cfg = Config::load(&get("config", "config"));
    let set = get("set", "S1");
    match args.first().map(|s| s.as_str()) {
        Some("run4") => four::run(&d, &cfg, &set, get("games", "1000").parse().unwrap(), &get("out", "results.csv"),
            get("every", "300").parse().unwrap(), get("check", "no") == "yes"),
        Some("run") => run(&d, &cfg, &set, get("games", "1000").parse().unwrap(), &get("out", "results.csv"),
            get("every", "300").parse().unwrap(), get("check", "no") == "yes"),
        Some("log") => {
            let find = |n: String| NAMES.iter().position(|x| x.eq_ignore_ascii_case(&n)).unwrap_or_else(|| panic!("no strategy called {n}"));
            let mut s = vec![find(get("a", "Engine")), find(get("b", "Rush"))];
            for k in ["c", "d"] { if let Some(x) = opt.get(k) { s.push(find(x.to_string())); } }
            let deck: u64 = get("deck", "1").parse().unwrap();
            let mut l = format!("# {}: set {set}, deck {deck}\n\n", s.iter().map(|&x| NAMES[x]).collect::<Vec<_>>().join(" v "));
            play(&d, &cfg, &s, plan_of(&set), deck, 1, true, Some(&mut l));
            println!("{l}");
        }
        _ => println!("s-sim run --set=S1 --games=1000 --out=results.csv --every=300 [--check=yes]\ns-sim run4 (same options, four players)\ns-sim log --a=Engine --b=Rush --set=S2 --deck=1"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn blank() -> State {
        State { n: 2, sup: [4, 4, 4, 4, 4, 5], tok: [[0; 6]; 4], bon: [[0; 5]; 4], pts: [0; 4], ncards: [0; 4],
            res: [[NONE; 3]; 4], hidden: [[false; 3]; 4], board: [NONE; 12], nobles: [NONE; 5] }
    }
    #[test]
    fn card_data() {
        let d = Data::load();
        for l in 1..=3 { for b in 0..5 {
            assert_eq!(d.cards.iter().filter(|c| c.level == l && c.bonus == b).count(), [8, 6, 4][l - 1]);
        }}
        assert_eq!(d.cards.iter().filter(|c| c.level == 1).map(|c| c.pts as i32).sum::<i32>(), 5);
    }
    #[test]
    fn token_rules() {
        let mut s = blank();
        let mut t = vec![];
        s.takes(&mut t);
        assert_eq!(t.len(), 15); // 10 triples + 5 pairs
        s.sup = [3, 3, 0, 0, 0, 5];
        s.takes(&mut t);
        assert_eq!(t, vec![[1, 1, 0, 0, 0]]); // two colours left: take both, no pair from a pile of 3
        s.sup = [0, 0, 0, 0, 0, 5];
        s.takes(&mut t);
        assert!(t.is_empty()); // gold cannot be taken
    }
    #[test]
    fn paying_uses_discounts_then_colour_then_gold() {
        let d = Data::load();
        let c = d.cards.iter().position(|c| c.level == 3 && c.pts == 4 && c.cost == [0, 0, 0, 0, 7]).unwrap();
        let mut s = blank();
        s.board[8] = c as u8;
        s.bon[0][4] = 3; s.tok[0][4] = 3; s.sup[4] = 1;
        assert!(!s.can_afford(0, &d.cards[c]));
        s.tok[0][5] = 1; s.sup[5] = 4;
        assert!(s.can_afford(0, &d.cards[c]));
        let e = s.apply(&d, 0, &Move::Buy(8));
        assert_eq!(e.paid, [0, 0, 0, 0, 3, 1]);
        assert_eq!((s.pts[0], s.sup[4], s.sup[5], s.bon[0][0]), (4, 4, 5, 1));
    }
    #[test]
    fn only_one_noble_per_turn() {
        let d = Data::load();
        let mut s = blank();
        s.nobles = [0, 3, NONE, NONE, NONE]; // Mary Stuart (green, red) and Suleiman (blue, green)
        s.bon[0] = [0, 4, 3, 4, 0];
        let c = d.cards.iter().position(|c| c.level == 1 && c.bonus == 2 && c.pts == 0).unwrap();
        s.board[0] = c as u8;
        s.tok[0] = [2, 0, 0, 0, 2, 0]; s.sup = [2, 4, 4, 4, 2, 5];
        s.apply(&d, 0, &Move::Buy(0));
        assert_eq!(s.pts[0], 3);
        assert_eq!(s.nobles.iter().filter(|&&n| n == NONE).count(), 4);
    }
    #[test]
    fn four_player_tables_are_balanced() {
        let mut met = [[0; 13]; 13];
        for t in four::tables() { for a in t { for b in t { met[a][b] += 1; } } }
        for a in 0..13 { for b in 0..13 { assert_eq!(met[a][b], if a == b { 4 } else { 1 }); } }
        let d = Data::load();
        let t = Table::deal(&d, 4, &mut Rng::new(1));
        assert_eq!((t.st.sup, t.st.nobles.iter().filter(|&&n| n != NONE).count()), ([7, 7, 7, 7, 7, 5], 5));
    }
    #[test]
    fn games_audit_and_repeat() {
        let (d, cfg) = (Data::load(), Config::load("config"));
        for set in ["S1", "R1"] { for a in 0..13 { for b in 0..13 {
            let o = play(&d, &cfg, &[a, b], plan_of(set), (a * 13 + b) as u64, 7, true, None);
            let q = play(&d, &cfg, &[a, b], plan_of(set), (a * 13 + b) as u64, 7, true, None);
            assert_eq!((o.winner, o.rounds), (q.winner, q.rounds));
        }}}
    }
}
