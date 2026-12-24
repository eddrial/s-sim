//! Rules of Splendor for 2 to 4 players. No strategy lives here.
//! Colour order everywhere: 0 white, 1 blue, 2 green, 3 red, 4 black, 5 gold.

pub const NONE: u8 = 255; // empty slot
pub const UNK: u8 = 254; // a card whose face is not known (blind reserve inside a look-ahead)
pub const COL: [&str; 6] = ["white", "blue", "green", "red", "black", "gold"];

pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) * n as u64 >> 32) as usize
    }
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[derive(Clone)]
pub struct Card {
    pub level: usize,
    pub bonus: usize,
    pub pts: i8,
    pub cost: [i8; 5],
}
pub struct Noble {
    pub name: String,
    pub req: [i8; 5],
}
pub struct Data {
    pub cards: Vec<Card>,
    pub nobles: Vec<Noble>,
}

impl Data {
    pub fn load() -> Data {
        let cards: Vec<Card> = include_str!("../data/cards.csv").lines().skip(1).map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            let mut cost = [0; 5];
            for i in 0..5 { cost[i] = f[3 + i].parse().unwrap(); }
            Card {
                level: f[0].parse().unwrap(),
                bonus: COL.iter().position(|c| *c == f[1]).unwrap(),
                pts: f[2].parse().unwrap(),
                cost,
            }
        }).collect();
        let nobles: Vec<Noble> = include_str!("../data/nobles.csv").lines().skip(1).map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            let mut req = [0; 5];
            for i in 0..5 { req[i] = f[1 + i].parse().unwrap(); }
            Noble { name: f[0].to_string(), req }
        }).collect();
        assert_eq!((cards.len(), nobles.len()), (90, 10));
        Data { cards, nobles }
    }
}

/// Everything on the table. The decks are kept apart so a look-ahead cannot see them.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct State {
    pub n: usize, // players; seats beyond this stay empty
    pub sup: [i8; 6],
    pub tok: [[i8; 6]; 4],
    pub bon: [[i8; 5]; 4],
    pub pts: [i8; 4],
    pub ncards: [u8; 4],
    pub res: [[u8; 3]; 4],
    pub hidden: [[bool; 3]; 4], // reserved blind: only the owner knows the face
    pub board: [u8; 12],        // slots 0-3 level 1, 4-7 level 2, 8-11 level 3
    pub nobles: [u8; 5],
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    Take { take: [i8; 5], ret: [i8; 6] },
    Buy(usize),                              // 0-11 table, 12-14 own reserve
    Reserve { slot: usize, ret: [i8; 6] },   // from the table
    Blind { level: usize, ret: [i8; 6] },    // top of a deck, level 0-2
    Pass,
}

/// What a move did, beyond the new state.
#[derive(Clone, Copy, Default)]
pub struct Effect {
    pub noble: Option<u8>,
    pub paid: [i8; 6],
}

/// Tokens per colour at the start. There are always 5 gold.
pub fn pile(players: usize) -> i8 { match players { 2 => 4, 3 => 5, _ => 7 } }

pub fn total(t: &[i8; 6]) -> i8 { t.iter().sum() }

