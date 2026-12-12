---
id: OX-10
repo: Rioh1118/oxshogi
title: "USI の局面の文字列と指し手を、1か所で読み書きできる"
blocked_by: [OX-05]
---

## 目的
USI の指し手の読み書きを1か所にする（要件 12）。いま obs-shogi では、フロントの `usiMove.ts`、tsshogi、Rust の定跡の `usi_move.rs` の3か所にある。

## 範囲
- 指し手の綴り（`7g7f`、`G*5b`、`+`）の読み書き。合法かは見ず、綴りと局面の上で成り立つかだけを見る
- `position startpos moves …` と `position sfen … moves …` の読み書き（tsshogi の `Record.newByUSI`、`getUSI`）
- 本譜だけでなく、並び（OX-05）で指した手順の USI を書く口

## 完了の条件
- 差分テストで、題材の全棋譜の USI が tsshogi と一致する
- 壊れた USI で panic せずにエラーを返す

## 先に終わる Issue
Blocked by OX-05

## 正本
`docs/spec/34-usi-sfen.md`、`docs/requirements.md` 要件 12・16
