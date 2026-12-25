"""Four-player results page: python3 tools/tables4.py results/P4-S1.csv S1"""
import math, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[2] / "tools"))
from heatmap import heatmap
from tables import ABOUT

STATS = ["games", "wins", "draws", "stalls", "rounds", "l1", "l2", "l3", "reserves", "over2", "blind",
         "nobles", "points", "seat1", "seat2", "seat3", "seat4"]


def load(path):
    me, ahead, met = {}, {}, 0
    for line in Path(path).read_text().splitlines()[1:]:
        f = line.split(",")
        if f[0] == "key":
            continue
        if f[0] == "player":
            me[f[1]] = dict(zip(STATS, map(int, f[3:])))
        else:
            met = int(f[3])
            ahead.setdefault(f[1], {})[f[2]] = int(f[4]) / met
            ahead.setdefault(f[2], {})[f[1]] = int(f[5]) / met
    return me, ahead, met


def main(path, name):
    me, ahead, met = load(path)
    out = Path(path).with_suffix(".md")
    win = {a: me[a]["wins"] / me[a]["games"] for a in me}
    order = sorted(me, key=lambda a: -win[a])
    heatmap(order, ahead, out.with_suffix(".svg"))
    n = me[order[0]]["games"]
    t = [f"# 4 players, set {name}: {ABOUT.get(name, '')}", "",
         f"**{n:,} games per strategy, {met:,} meetings per pair.** Average is 25%. Win rates are accurate to about "
         f"±{196*math.sqrt(.1875/n):.1f} points (95%), matrix cells to about ±{98/math.sqrt(met):.1f}. "
         "A draw counts as a loss for everyone.", "",
         "| Rank | Strategy | Wins % |", "|---|---|---|"]
    t += [f"| {i} | {a} | {100*win[a]:.1f} |" for i, a in enumerate(order, 1)]
    t += ["", "## Who finishes ahead of whom", "", "How often the row finishes above the column when both are at the table, in %.", "",
          f"![Matrix]({out.stem}.svg)", "", "| |" + "|".join(order) + "|", "|---" * 14 + "|"]
    t += [f"| **{a}** |" + "|".join("–" if a == b else f"{100*ahead[a][b]:.1f}" for b in order) + "|" for a in order]
    t += ["", "## What each strategy actually did (averages per game)", "",
          "| Strategy | Level 1 | Level 2 | Level 3 | Reserves | over 2 (% of games) | of them blind | Nobles | Points |", "|---" * 9 + "|"]
    for a in order:
        v = [me[a][k] / me[a]["games"] * (100 if k == "over2" else 1) for k in ["l1", "l2", "l3", "reserves", "over2", "blind", "nobles", "points"]]
        t.append(f"| {a} |" + "|".join(f"{x:.1f}" for x in v) + "|")
    G = sum(m["games"] for m in me.values()) / 4
    tot = lambda k: sum(m[k] for m in me.values())
    t += ["", "## Whole set", "", "- Wins by seat: " + ", ".join(f"{s} {100*tot('seat%d' % s)/G:.1f}%" for s in (1, 2, 3, 4)),
          f"- Draws {100*tot('draws')/4/G:.2f}% (stalled: {100*tot('stalls')/4/G:.2f}%)",
          f"- Average length: {tot('rounds')/4/G:.1f} rounds", ""]
    out.write_text("\n".join(t))


if __name__ == "__main__":
    main(*sys.argv[1:3])
