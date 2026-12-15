# oxshogi

将棋の棋譜とルールを扱う Rust のライブラリ。棋譜の読み書き・棋譜の木・表記・ルールに USI と定跡を足した公開の OSS で、第一の利用者はデスクトップアプリ obs-shogi（Tauri v2）。
crate は `oxshogi`（棋譜・ルール・USI の表記）、`oxshogi-usi`（USI のメッセージと手順）、`oxshogi-book`（定跡）、`oxshogi-wasm`（`oxshogi` だけの JS へのラッパー）に分ける。どれもある。ほかに、文書とコメントの検査だけを持つ crate `tools/repo-check` がある（公開しない）。
履歴は shogi-kifu-converter-obsshogi の v0.6.1 から始まる。取り込んだ読み書きは、新しく書いた読み手と書き手へ移し終え、消した（`docs/architecture.md` の「取り込んだ読み書きを消したこと」）。

## 検証（変更後に必ず実行）

```bash
bash scripts/verify.sh            # コマンドの正本。CI も commit の検査もこれを呼ぶ
bash .claude/hooks/verify-gate.test.sh   # commit の検査自身の表。hook を触ったとき
bash scripts/build-wasm.sh        # WASM のパッケージ。oxshogi-wasm・公開の型・依存を触ったとき（CI も走らせる）
bash scripts/test-wasm32.sh       # oxshogi のテストを wasm32 で。CI も走らせる
bash scripts/check-package.sh     # crates.io に出す crate のパッケージと dry-run。Cargo.toml・依存・LICENSE・NOTICE.md を触ったとき
```

WASM の2つは commit の検査が走らせない（wasm-bindgen-cli・wasmtime・Node が要る）。要るものは各スクリプトの冒頭にある。

`git commit` は `.claude/hooks/verify-gate.sh` が横取りし、変えたファイルの種類で上を走らせる。落ちれば commit が止まる。止まったら直す。
通るテストの数は `scripts/test-count-floor` の床を下回ると落ちる。テストを消すなら、床を下げる commit に何をなぜ消したかを書く。

## 正本

| 何の正本か | 場所 |
| --- | --- |
| ライブラリの要件 | `docs/requirements.md` |
| 設計の判断と判断ログ | `docs/decisions.md` |
| 構成（crate、モジュールの置き場、依存の向き） | `docs/architecture.md` |
| 形式・表記・手合割の仕様（R-… の ID） | `docs/spec/` |
| 用語（語、使わない語、名前の決め方、動詞の意味） | `docs/glossary.md` |
| 回帰のテストの期待値（書き直し方は `CONTRIBUTING.md`） | `crates/oxshogi/data/expected/` |
| JS に出す名前 | `crates/oxshogi-wasm/js/js-names.json` |
| converter の時点の要件（R-REQ）・判断（D…）・ずれ（GAP-…）の記録 | `docs/legacy/`。新しく足さない |
| 作業の単位 | GitHub の Issue |

- 挙動に迷ったら実装ではなく `docs/spec/` を読む。書いていないことは「まだ調べていない」。一次資料に当たらずに `docs/spec/` へ書き足さない
- `docs/spec/` の規定と `docs/legacy/` の判断は converter の時点のもの。`docs/requirements.md` や期待値と食い違ったら、黙ってどちらかに寄せず Issue で決める。obs-shogi の振る舞いが変わる選択は人に聞く
- 振る舞いを変えるときは、期待値を書き直し（`CONTRIBUTING.md` の「期待値を書き直す」）、振る舞いを変えたコードと同じ commit の本文に理由を書く。期待値の差分が、変えると決めた所だけであることを見る

## 公開の OSS であること

