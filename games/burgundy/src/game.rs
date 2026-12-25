//! Rules of The Castles of Burgundy: base game, 2 players, 2019 edition. No strategy lives here.

pub const CASTLE: usize = 0;
pub const SHIP: usize = 1;
pub const ANIMAL: usize = 2;
pub const MINE: usize = 3;
pub const MONK: usize = 4;
pub const BUILDING: usize = 5;
pub const BUILDINGS: [&str; 8] = ["Warehouse", "Carpenter's Workshop", "Church", "Market", "Boarding House", "Bank", "City Hall", "Watchtower"];
pub const WAREHOUSE: usize = 0;
pub const WORKSHOP: usize = 1;
pub const CHURCH: usize = 2;
pub const MARKET: usize = 3;
pub const BOARDING: usize = 4;
pub const BANK: usize = 5;
pub const HALL: usize = 6;
pub const WATCHTOWER: usize = 7;
pub const ANIMALS: [&str; 4] = ["sheep", "cattle", "pigs", "chickens"];
/// Building each scoring monastery 16-23 pays for.
pub const PATRON: [usize; 8] = [WAREHOUSE, WATCHTOWER, WORKSHOP, CHURCH, MARKET, BOARDING, BANK, HALL];

/// A tile is one byte: 0 none, 1 castle, 2 ship, 3 mine, 8-15 building, 16-31 livestock (kind * 4 + count - 1), 33-58 monastery 1-26.
pub type Tile = u8;
pub const NONE: Tile = 0;
pub const T_CASTLE: Tile = 1;
pub const T_SHIP: Tile = 2;
pub const T_MINE: Tile = 3;
pub fn building(b: usize) -> Tile { 8 + b as u8 }
pub fn animal(kind: usize, count: usize) -> Tile { 16 + (kind * 4 + count - 1) as u8 }
pub fn monk(n: usize) -> Tile { 32 + n as u8 }
pub fn colour(t: Tile) -> usize {
    match t { 1 => CASTLE, 2 => SHIP, 3 => MINE, 8..=15 => BUILDING, 16..=31 => ANIMAL, _ => MONK }
}
pub fn herd(t: Tile) -> (usize, i32) { ((t as usize - 16) / 4, (t as i32 - 16) % 4 + 1) }

pub fn name(t: Tile) -> String {
    match t {
        0 => "nothing".into(), 1 => "Castle".into(), 2 => "Ship".into(), 3 => "Mine".into(),
        8..=15 => BUILDINGS[t as usize - 8].into(),
        16..=31 => { let (k, n) = herd(t); format!("{n} {}", ANIMALS[k]) }
        _ => format!("Monastery {}", t - 32),
    }
}

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03) }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize { ((self.next() >> 32) * n as u64 >> 32) as usize }
    pub fn die(&mut self) -> u8 { self.below(6) as u8 + 1 }
    pub fn shuffle<T>(&mut self, v: &mut [T]) { for i in (1..v.len()).rev() { v.swap(i, self.below(i + 1)); } }
}

