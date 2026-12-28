# oxshogi の構成

crate とモジュールの構成、依存の向き、新しい型やモジュールの置き場をまとめた文書である。型やモジュールを追加するときに、置き場と、使ってよいモジュールを決めるために使う。

- ライブラリの crate は、`oxshogi`、`oxshogi-usi`、`oxshogi-book`、`oxshogi-wasm` の4つ
- `oxshogi` のルートには、役割ごとにモジュールを1つ置く（「モジュールの一覧」）
- `oxshogi` のモジュールは7つの層に分かれ、下の層だけを `use` する（「oxshogi の層」）

## crate

USI のメッセージと手順、定跡、WASM のパッケージは、それぞれ別の crate にしている（要件 20、`docs/decisions.md` の判断ログ）。

| crate | 内容 | 公開先 |
| --- | --- | --- |
| `oxshogi` | 棋譜、ルール、USI の表記 | crates.io |
| `oxshogi-usi` | USI のメッセージと手順 | crates.io |
| `oxshogi-book` | 定跡 | crates.io |
| `oxshogi-wasm` | `oxshogi` の JS 向けのラッパー | npm のパッケージ `oxshogi` として公開する。crate は公開しない |
| `oxshogi-fuzz` | cargo-fuzz で panic を検出するテスト。`fuzz/` にあり、nightly で実行する | 公開しない |
| `repo-check` | リポジトリの文書とコメントの検査。`tools/` にある | 公開しない |

依存の向き:

```text
oxshogi-usi  ──┐
oxshogi-book ──┼──> oxshogi
oxshogi-wasm ──┘
```

crate ごとの依存の規則:

- `oxshogi`: workspace のほかの crate に依存しない。外部の crate には4つ依存し、機能 `tsify` を有効にすると2つ（tsify、wasm-bindgen）増える。一覧は `crates/oxshogi/Cargo.toml` にある
- `oxshogi-usi`: `oxshogi` だけに依存する。プロセス、標準入出力、時計、非同期の実行環境の crate を依存に加えない。テストでは proptest と proptest-state-machine も使う
- `oxshogi-book`: `oxshogi` だけに依存する。ファイル、パス、圧縮の crate を依存に加えない。テストでは proptest と shogi_core も使う。定跡に含まれる USI の指し手と SFEN は、`oxshogi` で読み書きする
- `oxshogi-usi` と `oxshogi-book` は、互いに依存しない
- `oxshogi-wasm`: workspace の crate では `oxshogi` だけに依存し、機能 `tsify` を有効にする。USI のメッセージと手順、定跡は WASM に含めない（要件 20）。CI の WASM の job が、依存する crate を検査する
- `oxshogi-fuzz`: workspace に含めない。このリポジトリの crate では、`oxshogi` だけに依存する。`oxshogi` のテストのファイル `tests/support/entries.rs` を、`#[path]` で読み込む
- `repo-check`: ほかの crate に依存しない
- `oxshogi-fuzz` と `repo-check` に依存する crate はない

crate を追加したら、この節の内容が `cargo metadata --no-deps` の結果と一致することを確認する。

### oxshogi-wasm のモジュール

| モジュール | 内容 |
| --- | --- |
| `record` | 棋譜の版のクラス |
| `cursor` | カーソルのクラス |
| `values` | JS に渡す値のうち、`oxshogi` の型をそのまま使わないもの |
| `import`・`export` | 棋譜を読む関数と、書く関数 |
| `position` | SFEN の局面を受け取る、ルールの関数 |
| `notation` | 指し手と読み筋の表記 |
| `error` | Rust のエラーから JS の `Error` への変換 |
| `packed` | 戻り値をまとめて JS に渡すための変換 |

JS の値の形は、`oxshogi` の公開の型に付けた serde の derive で決まる（機能 `tsify`）。
`scripts/build-wasm.sh` が、WASM のパッケージを `crates/oxshogi-wasm/pkg/` に作る。Node のテストは `crates/oxshogi-wasm/js/` にある。

## oxshogi の層

