# テストの題材の出所

`crates/oxshogi/data/tests/` の棋譜は、下の「自作の題材」を除き、どれも shogi-kifu-converter の作者が 2022 年に足したもので、fork の履歴ごと取り込んだ。
足した commit は、`git log --follow --diff-filter=A -- <ファイル>` で引ける。ただし自作の題材では、同じ名前か似た中身の元の題材の履歴をたどり、2022 年の commit を返すことがある。自作の題材を足したのは 2026-12-13。
shogi-kifu-converter のリポジトリには、棋譜ごとの出所とライセンスの記録が無い（2026-12-13 に README と `data/` の一覧を見た）。
下の「出所」は、棋譜の冒頭のコメントと見出しから読んだもの。

棋譜ごとの `.json` は、同じ名前の棋譜を JKF にしたもの。`.kifu`・`.ki2u` は、同じ名前の `.kif`・`.ki2` を UTF-8 で書いたもの。
`crates/oxshogi/data/expected/` の期待値は、下の棋譜を読んだ結果を含む。
どれも crate のパッケージには入らない（各 crate の `Cargo.toml` の `include`）。

| ファイル | 出所 | ライセンス |
| --- | --- | --- |
| `csa/floodgate.csa` | floodgate（コンピュータ将棋の対局場）の対局 `wdoor+floodgate-300-10F+10b_n003_1060+40b_n007_1050Ti+20210405160009` | 分からない |
| `csa/WCSC32_F7_NBS_DLS.csa` | 第32回世界コンピュータ将棋選手権の対局（NBS 対 DLS、2022-05-05）。読み筋のコメントを含む | 分からない |
| `csa/v22.csa` | CSA 標準棋譜ファイル形式 V2.2 の仕様書の例（`http://www2.computer-shogi.org/protocol/record_v22.html`） | 分からない |
| `csa/initial_*.csa`（7つ） | 平手と駒落ちの初期局面だけ。対局者名は `player0`・`player1` | 分からない（作品と言える中身は無い） |
| `ki2/4.ki2` | 四枚落ちの対局。対局者は YaneuraOu NNUE 7.63 どうし | 分からない |
| `ki2/simple.ki2` | 見出しも対局者名も無い平手の対局 | 分からない |
| `kif/example.kif` | 柿木将棋の KIF 形式の説明のページの例（`http://kakinoki.o.oo7.jp/kif_format.html`） | 分からない |
| `kif/piyo-shogi_KY.kif` | ぴよ将棋w で指した香落ちの対局（2022-07-29、AI どうし） | 分からない |
| `kif/Shogidokoro.kif` | 将棋所で指した対局（Lesserkai 1.5.0 どうし） | 分からない |
| `kif/forks.kif`、`kif/empty.kif` | 将棋所で書いた、分岐の見本と空の棋譜 | 分からない |

## 自作の題材

oxshogi のために作った題材。局面と手は、oxshogi の合法手と詰みの判定で確認した。対局者・日時・場所・コメントは架空か、作った人が書いたもの。

| ファイル | 中身 | ライセンス |
| --- | --- | --- |
| `kif/commented_game.kif` | 104 手の平手の対局。手は、決まった種の乱数で合法手から選んだ。Kifu for Windows の形の見出し、消費時間、多くのコメント（空の行、末尾に半角の空白がある行、長い行を含む）、投了を持つ。Shift_JIS と CRLF | oxshogi と同じ（MIT） |
| `kif/tsume_lance.kif` | 5手詰の局面と、受けの変化1つ。変化の中に2行のコメントがある | oxshogi と同じ（MIT） |
| `kif/tsume_bishop.kif` | 5手詰の局面と、受けの変化（玉が逃げる手と合駒）、途中で中断する変化 | oxshogi と同じ（MIT） |
| `csa/tsumeshogi.csa` | 3手詰の局面（`P-00AL` で残りの駒を後手の持ち駒にする）。2手目が合駒。盤面の行に成駒（と金・馬）がある | oxshogi と同じ（MIT） |

2026-12-13 に、出所が分からず著作物を含みうる次の題材を、上の自作の題材に替えた。元の題材は git の履歴に残る。

- 中継の解説の文を含む、タイトル戦の棋譜（`kif/oui202106290101.kif`）
- 日本将棋連盟のサイトの「毎日詰将棋」2つ（`kif/everyday_20211107.kif`、`kif/everyday_20220604.kif`）
- 看寿賞の受賞作の詰将棋（`csa/tsumeshogi.csa` の元の中身）

同じ日に、呼び出しの期待値の入力（`crates/oxshogi/data/expected/calls/`）にあった実在の棋士の名前と、中継の見出しの句も、架空のものに替えた。

## ほかの題材

| ファイル | 出所 | ライセンス |
| --- | --- | --- |
| `crates/oxshogi/data/specification/json-kifu-format.schema.json` | json-kifu-format の JSON スキーマ（版 `e88122f`） | MIT（[NOTICE.md](../NOTICE.md)） |
| `crates/oxshogi-usi/data/engines/*.usi.txt` | obs-shogi のテストの見本 | MIT（[NOTICE.md](../NOTICE.md)） |
| `crates/oxshogi/data/expected/` | 元にしたライブラリの出力を元にし、oxshogi の結果で書き直したもの | MIT（[NOTICE.md](../NOTICE.md)） |