/// A duchy: 37 spaces in rows of 4, 5, 6, 7, 6, 5, 4.
pub struct Board {
    pub name: String,
    pub colour: [usize; 37], pub die: [u8; 37], pub region: [usize; 37], pub label: [(u8, u8); 37],
    pub near: [u64; 37],
    pub of_colour: [u64; 6],
    pub regions: Vec<u64>, pub region_colour: Vec<usize>, pub region_size: Vec<i32>,
    pub starts: Vec<usize>, // spaces where the starting castle may go
}
impl Board {
    pub fn load(name: &str) -> Board {
        let text = include_str!("../data/boards.csv");
        let row = |n: &str| -> Vec<String> {
            let l = text.lines().find(|l| l.split(',').next() == Some(n)).unwrap_or_else(|| panic!("no duchy {n}"));
            l.split(',').nth(1).unwrap().split(' ').map(|s| s.to_string()).collect()
        };
        let (rows, dice) = (row(name), row("dice"));
        let (mut at, mut colour, mut die, mut label) = (vec![], [0; 37], [0; 37], [(0, 0); 37]);
        for (i, r) in rows.iter().enumerate() {
            for (j, ch) in r.chars().enumerate() {
                let k = at.len();
                at.push((j as i32 - (i as i32).min(3), i as i32 - 3)); // axial coordinates
                colour[k] = "CSAMKB".find(ch).unwrap();
                die[k] = dice[i].as_bytes()[j] - b'0';
                label[k] = (i as u8 + 1, j as u8 + 1);
            }
        }
        assert_eq!(at.len(), 37);
        let mut near = [0u64; 37];
        for a in 0..37 { for b in 0..37 {
            let (q, r) = (at[a].0 - at[b].0, at[a].1 - at[b].1);
            if a != b && q.abs().max(r.abs()).max((q + r).abs()) == 1 { near[a] |= 1 << b; }
        }}
        let mut of_colour = [0; 6];
        for k in 0..37 { of_colour[colour[k]] |= 1 << k; }
        let (mut region, mut regions, mut region_colour, mut region_size) = ([usize::MAX; 37], vec![], vec![], vec![]);
        for k in 0..37 {
            if region[k] != usize::MAX { continue; }
            let mut m = 1u64 << k;
            loop {
                let grown = bits(m).fold(m, |x, c| x | near[c]) & of_colour[colour[k]];
                if grown == m { break; }
                m = grown;
            }
            for c in bits(m) { region[c] = regions.len(); }
            regions.push(m); region_colour.push(colour[k]); region_size.push(m.count_ones() as i32);
        }
        // Duchies 1 and 2 start in the centre; on the others any castle space may be used.
        let starts = if name == "1" { vec![18] } else { bits(of_colour[CASTLE]).collect() };
        Board { name: name.into(), colour, die, region, label, near, of_colour, regions, region_colour, region_size, starts }
    }
}
pub fn bits(mut m: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || if m == 0 { None } else { let i = m.trailing_zeros() as usize; m &= m - 1; Some(i) })
}

/// Where points came from.
pub const SOURCES: [&str; 8] = ["livestock", "goods sold", "region size", "phase bonus", "colour bonus", "watchtowers", "monasteries", "leftovers"];
pub const LIVESTOCK: usize = 0;
pub const GOODS: usize = 1;
pub const SIZE: usize = 2;
pub const PHASE: usize = 3;
pub const COLOUR: usize = 4;
pub const TOWER: usize = 5;
pub const MONASTERY: usize = 6;
pub const LEFTOVER: usize = 7;
pub const PHASE_BONUS: [i32; 5] = [10, 8, 6, 4, 2];
pub const BONUS: [i32; 3] = [5, 2, 0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Seat {
    pub filled: u64,           // spaces with a tile
    pub monks: u64,            // monasteries placed, bit n = number n
    pub vp: i32,
    pub from: [i16; 8],
    pub reserve: [Tile; 3],
    pub goods: [u8; 6], pub sold: [u8; 6],
    pub silver: u8, pub workers: u8,
    pub herds: [[u8; 4]; 6],   // livestock tiles per pasture and kind ...
    pub heads: [[u8; 4]; 6],   // ... and animals on them
    pub town: [u8; 24],        // building types per region, as bits
    pub built: [u8; 8],
    pub claimed: u8,           // colour bonuses held
    pub track: u8,
    pub bought: bool,
}
impl Seat {
    pub fn has(&self, n: usize) -> bool { self.monks >> n & 1 == 1 }
    pub fn free_slot(&self) -> Option<usize> { self.reserve.iter().position(|&t| t == NONE) }
    fn score(&mut self, src: usize, n: i32) { self.vp += n; self.from[src] += n as i16; }
}

/// A bonus action waiting to be used.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bonus { None, Castle, Ship, Sell, Take(u8), Hall } // Take holds the allowed colours as bits

/// Everything visible at the table. Tiles and dice still to come are in `Table`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct State {
    pub p: [Seat; 2],
    pub depot: [[Tile; 2]; 6], pub black: [Tile; 4],
    pub cargo: [[u8; 6]; 6],   // goods waiting at each depot
    pub taken: [u8; 6],        // colour bonuses already claimed
    pub round: u8,             // 0-24
    pub first: usize,          // who goes first this round
    pub top: usize,            // whose piece is on top when both share a space of the turn track
    pub dice: [[u8; 2]; 2],    // 0 = used
    pub bonus: Bonus,
}

/// `die`: 0 or 1 for a rolled die, 2 for a bonus action that needs none.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    Take { die: u8, depot: u8, slot: u8, drop: u8, cost: u8 },
    Place { die: u8, from: u8, space: u8, cost: u8 },
    Sell { die: u8, good: u8, cost: u8 },
    Workers { die: u8 },
    Buy { depot: u8, slot: u8, drop: u8, workers: bool }, // depot 6 is the black one
    Load { a: u8, b: u8, kinds: u8 },                    // b = 9: only one depot
    Skip,
    End,
}
const KEEP: u8 = 9; // `drop` when there is room

