---
id: OX-06
repo: Rioh1118/oxshogi
title: "棋譜を、手の追加・分岐の操作・コメントなどで編集できる"
blocked_by: [OX-05]
---

## 目的
obs-shogi のフロントにある編集の振る舞いを、ライブラリの版の操作として持つ（要件 6）。

## 範囲
- 手を足す: 同じ手があれば進むだけ、無ければ分岐を作る
- 分岐を消す・本譜にする・並べ替える
- コメント、消費時間、見出しを変える
- どの操作も前の版を変えず、新しい版を返す
- 振る舞いの手本は obs-shogi の `applyMoveWithBranch` と分岐の編集、tsshogi の `append`・`swapWithNextBranch`・`removeCurrentMove`

## 完了の条件
- 操作ごとに、操作の前後の版をテストで固定する
- 同じ操作の列を tsshogi に流した結果と、JKF に書き出して一致する（差分テスト）
- 無い位置への操作は panic せずにエラーを返す

## 先に終わる Issue
Blocked by OX-05

## 正本
`docs/requirements.md` 要件 6・7
