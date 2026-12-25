mod fingerprint;
mod game;
mod strategy;
use game::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use strategy::*;

/// What is recorded per strategy and game, after its points.
const DID: [&str; 18] = ["livestock", "goods", "size", "phase", "colour", "towers", "monasteries", "leftovers",
    "castles", "ships", "pastures", "mines", "monks", "buildings", "regions", "bonuses", "bought", "worker_actions"];
#[derive(Clone, Copy, Default)]
struct Print { points: i64, did: [i64; 18] }
struct Outcome { winner: usize, print: [Print; 2] }

/// Checks after every turn that nothing is lost, duplicated or scored twice.
fn audit(b: &Board, st: &State) {
    let goods: i32 = st.cargo.iter().flatten().chain(st.p.iter().flat_map(|s| s.goods.iter().chain(&s.sold))).map(|&g| g as i32).sum();
    assert_eq!(goods, 6 + st.round as i32 + 1, "a goods tile is lost or duplicated");
    for s in &st.p {
        assert_eq!(s.vp, s.from.iter().map(|&x| x as i32).sum::<i32>(), "points do not add up");
        let n = |c: usize| (s.filled & b.of_colour[c]).count_ones();
        assert_eq!(n(ANIMAL), s.herds.iter().flatten().map(|&x| x as u32).sum());
        assert_eq!(n(BUILDING), s.built.iter().map(|&x| x as u32).sum());
        assert_eq!(n(MONK), s.monks.count_ones());
        assert_eq!(n(SHIP), s.track as u32);
        assert!(s.goods.iter().filter(|&&g| g > 0).count() <= 3, "more than three kinds of goods");
        assert!(s.silver < 100 && s.workers < 100, "went below zero");
        let sizes: i32 = (0..b.regions.len()).filter(|&r| b.regions[r] & !s.filled == 0 && !b.starts.iter().any(|&k| b.regions[r] == 1 << k && b.region_size[r] == 1))
            .map(|r| b.region_size[r] * (b.region_size[r] + 1) / 2).sum();
        assert!(s.from[SIZE] as i32 >= sizes, "a finished region was not scored");
        let reach = (0..37).fold(1u64 << s.filled.trailing_zeros(), |m, _| bits(m).fold(m, |x, c| x | b.near[c]) & s.filled);
        assert_eq!(reach, s.filled, "the estate is not connected");
    }
}

fn goods(g: &[u8; 6]) -> String {
    let v: Vec<String> = (0..6).filter(|&i| g[i] > 0).map(|i| format!("{}× goods {}", g[i], i + 1)).collect();
    if v.is_empty() { "none".into() } else { v.join(", ") }
}
fn cost(n: u8) -> String { match n { 0 => String::new(), 1 => " (1 worker)".into(), n => format!(" ({n} workers)") } }
fn words(b: &Board, st: &State, me: usize, m: &Move) -> String {
    let s = &st.p[me];
    let with = |d: u8| if d < 2 { format!("die {}", st.dice[me][d as usize]) } else { "bonus action".into() };
    let drop = |i: u8| if i < 3 { format!(", discarding {}", name(s.reserve[i as usize])) } else { String::new() };
    match *m {
        Move::Take { die, depot, slot, drop: x, cost: c } =>
            format!("{}{}: takes **{}** from depot {}{}", with(die), cost(c), name(st.depot[depot as usize][slot as usize]), depot + 1, drop(x)),
        Move::Place { die, from, space, cost: c } => {
            let (r, k) = b.label[space as usize];
            format!("{}{}: places **{}** on row {r}, space {k} (a {})", with(die), cost(c), name(s.reserve[from as usize]), b.die[space as usize])
        }
        Move::Sell { die, good, cost: c } => format!("{}{}: sells {}× goods {}", with(die), cost(c), s.goods[good as usize], good + 1),
        Move::Workers { die } => format!("{}: takes workers", with(die)),
        Move::Buy { depot, slot, drop: x, workers } => {
            let t = if depot == 6 { st.black[slot as usize] } else { st.depot[depot as usize][slot as usize] };
            format!("buys **{}** from {} for 2 {}{}", name(t), if depot == 6 { "the black depot".into() } else { format!("depot {}", depot + 1) },
                if workers { "workers" } else { "silver" }, drop(x))
        }
        Move::Load { a, b: o, kinds } => {
            let mut g = [0; 6];
            for d in [a, o] { if d < 6 { for i in 0..6 { if kinds >> i & 1 == 1 { g[i] += st.cargo[d as usize][i]; } } } }
            format!("ship loads {} at depot {}{}", goods(&g), a + 1, if o < 6 { format!(" and {}", o + 1) } else { String::new() })
        }
        Move::Skip => "bonus not used".into(),
        Move::End => String::new(),
    }
}

