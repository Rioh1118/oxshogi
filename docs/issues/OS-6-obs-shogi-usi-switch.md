---
id: OS-6
repo: Rioh1118/obs-shogi
title: "obs-shogi のエンジンの手順が、oxshogi-usi の状態機械を使う"
blocked_by: [OX-27]
---

## 目的
obs-shogi の USI のメッセージと状態機械を oxshogi-usi にし、obs-shogi にはプロセスと非同期の扱いだけを残す。

## 範囲
- `usi_machine.rs` と、メッセージの読み書き（`usi` crate の直接の利用、`option_line`）を oxshogi-usi に替える
- `protocol` は oxshogi-usi の状態機械を持つ形にする

## 完了の条件
- obs-shogi の検証（`npm run verify:rust`）が通る
- エンジンの状態の表の全部の組のテストが、替えた後も通る

## 先に終わる Issue
Blocked by OX-27
