---
id: OX-31
repo: Rioh1118/oxshogi
title: "ライブラリがファイル・ネットワーク・プロセスに触ると検証が落ちる"
blocked_by: []
---

## 目的
「ファイルとネットワークに触らない」（要件 19）を、文ではなく検査で守る。

## 範囲
- 全部のライブラリの crate で、`std::fs`、`std::net`、`std::process` を使うと clippy が落ちるようにする（テストを除く）
- いまある、ファイルを開く公開関数（`parse_*_file`、`parse_file`）を外す。obs-shogi は文字列を読む関数だけを使っている（2026-12-12 に確かめた）。消えるテストの数を床と一緒に直す
- 新しく足す crate（`oxshogi-usi`、`oxshogi-book`、`oxshogi-wasm`）にも当たる形にする

## 完了の条件
- ライブラリのコードに `std::fs::File::open` を1行足すと、`scripts/verify.sh` が落ちる
- いまのコードで `scripts/verify.sh` が通る

## 先に終わる Issue
なし

## 正本
`docs/requirements.md` 要件 19
