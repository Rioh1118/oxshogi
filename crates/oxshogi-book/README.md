# oxshogi-book

YaneuraOu opening books for shogi, in Rust. It reads and writes the text book
(`#YANEURAOU-DB2016`) and the binary book (`.ybb`), looks positions up in a
sorted text book or a `.ybb` file without loading the whole file, and follows
book moves as far as the book goes. It never opens files: it reads from the
`BufRead` / `Seek` reader and writes to the writer the caller passes. The
documentation is in Japanese.

やねうら王の定跡ファイルを扱う Rust のライブラリ。

- テキスト定跡（`#YANEURAOU-DB2016`）の読み書き。局面の順に並んだファイルは、丸読みせずに引ける
- バイナリ定跡（`.ybb`）を丸読みせずに引き、書く
- 形式によらず引く `BookReader` と、候補手の先を定跡が続く限り辿る `walk`
- 局面の鍵 `BookKey`。同じ局面は、SFEN の書き方によらず同じ鍵になる

ファイルを開かず、パスを扱わない。渡された読み手から読み、渡された書き手に書く。
局面の SFEN は [`oxshogi`](https://crates.io/crates/oxshogi) で読む。

## ライセンス

MIT。元にしたプロジェクトと著作権の表示は、パッケージの `LICENSE` と `NOTICE.md` にある。
やねうら王（GPL-3.0）のコードは含まない。形式は、やねうら王の公開の文書とソースを読んで書いた（出典は `NOTICE.md`）。