impl State {
    pub fn card_at(&self, p: usize, slot: usize) -> u8 {
        if slot < 12 { self.board[slot] } else { self.res[p][slot - 12] }
    }
    pub fn free_reserve(&self, p: usize) -> Option<usize> {
        self.res[p].iter().position(|&c| c == NONE)
    }
    pub fn can_afford(&self, p: usize, c: &Card) -> bool {
        let mut gold = self.tok[p][5];
        for i in 0..5 {
            let short = c.cost[i] - self.bon[p][i] - self.tok[p][i];
            if short > 0 { gold -= short; }
        }
        gold >= 0
    }
    /// Token choices: 3 different, or 2 alike from a pile of 4+.
    /// Fewer than 3 only when fewer than 3 colours are left.
    pub fn takes(&self, out: &mut Vec<[i8; 5]>) {
        out.clear();
        let avail: Vec<usize> = (0..5).filter(|&i| self.sup[i] > 0).collect();
        let n = avail.len();
        if n >= 3 {
            for a in 0..n { for b in a + 1..n { for c in b + 1..n {
                let mut t = [0; 5];
                t[avail[a]] = 1; t[avail[b]] = 1; t[avail[c]] = 1;
                out.push(t);
            }}}
        } else if n > 0 {
            let mut t = [0; 5];
            for &i in &avail { t[i] = 1; }
            out.push(t);
        }
        for i in 0..5 {
            if self.sup[i] >= 4 { let mut t = [0; 5]; t[i] = 2; out.push(t); }
        }
    }
    fn give_back(&mut self, p: usize, ret: &[i8; 6]) {
        for i in 0..6 {
            self.tok[p][i] -= ret[i];
            self.sup[i] += ret[i];
            debug_assert!(self.tok[p][i] >= 0 && ret[i] >= 0);
        }
    }
    pub fn grab(&mut self, p: usize, take: &[i8; 5]) {
        for i in 0..5 { self.tok[p][i] += take[i]; self.sup[i] -= take[i]; }
    }
    pub fn grab_gold(&mut self, p: usize) {
        if self.sup[5] > 0 { self.sup[5] -= 1; self.tok[p][5] += 1; }
    }
    /// Plays a move. Bought or reserved table slots are left empty: the caller refills
    /// them from the deck, and a look-ahead leaves them unknown.
    pub fn apply(&mut self, d: &Data, p: usize, m: &Move) -> Effect {
        let mut e = Effect::default();
        match *m {
            Move::Pass => {}
            Move::Take { take, ret } => { self.grab(p, &take); self.give_back(p, &ret); }
            Move::Reserve { slot, ret } => {
                let f = self.free_reserve(p).expect("reserve is full");
                self.res[p][f] = self.board[slot];
                self.hidden[p][f] = false;
                self.board[slot] = NONE;
                self.grab_gold(p);
                self.give_back(p, &ret);
            }
            Move::Blind { ret, .. } => {
                let f = self.free_reserve(p).expect("reserve is full");
                self.res[p][f] = UNK;
                self.hidden[p][f] = true;
                self.grab_gold(p);
                self.give_back(p, &ret);
            }
            Move::Buy(slot) => {
                let c = &d.cards[self.card_at(p, slot) as usize];
                for i in 0..5 {
                    let need = (c.cost[i] - self.bon[p][i]).max(0);
                    let own = need.min(self.tok[p][i]);
                    e.paid[i] = own;
                    e.paid[5] += need - own;
                }
                self.give_back(p, &e.paid);
                if slot < 12 { self.board[slot] = NONE; }
                else { self.res[p][slot - 12] = NONE; self.hidden[p][slot - 12] = false; }
                self.bon[p][c.bonus] += 1;
                self.pts[p] += c.pts;
                self.ncards[p] += 1;
            }
        }
        // Nobles visit at the end of any turn, one at most. (Two earned at once: the second comes
        // next turn, whatever the player does then.) All are worth 3, so the first that fits is taken.
        for k in 0..self.nobles.len() {
            let n = self.nobles[k];
            if n != NONE && (0..5).all(|i| self.bon[p][i] >= d.nobles[n as usize].req[i]) {
                self.nobles[k] = NONE;
                self.pts[p] += 3;
                e.noble = Some(n);
                break;
            }
        }
        e
    }
}

/// A full table, including the hidden decks.
pub struct Table {
    pub st: State,
    pub decks: [Vec<u8>; 3],
}
impl Table {
    pub fn deal(d: &Data, n: usize, rng: &mut Rng) -> Table {
        let mut decks: [Vec<u8>; 3] = Default::default();
        for (i, c) in d.cards.iter().enumerate() { decks[c.level - 1].push(i as u8); }
        for k in decks.iter_mut() { shuffle(k, rng); }
        let mut nb: Vec<u8> = (0..10).collect();
        shuffle(&mut nb, rng);
        let g = pile(n);
        let mut st = State {
            n, sup: [g, g, g, g, g, 5], tok: [[0; 6]; 4], bon: [[0; 5]; 4], pts: [0; 4], ncards: [0; 4],
            res: [[NONE; 3]; 4], hidden: [[false; 3]; 4], board: [NONE; 12], nobles: [NONE; 5],
        };
        st.nobles[..n + 1].copy_from_slice(&nb[..n + 1]);
        for s in 0..12 { st.board[s] = decks[s / 4].pop().unwrap(); }
        Table { st, decks }
    }
    pub fn play(&mut self, d: &Data, p: usize, m: &Move) -> Effect {
        let e = self.st.apply(d, p, m);
        match *m {
            Move::Buy(s) if s < 12 => self.refill(s),
            Move::Reserve { slot, .. } => self.refill(slot),
            Move::Blind { level, .. } => {
                let f = self.st.res[p].iter().position(|&c| c == UNK).unwrap();
                self.st.res[p][f] = self.decks[level].pop().expect("blind reserve from an empty deck");
            }
            _ => {}
        }
        e
    }
    fn refill(&mut self, s: usize) { self.st.board[s] = self.decks[s / 4].pop().unwrap_or(NONE); }
}
fn shuffle(v: &mut [u8], rng: &mut Rng) {
    for i in (1..v.len()).rev() { v.swap(i, rng.below(i + 1)); }
}
