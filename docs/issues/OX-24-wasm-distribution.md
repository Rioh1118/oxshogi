---
id: OX-24
repo: Rioh1118/oxshogi
title: "WASM の包みを obs-shogi が取り込む置き場所が決まる"
blocked_by: [OX-19]
---

## 目的
obs-shogi が WASM の包みを依存として取り込む方法を決める。

## 範囲
- 候補: npm に公開、GitHub Packages、git の依存（ビルド物を置くブランチかタグ）
- 決めるのに要る事実: 公開してよいか、版の上げ方、CI でのビルドと置き方、obs-shogi の CI からの読み方
- WASM に組み込まれる依存（serde、nom、encoding_rs など）の著作権の表示を、配る物に付ける方法

## 決めること
どこに置くか。公開に関わるので利用者が決める。仮の答え: 公開を決めるまでは git のタグに付けたビルド物を obs-shogi が読む（npm と crates.io への公開は別に決める）。

## 完了の条件
- 決めたことが `docs/decisions.md` の判断ログにある
- obs-shogi の側から取り込めることを、小さな包みで1回確かめる

## 先に終わる Issue
Blocked by OX-19