fn play(b: &Board, cfg: [&Config; 2], strat: [usize; 2], plan: [Plan; 2], deck: u64, salt: u64, check: bool, mut log: Option<&mut String>) -> Outcome {
    // The starting castle rotates over the castle spaces from deck to deck; both players use the same one.
    let start = b.starts[deck as usize % b.starts.len()];
    let mut t = Table::deal(b, start, deck);
    let mut rng = Rng::new(deck.wrapping_mul(1_000_003) ^ salt.wrapping_mul(0xA24B_AED4_963E_E407));
    let mut pr = [Print::default(); 2];
    let who = |p: usize| if strat[0] == strat[1] { format!("{} ({})", NAMES[strat[p]], p + 1) } else { NAMES[strat[p]].to_string() };
    macro_rules! say { ($($a:tt)*) => { if let Some(l) = log.as_deref_mut() { l.push_str(&format!($($a)*)); l.push('\n'); } } }
    let (r, k) = b.label[start];
    say!("Duchy {}. Both start with a castle on row {r}, space {k}. Rows count from the top, spaces from the left.\n", b.name);
    for p in 0..2 { say!("- **{}**: 1 silver, {} worker{}, goods: {}", who(p), p + 1, if p == 0 { "" } else { "s" }, goods(&t.st.p[p].goods)); }
    loop {
        let round = t.st.round;
        if round % 5 == 0 {
            say!("\n## Phase {}\n", ["A", "B", "C", "D", "E"][phase(round)]);
            for d in 0..6 { say!("- Depot {}: {}, {}", d + 1, name(t.st.depot[d][0]), name(t.st.depot[d][1])); }
            say!("- Black depot: {}", t.st.black.map(name).join(", "));
        }
        say!("\n### Round {}\n", round + 1);
        say!("White die {}: goods {} land at depot {}.\n", t.white[round as usize], t.landed() + 1, t.white[round as usize]);
        for p in [t.st.first, 1 - t.st.first] {
            say!("- **{}** rolls {} and {}", who(p), t.st.dice[p][0], t.st.dice[p][1]);
            let path = choose(b, cfg[p], strat[p], &t.st, p, plan[p], &mut rng);
            for m in &path {
                if check { let mut legal = vec![]; t.st.moves(b, p, &mut legal); assert!(legal.contains(m), "illegal move {m:?}"); }
                let (text, before) = (words(b, &t.st, p, m), t.st.p[p]);
                t.st.apply(b, p, m);
                match m { Move::Buy { .. } => pr[p].did[16] += 1, Move::Workers { .. } => pr[p].did[17] += 1, _ => {} }
                if text.is_empty() { continue; }
                let s = &t.st.p[p];
                let gain: Vec<String> = (0..8).filter(|&i| s.from[i] != before.from[i]).map(|i| format!("+{} {}", s.from[i] - before.from[i], SOURCES[i])).collect();
                say!("  - {text}{}", if gain.is_empty() { String::new() } else { format!(" → {}", gain.join(", ")) });
            }
            let s = &t.st.p[p];
            say!("  - *{} points, workers: {}, silver: {}; reserve: {}; goods: {}*", s.vp, s.workers, s.silver,
                { let v: Vec<String> = s.reserve.iter().filter(|&&x| x != NONE).map(|&x| name(x)).collect(); if v.is_empty() { "empty".into() } else { v.join(", ") } }, goods(&s.goods));
            if check { assert!(t.st.dice[p] == [0, 0] && t.st.bonus == Bonus::None); audit(b, &t.st); }
        }
        t.st.next_round(b);
        if t.st.round == 25 { break; }
        t.open_round();
    }
    let winner = t.st.finish();
    say!("\n## Final scoring\n\n| | {} | {} |\n|---|---|---|", who(0), who(1));
    for i in 0..8 { say!("| {} | {} | {} |", SOURCES[i], t.st.p[0].from[i], t.st.p[1].from[i]); }
    say!("| **total** | **{}** | **{}** |\n\n**{} wins.**", t.st.p[0].vp, t.st.p[1].vp, who(winner));
    for p in 0..2 {
        let s = &t.st.p[p];
        pr[p].points = s.vp as i64;
        for i in 0..8 { pr[p].did[i] = s.from[i] as i64; }
        for c in 0..6 { pr[p].did[8 + c] = (s.filled & b.of_colour[c]).count_ones() as i64 - (c == CASTLE) as i64; }
        pr[p].did[14] = b.regions.iter().filter(|&&r| r & !s.filled == 0 && r != 1 << start).count() as i64;
        pr[p].did[15] = s.claimed as i64;
    }
    Outcome { winner, print: pr }
}