ルートのモジュールは、次の7つの層に分かれる。番号が小さいほど下の層である。**モジュールが `use` してよいのは、自分より下の層のモジュールと、同じ層で自分より先に書かれたモジュールだけである。**

1. 基礎: `errors`、`helpers`
   - 公開するのは `helpers::time` と、書き込む棋譜の改行を表す `ReturnCode` だけである。`helpers::string` と `helpers::keyed_entries` は crate の中だけで使う
2. 部品: `color`、`piece`、`direction`、`square`、`moves`・`hand`・`board`
   - `moves`、`hand`、`board` は、互いに `use` しない
3. 局面: `position`
   - 合法手、王手、詰み、持将棋の点数、入玉宣言、トライルール、規則に反した局面の検査、手合割の開始局面を置く
   - 非公開のモジュールに分け、型と関数は `position` から公開する。`position::jishogi` に持将棋の点数・入玉宣言・トライルール、`position::editing` に局面の編集、`position::violation` に規則に反した所の検査を置く
4. 表記: `text`
   - 指し手の「同」、相対表記、成・不成と、読み筋（PV）の読み書きを置く
5. 棋譜: `record`
   - 分岐のある木、木の中の位置、今の手（カーソル）、編集、千日手と終局の判定、見出し、棋譜の USI と USEN を置く
   - 千日手の回数は、今の手と一緒に変わる。このため、千日手は `record::cursor::repetition`、終局の判定は `record::cursor::game_outcome` という、カーソルの中の非公開のモジュールに置く
6. 形式: `kakinoki`（KIF・KI2・BOD）、`csa`、`jkf`
   - 形式のモジュールは、互いに `use` しない。例外として、`jkf` は `kakinoki` と `csa` にある名前の表（終局の語、見出しのキー、手合割の名前と開始局面）を使う
7. 判定: `detect`
   - 文字列やバイト列の形式と文字コードを判定して、棋譜を読む。同じ文字コードの表を使うため、文字列をバイト列に変換する関数もここに置く

表記の層は、棋譜の層より下にある。棋譜の指し手を表示する文字列（`Node::display_text`）を、表記の関数で作るためである。ノードはこの文字列を保存せず、呼ばれるたびに作る（[decisions.md](decisions.md) の「表記を置いたこと」）。

## モジュールの一覧

`oxshogi` のルートのモジュールと、属する層である。

| モジュール | 層 |
| --- | --- |
| `errors` | 基礎 |
| `helpers::time` | 基礎 |
| `helpers::string`（`ReturnCode` 以外は非公開） | 基礎 |
| `helpers::keyed_entries`（非公開） | 基礎 |
| `color` | 部品 |
| `piece` | 部品 |
| `direction` | 部品 |
| `square` | 部品 |
| `moves` | 部品 |
| `hand` | 部品 |
| `board` | 部品 |
| `position` | 局面 |
| `text` | 表記 |
| `record` | 棋譜 |
| `kakinoki` | 形式 |
| `csa` | 形式 |
| `jkf` | 形式 |
| `detect` | 判定 |

指し手のモジュールは、`move` が Rust の予約語なので、`moves` という名前にしている。

## 公開の範囲

`oxshogi`、`oxshogi-usi`、`oxshogi-book` は、モジュールを公開しない。公開する型と関数は、crate のルートから1つずつ `pub use` する（`oxshogi::Record`、`oxshogi_usi::UsiMachine`、`oxshogi_book::BookKey`）。どの型と関数も、使うときのパスは1つだけになる。モジュールの分け方は、利用者に影響しない（[decisions.md](decisions.md) の「公開の範囲と道を決めたこと」）。

- 公開するのは、次の3つに当てはまるものだけである
  - 5つの用途で最初に呼ぶ関数。用途は、棋譜を読む、棋譜を書く、文字コードと形式を判定する、位置から局面を求める、棋譜の全局面を位置と一緒に取り出す、である
  - その関数の引数と戻り値に現れる型
  - `oxshogi-wasm`、`oxshogi-usi`、`oxshogi-book` が使うもの
