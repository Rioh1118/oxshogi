---
id: OX-16
repo: Rioh1118/oxshogi
title: "持将棋の点数・入玉宣言・トライルール・最大手数を判定できる"
blocked_by: [OX-03, OX-14]
---

## 目的
obs-shogi が tsshogi で使っている入玉宣言の判定を移す（要件 10）。

## 範囲
- 持将棋の点数（`countJishogiPoint`、`countJishogiDeclarationPoint`）
- 入玉宣言（`judgeJishogiDeclaration` と規則の種類）、トライルール、最大手数

## 完了の条件
- 差分テストで、題材の全局面の点数と判定が tsshogi と一致する
- 規則の種類ごとに、宣言できる局面とできない局面のテストがある

## 先に終わる Issue
Blocked by OX-03、OX-14
