# oxshogi の構成

新しい型やモジュールを足す人が、置き場と、そこから使ってよいものを決めるための文書。

- crate は4つに分ける。`oxshogi`・`oxshogi-usi`・`oxshogi-book`・`oxshogi-wasm` がある
- `oxshogi` の根のモジュールは、tsshogi 2.3.4 のモジュールを1つずつ写す。名前も tsshogi のファイル名と同じにする。違うのは Rust の予約語に当たる `move` だけで、`moves` にする
- 根のモジュールは7つの層に並び、下の層だけを `use` する
- converter から取り込んだ読み書きは、形式の段で根の新しい型の上に移し終え、消した（下の「取り込んだ読み書きを消したこと」）

## crate

USI のメッセージと手順・定跡・WASM のパッケージは、それぞれ別の crate にする（要件 20、`docs/decisions.md` の判断ログ）。

| crate | 状態 | 持つもの |
| --- | --- | --- |
| `oxshogi` | ある | 棋譜・ルール・USI の表記 |
| `oxshogi-usi` | ある | USI のメッセージと手順 |
| `oxshogi-book` | ある | 定跡 |
| `oxshogi-wasm` | ある | `oxshogi` の JS へのラッパー。`scripts/build-wasm.sh` が WASM のパッケージを `crates/oxshogi-wasm/pkg/` に作る。公開しない（#21 で決める） |
| `oxshogi-fuzz` | ある（`fuzz/`。workspace の外） | panic しないことの遅い段の、cargo-fuzz の対象。nightly で流す。公開しない |
| `repo-check` | ある（`tools/`） | リポジトリの文書とコメントの検査と、対応表の検査の関数と、そのテスト |

依存の向き:

```text
oxshogi-usi  ──┐
oxshogi-book ──┼──> oxshogi
oxshogi-wasm ──┘
```

- `oxshogi` は workspace のほかの crate に依存しない
- `repo-check` はライブラリではなく、どの crate にも依存せず、どの crate からも依存されない。公開しない
- `oxshogi-fuzz` は workspace の外にあり、`oxshogi` だけに依存する。どの crate からも依存されない。公開しない。`oxshogi` のテストのファイル（`tests/support/entries.rs`）を `#[path]` で読む
- `oxshogi-usi` と `oxshogi-book` は互いに依存しない。定跡が持つ USI の指し手と SFEN は、`oxshogi` の表記を使う
- `oxshogi-book` は workspace の crate では `oxshogi` だけに依存し、workspace の外の crate には依存しない（テストの proptest と shogi_core を除く）。ファイル・パス・圧縮の crate を依存に入れない
- `oxshogi-usi` は workspace の crate では `oxshogi` だけに依存し、workspace の外の crate には依存しない（テストの proptest と proptest-state-machine を除く）。プロセス・標準入出力・時計・非同期の実行環境の crate を依存に入れない
- `oxshogi-wasm` は workspace の crate では `oxshogi` だけに依存し、機能 `tsify` を有効にする。USI のメッセージと手順、定跡は WASM に載せない（要件 20）。CI の WASM の job が依存の木を検査する
- `oxshogi-wasm` のモジュール: 版のクラス（`record`）、カーソルのクラス（`cursor`）、`oxshogi` の型をそのまま書き出さない JS の値（`values`）、棋譜を読む関数（`import`）と書く関数（`export`）、SFEN の局面から引くルールの関数（`position`）、指し手と読み筋の表記（`notation`）、読み手のエラーを JS の `Error` にするもの（`error`）。JS の値の形は `oxshogi` の公開の型の serde の derive が決める（機能 `tsify`）。Node のテストは `crates/oxshogi-wasm/js/` にある
- いまの `oxshogi` は、workspace の外の crate に4つ依存する。機能 `tsify` を有効にすると2つ（tsify、wasm-bindgen）足す。一覧は `crates/oxshogi/Cargo.toml` にある

crate を足したら、この節と `cargo metadata --no-deps` の結果を突き合わせる。

## oxshogi の層

根のモジュールは、下から次の7つの層に並ぶ。**モジュールは、自分より下の層と、同じ層の中で先に並ぶものだけを `use` する。** 並びは tsshogi の import の向きと同じにした。

1. 基礎: `errors`、`helpers`（`helpers::time` は公開、`helpers::string` は crate の中だけ。書き手の改行 `ReturnCode` だけは公開し、根から使えるようにする）
2. 部品: `color` → `piece` → `direction` → `square` → `moves`・`hand`・`board`
   - `moves`・`hand`・`board` は互いに `use` しない