pub fn phase(round: u8) -> usize { (round / 5) as usize }
fn steps(a: u8, b: u8) -> u8 { let d = a.abs_diff(b); d.min(6 - d) }
/// Workers needed to turn die `a` into `b`.
fn price(s: &Seat, a: u8, b: u8, free: bool) -> u8 {
    let d = steps(a, b).saturating_sub(free as u8);
    if s.has(8) { d.div_ceil(2) } else { d }
}

impl State {
    pub fn ordered(&self) -> usize { // who goes first next round
        match self.p[0].track.cmp(&self.p[1].track) { std::cmp::Ordering::Greater => 0, std::cmp::Ordering::Less => 1, _ => self.top }
    }
    /// Spaces next to the estate that can still be filled.
    pub fn edge(&self, b: &Board, me: usize) -> u64 {
        let f = self.p[me].filled;
        bits(f).fold(0, |m, c| m | b.near[c]) & !f
    }
    /// Spaces where a tile may go, whatever the die.
    pub fn spots(&self, b: &Board, me: usize, t: Tile, edge: u64) -> u64 {
        let (s, c) = (&self.p[me], colour(t));
        let mut m = edge & b.of_colour[c];
        if c == BUILDING && !s.has(1) {
            for k in bits(m) { if s.town[b.region[k]] >> (t - 8) & 1 == 1 { m &= !(1 << k); } }
        }
        m
    }
    fn drops(&self, me: usize, out: &mut Vec<Move>, make: impl Fn(u8) -> Move) {
        if self.p[me].free_slot().is_some() { out.push(make(KEEP)); return; }
        let r = &self.p[me].reserve;
        for i in 0..3 { if !r[..i].contains(&r[i]) { out.push(make(i as u8)); } }
    }
    pub fn moves(&self, b: &Board, me: usize, out: &mut Vec<Move>) {
        out.clear();
        let s = &self.p[me];
        let edge = self.edge(b, me);
        let place = |out: &mut Vec<Move>, die: u8, value: u8| {
            for i in 0..3 {
                let t = s.reserve[i];
                if t == NONE || s.reserve[..i].contains(&t) { continue; }
                let c = colour(t);
                let free = match c { BUILDING => s.has(9), SHIP | ANIMAL => s.has(10), _ => s.has(11) };
                for k in bits(self.spots(b, me, t, edge)) {
                    let cost = if die == 2 { 0 } else { price(s, value, b.die[k], free) };
                    if cost <= s.workers { out.push(Move::Place { die, from: i as u8, space: k as u8, cost }); }
                }
            }
        };
        let sell = |out: &mut Vec<Move>, die: u8, value: u8| {
            for g in 0..6 {
                let cost = if die == 2 { 0 } else { price(s, value, g as u8 + 1, false) };
                if s.goods[g] > 0 && cost <= s.workers { out.push(Move::Sell { die, good: g as u8, cost }); }
            }
        };
        let take = |out: &mut Vec<Move>, die: u8, value: u8, allowed: u8| {
            for d in 0..6 {
                let cost = if die == 2 { 0 } else { price(s, value, d as u8 + 1, s.has(12)) };
                if cost > s.workers { continue; }
                for slot in 0..2 {
                    let t = self.depot[d][slot];
                    if t != NONE && allowed >> colour(t) & 1 == 1 {
                        self.drops(me, out, |drop| Move::Take { die, depot: d as u8, slot: slot as u8, drop, cost });
                    }
                }
            }
        };
        match self.bonus {
            Bonus::None => {
                for die in 0..2 {
                    let v = self.dice[me][die];
                    if v == 0 || (die == 1 && v == self.dice[me][0]) { continue; }
                    let die = die as u8;
                    take(out, die, v, 63); place(out, die, v); sell(out, die, v);
                    out.push(Move::Workers { die });
                }
                if self.dice[me] == [0, 0] { out.push(Move::End); }
            }
            Bonus::Castle => { take(out, 2, 0, 63); place(out, 2, 0); sell(out, 2, 0); out.push(Move::Workers { die: 2 }); }
            Bonus::Sell => { sell(out, 2, 0); out.push(Move::Skip); }
            Bonus::Hall => { place(out, 2, 0); out.push(Move::Skip); }
            Bonus::Take(c) => { take(out, 2, 0, c); out.push(Move::Skip); }
            Bonus::Ship => {
                let held = (0..6).filter(|&g| s.goods[g] > 0).fold(0u8, |m, g| m | 1 << g);
                let room = 3 - held.count_ones();
                let mut load = |a: usize, b: usize| {
                    let here = (0..6).filter(|&g| self.cargo[a][g] + if b < 6 { self.cargo[b][g] } else { 0 } > 0).fold(0u8, |m, g| m | 1 << g);
                    if here == 0 { return; }
                    let (old, new) = (here & held, here & !held);
                    if old == 0 && room == 0 { return; }
                    let want = new.count_ones().min(room);
                    for m in 0..64u8 { if m & !new == 0 && m.count_ones() == want {
                        out.push(Move::Load { a: a as u8, b: b as u8, kinds: old | m });
                    }}
                };
                for a in 0..6 { load(a, 9); if s.has(5) { load(a, (a + 1) % 6); } }
                if out.is_empty() { out.push(Move::Skip); }
            }
        }
        if !s.bought {
            let (silver, workers) = (s.silver >= 2, s.has(6) && s.workers >= 2);
            if silver || workers {
                for slot in 0..4 { if self.black[slot] != NONE {
                    if silver { self.drops(me, out, |drop| Move::Buy { depot: 6, slot: slot as u8, drop, workers: false }); }
                    if workers { self.drops(me, out, |drop| Move::Buy { depot: 6, slot: slot as u8, drop, workers: true }); }
                }}
            }
            if workers {
                for d in 0..6 { for slot in 0..2 { if self.depot[d][slot] != NONE {
                    self.drops(me, out, |drop| Move::Buy { depot: d as u8, slot: slot as u8, drop, workers: true });
                }}}
            }
        }
    }

