---
id: OX-30
repo: Rioh1118/oxshogi
title: "定跡を局面から引き、定跡が続く手順を辿れる"
blocked_by: [OX-28, OX-29]
---

## 目的
形式によらず、局面から候補手を引き、その先を辿る口を持つ（要件 14・16）。

## 範囲
- 形式の差を閉じる読み手の型（obs-shogi の `BookReader`）
- 局面を定跡の鍵にする正規化（obs-shogi の `book/sfen/key.rs`）を、OX-03 の SFEN の読み手の上に置く。SFEN を読む実装を別に持たない
- 候補手の先を、定跡が続く限り辿る（obs-shogi の `walk`）

## 完了の条件
- obs-shogi の鍵と辿り方のテストを写し、件数を記録する
- `oxshogi-book` の中に SFEN を読む実装が無い（`oxshogi` の読み手を呼ぶ）

## 先に終わる Issue
Blocked by OX-28、OX-29
