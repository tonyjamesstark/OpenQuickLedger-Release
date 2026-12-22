#!/bin/sh
# Runs every ui/checks walkthrough against a fresh dev server and prints one line per walkthrough, then each FAIL.
# Exits non-zero when any check fails or a walkthrough doesn't finish.
#
#   NODE_PATH=<dir with playwright> tools/walkthroughs.sh [name ...]      (names as in ui/checks/<name>-walkthrough.js)
#
# The reports walkthrough prints PDFs with Chromium: set CHROME to a chrome-headless-shell if Playwright's isn't found.
set -u
cd "$(dirname "$0")/.." || exit 2
cargo build -q -p oql_devserver -p qmac_reader || exit 2
shots=$(mktemp -d)
log=$(mktemp)
# Port 0: the server takes a free port and prints its address once it is listening.
"${CARGO_TARGET_DIR:-target}/debug/oql_devserver" 0 >"$log" 2>&1 &
server=$!
port=
# A clean quit lets an instrumented server (tools/coverage.sh) write its profile.
stop() {
  [ -n "$port" ] && curl -s -X POST "http://127.0.0.1:$port/quit" >/dev/null
  n=0
  while kill -0 $server 2>/dev/null && [ $n -lt 50 ]; do sleep 0.1; n=$((n + 1)); done
  kill $server 2>/dev/null
  rm -rf "$shots" "$log"
}
trap stop EXIT
i=0
while [ -z "$port" ] && [ $i -lt 100 ]; do
  port=$(sed -n 's|^http://127.0.0.1:\([0-9]*\)/.*|\1|p' "$log" | head -1)
  kill -0 $server 2>/dev/null || break
  [ -z "$port" ] && sleep 0.1
  i=$((i + 1))
done
[ -n "$port" ] || { echo "the dev server didn't start:"; cat "$log"; exit 2; }
names=${*:-$(ls ui/checks/*-walkthrough.js | sed 's|.*/||; s|-walkthrough.js||')}
bad=0
for w in $names; do
  url="http://127.0.0.1:$port/index.html?sample"
  case $w in setup | quicken) url="http://127.0.0.1:$port/index.html" ;; esac
  out=$(timeout 600 node "ui/checks/$w-walkthrough.js" "$url" "$shots" 2>&1)
  code=$?
  pass=$(printf '%s\n' "$out" | grep -c '^PASS')
  fail=$(printf '%s\n' "$out" | grep -c '^FAIL')
  printf '%-14s %3d pass %3d fail%s\n' "$w" "$pass" "$fail" "$([ $code -ne 0 ] && echo "  (exit $code)")"
  if [ "$fail" -gt 0 ] || [ $code -ne 0 ]; then
    bad=1
    printf '%s\n' "$out" | grep -v '^PASS' | sed 's/^/    /' | head -20
  fi
done
if grep -q panicked "$log"; then
  echo "the dev server panicked:"; grep -A3 panicked "$log" | sed 's/^/    /'; bad=1
fi
exit $bad
