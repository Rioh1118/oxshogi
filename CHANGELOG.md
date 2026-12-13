# Changelog

Changes in each release of the oxshogi crates and the npm package `oxshogi`.
They share one version. Written in Japanese.

oxshogi の crate と npm のパッケージ `oxshogi` の、版ごとの変更。全部が同じ版を持つ。
0.x の間は、`0.MINOR` を上げた版が壊す変更を含みうる。`0.x.PATCH` を上げた版は互換。
版ごとの節は、版を上げる PR で書く（[docs/releasing.md](docs/releasing.md)）。

まだ出した版は無い。

## 次の版

版を上げる PR で、見出しを `## X.Y.Z（YYYY-MM-DD）` に替え、前のタグからの PR を足す。

### 壊す変更

- `oxshogi`・`oxshogi-usi`: 公開の項目は crate の根からだけ引く。モジュールの道（`oxshogi::record::Record`、`oxshogi_usi::machine::UsiMachine` など）を外した。`oxshogi-usi` の `UsiMachine` などの手順の項目は、根から引けるようにした
- `oxshogi`: 使う人に要らない項目を非公開にした。公開の項目は 190 から 142 になった。外したのは、手番・駒・向き・漢数字・時間の表示などの小さな計算の関数（`reverse_color`、`number_to_kanji`、`seconds_to_hhmmss` など 43）と、使われていなかった関数と非推奨の項目（`are_same_moves`、`are_same_special_moves`、`is_known_special_move`、`standard_piece_name`、`InvalidHandicapError`、`Square::sfen`、`Square::parse_sfen_square`）。手の比べは `==`、升の文字列は `Square::usi`・`Square::from_usi`、駒の成りは `Piece::promoted`・`Piece::unpromoted` を使う
- `oxshogi`: `export_ki2` は、ほかの書き手と同じく指定を参照（`&Ki2ExportOptions`）で受ける

### 足したもの

- 使い方の例（`examples/`）: `oxshogi` にバイト列から読む・全局面を位置と一緒に辿る・文字列に書くの3つ、`oxshogi-usi` と `oxshogi-book` に1つずつ
