---
id: OS-2
repo: Rioh1118/obs-shogi
title: "obs-shogi が WASM を読み込み、棋譜を版として開く"
blocked_by: [OX-22, OX-24]
---

## 目的
フロントの開く処理を版にする（oxshogi の `docs/decisions.md` の 1「obs-shogi での移し方」の 1）。

## 範囲
- WASM を起動時に読み込み、失敗したら白い画面にせず画面に出す
- CSP に `'wasm-unsafe-eval'` を足し、配布物で確かめる（開発用サーバーでは CSP が効かない）
- vitest の setupFiles で同期で初期化する。JKF を直接組むテストのために JKF から版を作る口を使う
- Linux（WebKitGTK）で動くかを確かめる（未確認）

## 完了の条件
- macOS・Windows・Linux の配布物で棋譜が開ける
- 初期化の失敗を起こすと、画面にエラーが出る

## 先に終わる Issue
Blocked by OX-22、OX-24
