#!/usr/bin/env bash
# tsshogi で読んだ結果（正解）を crates/oxshogi/data/tsshogi/ に、tsshogi の関数を呼んだ結果（正解）を
# crates/oxshogi/data/tsshogi-calls/ に、tsshogi の公開の名前の一覧を tools/tsshogi/public-names.tsv に作り直す。
# CI もこれを走らせ、差が無いことを見る。
# tsshogi の版は tools/tsshogi/package-lock.json が決める。`npm install` だと lock が書き換わりうるので `npm ci` を使う。

set -euo pipefail

cd "$(dirname "$0")/../tools/tsshogi"
npm ci --no-audit --no-fund --loglevel=error
node write-golden.mjs
node write-call-golden.mjs
node write-public-names.mjs
