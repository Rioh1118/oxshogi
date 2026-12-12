---
id: OX-03
repo: Rioh1118/oxshogi
title: "局面・駒・指し手を持ち、SFEN を tsshogi と同じ綴りで読み書きできる"
blocked_by: [OX-01]
---

## 目的
木・表記・ルールの土台になる型を置く。SFEN の綴りは obs-shogi が保存と突き合わせに使うので変えない（要件 12）。

## 範囲
- 升・駒・手番・指し手（特殊な手を含む）・盤・持ち駒・局面の型
- 局面と指し手の SFEN と USI の綴りの読み書き。手数の書き方も tsshogi と同じにする
- 手合割 16 種の初期局面（`docs/spec/40-handicap.md`）
- 規則に反した局面（行き所のない駒、王手放置）も持てる形にする（要件 11）

## 決めること
局面の型を自前で持つか、shogi_core の型を使うか。仮の答え: 自前で持ち、合法手の計算の中でだけ shogi_core に写す（tsshogi と同じ形にでき、規則に反した局面も持てる）。AI が決めて `docs/decisions.md` に残す。

## 完了の条件
- 差分テストで、題材の全局面の SFEN が tsshogi と一致する
- 不正な SFEN を渡すと panic せずにエラーを返す

## 先に終わる Issue
Blocked by OX-01

## 正本
`docs/requirements.md` 要件 11・12
