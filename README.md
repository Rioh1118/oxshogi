# oxshogi

> Shogi game records and rules in Rust, aiming to return the same results as
> [tsshogi](https://github.com/sunfish-shogi/tsshogi) for the same input, plus
> USI and opening books. Early development; not published to crates.io or npm.
> oxshogi is an independent project, not an official version of tsshogi and not
> affiliated with or endorsed by tsshogi or its author. The documents below are
> in Japanese.

将棋の棋譜とルールを扱う Rust のライブラリ。同じ入力に [tsshogi](https://github.com/sunfish-shogi/tsshogi) と同じ結果を返すことを目指し、そこに USI と定跡を足す。

**開発の初期の段階にある。** KIF・KI2・CSA・JKF の読み書き、棋譜の木、ルールを tsshogi から写している途中で、写した関数は tsshogi の結果と突き合わせている（進み具合は `docs/parity.md`）。WebAssembly のパッケージは、ビルドと型の書き出しまでを作り、JS へ出す関数はこれから足す。USI と定跡は、これから作る。crates.io にも npm にも公開していない。

oxshogi は独立したプロジェクトで、tsshogi を元にし、tsshogi と互換を目指す。tsshogi の公式の版ではなく、tsshogi やその作者と提携しておらず、承認も受けていない。shogi-kifu-converter とその作者についても同じ。

## 受け持つもの（予定を含む）

- KIF・KI2・CSA・JKF・SFEN・BOD・USI の指し手の読み書き。分岐、コメント、消費時間、特殊な手、駒落ちを含む
- 分岐を持つ棋譜の木、木の上の位置、編集
- 伝統的な表記（同、右・左・直・上・引・寄、成・不成）
- ルール（合法手、王手、詰み、千日手、持将棋の点数、入玉宣言）
- USI: 局面と指し手と読み筋の表記、エンジンとの間のメッセージ、手順の状態機械（プロセスと入出力は持たない）
- 定跡: やねうら王のテキストの定跡と `.ybb`。大きなファイルを丸読みせず、渡された読み手から引く
- ネイティブの Rust と WebAssembly の両方から使える。TypeScript の型は Rust の型から生成する（WebAssembly に載せるのは棋譜とルールだけ）

crate は `oxshogi`（棋譜・ルール・USI の表記）、`oxshogi-usi`（USI のメッセージと手順）、`oxshogi-book`（定跡）、`oxshogi-wasm`（`oxshogi` だけの JS へのラッパー）に分ける。いまあるのは `oxshogi`・`oxshogi-usi`・`oxshogi-wasm`。ほかに、文書とコメントの検査だけを持つ crate `tools/repo-check` がある（公開しない）。

## 文書

- [docs/requirements.md](docs/requirements.md): 要件
- [docs/decisions.md](docs/decisions.md): 設計の判断
- [docs/architecture.md](docs/architecture.md): crate とモジュールの構成、依存の向き
- [docs/spec/](docs/spec/): 形式・表記・手合割の仕様

## 由来

- 履歴は、Yoshihiro Sugi さんの [shogi-kifu-converter](https://github.com/sugyan/shogi-kifu-converter) の fork [shogi-kifu-converter-obsshogi](https://github.com/Rioh1118/shogi-kifu-converter-obsshogi) から始まる。取り込んだ読み書きは tsshogi を写した読み手と書き手に置き換えて消し、テストの棋譜（`crates/oxshogi/data/tests/`）を今も使う
- 棋譜の木、表記、ルールは、Kubo, Ryosuke さんの [tsshogi](https://github.com/sunfish-shogi/tsshogi) に倣う
- JKF の型は、na2hiro さんの [json-kifu-format](https://github.com/na2hiro/json-kifu-format) に倣う

著作権の表示は [NOTICE.md](NOTICE.md) にある。

## 開発

```bash
bash scripts/verify.sh
```

進め方は [CONTRIBUTING.md](CONTRIBUTING.md)。

## ライセンス

MIT。[LICENSE](LICENSE) と [NOTICE.md](NOTICE.md) を見る。