    fn store(&mut self, me: usize, t: Tile, drop: u8) {
        let i = if drop == KEEP { self.p[me].free_slot().unwrap() } else { drop as usize };
        self.p[me].reserve[i] = t;
    }
    fn spend(&mut self, me: usize, die: u8, cost: u8) {
        if die < 2 { self.dice[me][die as usize] = 0; } else { self.bonus = Bonus::None; }
        self.p[me].workers -= cost;
    }
    pub fn apply(&mut self, b: &Board, me: usize, m: &Move) {
        match *m {
            Move::Take { die, depot, slot, drop, cost } => {
                self.spend(me, die, cost);
                let t = std::mem::replace(&mut self.depot[depot as usize][slot as usize], NONE);
                self.store(me, t, drop);
            }
            Move::Buy { depot, slot, drop, workers } => {
                self.p[me].bought = true;
                if workers { self.p[me].workers -= 2; } else { self.p[me].silver -= 2; }
                let from = if depot == 6 { &mut self.black[slot as usize] } else { &mut self.depot[depot as usize][slot as usize] };
                let t = std::mem::replace(from, NONE);
                self.store(me, t, drop);
            }
            Move::Workers { die } => {
                self.spend(me, die, 0);
                let s = &mut self.p[me];
                s.workers += if s.has(14) { 4 } else { 2 };
                s.silver += s.has(13) as u8;
            }
            Move::Sell { die, good, cost } => {
                self.spend(me, die, cost);
                let s = &mut self.p[me];
                let n = std::mem::replace(&mut s.goods[good as usize], 0);
                s.sold[good as usize] += n;
                s.silver += if s.has(3) { 2 } else { 1 };
                s.workers += s.has(4) as u8;
                s.score(GOODS, 2 * n as i32);
            }
            Move::Load { a, b: other, kinds } => {
                self.bonus = Bonus::None;
                for d in [a, other] { if d < 6 { for g in 0..6 { if kinds >> g & 1 == 1 {
                    self.p[me].goods[g] += std::mem::replace(&mut self.cargo[d as usize][g], 0);
                }}}}
            }
            Move::Skip => self.bonus = Bonus::None,
            Move::End => {}
            Move::Place { die, from, space, cost } => {
                self.spend(me, die, cost);
                let t = std::mem::replace(&mut self.p[me].reserve[from as usize], NONE);
                self.put(b, me, t, space as usize);
            }
        }
    }
    fn put(&mut self, b: &Board, me: usize, t: Tile, space: usize) {
        let (r, c) = (b.region[space], colour(t));
        debug_assert!(b.colour[space] == c && self.p[me].filled >> space & 1 == 0);
        self.p[me].filled |= 1 << space;
        match c {
            CASTLE => self.bonus = Bonus::Castle,
            SHIP => {
                self.bonus = Bonus::Ship;
                self.p[me].track += 1;
                if self.p[me].track == self.p[1 - me].track { self.top = me; }
            }
            ANIMAL => {
                let (k, n) = herd(t);
                let s = &mut self.p[me];
                let r = pasture(b, r);
                s.herds[r][k] += 1; s.heads[r][k] += n as u8;
                let pts = s.heads[r][k] as i32 + if s.has(7) { s.herds[r][k] as i32 } else { 0 };
                s.score(LIVESTOCK, pts);
            }
            MONK => self.p[me].monks |= 1 << (t - 32),
            BUILDING => {
                let k = t as usize - 8;
                let s = &mut self.p[me];
                s.town[r] |= 1 << k;
                s.built[k] += 1;
                match k {
                    WAREHOUSE => self.bonus = Bonus::Sell,
                    WORKSHOP => self.bonus = Bonus::Take(1 << BUILDING),
                    CHURCH => self.bonus = Bonus::Take(1 << CASTLE | 1 << MINE | 1 << MONK),
                    MARKET => self.bonus = Bonus::Take(1 << SHIP | 1 << ANIMAL),
                    BOARDING => s.workers += 4,
                    BANK => s.silver += 2,
                    HALL => self.bonus = Bonus::Hall,
                    _ => s.score(TOWER, 4),
                }
            }
            _ => {}
        }
        let s = &mut self.p[me];
        if b.regions[r] & !s.filled == 0 {
            let n = b.region_size[r];
            s.score(SIZE, n * (n + 1) / 2);
            s.score(PHASE, PHASE_BONUS[phase(self.round)]);
        }
        if b.of_colour[c] & !s.filled == 0 {
            let pts = BONUS[self.taken[c] as usize];
            self.taken[c] += 1;
            s.claimed += 1;
            s.score(COLOUR, pts);
        }
    }
    /// Closes a round once both players have moved. At a phase end mines pay and all depots empty;
    /// the caller refills them and rolls the dice.
    pub fn next_round(&mut self, b: &Board) {
        if self.round % 5 == 4 {
            for s in &mut self.p {
                let n = (s.filled & b.of_colour[MINE]).count_ones() as u8;
                s.silver += n;
                if s.has(2) { s.workers += n; }
            }
            self.depot = [[NONE; 2]; 6];
            self.black = [NONE; 4];
        }
        self.round += 1;
        self.first = self.ordered();
        for s in &mut self.p { s.bought = false; }
    }
    /// Points a player would add if the game ended now: leftovers and scoring monasteries.
    pub fn closing(&self, me: usize) -> (i32, i32) {
        let s = &self.p[me];
        let left = s.goods.iter().map(|&g| g as i32).sum::<i32>() + s.silver as i32 + s.workers as i32 / 2;
        let mut m = 0;
        if s.monks >> 15 != 0 {
            if s.has(15) { m += 2 * s.sold.iter().filter(|&&n| n > 0).count() as i32; }
            for i in 0..8 { if s.has(16 + i) { m += 4 * s.built[PATRON[i]] as i32; } }
            if s.has(24) { m += 4 * (0..4).filter(|&k| s.herds.iter().any(|r| r[k] > 0)).count() as i32; }
            if s.has(25) { m += s.sold.iter().map(|&n| n as i32).sum::<i32>(); }
            if s.has(26) { m += 3 * s.claimed as i32; }
        }
        (left, m)
    }
    /// Final scoring. Returns the winner: most points, then fewest empty spaces, then furthest back on the turn track.
    pub fn finish(&mut self) -> usize {
        for me in 0..2 {
            let (left, m) = self.closing(me);
            self.p[me].score(LEFTOVER, left);
            self.p[me].score(MONASTERY, m);
        }
        let key = |p: usize| (self.p[p].vp, self.p[p].filled.count_ones(), self.ordered() != p);
        (key(1) > key(0)) as usize
    }
}
/// Livestock regions numbered from 0 (at most 6 of them).
pub fn pasture(b: &Board, region: usize) -> usize { b.region_colour[..region].iter().filter(|&&c| c == ANIMAL).count() }