- 公開の関数の引数と戻り値に現れる型は、必ずルートから公開する。公開していない型が残っていないかは、`unnameable_types` の lint で確認できる（`RUSTFLAGS="-W unnameable_types" cargo check -p oxshogi`）
- `oxshogi` 自身のテストと fuzz だけが使うものは、`oxshogi::__private` に置く。`#[doc(hidden)]` を付けており、互換性を保証しない。ここに追加してよいのは、テストだけに必要な場合に限る
- 公開する型や関数を追加したら、ルートの `pub use` にも追加する。追加しなければ、crate の外から使えない

## 新しい型の置き場の決め方

次の順に確認して決める。

1. 同じ役割の処理が既存のモジュールにあれば、そのモジュールに置く。USI の指し手の読み書きは `moves`、局面の SFEN は `position`、棋譜の USI は `record` にあり、ほかの場所には置かない（要件 12）
2. 棋譜、ルール、表記に関する新しい役割なら、使う型のうち、最も上の層にあるものと同じ層に置く。例えば、文字コードの判定（要件 1）は `detect` にある
3. 同じ層の2つ以上のモジュールが使い、どれか1つに属するとは言えない型は、それらより下の層に置く。`oxshogi` のほかの型を使わないなら、基礎の層に置く。エラーと、読み込みの結果に付く型（要件 3 の読み飛ばした行など）は `errors`、文字列と時間の補助の処理は `helpers` に置く
4. エンジンとのメッセージと手順は `oxshogi-usi`、定跡は `oxshogi-book` に置く
5. どの層にも当てはまらなければ、この文書に層を追加するための Issue を作る

どの層でも、ファイル、ネットワーク、プロセスを使わない（要件 19）。入力によって panic するコードを書かない（要件 17）。

## 機能を追加する場所

### 棋譜の形式

`oxshogi` の形式の層に、形式ごとのモジュールを1つ追加する。形式の判定は `detect` に追加する。
読む関数は、文字列から `record` の木を作り、読み飛ばした行と一緒に返す（要件 3）。書く関数は、木から文字列を作る。

- KIF、KI2、CSA、USI のように行ごとに読む形式では、読む関数は `record::ImportedRecord` を返す。棋譜の木と、読み飛ばした行の並びを持つ型である。読み飛ばした行は `errors::SkippedLine` で、行番号と行の文字列を持つ。どちらも2つ以上の形式で使うため、形式より下の層に置いている
- JKF は行ごとに読む形式ではないため、`Record` を返す
- 読み込めなかった場合は、理由を表す型を返す。この型は形式のモジュールに置く。例えば `kakinoki::InvalidKakinokiError` は、行番号と理由を持つ
- 形式を判定して読む関数は `detect` にある。文字列は `import_record`、バイト列は `import_record_bytes` で読む
  - `detect_record_format` の結果に応じて、形式ごとの関数を呼ぶ。戻り値には、判定した形式も含める。JKF の場合は、読み飛ばした行を空にした `ImportedRecord` を作る
  - バイト列は、`decode_record_bytes` で文字列に変換してから読む。候補にする文字コード、試す順序、名乗りの読み方は、`detect` だけに置く
- 判定できる形式は、すべて読むことができる。USEN を読む `record::import_usen` は、棋譜のほかに、指定した分岐の番号と手数にある今の手（`RecordCursor`）も返す。分岐の番号と手数は、USEN の文字列とは別に渡す値なので、`import_record` は棋譜だけを使う

### 定跡の形式

`oxshogi-book` に置く。渡された `BufRead`、`Read`、`Seek` から読み、`Write` に書く。ファイルを開く処理、パス、圧縮、ファイルの大きさの上限は、呼び出し側で扱う（要件 14・19）。

形式に共通するモジュール:

