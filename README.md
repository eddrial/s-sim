# s-sim

Plays board games against themselves to see which strategies win. Each game gets its own rules and strategies; running and publishing are shared.

| Game | Players | Strategies |
|---|---|---|
| [Splendor](games/splendor) | 2, 4 | 13 |
| [The Castles of Burgundy](games/burgundy) | 2, on duchies 1 and 8 | 13 |

**Results are on the [`results` branch](../../tree/results).**

## Run it

**Actions → Simulate → Run workflow**, then pick a game and how many games per pairing. Tables update every 5 minutes.

Only what is missing gets played. Every saved pairing carries a fingerprint of the rules version, the board, the look-ahead set, and the settings and weights it depends on.

| Change | Replayed |
|---|---|
| Nothing | Nothing |
| More games per pairing | Only the extra games |
| One strategy's weights | Its own pairings. If Adapter borrows those weights, Adapter's too, and then every R set |
| A new strategy | Its pairings (not Splendor with 4 players: see there) |
| Shared settings | That game |
| The rules or the planner | That game, once `VERSION` in `src/fingerprint.rs` is raised |

A golden test plays fixed games and fails if they change without a new `VERSION`. It cannot notice a change that none of those games run into.

## Layout

    games/<game>/       rules, strategies, data, weights, tables; builds on its own
    games/<game>/runs.json   which variants and sets exist
    tools/              publishing, shared
    results branch      <game>/<variant>/<set>.csv, .md and .svg

To add a game: make its folder with a program that accepts `run --set= --games= --out= --every=`, add `runs.json`, and add its name to the list in `.github/workflows/simulate.yml`.

## What this can and cannot show

It tests the strategies someone thought of, with hand-set weights. A result says "this version of A beats this version of B", not that a game is solved.