/// Running totals for one pairing (a, b) with a <= b.
const NUMS: usize = 5 + 2 * 19;
#[derive(Clone, Copy, PartialEq, Debug)]
struct Cell([i64; NUMS]); // games, a_wins, b_wins, first_player_wins, margin squared, then points and DID for a and b
impl Cell {
    fn new() -> Cell { Cell([0; NUMS]) }
    fn games(&self) -> u64 { self.0[0] as u64 }
    fn add(&mut self, o: &Outcome, seat_of_a: usize) {
        let (a, b) = (o.print[seat_of_a], o.print[1 - seat_of_a]);
        let mut v = vec![1, (o.winner == seat_of_a) as i64, (o.winner != seat_of_a) as i64, (o.winner == 0) as i64, (a.points - b.points).pow(2)];
        for x in [a, b] { v.push(x.points); v.extend(x.did); }
        for (x, y) in self.0.iter_mut().zip(v) { *x += y; }
    }
    fn merge(&mut self, o: &Cell) { for (x, y) in self.0.iter_mut().zip(o.0) { *x += y; } }
}
fn head() -> String {
    let mut s = String::from("a,b,games,a_wins,b_wins,first_player_wins,margin_squared");
    for x in ["a", "b"] { s.push_str(&format!(",{x}_points")); for d in DID { s.push_str(&format!(",{x}_{d}")); } }
    s + ",key"
}

fn plan_of(set: &str) -> Plan {
    match set {
        "S1" => Plan { own_turns: 1, replies: false },
        "S2" => Plan { own_turns: 2, replies: false },
        "R1" => Plan { own_turns: 2, replies: true },
        _ => panic!("unknown set {set}: use S1, S2 or R1"),
    }
}
fn pairs() -> Vec<(usize, usize)> { (0..NAMES.len()).flat_map(|a| (a..NAMES.len()).map(move |b| (a, b))).collect() }

/// 20 games of one pairing: 10 deals, each played from both seats. All pairings and sets use the same deals,
/// and the random choices depend only on the pairing, so adding a strategy never changes an existing one.
fn batch(b: &Board, cfg: &Config, plan: Plan, x: usize, y: usize, batch: u64, check: bool) -> Cell {
    let mut c = Cell::new();
    for g in 0..10 { for seat in 0..2 {
        let s = if seat == 0 { [x, y] } else { [y, x] };
        c.add(&play(b, [cfg; 2], s, [plan; 2], batch * 10 + g, (2000 * y + 2 * x + seat) as u64 + 1, check, None), seat);
    }}
    c
}

type Saved = HashMap<(String, String), (Cell, String)>;
fn load(path: &str) -> Saved {
    let mut m = HashMap::new();
    for l in std::fs::read_to_string(path).unwrap_or_default().lines().skip(1) {
        let f: Vec<&str> = l.split(',').collect();
        if f.len() != NUMS + 3 { continue; } // made by an older version
        let mut c = Cell::new();
        for i in 0..NUMS { c.0[i] = f[2 + i].parse().unwrap(); }
        m.insert((f[0].into(), f[1].into()), (c, f[NUMS + 2].to_string()));
    }
    m
}
fn save(out: &str, pairs: &[(usize, usize)], cells: &[Cell], keys: &[String]) {
    let mut s = head();
    for ((c, (a, b)), k) in cells.iter().zip(pairs).zip(keys) {
        let n: Vec<String> = c.0.iter().map(|x| x.to_string()).collect();
        s.push_str(&format!("\n{},{},{},{}", NAMES[*a], NAMES[*b], n.join(","), k));
    }
    s.push('\n');
    std::fs::write(format!("{out}.tmp"), s).unwrap();
    std::fs::rename(format!("{out}.tmp"), out).unwrap(); // never leaves a half-written file
}

