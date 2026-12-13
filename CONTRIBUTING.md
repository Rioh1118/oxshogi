# Contributing

oxshogi の進め方。

## 検証

```bash
bash scripts/verify.sh
```

fmt・clippy・test・doc を回し、通るテストの数が `scripts/test-count-floor` を下回っていないかを見る。CI も同じスクリプトを呼ぶ。
Claude Code で作業するときは、`git commit` の前に `.claude/hooks/verify-gate.sh` が同じものを走らせる。

## 期待値を書き直す

棋譜の読み書きと呼び出しの結果は、回帰のテストが期待値のファイル（`crates/oxshogi/data/expected/`）と比べる。
振る舞いを意図して変えたらテストが落ちるので、期待値を oxshogi の今の結果で書き直す。

```bash
OXSHOGI_UPDATE_EXPECTED=1 cargo test -p oxshogi --test subjects
OXSHOGI_UPDATE_EXPECTED=1 cargo test -p oxshogi --test calls
cargo test -p oxshogi
```

- 環境変数を付けると、期待値と比べるテストは、比べずに結果でファイルを書き直して通る。同じ binary の別のテストは書き直す前のファイルを読んで落ちることがあるので、最後に環境変数を付けずに流して通ることを見る
- 呼び出しの期待値は題材の期待値の木を使うので、題材（`subjects`）を先に書き直す
- `git diff -- crates/oxshogi/data/expected` が、変えた振る舞いの所だけであることを見る。キーは名前の順に並び、1つの手・1つの呼び出しが1行になる
- 書き直した期待値は、振る舞いを変えたコードと同じ commit に入れ、commit の本文に、何をなぜ変えたかを書く
- WASM の Node のテスト（`scripts/build-wasm.sh`）も同じ期待値を読む。JS の側に書き直す手段は無いので、Rust の側で書き直す

## ブランチ・commit・PR

- ブランチは `<type>/<slug>`。type は feat / fix / refactor / docs / test / chore / perf / ci
- commit と PR のタイトルは `<type>: <description>`
- main へは PR で入れる。直接 push しない
- マージは squash だけ。PR のタイトルが main の commit の見出しに、PR の本文が commit の本文になる。マージした後、ブランチは消える
- PR は、同じ理由で同じ確認の仕方をする変更のまとまりにする。単独で確認でき、単独で戻せる形にする
- 通していない検証は、通していないと書いてよい。通したふりをされる方が困る

## Issue

- Issue は「やると決まった作業」1件。仕様と判断の正本はリポジトリのファイル（`docs/`）に置き、Issue はそこを指す
- 本文に書くのは、目的、範囲、完了の条件、先に終わる Issue（`Blocked by #N`）、正本へのリンク

## ライセンス

コードを持ち込むときは、元のライセンスが MIT と両立することを確認し、`NOTICE.md` に元と著作権の表示を足す。
