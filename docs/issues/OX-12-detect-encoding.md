---
id: OX-12
repo: Rioh1118/oxshogi
title: "バイト列から文字コードと形式を判定して読める"
blocked_by: [OX-08, OX-09]
---

## 目的
ファイルの中身から形式と文字コードを決める処理を1か所にする。いまは取り込んだ読み手と obs-shogi の `kifu-text` に分かれている。

## 範囲
- 形式の判定（tsshogi の `detectRecordFormat` と同じ結果）
- 文字コードの判定（UTF-8 / Shift_JIS、BOM、CSA V3.0 の宣言）
- obs-shogi の `kifu-text` の振る舞いを取り込む。持ち込むコードはライセンスを確かめ、`NOTICE.md` に足す
- ファイルは開かない。バイト列か `Read` を受ける（要件 19）

## 完了の条件
- 差分テストで、題材の全棋譜の形式の判定が tsshogi と一致する
- Shift_JIS と UTF-8 の同じ棋譜が同じ木になる

## 先に終わる Issue
Blocked by OX-08、OX-09

## 正本
`docs/spec/00-requirements.md` R-REQ-003、`docs/requirements.md` 要件 1
