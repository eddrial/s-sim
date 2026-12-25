"""Rewrites the front page of the results branch from what is in it: python3 tools/index.py RESULTS_FOLDER"""
import json, sys
from pathlib import Path

root, games = Path(sys.argv[1]), Path(__file__).parents[1] / "games"
t = ["# Results", "", "Updated every 5 minutes during a run."]
for game in sorted(p.name for p in games.iterdir()):
    for v in json.loads((games / game / "runs.json").read_text()):
        links = [f"[{s}]({game}/{v['variant']}/{s}.md)" for s in v["sets"] if (root / game / v["variant"] / f"{s}.md").exists()]
        if links:
            t += ["", f"## {game.capitalize()}, {v['variant'].replace('p/', ' players, ').replace('board', 'duchy ').replace('2p', '2 players').replace('4p', '4 players')}", "", " · ".join(links)]
(root / "README.md").write_text("\n".join(t) + "\n")
