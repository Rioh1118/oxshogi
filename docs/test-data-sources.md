# テストの題材の出所

`crates/oxshogi/data/tests/` の棋譜は、どれも shogi-kifu-converter の作者が 2022 年に足したもので、fork の履歴ごと取り込んだ。
足した commit は、`git log --follow --diff-filter=A -- <ファイル>` で引ける。
shogi-kifu-converter のリポジトリには、棋譜ごとの出所とライセンスの記録が無い（2026-12-13 に README と `data/` の一覧を見た）。
下の「出所」は、棋譜の冒頭のコメントと見出しから読んだもの。

棋譜ごとの `.json` は、同じ名前の棋譜を JKF にしたもの。`.kifu`・`.ki2u` は、同じ名前の `.kif`・`.ki2` を UTF-8 で書いたもの。
`crates/oxshogi/data/tsshogi*` の期待値は、下の棋譜を tsshogi に読ませた出力を含む。
どれも crate のパッケージには入らない（各 crate の `Cargo.toml` の `include`）。

| ファイル | 出所 | ライセンス |
| --- | --- | --- |
| `csa/floodgate.csa` | floodgate（コンピュータ将棋の対局場）の対局 `wdoor+floodgate-300-10F+10b_n003_1060+40b_n007_1050Ti+20210405160009` | 分からない |
| `csa/WCSC32_F7_NBS_DLS.csa` | 第32回世界コンピュータ将棋選手権の対局（NBS 対 DLS、2022-05-05）。読み筋のコメントを含む | 分からない |
| `csa/v22.csa` | CSA 標準棋譜ファイル形式 V2.2 の仕様書の例（`http://www2.computer-shogi.org/protocol/record_v22.html`） | 分からない |
| `csa/tsumeshogi.csa` | 詰将棋「行き詰まり」（看寿賞 平成元年短編賞）。冒頭に全日本詰将棋連盟のページの URL がある | 分からない |
| `csa/initial_*.csa`（7つ） | 平手と駒落ちの初期局面だけ。対局者名は `player0`・`player1` | 分からない（作品と言える中身は無い） |
| `ki2/4.ki2` | 四枚落ちの対局。対局者は YaneuraOu NNUE 7.63 どうし | 分からない |
| `ki2/simple.ki2` | 見出しも対局者名も無い平手の対局 | 分からない |
| `kif/everyday_20211107.kif`、`kif/everyday_20220604.kif` | 日本将棋連盟のサイトの「毎日詰将棋」（冒頭に `https://www.shogi.or.jp/tsume_shogi/everyday/` の URL がある） | 分からない |
| `kif/oui202106290101.kif` | 第62期王位戦七番勝負 第1局（2021-06-29・30）の中継の棋譜。日本将棋連盟の中継ブログの記事の URL と、中継の解説の文を多く含む | 分からない |
| `kif/example.kif` | 柿木将棋の KIF 形式の説明のページの例（`http://kakinoki.o.oo7.jp/kif_format.html`） | 分からない |
| `kif/piyo-shogi_KY.kif` | ぴよ将棋w で指した香落ちの対局（2022-07-29、AI どうし） | 分からない |
| `kif/Shogidokoro.kif` | 将棋所で指した対局（Lesserkai 1.5.0 どうし） | 分からない |
| `kif/forks.kif`、`kif/empty.kif` | 将棋所で書いた、分岐の見本と空の棋譜 | 分からない |

## ほかの題材

| ファイル | 出所 | ライセンス |
| --- | --- | --- |
| `crates/oxshogi/data/specification/json-kifu-format.schema.json` | json-kifu-format の JSON スキーマ（版 `e88122f`） | MIT（[NOTICE.md](../NOTICE.md)） |
| `crates/oxshogi-usi/data/engines/*.usi.txt` | obs-shogi のテストの見本 | MIT（[NOTICE.md](../NOTICE.md)） |
| `crates/oxshogi/data/tsshogi*` | tsshogi 2.3.4 の出力 | MIT（[NOTICE.md](../NOTICE.md)） |
