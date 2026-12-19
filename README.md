# oxshogi

> Shogi game records and rules in Rust: KIF, KI2, CSA, JKF, SFEN and USEN
> readers and writers, a branching record tree, move notation and legal moves,
> plus USI messages and opening books. It also runs on WebAssembly. Published
> on crates.io and npm. The documents below are in Japanese.

将棋の棋譜とルールを扱う Rust のライブラリ。棋譜の読み書き・棋譜の木・表記・ルールに、USI と定跡を足す。

**0.x の段階にある。** `0.MINOR` を上げた版は壊す変更を含みうる。版ごとの変更は [CHANGELOG.md](CHANGELOG.md) にある。

## 入れ方

```bash
cargo add oxshogi        # 棋譜とルール
cargo add oxshogi-usi    # USI のエンジンとのメッセージと手順
cargo add oxshogi-book   # やねうら王の定跡
npm install oxshogi      # JavaScript と TypeScript から（WebAssembly）
```

## 使い方

```rust
use oxshogi::import_record_bytes;

// バイト列はファイルから読んだもの。文字コードと形式は中身から判定する。
let bytes = "手合割：平手\n   1 ７六歩(77)\n   2 ３四歩(33)\n".as_bytes();
let (_decoded, detected) = import_record_bytes(bytes)?;
for node in detected.imported.record.iter() {
    println!("{} {}", node.ply(), node.position().sfen());
}
```

例は各 crate の `examples/` にある（`cargo run -p oxshogi --example walk_positions` など）。JavaScript からの使い方は [crates/oxshogi-wasm/README.md](crates/oxshogi-wasm/README.md)。

## 受け持つもの

- KIF・KI2・CSA・JKF・SFEN・BOD・USI の指し手の読み書き。分岐、コメント、消費時間、特殊な手、駒落ちを含む
- 分岐を持つ棋譜の木、木の上の位置、編集
- 伝統的な表記（同、右・左・直・上・引・寄、成・不成）
- ルール（合法手、王手、詰み、千日手、持将棋の点数、入玉宣言）
- USI: 局面と指し手と読み筋の表記、エンジンとの間のメッセージ、手順の状態機械（プロセスと入出力は持たない）
- 定跡: やねうら王のテキストの定跡と `.ybb`、ShogiGUI の `.sbk`、Apery の `.bin`（読むだけ）。大きなファイルを丸読みせず、渡された読み手から引く
- ネイティブの Rust と WebAssembly の両方から使える。TypeScript の型は Rust の型から生成する（WebAssembly に載せるのは棋譜とルールだけ）

crate は `oxshogi`（棋譜・ルール・USI の表記）、`oxshogi-usi`（USI のメッセージと手順）、`oxshogi-book`（定跡）、`oxshogi-wasm`（`oxshogi` だけの JS へのラッパー）に分ける。ほかに、文書とコメントの検査だけを持つ crate `tools/repo-check` がある（公開しない）。

## 性能

JavaScript から WebAssembly で使う oxshogi は、同じ棋譜を同じ結果に読む操作で、TypeScript で書かれた [tsshogi](https://github.com/sunfish-shogi/tsshogi) より 8〜11 倍速い。
KI2 を書く操作は約 50 倍速い。KIF を書く操作だけは tsshogi の方が速く、WebAssembly は tsshogi の 1.5 倍の時間がかかる。

| 操作 | Rust（ネイティブ） | WebAssembly（Node） | tsshogi（Node） |
| --- | --- | --- | --- |
| KIF を読む（104 手、コメントつき） | 33 µs | 43 µs | 370 µs |
| KIF を書く（同じ棋譜） | 18 µs | 26 µs | 17 µs |
| KI2 を書く（同じ棋譜） | 25 µs | 28 µs | 1,360 µs |
| USI の `position` を読む（同じ 104 手） | 18 µs | 29 µs | 270 µs |
| KIF を読む（10,000 手） | 2.6 ms | 4.1 ms | 46 ms |

- 1回あたりの時間。200 ms ずつ繰り返した標本 15 個の中央値を取り、それを3回流した中央値。同じ台でも、負荷で 1〜2 割揺れる
- 測った台: Apple M6、macOS 27.2、rustc 1.100.0、Node 26.13.1。oxshogi は `main` の `af11863`（v0.2.2 の後）、tsshogi は npm の 2.3.4
- 入力: 104 手の棋譜は、このリポジトリのために作った `crates/oxshogi/data/tests/kif/commented_game.kif`。10,000 手の棋譜は、玉を行き来させる手を並べて作った。Shift_JIS から文字列にする時間は含めない
- 両方のライブラリが読んだ手順と、書いた KIF・KI2 の文字列は一致する。一致しなければ、測るスクリプトは測らずに止まる
- WebAssembly の「読む」は、読んだ棋譜の `free()` までを含む

この数字は oxshogi が測ったもので、tsshogi の作者が確認したものではない。tsshogi は oxshogi が元にしたライブラリで、oxshogi はその公式の版でも提携したものでもない（[由来](#由来)）。

測り直すには次を流す。

```bash
cargo bench -p oxshogi --bench operations    # Rust（ネイティブ）の列
bash scripts/build-wasm.sh                     # WebAssembly のパッケージを作る
npm ci --prefix crates/oxshogi-wasm/bench      # 比べる tsshogi を入れる
node crates/oxshogi-wasm/bench/operations.mjs  # WebAssembly と tsshogi の列
```

## 文書

- [docs/requirements.md](docs/requirements.md): 要件
- [docs/decisions.md](docs/decisions.md): 設計の判断
- [docs/architecture.md](docs/architecture.md): crate とモジュールの構成、依存の向き
- [docs/spec/](docs/spec/): 形式・表記・手合割の仕様
- [CHANGELOG.md](CHANGELOG.md): 版ごとの変更
- [docs/releasing.md](docs/releasing.md): 版を出す手順

## 由来

- 棋譜の木、表記、ルール、形式の読み書きは、Kubo, Ryosuke さんの [tsshogi](https://github.com/sunfish-shogi/tsshogi)（TypeScript、MIT）を元に Rust で書いた。テストの期待値も、tsshogi が書き出した出力から始めた
- 履歴は、Yoshihiro Sugi さんの [shogi-kifu-converter](https://github.com/sugyan/shogi-kifu-converter) の fork [shogi-kifu-converter-obsshogi](https://github.com/Rioh1118/shogi-kifu-converter-obsshogi) から始まる。取り込んだ読み書きは、新しく書いた読み手と書き手に置き換えて消し、テストの棋譜（`crates/oxshogi/data/tests/`）を今も使う
- JKF の型は、na2hiro さんの [json-kifu-format](https://github.com/na2hiro/json-kifu-format) に倣う

oxshogi は独立したプロジェクトで、上のどのプロジェクトの公式の版でもなく、そのプロジェクトや作者と提携しておらず、承認も受けていない。著作権の表示は [NOTICE.md](NOTICE.md) にある。

## 開発

```bash
bash scripts/verify.sh
```

進め方は [CONTRIBUTING.md](CONTRIBUTING.md)。

## ライセンス

MIT。[LICENSE](LICENSE) と [NOTICE.md](NOTICE.md) を見る。
