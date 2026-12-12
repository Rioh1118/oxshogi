---
id: OS-5
repo: Rioh1118/obs-shogi
title: "obs-shogi から json-kifu-format・shogi.js・tsshogi を外す"
blocked_by: [OS-3, OS-4]
---

## 目的
同じ責務のライブラリを1つにする（oxshogi の `docs/decisions.md` の 1「obs-shogi での移し方」の 3）。

## 範囲
- `state.jkf`、`cloneJkf`、json-kifu-format、shogi.js、tsshogi を消す
- フロントの合法手の判定を1つにする（Rioh1118/obs-shogi#536）
- フロントの USI の指し手の読み書き（`usiMove.ts`）と読み筋の表示を、oxshogi の口に替える
- 再生器の落とし穴（要求した局面に届かなくても黙って止まる）の注意書きを外す

## 完了の条件
- 3つのライブラリが package.json から消え、検証が通る
- 3つを読むファイルが0になる

## 先に終わる Issue
Blocked by OS-3、OS-4
