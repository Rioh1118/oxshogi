#!/usr/bin/env bash
# crates.io に公開する crate のパッケージを作り、次の点を検査する。crates.io には何も送らない。
#
# - パッケージの中のファイルだけでビルドできる
# - 大きさが crates.io の上限の 10 MB より小さい
# - `README.md`、`LICENSE`、`NOTICE.md` を含み、`LICENSE` と `NOTICE.md` が workspace のルートのものと一致する
# - ライブラリが `rust-version` の rustc でビルドできる
#
# 一時ディレクトリに複製したファイルを使うため、リポジトリは変わらない。
# 必要なもの: rustup、rsync、`rust-version` の rustc

set -euo pipefail

# 公開する crate を増やす場合は、`scripts/check-minimal-versions.sh` の `crates` にも加える。
crates=(oxshogi oxshogi-usi oxshogi-book)
limit=$((10 * 1024 * 1024))

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cd "$root"
# シンボリックリンクは、リンクのまま複製する。パッケージを作るときに、cargo がリンク先の内容を入れる。
git ls-files -z --cached --others --exclude-standard | rsync -a --from0 --files-from=- ./ "$work/src/"

cd "$work/src"
args=()
for crate in "${crates[@]}"; do
  manifest="crates/$crate/Cargo.toml"
  # `publish = false` があると、cargo は dry-run を拒否する。
  sed -i.bak '/^publish = false$/d' "$manifest"
  rm "$manifest.bak"
  args+=(-p "$crate")
done

export CARGO_TARGET_DIR="$work/target"
cargo publish --dry-run --locked --allow-dirty "${args[@]}"
# dry-run は `.crate` を残さないため、内容を検査するためにもう一度作る。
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
