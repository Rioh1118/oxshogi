# 著作権の表示

oxshogi は MIT ライセンスで公開している（[LICENSE](LICENSE)）。
oxshogi は、下のプロジェクトのコードやデータを含むか、それを元にしている。Apery と BookConv の節を除き、下のプロジェクトは MIT ライセンスで公開されている。
MIT のものの許諾の文は、どれも [LICENSE](LICENSE) と同じ。著作権の表示は、各プロジェクトの LICENSE の文をそのまま写した。
Apery の節は、リポジトリにだけ置くテストの資料で、許諾の文はその節にある。
配る物（crate のパッケージ）にコードが入っている tsshogi の表示は、[LICENSE](LICENSE) にも並べる。

oxshogi は独立したプロジェクトで、下のどのプロジェクトの公式の版でもない。そのプロジェクトや作者と提携しておらず、承認も受けていない。

## tsshogi

- リポジトリ: https://github.com/sunfish-shogi/tsshogi
- ライセンス: MIT
- 著作権の表示: Copyright (c) 2023 Kubo, Ryosuke
- 使ったところ: `oxshogi` の次の部分は、tsshogi 2.3.4 のソースコードを元に Rust で書いた。モジュールの分け方と公開する名前も、tsshogi を元にした
  - 局面と、盤・駒・指し手などの部品
  - 分岐を持つ棋譜の木
  - 指し手の表記
  - ルール
  - KIF・KI2・BOD・CSA・JKF・SFEN・USI・USEN の読み書きと、形式の判定
- 使ったところ: `crates/oxshogi/data/expected/` にあるテストの期待値は、tsshogi 2.3.4 が書き出した出力を元にし、oxshogi の結果で書き直したもの

## shogi-kifu-converter