/// Plays only what is missing: pairings whose fingerprint has changed start again, the others are topped up.
fn run(b: &Board, cfg: &Config, set: &str, games: u64, out: &str, every: u64, check: bool) {
    let (plan, pairs, old, tag) = (plan_of(set), pairs(), load(out), format!("duchy {} {set}", b.name));
    let keys: Vec<String> = pairs.iter().map(|&(x, y)| fingerprint::pair(cfg, b, set, x, y)).collect();
    let mut cells: Vec<Cell> = pairs.iter().zip(&keys).map(|(&(x, y), k)| match old.get(&(NAMES[x].into(), NAMES[y].into())) {
        Some((c, key)) if key == k => *c,
        _ => Cell::new(),
    }).collect();
    let todo = cells.iter().filter(|c| c.games() < games).count();
    println!("{tag}: {} pairings already have {games} games, {todo} to play", pairs.len() - todo);
    if todo == 0 { return; }
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let (start, mut last) = (Instant::now(), Instant::now());
    loop {
        let low = cells.iter().map(|c| c.games()).min().unwrap(); // the pairings furthest behind go first
        if low >= games { break; }
        let work: Vec<usize> = (0..pairs.len()).filter(|&k| cells[k].games() == low).collect();
        let next = AtomicUsize::new(0);
        let fresh = Mutex::new(vec![]);
        std::thread::scope(|sc| for _ in 0..threads { sc.spawn(|| loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            if i >= work.len() { break; }
            let (x, y) = pairs[work[i]];
            let c = batch(b, cfg, plan, x, y, low / 20, check);
            fresh.lock().unwrap().push((work[i], c));
        }); });
        for (k, f) in fresh.into_inner().unwrap() { cells[k].merge(&f); }
        if last.elapsed().as_secs() >= every { save(out, &pairs, &cells, &keys); last = Instant::now();
            println!("{tag}: at least {} of {games} games per pairing after {} s", low + 20, start.elapsed().as_secs()); }
    }
    save(out, &pairs, &cells, &keys);
    println!("{tag}: finished, {games} games per pairing, {:.1} s", start.elapsed().as_secs_f64());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt: HashMap<&str, &str> = args.iter().skip(1).filter_map(|a| a.strip_prefix("--")?.split_once('=')).collect();
    let get = |k: &str, default: &'static str| -> String { opt.get(k).copied().unwrap_or(default).to_string() };
    let cfg = Config::load(&get("config", "config"));
    let b = Board::load(&get("board", "1"));
    let set = get("set", "S1");
    match args.first().map(|s| s.as_str()) {
        Some("run") => run(&b, &cfg, &set, get("games", "1000").parse().unwrap(), &get("out", "results.csv"),
            get("every", "300").parse().unwrap(), get("check", "no") == "yes"),
        // Same strategy on both sides, different config folders or sets: which plays better? For the shared settings.
        Some("duel") => {
            let (other, games) = (Config::load(&get("against", "golden")), get("games", "1000").parse::<u64>().unwrap());
            let s = NAMES.iter().position(|x| *x == get("a", "Adapter")).unwrap();
            let (next, sum) = (AtomicUsize::new(0), Mutex::new([0i64; 2]));
            std::thread::scope(|sc| for _ in 0..std::thread::available_parallelism().unwrap().get() { sc.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed) as u64;
                if k >= games { break; }
                let seat = (k % 2) as usize; // each deal once from each seat
                let (mut c, mut p) = ([&cfg, &other], [plan_of(&set), plan_of(&get("against-set", "S1"))]);
                if seat == 1 { c.swap(0, 1); p.swap(0, 1); }
                let o = play(&b, c, [s; 2], p, 1_000_000 + k / 2, 1, false, None);
                let mut t = sum.lock().unwrap();
                t[0] += (o.winner == seat) as i64;
                t[1] += o.print[seat].points - o.print[1 - seat].points;
            }); });
            let t = sum.into_inner().unwrap();
            println!("{:.1}% wins, margin {:+.1}", 100.0 * t[0] as f64 / games as f64, t[1] as f64 / games as f64);
        }
        Some("log") => {
            let find = |n: String| NAMES.iter().position(|x| x.eq_ignore_ascii_case(&n)).unwrap_or_else(|| panic!("no strategy called {n}"));
            let s = [find(get("a", "Sprinter")), find(get("b", "Landowner"))];
            let deck: u64 = get("deck", "1").parse().unwrap();
            let mut l = format!("# {} v {}: set {set}, deal {deck}\n\n", NAMES[s[0]], NAMES[s[1]]);
            play(&b, [&cfg; 2], s, [plan_of(&set); 2], deck, 1, true, Some(&mut l));
            println!("{l}");
        }
        _ => println!("burgundy run --board=1 --set=S1 --games=1000 --out=results.csv --every=300 [--check=yes]\nburgundy log --board=1 --a=Sprinter --b=Landowner --set=S2 --deck=1"),
    }
}

#[cfg(test)]
mod tests;
