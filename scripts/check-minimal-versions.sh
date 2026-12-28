#!/usr/bin/env bash
# crates.io に公開する crate のライブラリが、`Cargo.toml` に書いた依存の下限のバージョンでビルドできることを検査する。
#
#   bash scripts/check-minimal-versions.sh
#
# 一時ディレクトリに複製したファイルを使うため、リポジトリは変わらない。
# テストは対象にしない。dev-dependencies は利用者のビルドに影響せず、下限のバージョンではビルドできない。
# 必要なもの: rustup、rsync、`nightly` に書いたバージョンの rustc

set -euo pipefail

# 公開する crate を増やす場合は、`scripts/check-package.sh` の `crates` にも加える。
crates=(oxshogi oxshogi-usi oxshogi-book)
# `-Z` の機能は nightly ごとに変わることがあるため、日付で固定する。
nightly=nightly-2026-12-12

root=$(cd "$(dirname "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

if ! rustup run "$nightly" rustc --version > /dev/null 2>&1; then
  printf '!!! rustc %s is not installed: rustup toolchain install %s --profile minimal\n' "$nightly" "$nightly"
  exit 1
fi

cd "$root"
git ls-files -z --cached --others --exclude-standard | rsync -a --from0 --files-from=- ./ "$work/src/"

cd "$work/src"
members=""
args=()
for crate in "${crates[@]}"; do
  members+="\"crates/$crate\", "
  args+=(-p "$crate")
done
# 公開しない crate の依存が、バージョンの解決に影響するのを防ぐ。
sed -i.bak "s|^members = \[.*\]$|members = [${members%, }]|" Cargo.toml
rm Cargo.toml.bak
grep -q "^members = \[${members%, }\]$" Cargo.toml || { echo '!!! could not rewrite the workspace members' >&2; exit 1; }

export CARGO_TARGET_DIR="$work/target"
cargo "+$nightly" update -Z direct-minimal-versions
# 解決したバージョンをログに残す。
cargo "+$nightly" tree --locked -e normal --depth 1 "${args[@]}"
cargo "+$nightly" check --locked --lib "${args[@]}"
echo "the libraries build with the lower bounds in Cargo.toml"
