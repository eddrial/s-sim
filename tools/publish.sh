#!/usr/bin/env bash
# Runs one set of one game and pushes its table to the results branch as it goes. Saved pairings that are
# still valid are kept, so only what is missing gets played.
# usage: tools/publish.sh GAME VARIANT SET GAMES TABLES SECONDS [arguments for the game]
set -euo pipefail
game=$1 variant=$2 set_name=$3 games=$4 tables=$5 every=$6; shift 6
root=$(pwd) out=$(mktemp -d) tree=$(mktemp -d)/results where=$game/$variant
git fetch -q origin results
git worktree add -q --detach "$tree" origin/results
mkdir -p "$tree/$where"
csv="$out/$set_name.csv"
if [ -f "$tree/$where/$set_name.csv" ]; then cp "$tree/$where/$set_name.csv" "$csv"; fi

push() {
  [ -f "$csv" ] || return 0
  cp "$csv" "$tree/$where/$set_name.csv"
  python3 "$root/games/$game/$tables" "$tree/$where/$set_name.csv" "$set_name"
  cd "$tree"
  git add "$where/$set_name".*
  if ! git diff --cached --quiet; then
    git commit -qm "$where $set_name: $(grep -o '[0-9,]* \(games\|meetings\) per pair[a-z]*' "$where/$set_name.md" | head -1)"
    # Several sets push to the same branch, so another may get in first.
    for try in 1 2 3 4 5 6; do
      if git push -q origin HEAD:results; then break; fi
      if [ "$try" = 6 ]; then echo "could not push this update; the next one will include it"; break; fi
      sleep $((RANDOM % 5 + 1)); git fetch -q origin results; git rebase -q origin/results
    done
  fi
  cd "$root"
}

cd "games/$game"
"./target/release/$game" run --set="$set_name" --games="$games" --out="$csv" --every="$every" "$@" &
sim=$!
cd "$root"
while kill -0 "$sim" 2>/dev/null; do
  for _ in $(seq "$every"); do kill -0 "$sim" 2>/dev/null || break; sleep 1; done
  push
done
wait "$sim"
push
git fetch -q origin results
cmp "$csv" <(git show "origin/results:$where/$set_name.csv") # fail loudly if the final table did not arrive
