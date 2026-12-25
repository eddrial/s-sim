# Splendor

Plays Splendor against itself, with 2 or 4 players, to see which strategies win. Thirteen strategies, five ways of looking ahead.

## Run it

**Actions → Simulate → Run workflow**, game `splendor`. See the [main README](../../README.md).

Locally, in this folder: `cargo run --release -- run --set=S1 --games=1000 --out=S1.csv`, then `python3 tools/tables.py S1.csv S1`.
One game in words: `cargo run --release -- log --a=Engine --b=Rush --set=S2 --deck=1` ([example](examples/engine-v-rush-S2.md)).

## Sets

| Set | Looks ahead |
|---|---|
| S1 | us |
| S2 | us-us |
| S3 | us-us-us |
| R1 | us-them-us |
| R2 | us-them-us-them-us |

In S sets the opponent stands still while a player plans. In R sets it makes its best single reply, assumed to play like Adapter. The best 5 moves are followed at each step. Cards that would refill the table are unknown while planning.

## Four players

Variant `4p`. All strategies are mixed at the tables, so changing one means replaying the whole set, and a 14th would need a new seating plan. The table has 7 tokens per colour, 5 gold and 5 nobles.

- The 13 strategies are dealt onto 13 tables of four so that every pair meets exactly once. Line-ups are reshuffled for each batch, and each table is played four times on the same deck, moving everyone round one seat.
- **Wins %** is the share of games won outright; 25% is average. The matrix shows how often the row finishes above the column when both are at the table. A draw counts as a win for nobody.
- Blocker looks at whichever opponent wants a card most. Adapter compares itself with the best opponent.
- In R sets all three opponents reply, in turn order, between a player's own turns.

One game in words: [example](examples/four-player-S2.md).

## Reading the 2-player tables

- Each cell is the share of games the row wins against the column. **A draw counts as a loss for both**, so a pair can add up to less than 100%.
- Each deck is played twice with seats swapped, and every pairing and set uses the same decks.
- The weights are hand-set, not tuned. A result says "this version of Engine beats this version of Rush", no more.

## Weights (`config/weights.csv`)

The unit is one prestige point. A card's value is the sum of these, then faded 15% per turn until it can be bought.

| Column | Meaning |
|---|---|
| points | per prestige point |
| discount | per discount, where 1 is an average colour given what visible cards still cost |
| noble | progress towards nobles: 3 points shared over the cards still missing |
| reserve | bonus for reserving a card: weight × its points / 5 |
| block | how much stopping the opponent's next purchase is worth |
| own_colour | bonus for the strategy's own colours (Colour chain, Magpie) |
| mult_l1-l3 | multiplier per card level (Middle game) |
| starve | per colour emptied from the supply while holding 2 or more of it (Dragon) |

A position is worth its best card plus 10% of the others. Special rules: Random and Opportunist never look ahead; Engine switches weights after 8 cards; Adapter plays like Rush when 3+ points ahead and like Blocker when 3+ behind; Gambler reserves blind from level 3 while gold lasts, unless it can buy a card with points or win.

## Rules used

- Taking fewer than 3 tokens is only allowed when fewer than 3 colours are left.
- At 15 points the round is finished. Most points wins, then fewest cards, then it is a draw.
- 100 rounds, or both players passing, is a stalled game: a draw.
- If a noble is earned while another visits, it comes at the end of the next turn.

Card data was compared between two independent lists; nobles were checked against a physical copy.
