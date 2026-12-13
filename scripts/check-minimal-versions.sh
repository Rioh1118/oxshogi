#!/usr/bin/env bash
# crates.io へ出す crate のライブラリが、`Cargo.toml` に書いた依存の下限の版で組めるかを見る。
# 利用者の lock が古い版を選んでも壊れないこと、つまり下限の宣言が正しいことを見る。
#
#   bash scripts/check-minimal-versions.sh
#
# git の管理下のファイルを一時の場所へ写し、workspace を出す crate だけにしてから、nightly の
# `-Z direct-minimal-versions` で直の依存を下限の版に解き直し、ライブラリをビルドする。リポジトリのファイルは変えない。
# テストは見ない。dev-dependencies は利用者のビルドに載らず、下限の版ではテストの依存が組めない。
# 要るもの: rustup、rsync、下の `nightly` の rustc。無ければ落ち、入れるコマンドを表示する。
# 公開する crate を足したら、下の `crates` と `scripts/check-package.sh` の `crates` に足す。

set -euo pipefail

crates=(oxshogi oxshogi-usi oxshogi-book)
# `-Z` の機能は nightly ごとに変わりうるので、日付で止める。上げるときは、この検査が通ることを見てから上げる。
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
# 出さない crate（`oxshogi-wasm`・`tools/`）の依存を、解き直しに混ぜない。
sed -i.bak "s|^members = \[.*\]$|members = [${members%, }]|" Cargo.toml
rm Cargo.toml.bak
grep -q "^members = \[${members%, }\]$" Cargo.toml || { echo '!!! could not rewrite the workspace members' >&2; exit 1; }

export CARGO_TARGET_DIR="$work/target"
cargo "+$nightly" update -Z direct-minimal-versions
# 解いた版をログに残す。
cargo "+$nightly" tree --locked -e normal --depth 1 "${args[@]}"
cargo "+$nightly" check --locked --lib "${args[@]}"
echo "the libraries build with the lower bounds in Cargo.toml"
