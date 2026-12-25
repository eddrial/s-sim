"""Turns a results CSV into a phone-readable page: python3 games/burgundy/tables.py board1/S1.csv S1"""
import csv, math, sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parents[2] / "tools"))
from heatmap import heatmap

ABOUT = {"S1": "plans its own turn only", "S2": "plans its next turn too, rival standing still",
         "R1": "plans its next turn too, rival replies like Adapter"}
SOURCES = ["livestock", "goods", "size", "phase", "colour", "towers", "monasteries", "leftovers"]
TILES = ["castles", "ships", "pastures", "mines", "monks", "buildings", "regions", "bonuses", "bought", "worker_actions"]


def load(path):
    rows = list(csv.DictReader(open(path)))
    for r in rows:
        for k in r:
            if k not in ("a", "b", "key"):
                r[k] = int(r[k])
    return rows


def main(path, name):
    rows, out = load(path), Path(path).with_suffix(".md")
    n, win, margin = min(r["games"] for r in rows), {}, {}
    for r in rows:
        g, d = r["games"], (r["a_points"] - r["b_points"]) / r["games"]
        win.setdefault(r["a"], {})[r["b"]] = r["a_wins"] / g
        margin.setdefault(r["a"], {})[r["b"]] = d
        if r["a"] != r["b"]:
            win.setdefault(r["b"], {})[r["a"]] = r["b_wins"] / g
            margin.setdefault(r["b"], {})[r["a"]] = -d
        else:
            win[r["a"]][r["a"]] = 0.5  # self-play: nobody can be ahead
    names = list(win)
    rivals = lambda a: [b for b in names if b != a and b != "Random"]
    mean = lambda t, a: sum(t[a][b] for b in rivals(a)) / len(rivals(a))
    order = sorted(names, key=lambda a: -mean(win, a))
    heatmap(order, win, out.with_suffix(".svg"))
    games = {a: sum(r["games"] * ((r["a"] == a) + (r["b"] == a)) for r in rows) for a in names}
    did = lambda a, k: sum(r["a_" + k] * (r["a"] == a) + r["b_" + k] * (r["b"] == a) for r in rows) / games[a]
    t = [f"# {out.parent.name.replace('board', 'Duchy ')}, set {name}: {ABOUT[name]}", "",
         f"**{n:,} games per pairing.** Cells are accurate to about ±{98/math.sqrt(n):.1f} points (95%). Row beats column, in %.", "",
         f"![Win matrix]({out.stem}.svg)", "",
         "| Rank | Strategy | Win % | Margin | Points |", "|---|---|---|---|---|"]
    t += [f"| {i} | {a} | {100*mean(win, a):.1f} | {mean(margin, a):+.1f} | {did(a, 'points'):.0f} |" for i, a in enumerate(order, 1)]
    t += ["", "Win % and margin are averages against the other strategies, without Random.", "",
          "## Win matrix", "", "| |" + "|".join(order) + "|", "|---" * (len(names) + 1) + "|"]
    t += [f"| **{a}** |" + "|".join("–" if a == b else f"{100*win[a][b]:.1f}" for b in order) + "|" for a in order]
    for title, keys in [("Where the points come from (per game)", SOURCES), ("What each strategy did (per game)", TILES)]:
        t += ["", f"## {title}", "", "| Strategy |" + "|".join(k.replace("_", " ").replace("monks", "monasteries").replace("pastures", "livestock") for k in keys) + "|", "|---" * (len(keys) + 1) + "|"]
        t += [f"| {a} |" + "|".join(f"{did(a, k):.1f}" for k in keys) + "|" for a in order]
    G = sum(r["games"] for r in rows)
    t += ["", f"First player wins {100*sum(r['first_player_wins'] for r in rows)/G:.1f}%.", ""]
    out.write_text("\n".join(t))


if __name__ == "__main__":
    main(*sys.argv[1:3])
