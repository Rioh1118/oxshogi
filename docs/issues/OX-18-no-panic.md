---
id: OX-18
repo: Rioh1118/oxshogi
title: "壊れた入力を流しても panic しない"
blocked_by: [OX-07, OX-08, OX-09, OX-10, OX-19, OX-26, OX-28, OX-29]
---

## 目的
WASM の panic はインスタンスごと止まり、以後の呼び出しが全部失敗する（要件 17）。全部の入口が `Result` で返すことを、壊れた入力で確かめる。

## 範囲
- 読み手（KIF・KI2・CSA・JKF・USI・SFEN、USI のメッセージ、定跡）に、壊れた入力を自動で作って流す検査（fuzz か性質のテスト）
- 見つかった入力は回帰テストとして残す
- `lib.rs` の panic の lint を、新しい crate（WASM の包み）にも当てる

## 完了の条件
- 入口ごとに一定時間流して panic が0件
- その検査をコマンド1つで回せ、CI で短く回す

## 先に終わる Issue
Blocked by OX-07、OX-08、OX-09、OX-10、OX-19、OX-26、OX-28、OX-29
