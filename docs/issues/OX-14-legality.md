---
id: OX-14
repo: Rioh1118/oxshogi
title: "合法手・王手・詰み・二歩・打ち歩詰め・行き所のない駒を判定できる"
blocked_by: [OX-03]
---

## 目的
obs-shogi のフロントにある2つの合法手の判定（Rioh1118/obs-shogi#536）を1つにする（要件 10）。

## 範囲
- 指し手が合法か、王手か、詰みか、二歩・打ち歩詰め・行き所のない駒か
- 合法手の一覧
- shogi_legality_lite（MIT）を使ってよい

## 決めること
tsshogi 2.3.4 には合法手の一覧と詰みの判定が無く、差分テストの正解を作れない。仮の答え: tsshogi にある判定（`isValidMove`、`checked`、`isPawnDropMate`）は差分テストで、無いものは shogi_legality_lite と、手で確かめた局面のテストで守る。AI が決める。

## 完了の条件
- tsshogi にある判定は、題材の全局面で差分テストが一致する
- 合法手の数を、知られた局面の数（初期局面など）で確かめるテストがある

## 先に終わる Issue
Blocked by OX-03

## 正本
`docs/requirements.md` 要件 10