/// Colours of the tiles laid out at depots 1-6 with two players.
pub const DEPOTS: [[usize; 2]; 6] = [[SHIP, BUILDING], [CASTLE, MONK], [ANIMAL, BUILDING], [SHIP, BUILDING], [MINE, MONK], [ANIMAL, BUILDING]];
/// Monasteries with black backs.
pub const BLACK_MONKS: [usize; 6] = [7, 12, 14, 15, 24, 25];

/// (ordinary supply by colour, black supply)
pub fn supply() -> ([Vec<Tile>; 6], Vec<Tile>) {
    let mut o: [Vec<Tile>; 6] = Default::default();
    let mut k = vec![];
    o[CASTLE] = vec![T_CASTLE; 14]; k.extend([T_CASTLE; 2]);
    o[SHIP] = vec![T_SHIP; 20]; k.extend([T_SHIP; 6]);
    o[MINE] = vec![T_MINE; 10]; k.extend([T_MINE; 2]);
    for b in 0..8 { o[BUILDING].extend([building(b); 5]); k.extend([building(b); 2]); }
    for a in 0..4 { o[ANIMAL].extend([2, 2, 3, 3, 4].map(|n| animal(a, n))); k.extend([3, 4].map(|n| animal(a, n))); }
    for n in 1..=26 { if BLACK_MONKS.contains(&n) { k.push(monk(n)) } else { o[MONK].push(monk(n)) } }
    (o, k)
}

