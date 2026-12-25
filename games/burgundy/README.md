# The Castles of Burgundy

2 players, base game, 2019 edition, 13 strategies. One full game in words: [example](examples/landowner-v-castellan-R1.md).

    cargo run --release -- run --board=1 --set=S1 --games=1000 --out=S1.csv
    cargo run --release -- log --board=8 --a=Sprinter --b=Scholar --set=R1 --deck=5
    cargo run --release -- duel --set=S2 --against-set=S1 --config=config --against=config

## Sets

| Set | Looks ahead |
|---|---|
| S1 | to the end of this turn, including every bonus action |
| S2 | to the end of the next turn, with the rival standing still |
| R1 | the same, but the rival replies like Adapter, in the real turn order |

- A turn is searched step by step, keeping the best 8 positions. S2 and R1 follow the best 5 finished turns, each over the same 4 imagined dice rolls.
- Future dice and tiles are never known. If the next turn is in a new phase, the depots are empty in the player's imagination.
- In R1 the rival may move twice, once or not at all between two turns, because ships change the turn order.
- Random plays any legal move. Opportunist picks one step at a time.

## Choices to know about

- **Both players use the same duchy.** On duchy 1 the starting castle is in the centre. Duchy 8 allows any castle space, so it rotates over all four from deal to deal; both players get the same one.
- **Every deal is played twice with seats swapped**, and all pairings and sets use the same deals.
- Monastery 6: one purchase per turn, either 2 silver for a black tile or 2 workers for any tile from any depot.
- Ties: fewest empty spaces, then furthest back on the turn track. So there are no draws.

## Weights (`config/weights.csv`)

They only change what a player *aims for*; real points are the same for all. They fade to neutral over the last 4 turns.

| Column | Meaning |
|---|---|
| livestock, goods, size, early, colour | how much those points are worth to it: 1 is neutral, 2 is double. `early` is the 10-8-6-4-2 bonus for finishing a region in phase A-E |
| resources | multiplier on the extra worth of workers and silver |
| castle ... building | extra points per tile of that colour placed |
| block | share of the rival's best available tile that counts against it |

Adapter plays neutral weights, like Sprinter when 15+ points ahead and like Blocker when 15+ behind.

The strategy weights are hand-set, not tuned. The shared settings in `config/settings.csv` were tuned with `duel`, neutral player against neutral player, because the first guesses took far too many workers.

## Where the data comes from

- Rules: the 2019 rulebook. Monastery 6 and duchy 8 were checked against a physical copy.
- Duchy colours: compared space by space with images of the boards. Duchy 1 also agrees with a second, independent list.
- Livestock counts, black-backed monasteries and the colours at each depot come from [a fan project's notes](https://github.com/ness001/castles-of-burgundy) on the 2011 edition, and are not checked against a 2019 copy. Only facts were taken, no code.
