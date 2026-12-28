# Contributing

oxshogi の開発の進め方をまとめた文書です。

## 検証

```bash
bash scripts/verify.sh
```

整形、clippy、テスト、文書の生成を検査します。合格したテストの数が `scripts/test-count-floor` の値を下回った場合も失敗します。CI でも同じスクリプトを実行します。
Claude Code で作業する場合は、`git commit` の前に `.claude/hooks/verify-gate.sh` が同じ検査を実行します。

## 期待値を書き直す

回帰のテストは、棋譜の読み書きと関数の呼び出しの結果を、期待値のファイル（`crates/oxshogi/data/expected/`）と比べます。
動作を意図して変えると、このテストは失敗します。その場合は、次の順に実行して、期待値を現在の結果で書き直します。

```bash
OXSHOGI_UPDATE_EXPECTED=1 cargo test -p oxshogi --test subjects
OXSHOGI_UPDATE_EXPECTED=1 cargo test -p oxshogi --test calls
cargo test -p oxshogi
```

- 環境変数を付けると、期待値と比べるテストは、比較をせずにファイルを書き直して合格します。このとき、同じバイナリの別のテストが、書き直す前のファイルを読んで失敗することがあります。最後に環境変数を付けずに実行し、すべて合格することを確認してください
- `calls` のテストは、`subjects` が書き直す期待値を使います。必ず `subjects` を先に実行してください
- `git diff -- crates/oxshogi/data/expected` で、意図した変更だけが含まれることを確認してください。ファイルのキーは名前の順に並び、1つの指し手または1つの呼び出しが1行になっています
- 書き直した期待値は、動作を変えたコードと同じ commit に入れ、変更の内容と理由を commit の本文に書いてください
- WASM の Node のテスト（`scripts/build-wasm.sh`）も、同じ期待値を使います。JS のテストからは書き直せないため、Rust のテストで書き直してください

## ブランチ、commit、PR

- ブランチの名前は `<type>/<slug>` にします。type は feat / fix / refactor / docs / test / chore / perf / ci のどれかです
- commit と PR のタイトルは `<type>: <description>` にします
- main への変更は PR で行います。直接 push しないでください
- マージの方法は squash だけです。PR のタイトルが main の commit のタイトルに、PR の本文が commit の本文になります。ブランチは、マージした後に自動で削除されます
- 1つの PR には、理由と確認の方法が同じ変更だけを入れます。PR ごとに、単独で確認でき、単独で取り消せるようにしてください
- 実行していない検証は、実行していないと書いてください。実行したように書かないでください

## Issue

- 1つの Issue には、実施すると決めた作業を1つ書きます。仕様と判断の正本は `docs/` のファイルなので、Issue からはそのファイルを参照します
- 本文には、目的、範囲、完了の条件、先に終える必要がある Issue（`Blocked by #N`）、正本へのリンクを書きます

## ライセンス

ほかのプロジェクトのコードを取り込む場合は、そのライセンスが MIT と両立することを確認し、元のプロジェクトと著作権の表示を `NOTICE.md` に追加してください。
