---
id: OS-4
repo: Rioh1118/obs-shogi
title: "obs-shogi の局面検索の索引が、oxshogi の並びで位置を残す"
blocked_by: [OS-1, OX-05]
---

## 目的
索引とフロントが同じ関数で位置を解き、空の変化の番号の食い違い（Rioh1118/obs-shogi#199）を起きなくする。

## 範囲
- 索引の位置（`fork_pointers`）を oxshogi の並びに替える
- 付け方が変わるなら `CACHE_VERSION` を上げてキャッシュを作り直す
- 画面では開けるのに索引だけ読めない棋譜を無くす（同じ読み手を使う）

## 完了の条件
- 索引の結果から開いた局面が、検索した局面と一致することを題材で確かめる
- 古いキャッシュが捨てられ、作り直される

## 先に終わる Issue
Blocked by OS-1、OX-05
