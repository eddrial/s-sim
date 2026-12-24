#!/usr/bin/env bash
# Runs one set and pushes its table to the results branch as it goes.
# usage: tools/publish.sh SET GAMES RESUME(yes|no) [SECONDS]
set -euo pipefail
set_name=$1 games=$2 resume=$3 every=${4:-300}
root=$(pwd) out=$(mktemp -d) tree=$(mktemp -d)/results
git fetch -q origin results
git worktree add -q --detach "$tree" origin/results
csv="$out/$set_name.csv"
if [ "$resume" = yes ] && [ -f "$tree/$set_name.csv" ]; then cp "$tree/$set_name.csv" "$csv"; fi

push() {
  [ -f "$csv" ] || return 0
  cp "$csv" "$tree/$set_name.csv"
  python3 "$root/tools/tables.py" "$tree/$set_name.csv" "$set_name"
  cd "$tree"
  git add "$set_name".*
  if ! git diff --cached --quiet; then
    git commit -qm "$set_name: $(awk -F, 'NR==2{print $3}' "$set_name.csv") games per pairing"
    # The five sets push to the same branch, so another may get in first.
    for try in 1 2 3 4 5 6; do
      if git push -q origin HEAD:results; then break; fi
      if [ "$try" = 6 ]; then echo "could not push this update; the next one will include it"; break; fi
      sleep $((RANDOM % 5 + 1)); git fetch -q origin results; git rebase -q origin/results
    done
  fi
  cd "$root"
}

"$root/target/release/s-sim" run --set="$set_name" --games="$games" --out="$csv" --every="$every" &
sim=$!
while kill -0 "$sim" 2>/dev/null; do
  for _ in $(seq "$every"); do kill -0 "$sim" 2>/dev/null || break; sleep 1; done
  push
done
wait "$sim"
push
git fetch -q origin results
cmp "$csv" <(git show "origin/results:$set_name.csv") # fail loudly if the final table did not arrive
