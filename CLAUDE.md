# oxshogi

将棋の棋譜とルールを扱う、公開の Rust のライブラリ。棋譜の読み書き、棋譜の木、表記、ルール、USI、定跡を扱う。主な利用者は、デスクトップアプリ obs-shogi（Tauri v2）である。

| crate | 内容 |
| --- | --- |
| `oxshogi` | 棋譜、ルール、USI の表記 |
| `oxshogi-usi` | USI のメッセージとやりとりの手順 |
| `oxshogi-book` | 定跡 |
| `oxshogi-wasm` | `oxshogi` だけを対象にした JS 向けのラッパー |
| `tools/repo-check` | 文書とコメントの検査。公開しない |

履歴は shogi-kifu-converter-obsshogi（以下 converter）の v0.6.1 から始まる。取り込んだ読み書きのコードは、新しいコードに置き換えて削除した（`docs/architecture.md` の「取り込んだ読み書きを消したこと」）。

## 検証

変更した後は、必ず `scripts/verify.sh` を実行する。ほかは、表の条件に当てはまるときに実行する。

```bash
bash scripts/verify.sh
```

| コマンド | 内容 | 実行する条件 |
| --- | --- | --- |
| `bash scripts/verify.sh` | 整形、lint、テスト、文書の生成。CI と commit の検査も、このスクリプトを呼ぶ | 毎回 |
| `bash .claude/hooks/verify-gate.test.sh` | commit の検査のテスト | hook を変更した |
| `bash scripts/build-wasm.sh` | WASM のパッケージのビルドとテスト。CI でも実行する | `oxshogi-wasm`、公開の型、依存を変更した |
| `bash scripts/test-wasm32.sh` | `oxshogi` のテストを wasm32 で実行する。CI でも実行する | wasm32 での動作を手元で確認したい |
| `bash scripts/check-package.sh` | crates.io に公開する crate のパッケージの検査と dry-run | `Cargo.toml`、依存、`LICENSE`、`NOTICE.md` を変更した |

- WASM の2つのスクリプトには wasm-bindgen-cli、wasmtime、Node が必要なため、commit の検査では実行しない。必要なツールは、各スクリプトの冒頭に記載している
- `git commit` を実行すると、`.claude/hooks/verify-gate.sh` が、変更したファイルの種類に応じて検査を実行する。失敗すると commit は中止されるので、原因を直す
- 合格したテストの数が `scripts/test-count-floor` の値を下回ると、検証は失敗する。テストを削除する場合は、この値を下げる commit に、削除したテストと理由を書く

## 正本

| 内容 | 正本 |
| --- | --- |
| ライブラリの要件 | `docs/requirements.md` |
| 設計の判断と判断ログ | `docs/decisions.md` |
| 構成（crate、モジュールの置き場、依存の向き） | `docs/architecture.md` |
| 形式、表記、手合割の仕様（`R-…` の ID） | `docs/spec/` |
| 用語（使う語、使わない語、名前の決め方、動詞の意味） | `docs/glossary.md` |
| 回帰のテストの期待値 | `crates/oxshogi/data/expected/` |
| JS に公開する名前 | `crates/oxshogi-wasm/js/js-names.json` |
| 作業の単位 | GitHub の Issue |

`docs/legacy/` には、converter の時点の要件（R-REQ）、判断（D…）、ずれ（GAP-…）の記録がある。新しい記録は追加しない。

- 期待される動作が分からないときは、実装ではなく `docs/spec/` を読む。`docs/spec/` に書かれていないことは、まだ調べていないことである。一次資料を確認せずに、`docs/spec/` に書き足さない
- `docs/spec/` の規定と `docs/legacy/` の判断は、converter の時点のものである。`docs/requirements.md` や期待値と矛盾していたら、どちらかに合わせて直す前に、Issue で決める。obs-shogi の動作が変わる選択は、人に確認する
- 動作を変えるときは、`CONTRIBUTING.md` の「期待値を書き直す」に従って期待値を更新し、コードと同じ commit に入れる。commit の本文に理由を書く。期待値の差分に、意図した変更だけが含まれることを確認する

## 公開の OSS として守ること

