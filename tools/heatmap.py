"""Draws a win matrix as an SVG. Shared by all games."""
from pathlib import Path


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
