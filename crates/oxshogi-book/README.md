# oxshogi-book

YaneuraOu, Apery and ShogiGUI opening books for shogi, in Rust. It reads and
writes the YaneuraOu text book (`#YANEURAOU-DB2016`), the YaneuraOu binary book
(`.ybb`) and the ShogiGUI book (`.sbk`), reads the Apery book (`.bin`), looks
positions up in a sorted text book, a `.ybb` file or
an Apery book without loading the whole file, can also look a position up as its
flipped position like YaneuraOu's `FlippedBook`, and follows book moves as far as
the book goes. It never opens files: it reads from the `BufRead` / `Seek`
reader and writes to the writer the caller passes. The documentation is in
Japanese.

やねうら王、Apery、ShogiGUI の定跡のファイルを扱う Rust のライブラリです。

| 形式 | 読む | 書く | ファイル全体を読み込まない検索 |
| --- | --- | --- | --- |
| やねうら王のテキスト定跡（`#YANEURAOU-DB2016`） | できる | できる | 局面の順に並んだファイルならできる |
| やねうら王のバイナリ定跡（`.ybb`） | できる | できる | できる |
| Apery の定跡（`.bin`） | できる | できない | できる |
| ShogiGUI の定跡（`.sbk`） | できる | できる | できない |

ShogiGUI の定跡で読み書きするのは、局面と、指し手とその回数だけです。コメント、評価値の記録、勝敗の数は扱いません。

形式に共通する機能は次のとおりです。

- `BookReader`: どの形式の定跡も、同じメソッドで検索する
- `walk`: 候補手を指した先の局面を、定跡にある限り続けて調べる
- `FlippedBook`: 局面が定跡になければ、先後を反転した局面で検索する。やねうら王の `FlippedBook` と同じ動作
- `BookKey`: 定跡の検索に使う局面の鍵。SFEN の書き方が違っても、局面が同じなら同じ鍵になる

このライブラリはファイルを開きません。呼び出し側が渡した `BufRead` などから読み、`Write` に書きます。
局面の SFEN は [`oxshogi`](https://crates.io/crates/oxshogi) で読みます。

## インストール

```bash
cargo add oxshogi-book
```

## 使い方

```rust
use oxshogi_book::{read_yaneuraou_db, walk, BookKey, BookReader, DbLimits};

// `file` は、呼び出し側が開いた `BufRead`。
let mut book = read_yaneuraou_db(file, &DbLimits::default())?.book;
let start: BookKey = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1".parse()?;
if let Some(entry) = book.find(&start)? {
    for candidate in &entry.moves {
        println!("{} {:?}", candidate.usi_move, candidate.value);
    }
}
let lines = walk(&mut book, &start, &["7g7f"])?;
```

### 検索するときの `BufReader` の容量

`SortedYaneuraouDb`、`YaneuraouYbb`、`AperyBin` は、ファイル全体を読み込まず、検索のたびに読む位置を移動します。
移動先がバッファの範囲の外にあると、`BufReader` はバッファの容量いっぱいまで読み直します。そのため、容量が大きいほど検索は遅くなります。

- `YaneuraouYbb`（`.ybb`）と `AperyBin`（`.bin`）には、`File` をそのまま渡してください
- `SortedYaneuraouDb`（局面の順に並んだテキスト定跡）には、容量が 8 KB 以下の `BufReader` を渡してください
- `read_yaneuraou_db` でファイル全体を読むために作った容量の大きい `BufReader` を、検索には使わないでください

`YaneuraouYbb` は、検索で読んだ索引の項目を最大約 224 KB までメモリに保持します。使っている間は、元のファイルを書き換えないでください。

公開している型と関数は、すべて crate のルートから使えます。例はリポジトリの `crates/oxshogi-book/examples/` にあります。

## ライセンス

MIT ライセンスです。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にあります。
やねうら王と Apery（どちらも GPL-3.0）のコードは含みません。それぞれが公開している文書とソースから形式を調べ、新しく書きました。
ShogiGUI の定跡は、BookConv の `book.proto`（CC0）、公開されている解説、ShogiHome（MIT）を読んで書きました。出典は `NOTICE.md` にあります。
