#!/usr/bin/env bash
# このリポジトリの検証。CI と、commit の前の検査も、このファイルを実行する。
#
# 検証のコマンドを他の場所に書くと、片方だけが変更されることがあるため、ここだけに書く。
# wasm-bindgen-cli、wasmtime、Node が必要な検査（scripts/build-wasm.sh、scripts/test-wasm32.sh）は含まない。CI で別に実行する。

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

# `--all-targets` がないと、clippy は `benches/` と `examples/` をコンパイルしない。
step "cargo fmt" cargo fmt --all --check
step "cargo clippy" cargo clippy --workspace --all-targets --all-features -- -D warnings

# 通ったテストの数が scripts/test-count-floor の下限より少なければ、失敗にする。テストの減少に気づけるようにする。
run_tests_above_floor() {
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
step "cargo test" run_tests_above_floor

# `crates/*/examples/` がエラーなしで終了することを検査する。
run_examples() {
  local path crate example status=0
  for path in crates/*/examples/*.rs; do
    crate=$(basename "$(dirname "$(dirname "$path")")")
    example=$(basename "$path" .rs)
    if ! cargo run --quiet -p "$crate" --example "$example" >/dev/null; then
      printf 'example %s of %s failed\n' "$example" "$crate"
      status=1
    fi
  done
  return "$status"
}
step "examples" run_examples

# `fuzz/` は workspace に含まれないため、別に検査する。fuzz の実行には nightly が必要なので、`scripts/fuzz.sh` で行う。
step "fuzz fmt" cargo fmt --manifest-path fuzz/Cargo.toml --check
step "fuzz check" env RUSTFLAGS="-D warnings" cargo check --manifest-path fuzz/Cargo.toml --bins

# clippy の `-D warnings` は rustdoc に適用されないため、`RUSTDOCFLAGS` で指定する。
# 非公開の項目へのリンクの誤りも見つけるため、`--document-private-items` を付ける。
step "cargo doc" env RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --all-features

exit "$failed"
