# 著作権の表示

oxshogi は MIT ライセンスで公開している（[LICENSE](LICENSE)）。
下の作品を含むか、下の作品を元にしている。どれも MIT ライセンスで、許諾の文は [LICENSE](LICENSE) と同じ。著作権の表示は、各プロジェクトの LICENSE のとおりにここに残す。

oxshogi は独立したプロジェクトで、下のどのプロジェクトの公式の版でもなく、そのプロジェクトや作者と提携しておらず、承認も受けていない。

## shogi-kifu-converter

- リポジトリ: https://github.com/sugyan/shogi-kifu-converter
- 著作権の表示: Copyright (c) 2022 Yoshihiro Sugi
- 使い方: fork の [shogi-kifu-converter-obsshogi](https://github.com/Rioh1118/shogi-kifu-converter-obsshogi) の v0.6.1 を、履歴ごと取り込んだ。テストのデータ（`crates/oxshogi/data/tests/`）は今も使う。取り込んだソースコードとテストは、tsshogi を元にした読み手と書き手に替えて消した（`docs/architecture.md` の「取り込んだ読み書きを消したこと」）。消す前の版は git の履歴にある

## json-kifu-format

- リポジトリ: https://github.com/na2hiro/json-kifu-format
- 著作権の表示: Copyright (c) 2014 na2hiro (https://github.com/na2hiro)
- 使い方: JSON スキーマ `crates/oxshogi/data/specification/json-kifu-format.schema.json` を写した。`jkf` のモジュールはこの形式に従う

## tsshogi

- リポジトリ: https://github.com/sunfish-shogi/tsshogi
- 著作権の表示: Copyright (c) 2023 Kubo, Ryosuke
- 使い方: oxshogi は、同じ入力に tsshogi と同じ結果を返すことを目指す。tsshogi から移したコードは tsshogi を元にしたもので、差分テストは tsshogi を正解として動かす

## obs-shogi

- リポジトリ: https://github.com/Rioh1118/obs-shogi
- 著作権の表示: Copyright (c) 2026 Rioh1118
- 使い方: 棋譜のバイト列を文字列にする決め方（候補の文字コードと試す順、BOM とエスケープの名乗りの読み方、誤りの出ない最初の候補を採ること）とそのテストを、`src-tauri/crates/kifu-text/src/lib.rs`（版 `0be56281`）から `crates/oxshogi/src/detect/encoding.rs` へ移した
- 使い方: トライルールの決め方（玉が相手の玉の初期位置へ着いた手で決め、玉が既にあるだけでは決めないこと）を、`src/entities/game/lib/gameOutcome.ts`（版 `c7733633`）の `reachedTrySquare` とそのテストから `crates/oxshogi/src/position/jishogi.rs` へ移した
- 使い方: 局面が規則に反している所の決め方（盤が空・二歩・行き所のない駒・王手の放置の4つと並び、玉の枚数を挙げないこと、王手の放置は両方に玉が1枚ずつあるときだけ見ること）とそのテストを、`src/entities/position/lib/inspectPosition.ts`（版 `c7733633`）から `crates/oxshogi/src/position/violation.rs` へ移した
- 使い方: `option` の行の読み方（名前の空白、型の欄の `type` の探し方、`string` / `filename` の既定値を行末まで取ること、`<empty>`、理由の分け方）とそのテストを、`src-tauri/src/engine/option_line.rs`（版 `62c800cd`）から `crates/oxshogi-usi/src/option.rs` へ移した。`checkmate` の行の読み方とそのテストを、`src-tauri/src/engine/usi_machine.rs`（版 `62c800cd`）の `MateAnswer` から `crates/oxshogi-usi/src/engine.rs` へ移した。エンジンの `usi` の応答の見本 `src-tauri/tests/fixtures/usi/` の3つ（同じ版）を `crates/oxshogi-usi/data/engines/` へ写した
- 使い方: エンジン1本との USI の状態機械（状態・入力・してほしいこと・答えの宛先のチケット・閉じた理由）とそのテスト（34 本）を、`src-tauri/src/engine/usi_machine.rs` から `crates/oxshogi-usi/src/machine.rs` と `crates/oxshogi-usi/src/machine/tests.rs` へ、`option` の宣言の集め方とその上限・テスト（5 本）を `src-tauri/src/engine/usi_machine/declared.rs` から `crates/oxshogi-usi/src/machine/declared.rs` へ移した（どれも版 `62c800cd`）。状態と入力の表を `docs/state-transitions/engine.md` の節「1本のプロセスの USI の状態」（同じ版）から `docs/state-transitions/usi-machine.md` へ写した
- 使い方: 定跡の値・局面の鍵・やねうら王のテキスト定跡の読み手とそのテストを、`src-tauri/src/book/`（版 `8645ca30`）の `types.rs`・`sfen/key.rs`・`yaneuraou_db/`・`error.rs` から `crates/oxshogi-book/src/` へ移した。読み手の行の判定の表を `docs/state-transitions/yaneuraou-db-parse.md`（同じ版）から同じ名前で写した。obs-shogi のこの部分は、やねうら王（https://github.com/yaneurao/YaneuraOu 、GPL-3.0）の公開の文書とソースを読んで、読み方を突き合わせて書いたもので、やねうら王のコードは写していない。突き合わせた所は、やねうら王 Wiki の「定跡の作成」と、`source/book/book.h`・`book.cpp`・`source/misc.cpp`（`v9.40` 時点）。oxshogi-book の書き手と、並んだファイルを丸読みせずに引く読み手は、同じ Wiki の頁と、移した読み手と表から書いた。どのファイルの冒頭にも同じ出典の記録がある
- 使い方: やねうら王のバイナリ定跡（`.ybb`）の読み手と局面の詰め方、そのテスト（6 本）を、`src-tauri/src/book/yaneuraou_ybb.rs`（版 `8645ca30`）から `crates/oxshogi-book/src/yaneuraou_ybb/` へ移した。obs-shogi のこのファイルは、やねうら王の公開ソース（https://github.com/yaneurao/YaneuraOu 、GPL-3.0）を読んで書いたもので、コードは写していない。読んだのは `source/book/book.cpp` の YbbMagic・read_ybb_header・read_ybb_index_entry・read_ybb_moves・find_ybb_bookmoves_on_the_fly、`source/extra/sfen_packer.cpp` の `SfenPacker::pack`、`source/types.h` の `Square`・`PieceType`・`Move16`。oxshogi-book の `.ybb` の書き手は、この形と移した読み手から書いた。同じ出典の記録が `crates/oxshogi-book/src/yaneuraou_ybb.rs` の冒頭にある
- 使い方: 候補手の先を定跡が続く限り辿る決め方（定跡に書かれた順の先頭を辿る、上限 64 手、止まった理由の3つ）とそのテスト（7 本）を、`src-tauri/src/book/walk.rs`（版 `8645ca30`）から `crates/oxshogi-book/src/walk.rs` へ、形式によらず引く読み手の約束を `src-tauri/src/book/reader.rs`（同じ版）から `crates/oxshogi-book/src/reader.rs` へ移した

## shogi_core

- リポジトリ: https://github.com/rust-shogi-crates/shogi_core
- 著作権の表示: Copyright (c) 2022 Rust shogi crates
- 使い方: テスト（`crates/oxshogi/tests/legal_moves.rs`）が、合法手を突き合わせるのに依存する

## shogi_legality_lite

- リポジトリ: https://github.com/rust-shogi-crates/shogi_legality_lite
- 著作権の表示: Copyright (c) 2022 Rust shogi crates
- 使い方: テスト（`crates/oxshogi/tests/legal_moves.rs`）が、合法手を突き合わせるのに依存する

ほかの依存は、それぞれのパッケージに記されたライセンスのもとで、ライブラリとして使う。