- `book`: 定跡の値（`Book`、`BookEntry`、`BookMove`）
- `key`: 局面の鍵（`BookKey`）。盤面、手番、持ち駒の3つの欄からなる。`oxshogi` の `Position::from_sfen` で読み、`Position::sfen()` で書き直して作る。SFEN を読む処理は、ここには実装しない
- `reader`: 局面を検索する trait（`BookReader`）。`Book`、`SortedYaneuraouDb`、`YaneuraouYbb`、`AperyBin` が実装する
- `flipped`: 局面が定跡になければ、先後を反転した局面で検索する `FlippedBook`。`BookReader` のラッパーで、自身も `BookReader` を実装するため、`walk` でも使える。反転した局面は `Position` から作る
- `walk`: 候補手を指した先の局面を続けて調べる。`BookReader` だけを使う。局面は `oxshogi` の `Position` で進め、合法手かどうかを検査する
- `numbering`: やねうら王と Apery が共通で使う、マス目と打つ駒の番号
- `error`: `BookError` と、形式ごとの理由の型

形式ごとのモジュール:

- `yaneuraou_db`: やねうら王のテキスト定跡
  - `read_yaneuraou_db` はファイル全体を読み込む。`SortedYaneuraouDb` は、局面の順に並んだファイルを、全体を読み込まずに検索する。`write_yaneuraou_db` は書き込む
  - 行と指し手の読み方は、2つの読み方で同じ関数を使う。読み込んだ後の大きさの見積もりと、1行の長さの上限は、`DbLimits` で指定する
- `yaneuraou_ybb`: やねうら王のバイナリ定跡
  - `YaneuraouYbb` は、開くときに先頭の 32 バイトだけを読み、検索のたびに索引を二分探索する。`write_yaneuraou_ybb` は書き込む
  - 局面を 256 ビットに詰める処理は、SFEN の文字列ではなく `Position` を受け取る
- `apery_bin`: Apery の定跡。読むだけで、書く機能はない
  - `AperyBin` は、開くときにファイルの大きさだけを調べ、検索のたびに項目を二分探索する
  - 局面の鍵は `Position` から作る。鍵の計算に使う乱数の表は、乱数のアルゴリズムを使って、コンパイル時に計算する
- `shogigui_sbk`: ShogiGUI の定跡
  - `read_shogigui_sbk` はファイル全体を読み込む。`write_shogigui_sbk` は書き込む
  - Protocol Buffers の読み書きは自前で実装し、依存する crate を増やさない
  - SFEN が書かれていない局面は、指し手をたどって `Position` で求める

### USI のメッセージと手順

`oxshogi-usi` に置く。指し手と局面の文字列は、`oxshogi` の `moves`、`position`、`record` の関数で読む。同じ処理をここに実装しない。

- `gui`: GUI からの命令（`GuiCommand`）。`position` の局面（`UsiPosition`）は、`oxshogi` の `import_usi` で読む
- `engine`: エンジンからの返事（`EngineCommand`）。`info` の読み筋は、USI の文字列の並びで持つ。`oxshogi` の `parse_usi_pv` を使うと、局面に合わせた指し手に変換できる
- `option`: `option` の行にある設定の定義（`OptionDefinition`）
- `machine`: エンジン1本とのやりとりの状態機械（`UsiMachine`）
  - エンジンが出力した行と、呼び出し側のリクエストを受け取り、呼び出し側が行う動作（`Effect`）を順に溜める
  - 時計、プロセス、標準入出力は、呼び出し側（obs-shogi）が扱う
  - 状態と入力の組み合わせは `docs/state-transitions/usi-machine.md` にある

メッセージは `FromStr` で読み、`Display` で書く。読めなければ `InvalidUsiMessageError` を返す。
OS による違いのうち、この crate が扱うものと、呼び出し側が扱うものは、crate の文書（`lib.rs`）に記載している。

## 取り込んだ読み書きを消したこと

converter（shogi-kifu-converter-obsshogi の v0.6.1）から取り込んだ読み書きのコードは、`crates/oxshogi/src/legacy/` に置いていた。同じ機能を `jkf`、`kakinoki`、`csa`、`detect` に新しく実装した後、#120 で削除した。
削除する前のコードは commit `644b2e4` にあり、`git show 644b2e4:crates/oxshogi/src/legacy/<パス>` で読める。`docs/spec/` と `docs/legacy/` にある `src/…` のパスは、この commit のファイルを指す。

