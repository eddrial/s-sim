"""Lists the jobs for one run: python3 tools/jobs.py GAME VARIANT SETS   (VARIANT and SETS may be "all")"""
import json, sys
from pathlib import Path

game, variant, sets = sys.argv[1:4]
jobs = []
for v in json.loads(Path(f"games/{game}/runs.json").read_text()):
    if variant in ("all", v["variant"]):
        jobs += [dict(variant=v["variant"], args=v["args"], tables=v["tables"], set=s)
                 for s in v["sets"] if sets == "all" or s in sets.replace(",", " ").split()]
if not jobs:
    sys.exit(f"no such variant or set: see games/{game}/runs.json")
print(json.dumps({"include": jobs}))
