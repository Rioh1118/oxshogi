---
id: OX-17
repo: Rioh1118/oxshogi
title: "規則に反した局面を作れ、どこが反しているかを一覧で返す"
blocked_by: [OX-03, OX-14]
---

## 目的
局面の編集で、規則に反した局面をいったん作らせ、断りの一覧を見せる（要件 11）。いまは obs-shogi の `inspectPosition` が持っている。

## 範囲
- 局面の編集（駒を置く・動かす・持ち駒にする、手番を変える。tsshogi の `edit`、`isValidEditing`）
- 局面の検査: 理由の一覧を返す（行き所のない駒、二歩、王手放置、玉の数など）

## 完了の条件
- 理由ごとに、その理由だけを持つ局面のテストがある
- 規則に反した局面からも SFEN を書け、読み戻せる

## 先に終わる Issue
Blocked by OX-03、OX-14

## 正本
`docs/requirements.md` 要件 11
