# oxshogi

> Shogi game records and rules in Rust: KIF, KI2, CSA, JKF, SFEN and USEN
> readers and writers, a branching record tree, move notation and legal moves,
> plus USI messages and opening books. It also runs on WebAssembly. Published
> on crates.io and npm. The documents below are in Japanese.

将棋の棋譜とルールを扱う Rust のライブラリです。棋譜の読み書き、分岐のある棋譜の木、指し手の表記、合法手の判定ができます。USI のメッセージと定跡のファイルも扱えます。

**現在は 0.x の開発段階です。** `0.MINOR` が上がるバージョンには、互換性のない変更が入ることがあります。変更の内容は [CHANGELOG.md](CHANGELOG.md) にあります。

## インストール

```bash
cargo add oxshogi        # 棋譜とルール
cargo add oxshogi-usi    # USI のメッセージと、エンジンとのやりとりの手順
cargo add oxshogi-book   # 定跡
npm install oxshogi      # JavaScript と TypeScript 用（WebAssembly）
```

## 使い方

```rust
use oxshogi::import_record_bytes;

// ファイルから読んだバイト列を渡す。文字コードと形式は自動で判定される。
let bytes = "手合割：平手\n   1 ７六歩(77)\n   2 ３四歩(33)\n".as_bytes();
let (_decoded, detected) = import_record_bytes(bytes)?;
for node in detected.imported.record.iter() {
    println!("{} {}", node.ply(), node.position().sfen());
}
```

ほかの例は、各 crate の `examples/` にあります（実行例: `cargo run -p oxshogi --example walk_positions`）。JavaScript での使い方は [crates/oxshogi-wasm/README.md](crates/oxshogi-wasm/README.md) を参照してください。

## 機能

- KIF、KI2、CSA、JKF、SFEN、USEN、BOD と、USI の指し手の読み書き。分岐、コメント、消費時間、特殊な指し手、駒落ちに対応
- 分岐のある棋譜の木、木の中の位置の指定、編集
- 指し手の表記（同、右・左・直・上・引・寄、成・不成）
- ルール（合法手、王手、詰み、千日手、持将棋の点数、入玉宣言）
- USI の局面・指し手・読み筋の読み書き、エンジンとのメッセージの読み書き、やりとりの手順を管理する状態機械。エンジンの起動と入出力は、呼び出し側で行う
- 定跡のファイルの読み書き（やねうら王のテキスト定跡と `.ybb`、ShogiGUI の `.sbk`）と、Apery の `.bin` の読み込み。やねうら王と Apery の定跡は、ファイル全体をメモリに読み込まずに検索できる（テキスト定跡は、局面の順に並んだものだけ）
- Rust と WebAssembly の両方に対応。TypeScript の型は Rust の型から生成する。WebAssembly で使えるのは、棋譜とルールの機能だけ

crate の構成は次のとおりです。

| crate | 内容 |
| --- | --- |
| `oxshogi` | 棋譜、ルール、USI の表記 |
| `oxshogi-usi` | USI のメッセージとやりとりの手順 |
| `oxshogi-book` | 定跡 |
| `oxshogi-wasm` | `oxshogi` の JavaScript 向けのラッパー |
| `tools/repo-check` | 文書とコメントの検査（公開しない） |

## 性能

