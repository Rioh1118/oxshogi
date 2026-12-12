---
id: OS-7
repo: Rioh1118/obs-shogi
title: "obs-shogi の定跡を oxshogi-book で引き、SFEN の受け取りが1本になる"
blocked_by: [OX-30, OS-1]
---

## 目的
定跡の読み手を oxshogi-book にし、SFEN を受け取る実装を1本にする（Rioh1118/obs-shogi#236）。

## 範囲
- `book/` の形式の読み手、鍵、辿り方を oxshogi-book に替える。ファイルを開くこと、大きさの検査、ハンドルの管理、Tauri コマンドは obs-shogi に残る
- 定跡の `sfen/key.rs` と局面検索の `sfen_position.rs` を消す

## 完了の条件
- obs-shogi の検証が通り、定跡の画面で同じ局面に同じ候補手が出る（題材で比べる）
- SFEN を読む実装が obs-shogi に無い

## 先に終わる Issue
Blocked by OX-30、OS-1
