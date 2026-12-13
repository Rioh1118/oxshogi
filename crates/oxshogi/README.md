# oxshogi

Shogi game records and rules in Rust. It reads and writes KIF, KI2, CSA, JKF,
SFEN and USEN, holds a game record as a tree with branches, writes moves in
traditional notation, and judges legal moves, repetition and impasse. It works
on strings and byte slices, and never touches files, the network or processes,
so it also runs on WebAssembly. The documentation is in Japanese.

将棋の棋譜とルールを扱う Rust のライブラリ。

- KIF・KI2・CSA・JKF・BOD・SFEN・USEN の読み書きと、文字コードと形式の判定。分岐、コメント、消費時間、特殊な手、駒落ちを含む
- 分岐を持つ棋譜の木と、木の上の位置、編集
- 伝統的な表記（同、右・左・直・上・引・寄、成・不成）
- ルール（合法手、王手、詰み、千日手、持将棋の点数、入玉宣言）

文字列かバイト列を受けて読み書きし、ファイル・ネットワーク・プロセスに触らない。WebAssembly でも動く。

USI のエンジンとのメッセージと手順は [`oxshogi-usi`](https://crates.io/crates/oxshogi-usi) にある。

## 由来

棋譜の木・表記・ルール・読み書きは [tsshogi](https://github.com/sunfish-shogi/tsshogi)（MIT）を元にした。
oxshogi は独立したプロジェクトで、tsshogi の公式の版ではなく、提携もしていない。

## ライセンス

MIT。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にある。
