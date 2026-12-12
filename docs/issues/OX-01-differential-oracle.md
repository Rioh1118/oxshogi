---
id: OX-01
repo: Rioh1118/oxshogi
title: "tsshogi で読んだ結果を正解にし、Rust の結果と比べられる"
blocked_by: []
---

## 目的
読みの結果が tsshogi と一致すること（要件 2）をテストで守る。以降の移植は、この比べ方で完了を判定する。

## 範囲
- tsshogi を obs-shogi と同じ 2.3.4 に固定し、Node で棋譜を読んで正解を書き出すスクリプト
- 正解の中身: JKF（`exportJKF`）、各手の SFEN と USI、各手の表記（`formatKIFMove`）、読めなかったときのエラー
- 題材: `crates/oxshogi/data/tests/` の棋譜と、ライセンスを確かめた外の棋譜
- 正解はリポジトリに置き、`cargo test` は Node なしで比べる。CI は別の job で正解を作り直し、差が無いことを見る
- Rust の木はまだ無いので、最初は取り込んだ読み手の JKF と比べ、いまの違いを件数つきで報告する（落とさない）

## 完了の条件
- コマンド1つで正解を作り直せる
- `cargo test` に正解と比べるテストがあり、いまの違いが件数つきで出る
- CI の正解の作り直しが差なしで通る

## 先に終わる Issue
なし

## 正本
`docs/requirements.md` 要件 2、`docs/decisions.md` の 5
