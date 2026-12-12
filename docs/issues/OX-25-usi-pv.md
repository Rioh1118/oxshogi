---
id: OX-25
repo: Rioh1118/oxshogi
title: "読み筋（PV）を読み書きし、日本語の表記にできる"
blocked_by: [OX-10, OX-13]
---

## 目的
エンジンの読み筋を、棋譜と同じ表記で見せる（要件 12）。いま obs-shogi は tsshogi の読み筋の表示を使っている。

## 範囲
- USI の読み筋（指し手の並び）を局面の上で読む（tsshogi の `parsePV`）。途中で指せない手が来たら、そこまでと理由を返す
- 読み筋を日本語の表記にする（tsshogi の `formatPV`）。「同」と相対表記は OX-13 を使う

## 完了の条件
- 差分テストで、題材の読み筋の表記が `formatPV` と一致するか、一覧に載った違いだけになる
- 指せない手を含む読み筋で、panic せず、読めた所までと理由が返る

## 先に終わる Issue
Blocked by OX-10、OX-13

## 正本
`docs/requirements.md` 要件 12
