---
id: OX-07
repo: Rioh1118/oxshogi
title: "JKF と木を行き来でき、何も失わない"
blocked_by: [OX-04, OX-01]
---

## 目的
JKF を、KIF や CSA と並ぶ形式の1つにする（`docs/decisions.md` の 2）。移行の間、obs-shogi のフロントは JKF を持ち続けるので、JKF から版を作る口が要る。

## 範囲
- JKF から木を作る、木から JKF を書く（tsshogi の `importJKF`・`exportJKF` と同じ結果）
- 取り込んだ `jkf` モジュールの構造体を使う
- 分岐（`forks`）、特殊な手、コメント、消費時間、手合割、`initial.data`

## 調べること
JKF → 木 → JKF の往復で何も失わないか（`docs/decisions.md` の確認事項 2。まだ確かめていない）。失うものがあれば一覧にし、OX-02 に入れるか直す。

## 完了の条件
- 題材の全 JKF で、往復の前後が一致する
- 差分テストで、tsshogi の `exportJKF` と一致する

## 先に終わる Issue
Blocked by OX-04、OX-01
