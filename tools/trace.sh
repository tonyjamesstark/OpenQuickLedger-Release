#!/bin/sh
# Writes the monkey walks' equivalence trace to $1 (one .tsv per seed: intent, reply hash, book hash per step), or,
# with a second folder, compares the two: `tools/trace.sh base` before a refactor, `tools/trace.sh after base` after.
set -e
[ -n "$1" ] || { echo "usage: tools/trace.sh <out dir> [baseline dir]"; exit 2; }
rm -rf "${1:?}"
OQL_TRACE="$(realpath -m "$1")" MONKEY_SCALE=3 cargo test -q -p oql_core random_walks >/dev/null
[ -z "$2" ] && { cat "$1"/*.tsv | wc -l | sed 's/$/ steps traced/'; exit 0; }
diff -rq "$2" "$1" >/dev/null && { echo "same behaviour on $(cat "$1"/*.tsv | wc -l) steps"; exit 0; }
for f in "$2"/*.tsv; do
  n=$(basename "$f")
  cmp -s "$f" "$1/$n" || { echo "seed ${n%.tsv}: first difference"; diff "$f" "$1/$n" | head -4; }
done
exit 1
