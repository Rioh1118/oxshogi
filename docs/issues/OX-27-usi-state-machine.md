---
id: OX-27
repo: Rioh1118/oxshogi
title: "エンジンとの手順を、時計と入出力を持たない状態機械で持てる"
blocked_by: [OX-26]
---

## 目的
エンジン1本とのやりとりの状態と判定を、プロセスや非同期の仕組みから切り離して持つ（要件 13）。

## 範囲
- obs-shogi の `usi_machine.rs` を移す。受けた行と手順の頼みを入力に取り、してほしいことを出た順に返す
- 状態と入力の全部の組の表（obs-shogi の `docs/state-transitions/engine.md` の該当の節）を `docs/` に写す
- プロセスの起動、標準入出力、時計、非同期の実行環境は持たない。obs-shogi の `protocol` に残る

## 完了の条件
- 表の全部の組にテストがある
- obs-shogi の状態機械のテストを写し、件数を記録する
- `oxshogi-usi` の依存に、非同期の実行環境とプロセスの crate が無い

## 先に終わる Issue
Blocked by OX-26

## 正本
`docs/requirements.md` 要件 13
