#!/usr/bin/env bash
# tsshogi で読んだ結果（正解）を crates/oxshogi/data/tsshogi/ に、tsshogi の関数を呼んだ結果（正解）を
# crates/oxshogi/data/tsshogi-calls/ に、棋譜の中の位置を tsshogi で辿った結果を crates/oxshogi/data/tsshogi-paths.json に、
# 乱数で作った編集の操作の列を tsshogi に流した結果を crates/oxshogi/data/tsshogi-edits.json に、
# 今の手の操作と編集の列の各操作の後の千日手の判定を crates/oxshogi/data/tsshogi-repetitions.json に、
# tsshogi の公開の名前の一覧を tools/tsshogi/public-names.tsv に作り直す。
# CI もこれを走らせ、差が無いことを見る。
# tsshogi の版は tools/tsshogi/package-lock.json が決める。`npm install` だと lock が書き換わりうるので `npm ci` を使う。

set -euo pipefail

cd "$(dirname "$0")/../tools/tsshogi"
npm ci --no-audit --no-fund --loglevel=error
node write-golden.mjs
node write-call-golden.mjs
node write-path-golden.mjs
node write-edit-golden.mjs
node write-repetition-golden.mjs
node write-public-names.mjs