3. 局面: `position`。合法手・王手・詰み・持将棋の点数・入玉宣言・トライルール・規則に反した局面の検査もここに置く。手合割の初期局面もここ。中のモジュール（非公開。名前は `position` から公開する）に、持将棋の点数・入玉宣言・トライルールを `position::jishogi`、局面の編集を `position::editing`、規則に反した所の一覧を `position::violation` に置く
4. 表記: `text`。指し手の「同」・相対表記・成・不成、読み筋（PV）の読み書き
5. 棋譜: `record`。分岐を持つ木と木の上の位置、今の手（カーソル）、編集、千日手と終局の判定、見出し、棋譜の USI と USEN。千日手の回数は今の手と一緒に動くので、カーソルの中のモジュール（非公開）に、千日手を `record::cursor::repetition`、終局の判定を `record::cursor::game_outcome` に置く
6. 形式: `kakinoki`（KIF・KI2・BOD）、`csa`、`jkf`
   - 形式の層の中で `use` してよいのは、`jkf` から `kakinoki` と `csa` の名前の表（終局の語、見出しのキー）だけ。ほかの形式のモジュールは、互いに `use` しない
7. 判定: `detect`。文字列やバイト列から、形式と文字コードを判定して読む。書いた文字列を文字コードのバイト列にする関数も、文字コードの表と同じここに置く

表記が棋譜より下にあるのは、棋譜の各手の表示の文字列（tsshogi の `Node.displayText`）を表記の関数で作るため。ノードは文字列を持たず、引くたびに作る（[decisions.md](decisions.md) の「表記を置いたこと」）。

## tsshogi のモジュールの置き場

tsshogi の 15 のモジュールと helpers の2つは、全て `oxshogi` の根に置く。公開の名前1つずつの対応と進み具合は [parity.md](parity.md) の表で持つ。

| tsshogi | oxshogi の置き場 | 層 |
| --- | --- | --- |
| `errors` | `errors` | 基礎 |
| `helpers/time` | `helpers::time` | 基礎 |
| `helpers/string` | `helpers::string`（`ReturnCode` のほか非公開） | 基礎 |
| `color` | `color` | 部品 |
| `piece` | `piece` | 部品 |
| `direction` | `direction` | 部品 |
| `square` | `square` | 部品 |
| `move` | `moves` | 部品 |
| `hand` | `hand` | 部品 |
| `board` | `board` | 部品 |
| `position` | `position` | 局面 |
| `text` | `text` | 表記 |
| `record` | `record` | 棋譜 |
| `kakinoki` | `kakinoki` | 形式 |
| `csa` | `csa` | 形式 |
| `jkf` | `jkf` | 形式 |
| `detect` | `detect` | 判定 |

公開の名前は、tsshogi の `index` と同じく crate の根からも引けるようにする（`pub use`）。

## 新しい型の置き場の決め方

1. tsshogi に同じ働きのものがあれば、tsshogi と同じモジュールに置く。USI の指し手の読み書きは `moves`、局面の SFEN は `position`、棋譜の USI は `record` で、どれも1か所だけに置く（要件 12）
2. tsshogi に無く、棋譜・ルール・表記に属するものは、それが使う型のうち一番上の層に置く。文字コードの判定（要件 1）は `detect` に置く
3. 同じ層の2つ以上のモジュールが使い、どれか1つのものとは言えない型は、使う側より下の層に置く。`oxshogi` のほかの型を使わないものは基礎の層に置く。エラーと、読み飛ばした行の報告（要件 3）のような読みの結果に付く型は `errors`、文字列と時間の道具は `helpers` に置く
4. エンジンとのメッセージと手順は `oxshogi-usi`、定跡は `oxshogi-book` に置く
5. どの層にも置けないなら、この文書に層を足す Issue を立てる

どの層でも、ファイル・ネットワーク・プロセスに触らない（要件 19）。入力から届く経路で panic しない（要件 17）。

## 拡張の入口

置き場だけを書く。実装する型・関数の形・足すテストの詳細は、各段の Issue で決まってから、ここに書き足す。

### 棋譜の形式

`oxshogi` の形式の層に、形式ごとのモジュールを1つ足す。読みは文字列から `record` の木を作り、読み飛ばした行を返す（要件 3）。書きは木から文字列を作る。形式の判定は `detect` に足す。型は #7・#8・#9・#11 で決まる。

