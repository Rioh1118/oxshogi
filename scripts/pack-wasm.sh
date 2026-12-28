#!/usr/bin/env bash
# npm に公開するパッケージ `oxshogi` の tgz を作り、インストールして使えることを検査する。
#
#   bash scripts/pack-wasm.sh [出力先のディレクトリ]     既定は target/npm
#
# 必要なもの: `scripts/build-wasm.sh` と同じ

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/target/npm}
mkdir -p "$out"
out=$(cd "$out" && pwd)
package=$root/crates/oxshogi-wasm
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cd "$root"

bash scripts/build-wasm.sh

# npm のパッケージのバージョンには、workspace のバージョンを使う（`docs/releasing.md`）。
version=$(cargo metadata --format-version 1 --locked --no-deps | jq -r '.packages[] | select(.name == "oxshogi-wasm") | .version')
test -n "$version"
staging=$work/package
mkdir -p "$staging"
jq --arg version "$version" '{name, version: $version} + del(.name)' "$package/npm/package.json" > "$staging/package.json"
cp "$package"/pkg/oxshogi_wasm.js "$package"/pkg/oxshogi_wasm.d.ts "$package"/pkg/oxshogi_wasm_bg.wasm \
  "$package"/pkg/oxshogi_wasm_bg.wasm.d.ts "$staging/"
# `oxshogi_wasm.js` が、`snippets/` の JavaScript を相対パスで読み込む。
cp -R "$package"/pkg/snippets "$staging/"
cp "$package/README.md" LICENSE NOTICE.md "$staging/"
node scripts/wasm-third-party-notices.mjs "$staging/THIRD-PARTY-NOTICES.md"

# `package.json` の `files` にないファイルは、エラーにならずにパッケージから除かれる。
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

# 利用者と同じように、tgz を依存としてインストールする。
consumer=$work/consumer
mkdir -p "$consumer"
cp "$package/npm/smoke.mjs" "$package/npm/smoke.ts" "$package/npm/tsconfig.json" "$consumer/"
(cd "$consumer" \
  && npm init -y > /dev/null \
  && npm pkg set type=module \
  && npm install --no-audit --no-fund --loglevel=error "$tgz")
"$package/js/node_modules/.bin/tsc" -p "$consumer"
node "$consumer/smoke.mjs"

(cd "$out" && shasum -a 256 "$(basename "$tgz")" > SHA256SUMS)
cat "$out/SHA256SUMS"
