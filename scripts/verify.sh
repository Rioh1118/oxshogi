#!/usr/bin/env bash
# このリポジトリの検証のコマンドは、ここにだけ置く。文書はこのファイルを示し、CI と commit の前の
# 検査はこのファイルを走らせる。コマンドを別の場所へ写すと、片方だけが直って、もう片方が古くなる。
# 例外は WASM の検査（scripts/build-wasm.sh、scripts/test-wasm32.sh）。wasm-bindgen-cli・wasmtime・Node が要るので
# ここからは呼ばず、CI の job が走らせる。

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

# `--all-targets` が無いと、clippy は `benches/` と `examples/` をコンパイルせず、壊れても通る。
step "cargo fmt" cargo fmt --all --check
step "cargo clippy" cargo clippy --workspace --all-targets --all-features -- -D warnings

# テストが減ったことを、床を下げる変更として差分に出させる。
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

# 使い方の例（`crates/*/examples/`）が、ビルドでき、終了コード 0 で終わるか。出力は見ない。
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

# `fuzz/` は workspace の外なので、上の fmt・clippy・test は見ない。公開 API を変えた変更で fuzz の対象が
# 壊れても通らないよう、ここで整形とコンパイルだけを見る。fuzz を流すのは `scripts/fuzz.sh` で、nightly が要る。
step "fuzz fmt" cargo fmt --manifest-path fuzz/Cargo.toml --check
step "fuzz check" env RUSTFLAGS="-D warnings" cargo check --manifest-path fuzz/Cargo.toml --bins

# 上の `-D warnings` は clippy にしか効かないので、rustdoc の警告もここで落とす。
# 消した項目を指す doc のリンクは、ほとんどが非公開の項目へのリンクなので、
# `--document-private-items` を付ける。
step "cargo doc" env RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --document-private-items --all-features

exit "$failed"
