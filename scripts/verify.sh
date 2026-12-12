#!/usr/bin/env bash
# The verification for this repository. **The only place the commands live.**
#
# CLAUDE.md, CONTRIBUTING.md, CI and the commit gate all call this script.
# Copying a command elsewhere lets one copy be fixed and the other rot.
#
# Run it as `bash scripts/verify.sh`.

set -uo pipefail

cd "$(dirname "$0")/.." || exit 1

failed=0

step() {
  local label=$1
  shift
  printf '=== %s\n' "$label"
  if ! "$@"; then
    printf '!!! %s failed\n' "$label"
    failed=1
  fi
}

# `--all-targets` makes clippy compile `benches/` and `examples/` too. Without
# it, a commit that breaks them passes.
step "cargo fmt" cargo fmt --all --check
step "cargo clippy" cargo clippy --workspace --all-targets --all-features -- -D warnings

# The test step also checks that the number of passing tests has not fallen
# below the floor in `scripts/test-count-floor`. Reworking the imported
# readers around the record tree will delete and rewrite tests; a drop has to
# show up as an edit to the floor, not pass in silence.
run_tests() {
  local out floor passed
  out=$(cargo test --workspace --all-features 2>&1)
  local status=$?
  printf '%s\n' "$out" | grep -E '^(test result|error|failures:|---- )' || true
  [ "$status" -eq 0 ] || return "$status"

  floor=$(grep -Eo '^[0-9]+' scripts/test-count-floor)
  passed=$(printf '%s\n' "$out" | awk '/^test result:/ { sum += $4 } END { print sum + 0 }')
  printf 'passed %s tests (floor %s)\n' "$passed" "$floor"
  if [ "$passed" -lt "$floor" ]; then
    printf 'passing tests fell below the floor in scripts/test-count-floor: %s < %s\n' "$passed" "$floor"
    return 1
  fi
}
step "cargo test" run_tests

# rustdoc fails on warnings too. `-D warnings` above covers clippy only, and a
# doc link pointing at a removed item passed the commit gate three times in the
# converter this crate came from. `--document-private-items` is needed: the
# broken links are almost always to private items.
step "cargo doc" env RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --all-features

exit "$failed"
