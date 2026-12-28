# oxshogi

Shogi game records and rules in Rust. It reads and writes KIF, KI2, CSA, JKF,
SFEN and USEN, holds a game record as a tree with branches, writes moves in
traditional notation, and judges legal moves, repetition and impasse. It works
on strings and byte slices, and never touches files, the network or processes,
so it also runs on WebAssembly. The documentation is in Japanese.

将棋の棋譜とルールを扱う Rust のライブラリです。

- KIF、KI2、CSA、JKF、BOD、SFEN、USEN の読み書きと、文字コードと形式の判定。分岐、コメント、消費時間、特殊な指し手、駒落ちに対応
- 分岐のある棋譜の木、木の中の位置の指定、編集
- 指し手の表記（同、右・左・直・上・引・寄、成・不成）
- ルール（合法手、王手、詰み、千日手、持将棋の点数、入玉宣言）

入力は文字列かバイト列で受け取ります。ファイル、ネットワーク、プロセスは使わないため、WebAssembly でも動きます。

## インストール

```bash
cargo add oxshogi
```

## 使い方

公開している型と関数は、すべて crate のルートから使えます（`oxshogi::Record` など）。

```rust
use oxshogi::import_record_bytes;

// ファイルから読んだバイト列を渡す。文字コードと形式は自動で判定される。
let bytes = "手合割：平手\n   1 ７六歩(77)\n   2 ３四歩(33)\n".as_bytes();
let (_decoded, detected) = import_record_bytes(bytes)?;
for node in detected.imported.record.iter() {
    println!("{} {}", node.ply(), node.position().sfen());
}
```

リポジトリの `crates/oxshogi/examples/` に、バイト列から棋譜を読む例、全部の局面を位置と一緒に取り出す例、棋譜を文字列に書く例があります。

USI のエンジンとのメッセージとやりとりの手順は、[`oxshogi-usi`](https://crates.io/crates/oxshogi-usi) で扱います。

## 由来

棋譜の木、表記、ルール、形式の読み書きは、[tsshogi](https://github.com/sunfish-shogi/tsshogi)（MIT）を元に書きました。
oxshogi は独立したプロジェクトです。tsshogi の公式のプロジェクトではなく、提携もしていません。

## ライセンス

MIT ライセンスです。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にあります。
