#!/usr/bin/env bash
# npm に出す WASM のパッケージ `oxshogi` を tgz にし、別のパッケージに入れて読めることを見る。
# CI の WASM の job と、出す workflow（`.github/workflows/release.yml`）がこれを走らせる。
#
#   bash scripts/pack-wasm.sh [書く先のフォルダ]     既定は target/npm
#
# 要るもの: `scripts/build-wasm.sh` と同じ（wasm32 の target、wasm-bindgen-cli、jq、Node と npm）。
#
# 1. `scripts/build-wasm.sh` で WASM のパッケージを作り、型と呼び出しを見る
# 2. `crates/oxshogi-wasm/npm/package.json` に workspace の版を入れ、JS（`snippets/` を含む）・型・`.wasm`・README・`LICENSE`・
#    `NOTICE.md`・組み込んだ crate の表示（`THIRD-PARTY-NOTICES.md`）と並べて `npm pack` する
# 3. 空のパッケージに tgz を入れ、名前 `oxshogi` で型が引けることを tsc で、同期で初期化して呼べることを Node で見る
# 4. tgz の sha256 を `SHA256SUMS` に書く

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/target/npm}
mkdir -p "$out"
out=$(cd "$out" && pwd)
package=$root/crates/oxshogi-wasm
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cd "$root"

# 1.
bash scripts/build-wasm.sh

# 2. 版は workspace の1つだけ（`docs/releasing.md`）。
version=$(cargo metadata --format-version 1 --locked --no-deps | jq -r '.packages[] | select(.name == "oxshogi-wasm") | .version')
test -n "$version"
staging=$work/package
mkdir -p "$staging"
jq --arg version "$version" '{name, version: $version} + del(.name)' "$package/npm/package.json" > "$staging/package.json"
cp "$package"/pkg/oxshogi_wasm.js "$package"/pkg/oxshogi_wasm.d.ts "$package"/pkg/oxshogi_wasm_bg.wasm \
  "$package"/pkg/oxshogi_wasm_bg.wasm.d.ts "$staging/"
# `snippets/` は Rust が呼ぶ JS で、`oxshogi_wasm.js` が相対のパスで読む。
cp -R "$package"/pkg/snippets "$staging/"
cp "$package/README.md" LICENSE NOTICE.md "$staging/"
node scripts/wasm-third-party-notices.mjs "$staging/THIRD-PARTY-NOTICES.md"

# `files` に挙げたものと、置いたものが同じか。片方だけ直すと、入るはずのファイルが黙って抜ける。
listed=$(jq -r '.files[]' "$staging/package.json" | sort)
placed=$(cd "$staging" && ls | grep -v '^package\.json$' | sort)
if [ "$listed" != "$placed" ]; then
  printf '!!! files in package.json and the staged files differ\n--- listed\n%s\n--- placed\n%s\n' "$listed" "$placed" >&2
  exit 1
fi

rm -f "$out/oxshogi-$version.tgz"
(cd "$staging" && npm pack --pack-destination "$out" --loglevel=error)
tgz=$out/oxshogi-$version.tgz
test -f "$tgz"
echo "contents of $(basename "$tgz"):"
tar -tzf "$tgz" | sort

# 3. 利用者と同じく、tgz を依存として入れる。
consumer=$work/consumer
mkdir -p "$consumer"
cp "$package/npm/smoke.mjs" "$package/npm/smoke.ts" "$package/npm/tsconfig.json" "$consumer/"
(cd "$consumer" \
  && npm init -y > /dev/null \
  && npm pkg set type=module \
  && npm install --no-audit --no-fund --loglevel=error "$tgz")
"$package/js/node_modules/.bin/tsc" -p "$consumer"
node "$consumer/smoke.mjs"

# 4.
(cd "$out" && shasum -a 256 "$(basename "$tgz")" > SHA256SUMS)
cat "$out/SHA256SUMS"
