---
id: OX-21
repo: Rioh1118/oxshogi
title: "obs-shogi の Rust 側が、converter から乗り換えられる口を持つ"
blocked_by: [OX-05, OX-11, OX-12]
---

## 目的
obs-shogi の Rust 側（局面検索の索引、保存）が使う機能を、oxshogi で揃える。

## 範囲
- obs-shogi の Rust 側がいま converter・shogi_core・`kifu-text` で使っている機能の一覧を作り、oxshogi の対応する口を示す
- 索引のための、棋譜の全局面と位置の並びを返す口
- 保存のための、木または JKF から棋譜の文字列を書く口
- ファイルとネットワークに触らない（要件 19）。USI と定跡は OX-26〜30 で別に受ける

## 完了の条件
- 一覧の全項目に、oxshogi の口かテストがある
- obs-shogi の Rust 側の使い方を写した例（`examples/`）がビルドできる

## 先に終わる Issue
Blocked by OX-05、OX-11、OX-12
