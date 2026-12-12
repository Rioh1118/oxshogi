---
id: OX-13
repo: Rioh1118/oxshogi
title: "指し手を「同」と相対表記つきで、tsshogi と同じ文字列に書ける"
blocked_by: [OX-03, OX-01]
---

## 目的
棋譜一覧と画面の表記をライブラリで作る（要件 9）。いまは obs-shogi のフロントが tsshogi の `formatKIFMove` を呼んでいる。

## 範囲
- 「同」、相対表記（右・左・直・上・引・寄）、成・不成、打
- 特殊な手の表記（`formatSpecialMove`）
- 取り込んだ `notation` の相対位置の規則（R-NOT-004）と突き合わせる

## 完了の条件
- 差分テストで、題材の全指し手の表記が `formatKIFMove` と一致するか、一覧に載った違いだけになる
- 駒落ちと、3枚以上が同じ升へ動ける局面のテストがある

## 先に終わる Issue
Blocked by OX-03、OX-01

## 正本
`docs/spec/20-notation.md`、`docs/requirements.md` 要件 9
