# テストの資料

## apery-wcsc28-book.bin

Apery の配布物の定跡。`tests/apery_bin.rs` と `tests/no_panic.rs` が読む。crate のパッケージには入れない。

- 出所: https://github.com/HiraokaTakuya/apery/releases の `WCSC28`（2018-05-06）の `apery_wcsc28.zip` の中の
  `apery_wcsc28/bin/book/20180505/book.bin`。手を加えずに置いた
- 大きさ: 16,544 バイト（1,034 項目、1,029 局面）
- SHA-256: `a18f9b7531869a2f33b4eb1751aacef2cfa8b18de26460a811c4423872123bfa`
- 許諾: 同じ zip の `apery_wcsc28/bin/Readme.txt`。Apery のソースは GPL-3.0 だが、`bin/` のデータには、次の許諾の文が
  付いている

  > Apery の評価関数、定跡などのバイナリデータです。
  > ソースコードとは別に保存することにしています。
  >
  > これらのバイナリデータは自由にご利用下さい。
  > 改変、再配布に関しても自由におこなって頂いて構いません。
  > ただし、これらのデータを用いてコンピュータ将棋の大会等に出る際には、
  > 大会のルールが優先される場合がありますので、ルールを確認した上でご利用なさって下さい。
  >
  > 平岡 拓也

## shogigui01.sbk・shogigui02.sbk

ShogiGUI が書いた定跡（`.sbk`）。`tests/shogigui_sbk.rs`・`src/shogigui_sbk/tests.rs`・`tests/no_panic.rs` が読む。crate の
パッケージには入れない。

- 出所: ShogiHome（https://github.com/sunfish-shogi/shogihome 、MIT）の版 `0265a81b` の `src/tests/testdata/book/` にある同じ名前の
  ファイル。手を加えずに置いた
- 大きさ: `shogigui01.sbk` は 69 局面・69 手、`shogigui02.sbk` は 132 局面・142 手
- SHA-256: `shogigui01.sbk` は `935c9e00d7d4b547bcc47374968d862e8f3e2ee7ffa23f5603e091d2a5940c2e`、`shogigui02.sbk` は
  `a8e5ebc82bbb7e804fad1338f71896179d16e4019aa8240ebbad5b592811af26`
- ShogiGUI が書いたと見る根拠: どの局面にも、ShogiGUI だけが求める局面のハッシュ（`BoardKey`・`HandKey`）に 0 でない値がある。
  ShogiGUI の外の書き手（BookConv・ShogiHome）は 0 を書く
- 許諾: MIT。著作権の表示は `NOTICE.md` の ShogiHome の節
