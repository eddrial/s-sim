use super::*;

/// A table in phase A with nothing on it, both players with one castle in the centre of duchy 1.
fn blank() -> (Board, State) {
    let b = Board::load("1");
    let mut st = Table::deal(&b, 18, 1).st;
    st.depot = [[NONE; 2]; 6]; st.black = [NONE; 4]; st.cargo = [[0; 6]; 6]; st.dice = [[0; 2]; 2];
    for s in &mut st.p { s.goods = [0; 6]; s.silver = 0; s.workers = 0; }
    (b, st)
}
fn at(b: &Board, row: u8, space: u8) -> usize { b.label.iter().position(|&l| l == (row, space)).unwrap() }
fn legal(b: &Board, st: &State, me: usize) -> Vec<Move> { let mut v = vec![]; st.moves(b, me, &mut v); v }
/// Places a tile on a space for free.
fn put(b: &Board, st: &mut State, me: usize, t: Tile, row: u8, space: u8) {
    st.p[me].reserve[0] = t;
    st.apply(b, me, &Move::Place { die: 2, from: 0, space: at(b, row, space) as u8, cost: 0 });
}
fn fill(b: &Board, st: &mut State, me: usize, row: u8, space: u8) { st.p[me].filled |= 1 << at(b, row, space); }

