# Changelog

Changes in each release of the oxshogi crates and the npm package `oxshogi`.
They share one version. Written in Japanese.

oxshogi の crate と npm のパッケージ `oxshogi` の、版ごとの変更。全部が同じ版を持つ。
0.x の間は、`0.MINOR` を上げた版が壊す変更を含みうる。`0.x.PATCH` を上げた版は互換。
版ごとの節は、版を上げる PR で書く（[docs/releasing.md](docs/releasing.md)）。

## 次の版

版を上げる PR で、見出しを `## X.Y.Z（YYYY-MM-DD）` に替え、前のタグからの PR を足す。

## 0.1.0（2026-12-13）

最初の版。crates.io に `oxshogi`・`oxshogi-usi`・`oxshogi-book` を、npm に `oxshogi` を出す。

- `oxshogi`: KIF・KI2・CSA・JKF・BOD・SFEN・USEN の読み書きと、文字コードと形式の判定。分岐を持つ棋譜の木と、木の上の位置、編集。伝統的な表記。合法手・王手・詰み・千日手・持将棋の点数・入玉宣言
- `oxshogi-usi`: USI のエンジンとのメッセージの読み書きと、エンジン1本との手順の状態機械。プロセスと入出力は持たない
- `oxshogi-book`: やねうら王のテキスト定跡と `.ybb` の読み書きと、形式によらず定跡を引く読み手
- npm の `oxshogi`: `oxshogi` を WebAssembly にしたもの。TypeScript の型を Rust の型から作る
- 公開の項目は、どれも crate の根から引く。使い方の例は、リポジトリの `crates/*/examples/` にある
