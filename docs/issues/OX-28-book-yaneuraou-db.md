---
id: OX-28
repo: Rioh1118/oxshogi
title: "やねうら王のテキスト定跡を読み書きできる"
blocked_by: [OX-03, OX-10]
---

## 目的
定跡の読み書きを oxshogi に置く（要件 14）。移植の元は obs-shogi の `src-tauri/src/book/yaneuraou_db/`。

## 範囲
- `crates/oxshogi-book` を作る。`oxshogi` に依存し、WASM の包みには載せない（要件 20）
- `#YANEURAOU-DB2016` の形式を、渡された読み手（`BufRead`）から読む。ファイルは開かない（要件 19）
- 書く（obs-shogi には無いので新しく作る）
- 形式の突き合わせの表（obs-shogi の `docs/state-transitions/yaneuraou-db-parse.md`）と、やねうら王の版を引いた出典を写す

## 決めること
テキストの定跡も丸読みせずに引くか。いまの obs-shogi は全体をメモリに展開し、大きさの上限で断っている。仮の答え: 展開する作りを移し、丸読みしない引き方は `.ybb`（OX-29）で受ける。要件 14 の読み方なので利用者に確かめる。

## 完了の条件
- obs-shogi の読み手のテストを写し、件数を記録する
- 書いて読み戻すと同じ定跡になる

## 先に終わる Issue
Blocked by OX-03、OX-10
