//! Four-player runs. The 13 strategies sit at 13 tables of 4 so that every pair meets exactly once
//! (the projective plane of order 3). Each batch relabels them at random, so all line-ups come up,
//! and plays each table four times on the same deck, moving everyone round one seat.
use crate::game::*;
use crate::strategy::*;
use crate::{plan_of, play};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

pub fn tables() -> Vec<[usize; 4]> {
    (0..13).map(|i| [i, (i + 1) % 13, (i + 3) % 13, (i + 9) % 13]).collect()
}
const STATS: usize = 17;
const HEAD: &str = "kind,a,b,games,wins_or_a_ahead,draws_or_b_ahead,stalls,rounds,l1,l2,l3,reserves,over2,blind,nobles,points,win_seat1,win_seat2,win_seat3,win_seat4";

#[derive(Clone)]
struct Totals { ahead: Vec<[u64; 13]>, me: Vec<[u64; STATS]> } // ahead[a][b]: a finished above b
impl Totals {
    fn new() -> Totals { Totals { ahead: vec![[0; 13]; 13], me: vec![[0; STATS]; 13] } }
    fn merge(&mut self, o: &Totals) {
        for a in 0..13 {
            for b in 0..13 { self.ahead[a][b] += o.ahead[a][b]; }
            for i in 0..STATS { self.me[a][i] += o.me[a][i]; }
        }
    }
    /// Meetings per pair. A strategy plays 16 games a batch and meets each rival in 4 of them.
    fn met(&self) -> u64 { self.me[0][0] / 4 }
    fn save(&self, out: &str, key: &str) {
        let mut s = format!("{HEAD}\nkey,{key},\n");
        for a in 0..13 {
            let v: Vec<String> = self.me[a].iter().map(|x| x.to_string()).collect();
            s.push_str(&format!("player,{},,{}\n", NAMES[a], v.join(",")));
        }
        for a in 0..13 { for b in a + 1..13 {
            s.push_str(&format!("pair,{},{},{},{},{}\n", NAMES[a], NAMES[b], self.met(), self.ahead[a][b], self.ahead[b][a]));
        }}
        std::fs::write(format!("{out}.tmp"), s).unwrap();
        std::fs::rename(format!("{out}.tmp"), out).unwrap();
    }
    /// Saved totals and their fingerprint.
    fn load(out: &str) -> Option<(Totals, String)> {
        let text = std::fs::read_to_string(out).ok()?;
        let find = |n: &str| NAMES.iter().position(|x| *x == n).unwrap();
        let (mut t, mut key) = (Totals::new(), String::new());
        for l in text.lines().skip(1) {
            let f: Vec<&str> = l.split(',').collect();
            let n = |i: usize| f[i].parse::<u64>().unwrap();
            if f[0] == "key" { key = f[1].into(); }
            else if f[0] == "player" { for i in 0..STATS { t.me[find(f[1])][i] = n(3 + i); } }
            else { t.ahead[find(f[1])][find(f[2])] = n(4); t.ahead[find(f[2])][find(f[1])] = n(5); }
        }
        Some((t, key))
    }
}

/// `games` counts meetings per pair, a multiple of 4.
pub fn run(d: &Data, cfg: &Config, set: &str, games: u64, out: &str, every: u64, check: bool) {
    let (plan, base) = (plan_of(set), tables());
    let key = crate::fingerprint::four(cfg, set);
    let mut all = match Totals::load(out) { Some((t, k)) if k == key => t, _ => Totals::new() };
    println!("4 players, {set}: {} of {games} meetings per pair already saved", all.met());
    if all.met() >= games { return; }
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let (start, mut last) = (Instant::now(), Instant::now());
    const ROUND: usize = 5; // batches handed out at once, so that processors are not left idle
    while all.met() < games {
        let first = all.met() / 4;
        let next = AtomicUsize::new(0);
        let fresh = Mutex::new(Totals::new());
        std::thread::scope(|sc| for _ in 0..threads { sc.spawn(|| {
            let mut mine = Totals::new();
            loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= ROUND * 13 { break; }
                let batch = first + (k / 13) as u64;
                // The same line-ups and decks in every set.
                let mut rng = Rng::new(batch ^ 0x4444_0000_0000);
                let mut label: Vec<usize> = (0..13).collect();
                for i in (1..13).rev() { label.swap(i, rng.below(i + 1)); }
                let deck = batch * 13 + (k % 13) as u64;
                for turn in 0..4 {
                    let seats: Vec<usize> = (0..4).map(|i| label[base[k % 13][(i + turn) % 4]]).collect();
                    let o = play(d, cfg, &seats, plan, deck, turn as u64 + 1, check, None);
                    for p in 0..4 {
                        let (x, m) = (&o.print[p], &mut mine.me[seats[p]]);
                        let won = (o.winner == Some(p)) as u64;
                        let v = [1, won, (o.winner.is_none()) as u64, o.stalled as u64, o.rounds as u64, x.levels[0] as u64,
                            x.levels[1] as u64, x.levels[2] as u64, x.reserves as u64, (x.reserves > 2) as u64, x.blind as u64,
                            x.nobles as u64, x.pts as u64];
                        for i in 0..13 { m[i] += v[i]; }
                        m[13 + p] += won;
                        if !o.stalled { for q in 0..4 { if o.key[p] > o.key[q] { mine.ahead[seats[p]][seats[q]] += 1; } } }
                    }
                }
            }
            fresh.lock().unwrap().merge(&mine);
        }); });
        all.merge(&fresh.into_inner().unwrap());
        if last.elapsed().as_secs() >= every { all.save(out, &key); last = Instant::now();
            println!("4 players, {set}: {} of {games} meetings per pair after {} s", all.met(), start.elapsed().as_secs()); }
    }
    all.save(out, &key);
    println!("4 players, {set}: finished, {} meetings per pair, {:.1} s", all.met(), start.elapsed().as_secs_f64());
}

pub fn stamp(cfg: &Config, set: &str, out: &str) {
    Totals::load(out).unwrap().0.save(out, &crate::fingerprint::four(cfg, set));
}