- 名前と説明で、元にしたプロジェクト（`NOTICE.md` に並べたもの）とその作者の公式のもの、提携しているものと読める書き方をしない。「〜と互換」「〜を元にした」は書いてよい
- 元のコードを持ち込んだら、`NOTICE.md` に元と著作権の表示を足す。ライセンスを確認できないコードは持ち込まない
- やねうら王（GPL-3.0）のコードは写さない。定跡の読み手は、仕様を読んで書いたという出典の記録を冒頭に持つ。写したコードが混じっていると分かったら止めて報告する
- ライブラリはファイル・ネットワーク・プロセスに触らない。文字列か、渡された `Read` / `Seek` に対して読み書きする。workspace のルートの `clippy.toml` が、`std::fs`・`std::net`・`std::process` などへの入口を並べ、全部の crate で止める（ユニットテスト・examples・benches は外してある）。標準入出力と `unsafe` で作るファイル記述子は並べていないので、レビューで見る
- 個人の手元のキット（`/gl-kit:…` の skill）は非公開。名前で呼ぶのはよいが、本文をこのリポジトリへ写さない

## 実装

コードを変える前に `/gl-kit:implement` を読む。レビューの基準と出力の形は `REVIEW.md`。判断点は `/gl-kit:decide` で決め、残す判断は `docs/decisions.md` の判断ログへ書く。

新しい型やモジュールの置き場と、`use` してよい向きは `docs/architecture.md`。crate・層・依存の向きを変えたら、同じ PR でそれを直す。

**入力から届く経路で panic しない。** WASM では panic がインスタンスごと止め、Tauri ではアプリが落ちる。`lib.rs` の lint と `clippy.toml` が止めるので、外すときは理由を書く。

## 既知の落とし穴

- `moves[0]` は指し手ではない。初期局面のコメントの枠で、指し手は添字 1 から（R-JKF-001）
- 駒落ちでは1手目が後手（上手）。手数の偶奇だけで手番を決めると全部入れ替わる（R-RULE-006）
- KIF は打に必ず「打」を付け「不成」を書かない。KI2 は逆（R-KIF-006、R-NOT-003、R-NOT-005）
- `forks[k][0]` はその手の代替で、次の手ではない（R-JKF-004）
- 反則手が記録された棋譜は正常な入力。合法性で読み込みを弾かない（R-RULE-002）

## テストの現状

件数をここに書かない。現在値は `bash scripts/verify.sh` の `passed N tests` で見る。
緑は「テストしている範囲が壊れていない」以上を意味しない。

## 名前とコメント

言えることは、先に名前・型・テストで言う。コメントに残すのは、それらで言えない「なぜ」だけ。判定は `/gl-kit:readable-code`、名前を決める手順は `/gl-kit:naming`。

- 名前: `docs/glossary.md` の語と「名前の決め方」で Rust の名前を作る。動詞は同じ文書の「動詞」の表の意味で使う。JS に出す名前は `crates/oxshogi-wasm/js/js-names.json` に並べる
- 語: `docs/glossary.md` の語で書く。同じ概念に別の語を足さない
- 型: 取りうる値は型で絞る（enum、newtype）。コメントで「〜のときは来ない」と書かない
- テスト: 振る舞いの約束はテストの名前で書く。コメントで約束を繰り返さない
- 仕様に根拠がある判断には `docs/spec/` の ID を書く（`// R-KIF-006: KIF は不成を書かない`）
- 変更の経緯を書かない。経緯は git と PR に残る
- `TODO` は Issue 番号を付ける（`// TODO(#123): …`）。公開 API には `///` を付け、エラーの意味を書く
- コメントと `///` は日本語で書く。将棋の表記（`打`、`同`）と、外部の仕様の語（USI の `position`、JKF の `forks`、SFEN）はそのまま書く

## 進め方

- ブランチは `<type>/<slug>`、commit と PR のタイトルは `<type>: <description>`（type: feat/fix/refactor/docs/test/chore/perf/ci）
- main には PR で入れ、squash でマージする。PR のタイトルがそのまま main の commit になる。手順は `CONTRIBUTING.md`
- PR の本文: `/gl-kit:pr-description`
- 同じ失敗を2回するまでルールを足さない。1回目はルールではなくテストを書く
