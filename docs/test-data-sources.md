# テスト用の棋譜の出所

`crates/oxshogi/data/tests/` にある棋譜の出所とライセンスの記録である。

「自作の題材」の節にあるもの以外は、shogi-kifu-converter の作者が 2022 年に追加した棋譜で、fork の履歴と一緒に取り込んだ。
追加した commit は、`git log --follow --diff-filter=A -- <ファイル>` で調べられる。ただし、2026-12-13 に追加した自作の題材では、名前や内容が似ている元の棋譜の履歴をたどり、2022 年の commit が表示されることがある。
shogi-kifu-converter のリポジトリには、棋譜ごとの出所とライセンスの記録がない（2026-12-13 に README と `data/` の一覧を確認した）。
次の表の「出所」は、棋譜の冒頭のコメントと見出しから判断した。

- 拡張子が `.json` のファイルは、同じ名前の棋譜を JKF に変換したもの
- 拡張子が `.kifu` と `.ki2u` のファイルは、同じ名前の `.kif` と `.ki2` を UTF-8 に変換したもの
- `crates/oxshogi/data/expected/` の期待値は、これらの棋譜を読んだ結果を含む
- どのファイルも、公開する crate のパッケージには含まれない（各 crate の `Cargo.toml` の `include`）

| ファイル | 出所 | ライセンス |
| --- | --- | --- |
| `csa/floodgate.csa` | コンピュータ将棋の対局サーバー floodgate の対局 `wdoor+floodgate-300-10F+10b_n003_1060+40b_n007_1050Ti+20210405160009` | 不明 |
| `csa/WCSC32_F7_NBS_DLS.csa` | 第32回世界コンピュータ将棋選手権の対局（NBS 対 DLS、2022-05-05）。読み筋のコメントを含む | 不明 |
| `csa/v22.csa` | CSA 標準棋譜ファイル形式 V2.2 の仕様書の例（`http://www2.computer-shogi.org/protocol/record_v22.html`） | 不明 |
| `csa/initial_*.csa`（7つ） | 平手と駒落ちの開始局面だけの棋譜。対局者名は `player0` と `player1` | 不明（著作物と言える内容はない） |
| `ki2/4.ki2` | 四枚落ちの対局。対局者はどちらも YaneuraOu NNUE 7.63 | 不明 |
| `ki2/simple.ki2` | 見出しと対局者名のない平手の対局 | 不明 |
| `kif/example.kif` | 柿木将棋の KIF 形式の説明ページの例（`http://kakinoki.o.oo7.jp/kif_format.html`） | 不明 |
| `kif/piyo-shogi_KY.kif` | ぴよ将棋w の香落ちの対局（2022-07-29、AI どうし） | 不明 |
| `kif/Shogidokoro.kif` | 将棋所の対局（対局者はどちらも Lesserkai 1.5.0） | 不明 |
| `kif/forks.kif`、`kif/empty.kif` | 将棋所で作った、分岐の例と空の棋譜 | 不明 |

## 自作の題材

oxshogi のために作った棋譜である。局面と指し手は、oxshogi の合法手と詰みの判定で確認した。対局者、日時、場所は架空のもの、コメントは架空のものか、作者が書いたものである。
ライセンスは、すべて oxshogi と同じ MIT である。

| ファイル | 内容 |
| --- | --- |
| `kif/commented_game.kif` | 104 手の平手の対局。固定した種の乱数で、合法手から指し手を選んだ。Kifu for Windows の形式の見出し、消費時間、投了、多くのコメントを含む。コメントには、空行、行末に半角空白がある行、長い行がある。文字コードは Shift_JIS、改行は CRLF |
| `kif/tsume_lance.kif` | 5手詰の局面と、受けの変化1つ。変化の中に2行のコメントがある |
| `kif/tsume_bishop.kif` | 5手詰の局面と、受けの変化（玉が逃げる手と合駒）。途中で中断する変化もある |
| `csa/tsumeshogi.csa` | 3手詰の局面。`P-00AL` で、残りの駒を後手の持ち駒にする。2手目は合駒。盤面の行に、成った駒（と金と馬）がある |

次の棋譜は、出所が分からず、著作物を含む可能性があったため、2026-12-13 に自作の題材に置き換えた。元の棋譜は git の履歴に残っている。

- 中継の解説文を含む、タイトル戦の棋譜（`kif/oui202106290101.kif`）
- 日本将棋連盟のサイトの「毎日詰将棋」2つ（`kif/everyday_20211107.kif`、`kif/everyday_20220604.kif`）
- 看寿賞を受賞した詰将棋（置き換える前の `csa/tsumeshogi.csa`）

同じ日に、関数の呼び出しの期待値（`crates/oxshogi/data/expected/calls/`）の入力にあった実在の棋士の名前と、中継の見出しの語句も、架空のものに置き換えた。

## ほかのテストデータ

| ファイル | 出所 | ライセンス |
| --- | --- | --- |
| `crates/oxshogi/data/specification/json-kifu-format.schema.json` | json-kifu-format の JSON スキーマ（版 `e88122f`） | MIT（[NOTICE.md](../NOTICE.md)） |
| `crates/oxshogi-usi/data/engines/*.usi.txt` | obs-shogi のテスト用のデータ | MIT（[NOTICE.md](../NOTICE.md)） |
| `crates/oxshogi/data/expected/` | 元にしたライブラリの出力から作り、oxshogi の結果で書き直したもの | MIT（[NOTICE.md](../NOTICE.md)） |
