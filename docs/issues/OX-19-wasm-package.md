---
id: OX-19
repo: Rioh1118/oxshogi
title: "WASM の包みをビルドでき、TS の型が Rust の型から生成される"
blocked_by: [OX-03]
---

## 目的
フロントから同じライブラリを使えるようにする（要件 18〜20）。型は手で写さない（`docs/decisions.md` の 3）。

## 範囲
- `crates/oxshogi-wasm` を wasm-bindgen で包む。依存は `oxshogi` だけで、`oxshogi-usi` と `oxshogi-book` は載せない（要件 20）
- TS の型を Rust の型から生成し、`.d.ts` として同梱する
- テスト（vitest）から同期で初期化できる口
- CI でネイティブと WASM の両方をビルドする

## 調べること
型の生成に tsify の系統と ts-rs のどちらを使うか。保守の状況と、関数の引数・戻り値まで型が付くかを試作で確かめる。

## 完了の条件
- CI で WASM のビルドが通る
- `oxshogi-wasm` の依存の木に `oxshogi-usi` と `oxshogi-book` が無いことを CI が見る
- 生成した `.d.ts` を tsc が読め、小さな関数1つを Node から呼べる
- ビルド物の大きさを測って記録する

## 先に終わる Issue
Blocked by OX-03

## 正本
`docs/requirements.md` 要件 18〜20