/// The visible state plus everything still hidden, all fixed when the game is dealt.
pub struct Table {
    pub st: State,
    tiles: [[[Tile; 2]; 6]; 5], black: [[Tile; 4]; 5],
    goods: [u8; 25], pub white: [u8; 25], rolls: [[[u8; 2]; 2]; 25],
}
impl Table {
    pub fn deal(b: &Board, start: usize, seed: u64) -> Table {
        let mut rng = Rng::new(seed);
        let (mut o, mut k) = supply();
        for v in &mut o { rng.shuffle(v); }
        rng.shuffle(&mut k);
        let mut goods: Vec<u8> = (0..42).map(|i| i / 7).collect();
        rng.shuffle(&mut goods);
        let mut tiles = [[[NONE; 2]; 6]; 5];
        let mut black = [[NONE; 4]; 5];
        for ph in 0..5 {
            for d in 0..6 { for s in 0..2 { tiles[ph][d][s] = o[DEPOTS[d][s]].pop().unwrap(); } }
            for s in 0..4 { black[ph][s] = k.pop().unwrap(); }
        }
        let mut hidden = [0; 25];
        hidden.copy_from_slice(&goods[..25]);
        let mut white = [0; 25];
        let mut rolls = [[[0; 2]; 2]; 25];
        for r in 0..25 { white[r] = rng.die(); for p in 0..2 { rolls[r][p] = [rng.die(), rng.die()]; } }
        let seat = |p: usize| {
            let mut g = [0; 6];
            for i in 0..3 { g[goods[25 + p * 3 + i] as usize] += 1; }
            Seat { filled: 1 << start, monks: 0, vp: 0, from: [0; 8], reserve: [NONE; 3], goods: g, sold: [0; 6], silver: 1,
                workers: p as u8 + 1, herds: [[0; 4]; 6], heads: [[0; 4]; 6], town: [0; 24], built: [0; 8], claimed: 0, track: 0, bought: false }
        };
        debug_assert!(b.colour[start] == CASTLE);
        let st = State { p: [seat(0), seat(1)], depot: [[NONE; 2]; 6], black: [NONE; 4], cargo: [[0; 6]; 6], taken: [0; 6],
            round: 0, first: 0, top: 0, dice: [[0; 2]; 2], bonus: Bonus::None };
        let mut t = Table { st, tiles, black, goods: hidden, white, rolls };
        t.open_round();
        t
    }
    /// Refills at the start of a phase, lands one good and rolls the dice.
    pub fn open_round(&mut self) {
        let r = self.st.round as usize;
        if r % 5 == 0 { self.st.depot = self.tiles[r / 5]; self.st.black = self.black[r / 5]; }
        self.st.cargo[self.white[r] as usize - 1][self.goods[r] as usize] += 1;
        self.st.dice = self.rolls[r];
    }
    pub fn landed(&self) -> u8 { self.goods[self.st.round as usize] }
}
