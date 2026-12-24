"""Turns a results CSV into a phone-readable page: python3 tools/tables.py results/S1.csv S1"""
import csv, math, sys
from pathlib import Path

ABOUT = {
    "S1": "one turn ahead", "S2": "two of its own turns ahead, opponent standing still",
    "S3": "three of its own turns ahead, opponent standing still",
    "R1": "us-them-us, opponent assumed to play like Adapter",
    "R2": "us-them-us-them-us, opponent assumed to play like Adapter"}


def load(path):
    rows = list(csv.DictReader(open(path)))
    for r in rows:
        for k in r:
            if k not in "ab":
                r[k] = int(r[k])
    return rows


def matrix(rows):
    """win[x][y]: share of games x wins against y. A draw is a win for nobody."""
    win = {}
    for r in rows:
        win.setdefault(r["a"], {})[r["b"]] = r["a_wins"] / r["games"]
        if r["a"] != r["b"]:
            win.setdefault(r["b"], {})[r["a"]] = r["b_wins"] / r["games"]
    return win


def heatmap(names, win, path):
    c, left, top = 46, 120, 100
    w, h = left + c * len(names) + 10, top + c * len(names) + 10
    s = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" font-family="sans-serif" font-size="13">',
         f'<rect width="{w}" height="{h}" fill="#fff"/>']
    for i, a in enumerate(names):
        y, x = top + c * i, left + c * i
        s.append(f'<text x="{left-8}" y="{y+c/2+5}" text-anchor="end">{a}</text>')
        s.append(f'<text transform="translate({x+c/2+4},{top-8}) rotate(-50)">{a}</text>')
        for j, b in enumerate(names):
            if b not in win[a]:  # four-player tables have no self-play
                continue
            v = win[a][b]
            t = min(abs(v - .5) * 2, 1)  # blue wins, orange loses, white is even
            end = (33, 102, 172) if v > .5 else (217, 95, 14)
            rgb = [round(255 + (e - 255) * t) for e in end]
            s.append(f'<rect x="{left+c*j}" y="{y}" width="{c-1}" height="{c-1}" fill="rgb{tuple(rgb)}"/>')
            s.append(f'<text x="{left+c*j+c/2}" y="{y+c/2+5}" text-anchor="middle" fill="{"#fff" if t > .6 else "#111"}">{100*v:.0f}</text>')
    Path(path).write_text("\n".join(s + ["</svg>"]))


def main(path, name):
    rows, out = load(path), Path(path).with_suffix(".md")
    win, n = matrix(rows), rows[0]["games"]
    names = list(win)
    mean = {a: sum(win[a][b] for b in names if b != a) / (len(names) - 1) for a in names}
    skill = {a: sum(win[a][b] for b in names if b not in (a, "Random")) / (len(names) - 1 - (a != "Random")) for a in names}
    order = sorted(names, key=lambda a: -mean[a])
    heatmap(order, win, out.with_suffix(".svg"))
    t = [f"# Set {name}: {ABOUT.get(name, '')}", "",
         f"**{n:,} games per pairing.** Cells are accurate to about ±{98/math.sqrt(n):.1f} points (95%). "
         "Row beats column, in %. A draw counts as a loss for both.", "", f"![Win matrix]({out.stem}.svg)", "",
         "| Rank | Strategy | Mean win % | Without Random |", "|---|---|---|---|"]
    t += [f"| {i} | {a} | {100*mean[a]:.1f} | {100*skill[a]:.1f} |" for i, a in enumerate(order, 1)]
    t += ["", "## Win matrix", "", "| |" + "|".join(order) + "|", "|---" * (len(names) + 1) + "|"]
    t += [f"| **{a}** |" + "|".join(f"{100*win[a][b]:.1f}" for b in order) + "|" for a in order]
    t += ["", "## What each strategy actually did (averages per game)", "",
          "| Strategy | Level 1 | Level 2 | Level 3 | Reserves | of them blind | Nobles | Points |", "|---" * 8 + "|"]
    keys = ["l1", "l2", "l3", "reserves", "blind", "nobles", "points"]
    for a in order:
        g = sum(r["games"] * ((r["a"] == a) + (r["b"] == a)) for r in rows)
        v = [sum(r["a_" + k] * (r["a"] == a) + r["b_" + k] * (r["b"] == a) for r in rows) / g for k in keys]
        t.append(f"| {a} |" + "|".join(f"{x:.1f}" for x in v) + "|")
    G = sum(r["games"] for r in rows)
    pct = lambda k: 100 * sum(r[k] for r in rows) / G
    t += ["", "## Whole set", "", f"- First player wins {pct('first_player_wins'):.1f}%, draws {pct('draws'):.2f}% (stalled: {pct('stalls'):.2f}%)",
          f"- Average length: {sum(r['rounds'] for r in rows)/G:.1f} rounds", ""]
    out.write_text("\n".join(t))


if __name__ == "__main__":
    main(*sys.argv[1:3])