JavaScript から WebAssembly の oxshogi を使うと、棋譜を読む操作は、TypeScript で書かれた [tsshogi](https://github.com/sunfish-shogi/tsshogi) の 8〜11 倍、KI2 を書く操作は約 50 倍の速さになります。
KIF を書く操作は tsshogi の方が速く、WebAssembly では tsshogi の 1.5 倍の時間がかかります。

| 操作 | Rust（ネイティブ） | WebAssembly（Node） | tsshogi（Node） |
| --- | --- | --- | --- |
| KIF を読む（104 手、コメントつき） | 33 µs | 43 µs | 370 µs |
| KIF を書く（同じ棋譜） | 18 µs | 26 µs | 17 µs |
| KI2 を書く（同じ棋譜） | 25 µs | 28 µs | 1,360 µs |
| USI の `position` を読む（同じ 104 手） | 18 µs | 29 µs | 270 µs |
| KIF を読む（10,000 手） | 2.6 ms | 4.1 ms | 46 ms |

測定の条件:

- 値は、操作1回あたりの時間。200 ms の繰り返しを1標本として15標本を測り、その中央値を求める。これを3回行い、3つの値の中央値を載せた。同じマシンでも、負荷によって 1〜2 割変わる
- 環境は、Apple M6、macOS 27.2、rustc 1.100.0、Node 26.13.1。oxshogi は `main` の `af11863`（v0.2.2 より後）、tsshogi は npm の 2.3.4
- 104 手の棋譜は、このリポジトリのために作った `crates/oxshogi/data/tests/kif/commented_game.kif`。10,000 手の棋譜は、玉を往復させる手を並べて作った。Shift_JIS を文字列に変換する時間は含まない
- 測定の前に、2つのライブラリが読んだ手順と、書いた KIF・KI2 の文字列が一致することを検査する。一致しなければ測定しない
- WebAssembly で読む時間には、読んだ棋譜の `free()` の時間を含む

この結果は oxshogi の側で測ったもので、tsshogi の作者の確認は受けていません。tsshogi は oxshogi の元になったライブラリですが、oxshogi は tsshogi の公式のプロジェクトではなく、提携もしていません（[由来](#由来)）。

次のコマンドで測り直せます。

```bash
cargo bench -p oxshogi --bench operations    # Rust（ネイティブ）の列
bash scripts/build-wasm.sh                     # WebAssembly のパッケージを作る
npm ci --prefix crates/oxshogi-wasm/bench      # 比較に使う tsshogi を入れる
node crates/oxshogi-wasm/bench/operations.mjs  # WebAssembly と tsshogi の列
```

## 文書

- [docs/requirements.md](docs/requirements.md): 要件
- [docs/decisions.md](docs/decisions.md): 設計の判断
- [docs/architecture.md](docs/architecture.md): crate とモジュールの構成、依存の向き
- [docs/spec/](docs/spec/): 形式、表記、手合割の仕様
- [CHANGELOG.md](CHANGELOG.md): バージョンごとの変更
- [docs/releasing.md](docs/releasing.md): リリースの手順

## 由来

- 棋譜の木、表記、ルール、形式の読み書きは、Kubo, Ryosuke さんの [tsshogi](https://github.com/sunfish-shogi/tsshogi)（TypeScript、MIT）を元に Rust で書きました。テストの期待値も、最初は tsshogi の出力から作りました
- リポジトリの履歴は、Yoshihiro Sugi さんの [shogi-kifu-converter](https://github.com/sugyan/shogi-kifu-converter) の fork である [shogi-kifu-converter-obsshogi](https://github.com/Rioh1118/shogi-kifu-converter-obsshogi) から始まります。このとき取り込んだ読み書きのコードは、新しく書いたコードに置き換えて削除しました。テスト用の棋譜（`crates/oxshogi/data/tests/`）は現在も使っています
- JKF の型は、na2hiro さんの [json-kifu-format](https://github.com/na2hiro/json-kifu-format) に合わせています

oxshogi は独立したプロジェクトです。上に挙げたプロジェクトの公式のものではなく、それらのプロジェクトや作者と提携しておらず、承認も受けていません。著作権の表示は [NOTICE.md](NOTICE.md) にあります。

## 開発

変更した後は、次のコマンドで検証します。

```bash
bash scripts/verify.sh
```

開発の進め方は [CONTRIBUTING.md](CONTRIBUTING.md) を参照してください。

## ライセンス

MIT ライセンスです。[LICENSE](LICENSE) と [NOTICE.md](NOTICE.md) を参照してください。
