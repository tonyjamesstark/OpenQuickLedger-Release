#!/bin/sh
# Line coverage of the Rust crates from the unit and integration tests plus the ui/checks walkthroughs, which drive
# the core through an instrumented dev server. Needs cargo-llvm-cov (cargo install cargo-llvm-cov --locked) and the
# walkthroughs' NODE_PATH and CHROME (see tools/walkthroughs.sh). With tauri-driver it also runs the app e2e on an
# instrumented debug build, for the app shell.
#
#   tools/coverage.sh            summary per file
#   tools/coverage.sh --missing  also the lines no test reaches
set -u
cd "$(dirname "$0")/.." || exit 2
export CARGO_TARGET_DIR="$PWD/target/cov"
eval "$(cargo llvm-cov show-env --sh 2>/dev/null)"
cargo llvm-cov clean --workspace
cargo test -q --workspace >/dev/null || { echo "cargo test failed"; exit 1; }
tools/walkthroughs.sh || echo "(a walkthrough failed: coverage below is still from everything that ran)"
if command -v tauri-driver >/dev/null; then
  e2e="$CARGO_TARGET_DIR/e2e.txt"
  cargo build -q -p openquickledger --features e2e && OQL_APP="$CARGO_TARGET_DIR/debug/openquickledger" node src-tauri/e2e/app-e2e.js >"$e2e" 2>&1
  printf 'app e2e        %3d pass %3d fail\n' "$(grep -c '^PASS' "$e2e")" "$(grep -c '^FAIL' "$e2e")"
  grep '^FAIL' "$e2e" | sed 's/^/    /'
else
  echo "(no tauri-driver: the app shell's coverage is left out)"
fi
if [ "${1:-}" = --missing ]; then
  cargo llvm-cov report --show-missing-lines
else
  cargo llvm-cov report --summary-only
fi
