---
id: OX-22
repo: Rioh1118/oxshogi
title: "obs-shogi のフロントが、表示と編集を版の関数で作れる"
blocked_by: [OX-20, OX-13, OX-07, OX-25, OX-11, OX-12, OX-14, OX-16, OX-17]
---

## 目的
obs-shogi のフロントが、tsshogi・json-kifu-format・shogi.js を使わずに棋譜を開き、表示し、編集できる口を揃える。

## 範囲
- バイト列から版を作る、JKF から版を作る（移行の間とテスト用）
- (版, 位置) から表示用の値（局面、直前の手、表記）を返す
- 1本の手順の全行（棋譜一覧）をまとめて返す
- 版から JKF を1回だけ書き出す（JKF を読む画面が残る間）
- 版から保存用の文字列を書く
- USI の指し手と読み筋の表記（フロントの `usiMove.ts` と読み筋の表示の代わり）
- ルール: 合法手、入玉宣言、局面の検査（Rioh1118/obs-shogi#536 の受け口）

## 完了の条件
- obs-shogi のフロントがいま使っている tsshogi・json-kifu-format・shogi.js の機能の一覧の全項目に、口がある
- 各口に Node から呼ぶテストがある

## 先に終わる Issue
Blocked by OX-20、OX-13、OX-07、OX-25、OX-11、OX-12、OX-14、OX-16、OX-17