- 行で読む形式（KIF・KI2、#9 の CSA、#10 の USI）の読み手は、`record::ImportedRecord`（木と、読み飛ばした行の並び）を返す。読み飛ばした行は `errors::SkippedLine`（行番号と行の文字列）。どちらも形式のモジュールの間で共有するので、形式の層より下に置く（置き場の決め方の 3）
- 読めなかったときは、形式のモジュールに置いた理由の型を返す（`kakinoki::InvalidKakinokiError` は行番号と、tsshogi と同じエラーの型）
- JKF は行で読まないので、`Record` を返す
- 形式を判定して読むのは `detect` の `import_record`（文字列）と `import_record_bytes`（バイト列）。`detect_record_format` の結果で形式の読み手へ振り分け、JKF の `Record` は読み飛ばした行を空にした `ImportedRecord` に入れて、判定した形式と一緒に返す。バイト列は `decode_record_bytes` で文字列にしてから読む。文字コードの候補と試す順、名乗りの読み方は `detect` だけが持つ
- 判定した形式は、どれも読み手を持つ。USEN の読み手 `record::import_usen` は、欄の番号と手数の所の今の手（`RecordCursor`）も返し、`import_record` は棋譜だけを使う（USEN の文字列は棋譜で、欄の番号と手数は文字列の外から渡すので）

### 定跡の形式

`oxshogi-book` に置く。渡された `BufRead` / `Read` / `Seek` から読み、`Write` へ書く。ファイルを開くこと、パス、圧縮、ファイルの大きさの上限は呼び出し側に残す（要件 14・19）。

- 定跡の値は `book`（`Book`・`BookEntry`・`BookMove`）。形式によらない
- 局面の鍵は `key`（`BookKey`）。盤・手番・持ち駒の3つの欄で、`oxshogi` の SFEN の読み手（`Position::from_sfen`）で読んで `Position::sfen()` で書き直す。SFEN の読み手を別に持たない
- やねうら王のテキスト定跡は `yaneuraou_db`。全部を展開する読み手（`read_yaneuraou_db`）と、局面の順に並んだファイルを丸読みせずに引く読み手（`SortedYaneuraouDb`）と、書き手（`write_yaneuraou_db`）。行の読み方と指し手の行の読み方は、2つの読み手で同じ関数を使う。展開の見積もりと1行の長さの上限は `DbLimits`
- やねうら王のバイナリ定跡は `yaneuraou_ybb`。開くときに頭の 32 バイトだけを読み、引くたびに索引を二分探索する読み手（`YaneuraouYbb`）と、書き手（`write_yaneuraou_ybb`）。局面の詰め方は `Position` から作り、SFEN の文字列を読まない
- 形式によらず引く trait は `reader`（`BookReader`）。`Book`・`SortedYaneuraouDb`・`YaneuraouYbb` が実装する
- 候補手の先を辿るのは `walk`。`BookReader` だけを使い、局面は `oxshogi` の `Position` で進める（合法かを見る）
- エラーは `error`（`BookError` と、形式ごとの理由の型）
### USI のメッセージと手順

`oxshogi-usi` に置く。指し手と局面の文字列は `oxshogi` の `moves`・`position`・`record` の読み手を使い、別に読み手を持たない。

- GUI からの命令は `gui`（`GuiCommand`）、エンジンからの返事は `engine`（`EngineCommand`）、`option` の行の定義は `option`（`OptionDefinition`）。読むのは `FromStr`、書くのは `Display` で、エラーは `InvalidUsiMessageError`（#25）
- `position` の局面（`UsiPosition`）は `oxshogi` の `import_usi` で読む。`info` の読み筋は USI の文字列の並びで持ち、`oxshogi` の `parse_usi_pv` で局面の上の指し手にする
- エンジン1本との手順は `machine`（`UsiMachine`）。受けた行と手順のリクエストを受け、してほしいこと（`Effect`）を出た順に溜める。時計・プロセス・標準入出力を持たず、それらは持ち主（obs-shogi）が持つ。状態と入力の表は `docs/state-transitions/usi-machine.md`（#26）
- OS の違いのうち、この crate が受け持つものと呼び出し側に残すものは、crate の文書（`lib.rs`）にある

## 取り込んだ読み書きを消したこと

converter（shogi-kifu-converter-obsshogi の v0.6.1）から取り込んだ読み書きは、`crates/oxshogi/src/legacy/` に置き、形式の段（#7・#8・#9・#11・#12）で根の `jkf`・`kakinoki`・`csa`・`detect` へ移した。移し終えたので #120 で消した。消す前の木は `644b2e4` にあり、`git show 644b2e4:crates/oxshogi/src/legacy/<パス>` で読める。`docs/spec/` と `docs/legacy/` が引く `src/…` のパスは、この木のファイルを指す。

