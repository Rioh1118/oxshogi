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

やねうら王・Apery・ShogiGUI の定跡ファイルを扱う Rust のライブラリ。

- テキスト定跡（`#YANEURAOU-DB2016`）の読み書き。局面の順に並んだファイルは、丸読みせずに引ける
- バイナリ定跡（`.ybb`）を丸読みせずに引き、書く
- Apery の定跡（`.bin`）を丸読みせずに引く。書き手は無い
- ShogiGUI の定跡（`.sbk`）を展開し、書く。読み書きするのは局面と、指し手・回数だけで、コメント・評価値の記録・勝敗の数は持たない
- 形式によらず引く `BookReader` と、候補手の先を定跡が続く限り辿る `walk`
- 局面が無ければ先後を反転した局面でも引く `FlippedBook`（やねうら王の `FlippedBook` と同じ引き方）
- 局面の鍵 `BookKey`。同じ局面は、SFEN の書き方によらず同じ鍵になる

ファイルを開かず、パスを扱わない。渡された読み手から読み、渡された書き手に書く。
局面の SFEN は [`oxshogi`](https://crates.io/crates/oxshogi) で読む。

## 入れ方

```bash
cargo add oxshogi-book
```

## 使い方

```rust
use oxshogi_book::{read_yaneuraou_db, walk, BookKey, BookReader, DbLimits};

// `file` は呼び出し側が開いた `BufRead`。
let mut book = read_yaneuraou_db(file, &DbLimits::default())?.book;
let start: BookKey = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1".parse()?;
if let Some(entry) = book.find(&start)? {
    for candidate in &entry.moves {
        println!("{} {:?}", candidate.usi_move, candidate.value);
    }
}
let lines = walk(&mut book, &start, &["7g7f"])?;
```

丸読みせずに引く読み手（`SortedYaneuraouDb`・`YaneuraouYbb`・`AperyBin`）は、引くたびに位置を動かして読む。
`BufReader` は、動かした先がバッファの外なら、バッファを容量いっぱいまで読み直すので、容量が大きいほど遅い。

- `.ybb`（`YaneuraouYbb`）と Apery の `.bin`（`AperyBin`）には、`File` をそのまま渡す
- 並んだテキスト定跡（`SortedYaneuraouDb`）には、小さい容量（8 KB 以下）の `BufReader` を渡す
- 展開する `read_yaneuraou_db` のために作った大きい `BufReader` を、引く読み手に使い回さない

`YaneuraouYbb` は、引いた索引の項目を最大約 224 KB 覚える。開いている間にファイルを書き換えない。

公開の項目は、どれも crate のルートから引く。リポジトリの `crates/oxshogi-book/examples/` に例がある。

## ライセンス

MIT。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にある。
やねうら王と Apery（どちらも GPL-3.0）のコードは含まない。形式は、それぞれの公開の文書とソースを読んで書いた。ShogiGUI の
定跡は、BookConv の `book.proto`（CC0）と公開の解説と ShogiHome（MIT）を読んで書いた（出典は `NOTICE.md`）。