- legacy のテストは 222 件あった。テストごとの扱い（新しいテストで確認している、移した、移さなかった理由）は、`docs/decisions.md` の「取り込んだ読み書きを消したこと」に記録している
- JKF から shogi_core の局面を作る機能（`legacy::shogi_core`）は、利用者がいなかったため、移さずに削除した

## docs と scripts

文書:

| 場所 | 内容 |
| --- | --- |
| `docs/requirements.md` | ライブラリの要件 |
| `docs/decisions.md` | 設計の判断と判断ログ |
| `docs/architecture.md` | この文書 |
| `docs/glossary.md` | 用語と、名前の決め方 |
| `docs/spec/` | 形式、表記、手合割の仕様 |
| `docs/legacy/` | converter の時点の要件、判断、ずれの記録 |

検証:

| 場所 | 内容 |
| --- | --- |
| `scripts/verify.sh` | 検証のコマンドの正本 |
| `scripts/test-count-floor` | 合格するテストの数の下限 |
| `scripts/fuzz.sh` | cargo-fuzz の対象1つを、指定した秒数だけ実行する。毎日の job（`.github/workflows/fuzz.yml`）でも使う |
| `fuzz/` | cargo-fuzz の対象と、libFuzzer の辞書。`scripts/verify.sh` は整形とコンパイルだけを検査する |
| `tools/repo-check/` | 用語集の「使わない語」が、文書とコメントにないかを調べる検査 |
| `crates/*/examples/` | 使い方の例。`scripts/verify.sh` がすべて実行し、終了コードが 0 であることを検査する |

テスト（`crates/oxshogi/` の中のパス）:

| 場所 | 内容 |
| --- | --- |
| `data/tests/` | テスト用の棋譜。出所は `docs/test-data-sources.md` にある |
| `data/expected/` | 回帰のテストの期待値 |
| `tests/subjects.rs` | 棋譜を読んだ結果の木と、書いた JKF を、期待値と比べる |
| `tests/calls/` | 関数を呼び出した結果を、期待値と比べる |
| `tests/properties.rs` | 乱数で作った局面と棋譜で、期待値を使わずに確認できる性質を調べる。乱数の種は固定している |
| `tests/no_panic.rs` | テスト用の棋譜を乱数で壊し、文字列を受け取るすべての関数に渡して、panic しないことを調べる |
| `tests/support/` | テストで共通に使う処理。`config.rs` は性質のテストの設定、`entries.rs` は文字列を受け取る関数の呼び出し、`expected.rs` は期待値の読み書き |

- `data/expected/` には、次のファイルがある。書き直し方は `CONTRIBUTING.md` の「期待値を書き直す」にある
  - `subjects/`: 棋譜ごとの結果。1つの棋譜に1ファイル
  - `calls/`: 関数の呼び出しの結果。モジュールごとに1ファイル
  - `edits.json`: 乱数で作った、編集と今の手の操作の列
  - `repetitions.json`: 千日手の判定の列
  - `paths.json`: 棋譜の中の位置
- `tests/calls/` のファイルは、`data/expected/calls/` の `<モジュール>.json` と同じ名前にし、`-` は `_` に変える（`record-merge.json` は `record_merge.rs`）。ただし `move` は `moves.rs` にする。`paths.rs`、`edits.rs`、`repetitions.rs` は、それぞれ上の同じ名前のファイルを使う。値の変換は `codec.rs` にある
- `tests/support/expected.rs` は、`OXSHOGI_UPDATE_EXPECTED=1` を付けて実行すると、期待値を書き直す
- `tests/support/entries.rs` は、`fuzz/` でも使う
- WASM のパッケージのテストは `crates/oxshogi-wasm/js/` にあり、Rust のテストと同じ期待値を使う。JS に公開する名前の一覧は `js-names.json` にある

## この文書を更新する条件

crate、層、モジュールの置き場、依存の向きを変える場合は、同じ PR でこの文書を更新する（`REVIEW.md`）。