#[test]
fn duchies() {
    for (n, regions) in [("1", 13), ("8", 21)] {
        let b = Board::load(n);
        assert_eq!(b.of_colour.map(|m| m.count_ones()), [4, 6, 6, 3, 6, 12]);
        assert_eq!(b.regions.len(), regions);
        assert_eq!(b.near.iter().map(|m| m.count_ones()).sum::<u32>(), 180); // 90 shared edges
    }
    let b = Board::load("1");
    let mut towns: Vec<i32> = (0..13).filter(|&r| b.region_colour[r] == BUILDING).map(|r| b.region_size[r]).collect();
    towns.sort();
    assert_eq!(towns, [1, 3, 3, 5]); // as the 2019 rulebook describes duchy 1
}
#[test]
fn tile_supply() {
    let (o, k) = supply();
    assert_eq!(o.each_ref().map(|v| v.len()), [14, 20, 20, 10, 20, 40]);
    assert_eq!(k.len(), 40);
    let mut n = [0; 6];
    for t in o.iter().flatten().chain(&k) { n[colour(*t)] += 1; }
    assert_eq!(n, [16, 26, 28, 12, 26, 56]);
    let mut monks: Vec<Tile> = o.iter().flatten().chain(&k).copied().filter(|&t| t > 32).collect();
    monks.sort();
    assert_eq!(monks, (33..=58).collect::<Vec<u8>>());
}
#[test]
fn setup() {
    let b = Board::load("1");
    let t = Table::deal(&b, 18, 5);
    assert_eq!((t.st.p[0].workers, t.st.p[1].workers, t.st.p[0].silver, t.st.p[1].silver), (1, 2, 1, 1));
    assert!(t.st.p.iter().all(|s| s.goods.iter().sum::<u8>() == 3 && s.vp == 0));
    for d in 0..6 { assert_eq!(t.st.depot[d].map(colour), DEPOTS[d]); }
    assert_eq!(t.st.first, 0);
}
#[test]
fn dice_wrap_and_workers_pay() {
    let (b, mut st) = blank();
    st.depot[0][0] = T_SHIP; // depot 1
    st.dice[0] = [6, 0];
    let takes = |st: &State| legal(&b, st, 0).into_iter().filter(|m| matches!(m, Move::Take { .. })).collect::<Vec<_>>();
    assert!(takes(&st).is_empty());
    st.p[0].workers = 1;
    assert_eq!(takes(&st), [Move::Take { die: 0, depot: 0, slot: 0, drop: 9, cost: 1 }]);
    st.apply(&b, 0, &takes(&st)[0].clone());
    assert_eq!((st.p[0].workers, st.p[0].reserve[0], st.depot[0][0], st.dice[0]), (0, T_SHIP, NONE, [0, 0]));
    // Die 4 to depot 1 is three steps: 2 workers with monastery 8, 1 with monasteries 8 and 12.
    st.depot[0][0] = T_SHIP; st.dice[0] = [4, 0]; st.p[0].workers = 2; st.p[0].monks = 1 << 8;
    assert!(matches!(takes(&st)[0], Move::Take { cost: 2, .. }));
    st.p[0].monks |= 1 << 12;
    assert!(matches!(takes(&st)[0], Move::Take { cost: 1, .. }));
}
#[test]
fn a_full_reserve_must_discard() {
    let (b, mut st) = blank();
    st.depot[2][0] = T_MINE; st.dice[0] = [3, 0];
    st.p[0].reserve = [T_SHIP, T_SHIP, T_CASTLE];
    let v: Vec<Move> = legal(&b, &st, 0).into_iter().filter(|m| matches!(m, Move::Take { .. })).collect();
    assert_eq!(v.len(), 2); // drop a ship or the castle
}
#[test]
fn placing_needs_colour_number_and_a_neighbour() {
    let (b, mut st) = blank();
    st.p[0].reserve[0] = T_SHIP; st.dice[0] = [5, 0];
    let v: Vec<Move> = legal(&b, &st, 0).into_iter().filter(|m| matches!(m, Move::Place { .. })).collect();
    assert_eq!(v, [Move::Place { die: 0, from: 0, space: at(&b, 4, 5) as u8, cost: 0 }]);
}
#[test]
fn one_building_of_a_kind_per_town() {
    let (b, mut st) = blank();
    put(&b, &mut st, 0, building(BANK), 3, 3); // the single town above the centre
    assert_eq!(st.p[0].silver, 2);
    assert_eq!((st.p[0].from[SIZE], st.p[0].from[PHASE]), (1, 10));
    put(&b, &mut st, 0, building(BANK), 5, 4);
    let edge = st.edge(&b, 0);
    let town = b.regions[b.region[at(&b, 5, 4)]];
    assert_eq!(st.spots(&b, 0, building(BANK), edge) & town, 0);
    assert_ne!(st.spots(&b, 0, building(HALL), edge) & town, 0);
    st.p[0].monks = 1 << 1;
    assert_ne!(st.spots(&b, 0, building(BANK), edge) & town, 0);
}
#[test]
fn livestock_scores_again() {
    let (b, mut st) = blank();
    fill(&b, &mut st, 0, 3, 3);
    put(&b, &mut st, 0, animal(0, 2), 3, 2);
    put(&b, &mut st, 0, animal(1, 3), 3, 1);
    put(&b, &mut st, 0, animal(0, 4), 2, 2);
    assert_eq!(st.p[0].from[LIVESTOCK], 2 + 3 + 6);
    st.p[0].monks = 1 << 7;
    put(&b, &mut st, 0, animal(0, 3), 2, 1);
    assert_eq!(st.p[0].from[LIVESTOCK], 11 + 9 + 3); // three sheep tiles, one extra point each
    put(&b, &mut st, 0, animal(0, 3), 1, 1);
    assert_eq!((st.p[0].from[SIZE], st.p[0].from[PHASE]), (15, 10)); // pasture of five in phase A
}
#[test]
fn selling() {
    let (b, mut st) = blank();
    st.p[0].goods = [0, 3, 1, 0, 0, 0]; st.dice[0] = [2, 0];
    st.apply(&b, 0, &Move::Sell { die: 0, good: 1, cost: 0 });
    let s = st.p[0];
    assert_eq!((s.vp, s.silver, s.goods, s.sold[1]), (6, 1, [0, 0, 1, 0, 0, 0], 3));
    st.p[0].monks = 1 << 3 | 1 << 4;
    st.bonus = Bonus::Sell;
    st.apply(&b, 0, &Move::Sell { die: 2, good: 2, cost: 0 });
    assert_eq!((st.p[0].silver, st.p[0].workers), (3, 1));
}
#[test]
fn ships_load_up_to_three_kinds_and_move_up() {
    let (b, mut st) = blank();
    st.cargo[3] = [2, 1, 1, 0, 0, 0]; st.p[1].goods = [1, 0, 0, 0, 1, 0];
    put(&b, &mut st, 1, T_SHIP, 4, 3);
    assert_eq!((st.p[1].track, st.ordered()), (1, 1));
    let v = legal(&b, &st, 1);
    assert_eq!(v.len(), 2); // goods 1 always, plus goods 2 or goods 3
    st.apply(&b, 1, &v[0]);
    assert_eq!((st.p[1].goods, st.cargo[3]), ([3, 1, 0, 0, 1, 0], [0, 0, 1, 0, 0, 0]));
    put(&b, &mut st, 0, T_SHIP, 4, 3);
    assert_eq!(st.ordered(), 0); // same space, latest arrival on top
}
#[test]
fn monastery_5_loads_from_neighbours_including_6_and_1() {
    let (b, mut st) = blank();
    st.cargo[5][0] = 1; st.cargo[0][1] = 1; st.p[0].monks = 1 << 5;
    put(&b, &mut st, 0, T_SHIP, 4, 3);
    assert!(legal(&b, &st, 0).contains(&Move::Load { a: 5, b: 0, kinds: 3 }));
}
#[test]
fn chains_resolve_in_order() {
    let (b, mut st) = blank();
    // Castle, whose action places a city hall, which places a watchtower.
    st.p[0].reserve = [T_CASTLE, building(HALL), building(WATCHTOWER)];
    for (r, k) in [(3, 3), (3, 4), (2, 4)] { fill(&b, &mut st, 0, r, k); }
    st.apply(&b, 0, &Move::Place { die: 2, from: 0, space: at(&b, 2, 3) as u8, cost: 0 });
    assert_eq!(st.bonus, Bonus::Castle);
    st.apply(&b, 0, &Move::Place { die: 2, from: 1, space: at(&b, 3, 5) as u8, cost: 0 });
    assert_eq!(st.bonus, Bonus::Hall);
    st.apply(&b, 0, &Move::Place { die: 2, from: 2, space: at(&b, 3, 6) as u8, cost: 0 });
    assert_eq!((st.bonus, st.p[0].from[TOWER], st.p[0].reserve), (Bonus::None, 4, [NONE; 3]));
}
#[test]
fn church_market_workshop_offer_the_right_tiles() {
    let (b, mut st) = blank();
    st.depot = DEPOTS.map(|d| d.map(|c| match c { CASTLE => T_CASTLE, SHIP => T_SHIP, ANIMAL => animal(0, 2), MINE => T_MINE, MONK => monk(1), _ => building(0) }));
    for (k, n) in [(WORKSHOP, 4), (CHURCH, 4), (MARKET, 4)] {
        let mut x = st;
        put(&b, &mut x, 0, building(k), 3, 3);
        assert_eq!(legal(&b, &x, 0).iter().filter(|m| matches!(m, Move::Take { .. })).count(), n);
    }
}
#[test]
fn buying() {
    let (b, mut st) = blank();
    st.black[1] = T_MINE; st.depot[2][0] = T_CASTLE;
    let buys = |st: &State| legal(&b, st, 0).into_iter().filter(|m| matches!(m, Move::Buy { .. })).collect::<Vec<_>>();
    st.p[0].workers = 2;
    assert!(buys(&st).is_empty());
    st.p[0].silver = 4;
    assert_eq!(buys(&st).len(), 1);
    st.p[0].monks = 1 << 6; // workers buy from any depot, silver still only from the black one
    assert_eq!(buys(&st).len(), 3);
    st.apply(&b, 0, &Move::Buy { depot: 2, slot: 0, drop: 9, workers: true });
    assert_eq!((st.p[0].workers, st.p[0].silver, st.p[0].reserve[0]), (0, 4, T_CASTLE));
    st.p[0].workers = 2;
    assert!(buys(&st).is_empty()); // once per turn
    st.next_round(&b);
    assert!(!buys(&st).is_empty());
}
#[test]
fn worker_action() {
    let (b, mut st) = blank();
    st.dice[0] = [1, 1];
    st.apply(&b, 0, &Move::Workers { die: 0 });
    assert_eq!((st.p[0].workers, st.p[0].silver), (2, 0));
    st.p[0].monks = 1 << 13 | 1 << 14;
    st.apply(&b, 0, &Move::Workers { die: 1 });
    assert_eq!((st.p[0].workers, st.p[0].silver), (6, 1));
}
#[test]
fn mines_pay_at_phase_end_only() {
    let (b, mut st) = blank();
    st.p[0].filled |= b.of_colour[MINE]; st.p[0].monks = 1 << 2;
    st.depot[0][0] = T_SHIP; st.cargo[0][0] = 1;
    for _ in 0..4 { st.next_round(&b); }
    assert_eq!(st.p[0].silver, 0);
    st.next_round(&b);
    assert_eq!((st.p[0].silver, st.p[0].workers, st.depot[0][0], st.cargo[0][0]), (3, 3, NONE, 1)); // goods stay
}
#[test]
fn colour_bonus_first_and_second() {
    let (b, mut st) = blank();
    for me in [1, 0] {
        for (r, k) in [(5, 3), (6, 2)] { fill(&b, &mut st, me, r, k); }
        put(&b, &mut st, me, T_MINE, 7, 1);
    }
    assert_eq!((st.p[1].from[COLOUR], st.p[0].from[COLOUR]), (5, 2));
}
#[test]
fn final_scoring() {
    let (_, mut st) = blank();
    let s = &mut st.p[0];
    s.goods = [1, 0, 2, 0, 0, 0]; s.silver = 2; s.workers = 5; // 3 + 2 + 2
    s.sold = [3, 0, 0, 1, 0, 0]; s.built[BANK] = 2; s.herds[0][0] = 2; s.herds[1][3] = 1; s.claimed = 2;
    s.monks = 1 << 15 | 1 << 22 | 1 << 24 | 1 << 25 | 1 << 26; // 4 + 8 + 8 + 4 + 6
    assert_eq!(st.closing(0), (7, 30));
    // Each patron monastery pays for its own building.
    for (n, k) in [(16, WAREHOUSE), (17, WATCHTOWER), (18, WORKSHOP), (19, CHURCH), (20, MARKET), (21, BOARDING), (22, BANK), (23, HALL)] {
        assert_eq!(PATRON[n - 16], k);
    }
}
#[test]
fn ties() {
    let (_, st) = blank();
    let mut x = st;
    assert_eq!(x.finish(), 1); // all equal: the one further back wins, and player 1 is on top
    x = st; x.p[0].filled |= 1; // fewer empty spaces
    assert_eq!(x.finish(), 0);
}
#[test]
fn games_audit_and_repeat() {
    let cfg = Config::load("golden");
    for board in ["1", "8"] { let b = Board::load(board); for (set, n) in [("S1", 13), ("R1", 3)] { for x in 0..n { for y in 0..n {
        let deck = (x * 13 + y) as u64;
        let (o, q) = (play(&b, [&cfg; 2], [x, 12 - y], [plan_of(set); 2], deck, 7, true, None), play(&b, [&cfg; 2], [x, 12 - y], [plan_of(set); 2], deck, 7, true, None));
        assert_eq!((o.winner, o.print[0].points, o.print[1].points), (q.winner, q.print[0].points, q.print[1].points));
    }}}}
}
/// Saved results stay valid only while the same game plays out the same way. If this fails and you meant
/// to change the play, raise VERSION in fingerprint.rs and run `UPDATE_GOLDEN=1 cargo test --release golden`.
#[test]
fn golden_games_are_unchanged() {
    let cfg = Config::load("golden"); // its own weights, so tuning config/ is not a code change
    let mut text = String::new();
    for board in ["1", "8"] { let b = Board::load(board); for (k, (x, y)) in pairs().into_iter().enumerate() {
        for set in if k % 9 == 0 { vec!["S1", "S2", "R1"] } else { vec!["S1"] } {
            let o = play(&b, [&cfg; 2], [x, y], [plan_of(set); 2], k as u64, 7, false, None);
            text.push_str(&format!("{board}{set}{x}{y}{}{:?}{:?}", o.winner, o.print[0].did, o.print[1].did));
        }
    }}
    fingerprint::check_golden(&fingerprint::hash(&text));
}