- リポジトリ: https://github.com/sugyan/shogi-kifu-converter
- ライセンス: MIT
- 著作権の表示: Copyright (c) 2022 Yoshihiro Sugi
- 使ったところ: oxshogi の git の履歴は、fork の [shogi-kifu-converter-obsshogi](https://github.com/Rioh1118/shogi-kifu-converter-obsshogi) の v0.6.1 から始まる
- 使ったところ: テストの棋譜（`crates/oxshogi/data/tests/`）を、今も使っている。棋譜ごとの出所は [docs/test-data-sources.md](https://github.com/Rioh1118/oxshogi/blob/main/docs/test-data-sources.md) にある
- 取り込んだソースコードは、今の版には残っていない

## json-kifu-format

- リポジトリ: https://github.com/na2hiro/json-kifu-format
- ライセンス: MIT
- 著作権の表示: Copyright (c) 2014 na2hiro (https://github.com/na2hiro)
- 使ったところ: JSON スキーマを `crates/oxshogi/data/specification/json-kifu-format.schema.json` へ写した。`oxshogi` の `jkf` モジュールの型は、この形式に従う

## obs-shogi

- リポジトリ: https://github.com/Rioh1118/obs-shogi
- ライセンス: MIT
- 著作権の表示: Copyright (c) 2026 Rioh1118
- 使ったところ: 次のコードとテストを、obs-shogi から移した
  - 棋譜のバイト列を文字列にする決め方: 候補の文字コードと試す順、BOM とエスケープの名乗りの読み方、誤りの出ない最初の候補を採ること
    - 元: `src-tauri/crates/kifu-text/src/lib.rs`（版 `0be56281`）
    - 移した先: `crates/oxshogi/src/detect/encoding.rs`
  - トライルールの決め方: 玉が相手の玉の初期位置へ着いた手で決め、玉が既にあるだけでは決めないこと
    - 元: `src/entities/game/lib/gameOutcome.ts` の `reachedTrySquare`（版 `c7733633`）
    - 移した先: `crates/oxshogi/src/position/jishogi.rs`
  - 局面が規則に反している所の決め方: 盤が空・二歩・行き所のない駒・王手の放置の4つと、その並び。玉の枚数は挙げない。王手の放置は、両方に玉が1枚ずつあるときだけ見る
    - 元: `src/entities/position/lib/inspectPosition.ts`（版 `c7733633`）
    - 移した先: `crates/oxshogi/src/position/violation.rs`
  - `option` の行の読み方: 名前の空白、型の欄の `type` の探し方、`string` / `filename` の既定値を行末まで取ること、`<empty>`、理由の分け方
    - 元: `src-tauri/src/engine/option_line.rs`（版 `62c800cd`）
    - 移した先: `crates/oxshogi-usi/src/option.rs`
  - `checkmate` の行の読み方
    - 元: `src-tauri/src/engine/usi_machine.rs` の `MateAnswer`（版 `62c800cd`）
    - 移した先: `crates/oxshogi-usi/src/engine.rs`
  - エンジン1本との USI の状態機械（状態・入力・してほしいこと・答えの宛先のチケット・閉じた理由）と、そのテスト
    - 元: `src-tauri/src/engine/usi_machine.rs`（版 `62c800cd`）
    - 移した先: `crates/oxshogi-usi/src/machine.rs` と `crates/oxshogi-usi/src/machine/tests.rs`
  - `option` の宣言の集め方と、その上限
    - 元: `src-tauri/src/engine/usi_machine/declared.rs`（版 `62c800cd`）
    - 移した先: `crates/oxshogi-usi/src/machine/declared.rs`
  - 定跡の値・局面の鍵・やねうら王のテキスト定跡の読み手と、そのテスト
    - 元: `src-tauri/src/book/` の `types.rs`・`sfen/key.rs`・`yaneuraou_db/`・`error.rs`（版 `8645ca30`）
    - 移した先: `crates/oxshogi-book/src/`
  - やねうら王のバイナリ定跡（`.ybb`）の読み手と局面の詰め方と、そのテスト
    - 元: `src-tauri/src/book/yaneuraou_ybb.rs`（版 `8645ca30`）
    - 移した先: `crates/oxshogi-book/src/yaneuraou_ybb/`
  - 候補手の先を定跡が続く限り辿る決め方（定跡に書かれた順の先頭を辿る、上限 64 手、止まった理由の3つ）と、そのテスト
    - 元: `src-tauri/src/book/walk.rs`（版 `8645ca30`）
    - 移した先: `crates/oxshogi-book/src/walk.rs`
  - 形式によらず引く読み手の約束
    - 元: `src-tauri/src/book/reader.rs`（版 `8645ca30`）
    - 移した先: `crates/oxshogi-book/src/reader.rs`
- 使ったところ: 次の資料を、obs-shogi から写した
  - エンジンの `usi` への応答の見本3つ
    - 元: `src-tauri/tests/fixtures/usi/`（版 `62c800cd`）
    - 写した先: `crates/oxshogi-usi/data/engines/`
  - 状態と入力の表
    - 元: `docs/state-transitions/engine.md` の節「1本のプロセスの USI の状態」（版 `62c800cd`）
    - 写した先: `docs/state-transitions/usi-machine.md`
  - やねうら王のテキスト定跡の読み手の、行の判定の表
    - 元: `docs/state-transitions/yaneuraou-db-parse.md`（版 `8645ca30`）
    - 写した先: `docs/state-transitions/yaneuraou-db-parse.md`
- やねうら王について: 定跡の部分は、obs-shogi が、やねうら王（https://github.com/yaneurao/YaneuraOu 、GPL-3.0）の公開の文書とソースを読み、読み方を突き合わせて書いたもの。やねうら王のコードは写していない
  - テキスト定跡で突き合わせた所: やねうら王 Wiki の「定跡の作成」と、`source/book/book.h`・`book.cpp`・`source/misc.cpp`（`v9.40` 時点）。oxshogi-book の書き手と、並んだファイルを丸読みせずに引く読み手は、同じ Wiki の頁と、移した読み手と表から書いた
  - `.ybb` で読んだ所: `source/book/book.cpp` の YbbMagic・read_ybb_header・read_ybb_index_entry・read_ybb_moves・find_ybb_bookmoves_on_the_fly、`source/extra/sfen_packer.cpp` の `SfenPacker::pack`、`source/types.h` の `Square`・`PieceType`・`Move16`。oxshogi-book の `.ybb` の書き手は、この形と移した読み手から書いた
  - 同じ出典の記録が、テキスト定跡の部分はどのファイルの冒頭にも、`.ybb` は `crates/oxshogi-book/src/yaneuraou_ybb.rs` の冒頭にある

## ShogiHome

- リポジトリ: https://github.com/sunfish-shogi/shogihome
- ライセンス: MIT
- 著作権の表示: Copyright (c) 2022 Kubo Ryosuke
- 使ったところ: `oxshogi-book` の Apery の局面の鍵のテスト（`crates/oxshogi-book/src/apery_bin/tests.rs`）が、ShogiHome のテスト
  `src/tests/background/book/apery_zobrist.spec.ts`（版 `0265a81b`）にある局面と鍵の組 6 つを、期待値として写した。コードは写していない
- 使ったところ: ShogiHome のテストの資料 `src/tests/testdata/book/shogigui01.sbk`・`shogigui02.sbk`（版 `0265a81b`）を、
  `crates/oxshogi-book/tests/data/` へ手を加えずに写した。リポジトリにだけ置き、配る物（crate のパッケージ）には含まない
- 使ったところ: `oxshogi-book` の ShogiGUI の定跡（`.sbk`）の指し手の駒の番号は、ShogiHome の
  `src/background/book/sbk_move.ts`（版 `0265a81b`）を読んで書いた。コードは写していない

## Apery

- リポジトリ: https://github.com/HiraokaTakuya/apery
- ライセンス: ソースは GPL-3.0。配布物の `bin/` のデータ（評価関数・定跡）は、作者が自由な利用・改変・再配布を認めている
  （許諾の文は `crates/oxshogi-book/tests/data/README.md`）
- 著作権の表示: Copyright (C) 2011-2018 Hiraoka Takuya
- 使ったところ: 配布物の定跡 `book.bin`（リリース `WCSC28`）を、テストの資料 `crates/oxshogi-book/tests/data/apery-wcsc28-book.bin`
  として手を加えずに置いた。リポジトリにだけ置き、配る物（crate のパッケージ）には含まない
- 定跡の形式について: `oxshogi-book` の Apery の定跡の読み手は、Apery の公開ソース（版 `d14471fc`）を読んで書いたもの。Apery の
  コードは写していない
  - 読んだ所: `src/book.hpp` の `BookEntry`、`src/book.cpp` の `Book::init`・`Book::bookKey`・`Book::binary_search`・
    `Book::probe`・`makeBook`、`src/mt64bit.hpp` の `MT64bit`、`src/square.hpp` の `Square`、`src/piece.hpp` の `Piece`・
    `HandPiece`、`src/move.hpp` の `Move`
  - 局面の鍵の乱数表は、Apery のソースに値として書かれていない（`std::mt19937_64` を既定の種で回して作る）。oxshogi-book は、
    C++ の規格の乱数の算法から同じ表を作る
  - 同じ出典の記録が `crates/oxshogi-book/src/apery_bin.rs` の冒頭にある

## BookConv

- リポジトリ: https://github.com/ai5/BookConv
- ライセンス: `BookConv/Book/book.proto` に、作者が CC0-1.0 を表示している。ほかのファイルにはライセンスの表示が無い
- 使ったところ: `oxshogi-book` の ShogiGUI の定跡（`.sbk`）の読み手と書き手は、`book.proto`（版 `2c50aa62`）のメッセージと欄の
  番号、指し手の 32 ビットの説明を読んで書いた。ほかのファイル（C# のソース）は読んでいない
  - 同じ出典の記録が `crates/oxshogi-book/src/shogigui_sbk.rs` の冒頭にある

## shogi_core

- リポジトリ: https://github.com/rust-shogi-crates/shogi_core
- ライセンス: MIT
- 著作権の表示: Copyright (c) 2022 Rust shogi crates
- 使ったところ: テストが依存する。`crates/oxshogi/tests/legal_moves.rs` は合法手を、`oxshogi-book` の局面の鍵のテストは局面の SFEN を突き合わせる。配る物には含まない

## shogi_legality_lite

- リポジトリ: https://github.com/rust-shogi-crates/shogi_legality_lite
- ライセンス: MIT
- 著作権の表示: Copyright (c) 2022 Rust shogi crates
- 使ったところ: テスト（`crates/oxshogi/tests/legal_moves.rs`）が、合法手を突き合わせるために依存する。配る物には含まない

## ほかの依存

ほかの依存は、ライブラリとして使っている。それぞれ、そのパッケージに記されたライセンスに従う。
