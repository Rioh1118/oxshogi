---
id: OS-1
repo: Rioh1118/obs-shogi
title: "obs-shogi の Rust 側が、converter と shogi_core の代わりに oxshogi を使う"
blocked_by: [OX-21]
---

## 目的
obs-shogi の Rust 側の棋譜の読み書きを oxshogi にする。

## 範囲
- 依存を converter の git タグから oxshogi に替える
- 局面検索の索引と保存の呼び出しを、OX-21 の口に替える
- 文字コードの判定（`kifu-text`）を oxshogi の判定に替える
- 局面検索の SFEN の受け取りを oxshogi の1本に替える（Rioh1118/obs-shogi#236。定跡の側は OS-7）

## 完了の条件
- obs-shogi の検証（`npm run verify:rust`）が通る
- 保存した棋譜のファイルが、替える前と同じになる（題材で比べる）

## 先に終わる Issue
Blocked by OX-21