- legacy のテスト 222 本は、見ている振る舞いごとに、新しいテストが見ているか、移したか、移さなかった理由を `docs/decisions.md` の「取り込んだ読み書きを消したこと」に書いた
- JKF から shogi_core の局面を作る働き（`legacy::shogi_core`）は、tsshogi に無く利用者もいないので、移さずに消した

## docs と scripts

| 場所 | 持つもの |
| --- | --- |
| `docs/requirements.md` | ライブラリの要件 |
| `docs/decisions.md` | 設計の判断と判断ログ |
| `docs/architecture.md` | この文書 |
| `docs/glossary.md` | 用語と名前の決め方 |
| `docs/parity.md` | tsshogi の公開の名前ごとの Rust の名前・受け持つ Issue・状態 |
| `docs/spec/` | 形式・表記・手合割の仕様 |
| `docs/legacy/` | converter の時点の要件・判断・ずれ |
| `scripts/verify.sh` | 検証のコマンドの正本 |
| `scripts/test-count-floor` | 通るテストの数の床 |
| `tools/repo-check/` | 用語集の使わない語を、文書とコメントで止める検査。対応表と、tsshogi の公開の名前の一覧・関数ごとの正解の呼び出しの名前との突き合わせ |
| `tools/tsshogi/` | 差分テストと対応表のために、tsshogi を固定した版で動かす Node のスクリプトと lock。公開しない |
| `tools/tsshogi/calls/` | 関数ごとの正解を書く `write-call-golden.mjs` の部品。tsshogi のモジュールごとの呼び出しの表 `<モジュール>.mjs`（record の今の手の操作の列は `record-cursor.mjs`、編集の操作の列は `record-edit.mjs`、position の持将棋は `jishogi.mjs`、局面の編集は `position-edit.mjs`、棋譜の USI は `record-usi.mjs`、text の読み筋は `pv.mjs`）と、入力の組 `inputs.mjs`、書き手の入力の棋譜 `export-records.mjs`、種を固定した乱数の入力 `random.mjs`、値の書き方 `encode.mjs` |
| `tools/tsshogi/public-names.tsv` | tsshogi の型定義から抜いた公開の名前の一覧。対応表と突き合わせる |
| `scripts/write-tsshogi-golden.sh` | 差分テストの正解と、公開の名前の一覧を作り直すコマンド |
| `crates/oxshogi/data/tsshogi/` | 差分テストの正解。`crates/oxshogi/data/tests/` の題材1つに1ファイル |
| `crates/oxshogi/data/tsshogi-calls/` | 関数ごとの差分テストの正解。tsshogi のモジュール1つに1ファイルで、関数と中身を入力の組ごとに呼んだ結果 |
| `crates/oxshogi/data/tsshogi-edits.json` | 種を固定した乱数で作った編集と今の手の操作の列を tsshogi に流した、操作ごとの観測。`tools/tsshogi/write-edit-golden.mjs` が書き、`tests/tsshogi_calls/edits.rs` が比べる |
| `crates/oxshogi/tests/tsshogi_diff.rs` | 棋譜の正解と Rust の結果を比べる差分テスト。Node を使わない |
| `crates/oxshogi/tests/tsshogi_calls/` | 関数ごとの正解と Rust の結果を比べる差分テスト。違いがあれば落ちる。Node を使わない。正解の `<モジュール>.json` 1つに、同じ名前のファイル1つ（`move` は `moves.rs`）。位置の正解は `paths.rs`、乱数の編集の列の正解は `edits.rs`。値の読み書きは `codec.rs` |
| `crates/oxshogi/tests/properties.rs` | 性質のテスト。乱数で作った局面と棋譜の木で、正解の値の要らない性質（往復、指す・戻す、合法手と判定）を見る。種は固定。Node を使わない |
| `crates/oxshogi/tests/no_panic.rs` | panic しないことの速い段。題材を乱数で崩した文字列を、文字列を受ける入口の全部に流す |
| `crates/oxshogi/tests/support/` | 性質のテストの設定（`config.rs`）と、入口ごとの流し方（`entries.rs`）。`entries.rs` は `fuzz/` の対象も読む |
| `fuzz/` | panic しないことの遅い段の、cargo-fuzz の対象と libFuzzer の辞書。`scripts/verify.sh` は整形とコンパイルだけを見る |
| `scripts/fuzz.sh` | 遅い段を、1つの対象について決めた秒数だけ流すコマンド。毎日の job（`.github/workflows/fuzz.yml`）も呼ぶ |

## この文書を直すとき

crate・層・モジュールの置き場・依存の向きを変える PR は、同じ PR でこの文書を直す（`REVIEW.md`）。
