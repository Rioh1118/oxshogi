---
id: OX-15
repo: Rioh1118/oxshogi
title: "千日手と連続王手の千日手を、1手ごとに根から組み直さずに判定できる"
blocked_by: [OX-04, OX-14]
---

## 目的
対局の間、判定を持ち回る（要件 10）。

## 範囲
- 同一局面の回数、千日手、連続王手の千日手（tsshogi の `repetition`、`getRepetitionCount`、`perpetualCheck`）
- 手を1つ足したときに、前の結果から次の結果を求める

## 完了の条件
- 差分テストで、題材の全棋譜の判定が tsshogi と一致する
- 1手足すときの費用が手数に比例しないことをベンチで示す

## 先に終わる Issue
Blocked by OX-04、OX-14
