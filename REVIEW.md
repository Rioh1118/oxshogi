# レビューの指針

AI のレビュー（Claude Code の Code Review、`/code-review`、GitHub Copilot のレビュー）と人のレビューが読む。ベースブランチの版が使われる。

## このリポジトリで失敗と呼ぶもの

- 壊れた入力で panic する。WASM ではインスタンスごと止まり、以後の呼び出しが全部失敗する
- 読めない行や手を、報告せずに落とす（`docs/requirements.md` の 3）
- 同じ入力に tsshogi と違う結果を返すのに、違いの一覧とテストに無い（`docs/requirements.md` の 2）
- 読んで同じ形式で書いたら中身が変わる（`docs/requirements.md` の 4）
- SFEN の文字列が変わる。obs-shogi が SFEN の文字列で保存と突き合わせをしている（`docs/requirements.md` の 16）
- 棋譜の中の位置が、読み直すと別の所を指す（`docs/requirements.md` の 5）
- コメントやテスト名が引く仕様の ID（`R-…`）が、`docs/spec/` の規定（R-REQ は `docs/legacy/requirements.md`）と食い違う
- 元のコードを持ち込んだのに `NOTICE.md` に元の表示が無い。tsshogi などの公式・提携と読める書き方
- やねうら王（GPL-3.0）など、MIT と両立しないライセンスのコードが混じる。定跡の読み手は「仕様を読んで書いた、コードは写していない」記録を冒頭に持つ（`docs/requirements.md` の 15）
- ライブラリがファイルやネットワークに触る。読み書きは文字列か、渡された `Read` / `Seek` に対して行う（`docs/requirements.md` の 19）
- WASM のパッケージに、USI のメッセージと手順・定跡が入る（`docs/requirements.md` の 20）
- モジュールが、`docs/architecture.md` の層で上にあるものを `use` する。根のモジュールが `legacy` を `use` する（形式の段の載せ替えの途中を除く）
- crate・層・モジュールの置き場・依存の向きを変えたのに、`docs/architecture.md` を直していない

## 見るもの

- この変更による正しさの問題（境界値、エラーの扱い、駒落ち、分岐、特殊な手）
- `docs/spec/` と `docs/requirements.md`、Issue の完了の条件との食い違い
- 公開 API の変更が、要件に書いた利用者の使い方（`docs/requirements.md` の 16〜20）を壊さないか

## 見ないもの

- 整形、import の順、lint が見ること（`scripts/verify.sh` が見る）
- 用語集の「使わない語」（`tools/repo-check` のテストが見る）。用語集に無い語の揺れは見る
- 好みの問題、代案を出すだけの指摘
- 次のパス: `crates/*/data/tests/`（棋譜の見本と期待値）、`docs/spec/99-sources.md`（一次資料の抜き書き）、`Cargo.lock`

## 出し方

- 冒頭に判定と、印ごとの件数を書く。指摘が無ければ「指摘なし」と書く
- 位置は `path:line`。ファイル名を推測しない
- 印は Important（マージ前に直す）、Nit（直す価値はあるがマージを止めない）、Pre-existing（この変更が原因でない）のどれか
- 指摘ごとに、起きること（入力と結果）、根拠（再現したか、どこまでコードを追ったか）、直し方を書く。根拠を書けない指摘は Important にしない
- Important と Nit を合わせて5件まで。超えた分は件数だけ書く
- Pre-existing はその PR では直さない

## 繰り返し

- 直した後のレビューは、前回からの差分だけを見る。同じ指摘を出し直さない
- 2周で止め、残りは人が判断する
