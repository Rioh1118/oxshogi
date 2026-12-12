---
id: OX-10
repo: Rioh1118/oxshogi
title: "USI の棋譜（position … moves）と SFEN の棋譜を読み書きできる"
blocked_by: [OX-04]
---

## 目的
エンジンへの送信と、obs-shogi の Rust 側で2本ある SFEN の受け取り（obs-shogi #236）を1つにする。

## 範囲
- `position startpos moves …` と `position sfen … moves …` の読み書き（tsshogi の `Record.newByUSI`、`getUSI`）
- 本譜だけでなく、道（OX-05）で指した手順の USI を書く口

## 完了の条件
- 差分テストで、題材の全棋譜の USI が tsshogi と一致する
- 壊れた USI で panic せずにエラーを返す

## 先に終わる Issue
Blocked by OX-04

## 正本
`docs/spec/34-usi-sfen.md`、`docs/requirements.md` 要件 12