- 元にしたプロジェクト（`NOTICE.md` に記載）やその作者の公式のもの、または提携しているものと誤解される名前や説明を使わない。「〜と互換」「〜を元にした」は使ってよい
- ほかのプロジェクトのコードを取り込んだら、`NOTICE.md` に、元のプロジェクトと著作権の表示を追加する。ライセンスを確認できないコードは取り込まない
- やねうら王（GPL-3.0）のコードを写さない。定跡を読むコードの冒頭には、仕様を読んで書いたことと出典を記録する。写したコードが見つかったら、作業を止めて報告する
- ライブラリは、ファイル、ネットワーク、プロセスを使わない。文字列か、渡された `Read` / `Seek` を対象に読み書きする
  - ルートの `clippy.toml` に `std::fs`、`std::net`、`std::process` などを登録し、すべての crate で使用を禁止している。ユニットテスト、examples、benches は対象外
  - 標準入出力と、`unsafe` で作るファイル記述子は登録していないため、レビューで確認する
- 個人のキット（`/gl-kit:…` の skill）は公開していない。名前を書くのはよいが、内容をこのリポジトリに写さない

## 実装

コードを変更する前に `/gl-kit:implement` を読む。レビューの基準と出力の形式は `REVIEW.md` にある。判断が必要なときは `/gl-kit:decide` で決め、記録する判断は `docs/decisions.md` の判断ログに書く。

新しい型やモジュールの置き場と、`use` してよい向きは `docs/architecture.md` で決めている。crate、層、依存の向きを変えたら、同じ PR でこの文書も更新する。

**入力によって panic するコードを書かない。** panic すると、WASM ではインスタンス全体が使えなくなり、Tauri ではアプリが終了する。`lib.rs` の lint と `clippy.toml` で禁止しているので、例外を認める場合は理由を書く。

## 間違えやすい仕様

- `moves[0]` は指し手ではなく、開始局面のコメントを入れる要素である。指し手は添字 1 から始まる（R-JKF-001）
- 駒落ちでは、1手目を後手（上手）が指す。手数の偶奇だけで手番を決めると、先後が逆になる（R-RULE-006）
- KIF では、打つ手に必ず「打」を付け、「不成」は書かない。KI2 では逆になる（R-KIF-006、R-NOT-003、R-NOT-005）
- `forks[k][0]` は、その手の代わりに指せる手であり、次の手ではない（R-JKF-004）
- 反則の手を記録した棋譜も、正しい入力である。合法手でないことを理由に、読み込みを失敗させない（R-RULE-002）

## テストの状況

テストの件数は、この文書に書かない。`bash scripts/verify.sh` の `passed N tests` で確認する。
テストの合格は、テストした範囲に問題がなかったことだけを示す。

## 名前とコメント

名前、型、テストで表せる内容は、コメントに書かない。コメントには、それらで表せない理由だけを書く。判断の基準は `/gl-kit:readable-code`、名前を決める手順は `/gl-kit:naming` にある。

- 名前: `docs/glossary.md` の語と「名前の決め方」に従う。動詞は、同じ文書の「動詞」の表にある意味で使う。JS に公開する名前は `crates/oxshogi-wasm/js/js-names.json` に追加する
- 語: `docs/glossary.md` の語を使う。1つの概念に、2つ以上の語を使わない
- 型: 取りうる値を、enum や newtype で制限する。「この値は渡されない」という説明を、コメントで済ませない
- テスト: 保証する動作を、テストの名前で表す。同じ内容をコメントに書かない
- 仕様の ID: 仕様に基づく処理には、`docs/spec/` の ID を書く（`// R-KIF-006: KIF は不成を書かない`）
- 変更の経緯: コメントに書かない。経緯は git と PR に残る
- `TODO`: Issue の番号を付ける（`// TODO(#123): …`）
- 公開 API: `///` を付け、エラーになる条件を書く
- 言語: コメントと `///` は日本語で書く。将棋の表記（`打`、`同`）と、外部の仕様の語（USI の `position`、JKF の `forks`、SFEN）は、そのまま書く

## 進め方

- ブランチの名前は `<type>/<slug>`、commit と PR のタイトルは `<type>: <description>` にする。type は feat / fix / refactor / docs / test / chore / perf / ci のどれか
- main への変更は、PR を作り、squash でマージする。PR のタイトルが、main の commit のタイトルになる。手順は `CONTRIBUTING.md` にある
- PR の本文は `/gl-kit:pr-description` で書く
- 規則は、同じ失敗が2回起きてから追加する。1回目は、規則ではなくテストを追加する
