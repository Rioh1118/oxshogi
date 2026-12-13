#!/usr/bin/env bash
# crates.io へ出す crate のパッケージを作り、何も送らずに `cargo publish --dry-run` を通す。見るのは次の4つ。
#   - パッケージがビルドできる（dry-run が中身を展開してビルドする）
#   - 大きさが crates.io の上限（10MB）を下回る
#   - `LICENSE`・`NOTICE.md`・`README.md` が入り、`LICENSE` と `NOTICE.md` の中身が workspace の根と同じ
#   - ライブラリが `rust-version` の rustc でビルドできる
# どの crate も `publish = false` なので、git の管理下のファイルを一時の場所へ写し、そこで `publish = false` を
# 外してから流す。リポジトリのファイルは変えない。
# 要るもの: rustup、rsync、`rust-version` の rustc。rustc が無ければ落ち、入れるコマンドを表示する。
# 公開する crate を足したら、下の `crates` に足す。

set -euo pipefail

crates=(oxshogi oxshogi-usi oxshogi-book)
limit=$((10 * 1024 * 1024))

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cd "$root"
# symlink は symlink のまま写す。cargo がパッケージを作るときに中身を入れる。
git ls-files -z --cached --others --exclude-standard | rsync -a --from0 --files-from=- ./ "$work/src/"

cd "$work/src"
args=()
for crate in "${crates[@]}"; do
  manifest="crates/$crate/Cargo.toml"
  if ! grep -q '^publish = false$' "$manifest"; then
    printf '!!! %s: no `publish = false` line; this script only checks crates that are not published yet\n' "$manifest"
    exit 1
  fi
  sed -i.bak '/^publish = false$/d' "$manifest"
  rm "$manifest.bak"
  args+=(-p "$crate")
done

export CARGO_TARGET_DIR="$work/target"
cargo publish --dry-run --locked --allow-dirty "${args[@]}"
# dry-run は作った `.crate` を残さない。中身を見るために、同じパッケージをもう一度作る。
cargo package --locked --allow-dirty --no-verify "${args[@]}"

failed=0
for crate in "${crates[@]}"; do
  file=$(ls "$CARGO_TARGET_DIR"/package/"$crate"-[0-9]*.crate)
  size=$(wc -c < "$file" | tr -d ' ')
  printf '%s: %s bytes (%s)\n' "$crate" "$size" "$(basename "$file")"
  if [ "$size" -ge "$limit" ]; then
    printf '!!! %s: the package is not below %s bytes\n' "$crate" "$limit"
    failed=1
  fi

  unpacked="$work/unpacked/$crate"
  mkdir -p "$unpacked"
  tar -xzf "$file" -C "$unpacked" --strip-components=1
  for name in README.md LICENSE NOTICE.md; do
    if [ ! -f "$unpacked/$name" ] || [ -L "$unpacked/$name" ]; then
      printf '!!! %s: %s is not a file in the package\n' "$crate" "$name"
      failed=1
    fi
  done
  for name in LICENSE NOTICE.md; do
    if ! cmp -s "$unpacked/$name" "$root/$name"; then
      printf '!!! %s: %s differs from the one at the workspace root\n' "$crate" "$name"
      failed=1
    fi
  done
done

msrv=$(sed -n 's/^rust-version = "\(.*\)"$/\1/p' Cargo.toml)
if ! rustup run "$msrv" rustc --version > /dev/null 2>&1; then
  printf '!!! rustc %s is not installed: rustup toolchain install %s --profile minimal\n' "$msrv" "$msrv"
  exit 1
fi
if ! cargo "+$msrv" check --locked --lib "${args[@]}"; then
  printf '!!! the libraries do not build with rust-version %s\n' "$msrv"
  failed=1
fi

exit "$failed"
