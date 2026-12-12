---
id: OX-26
repo: Rioh1118/oxshogi
title: "エンジンとの USI のメッセージを、型で読み書きできる"
blocked_by: [OX-10]
---

## 目的
USI のメッセージの読み書きを oxshogi に置く（要件 13）。tsshogi には無く、移植の元は obs-shogi の Rust 側。

## 範囲
- `crates/oxshogi-usi` を作る。`oxshogi` に依存し、WASM の包みには載せない（要件 20）
- GUI からの命令（`usi`、`isready`、`setoption`、`position`、`go`、`stop` など）と、エンジンからの返事（`id`、`option`、`usiok`、`info`、`bestmove`、`checkmate` など）
- `option` の行を、型・既定値・範囲の定義にする（obs-shogi の `option_line`）
- `info` の読み筋は OX-10 の指し手として読む

## 決めること
`usi` crate（0.6.2、MIT、obs-shogi が使っている）に依存するか、自前で書くか。AI が決め、依存するなら `NOTICE.md` に足す。

## 完了の条件
- メッセージの種類ごとに、読んで書いて同じ行に戻るテストがある
- obs-shogi のメッセージのテストを写し、件数を記録する
- 壊れた行で panic せずにエラーを返す

## 先に終わる Issue
Blocked by OX-10
