# やねうら王テキスト定跡 (.db) の読み取り

`oxshogi-book` の `read_yaneuraou_db`（`crates/oxshogi-book/src/yaneuraou_db/expand.rs`）が、ファイルを1行ずつ読むときの状態と動作を示す。

**この表は、読み取りの動作を、形式の実際の書かれ方と突き合わせるために置く。** 「その形式は実際にはどう書かれているか」という不具合の
指摘が続くとき、1件ずつ直しても、次の書き方でまた失敗する。そこで、行の種類を先に全部挙げ、**どの状態でその種類の行が来たらどうなるか**を
全部書く。

この文書は、obs-shogi の `docs/state-transitions/yaneuraou-db-parse.md`（版 `8645ca30`）を写し、この crate の名前と動作に合わせて
書き直したもの。obs-shogi は MIT ライセンスで、著作権は Rioh1118（`NOTICE.md`）。obs-shogi だけにある検査、テスト、ファイルには、
「obs-shogi の」と付ける。

## oxshogi-book での違い

| obs-shogi | oxshogi-book |
| --- | --- |
| `parse`（`expand.rs`） | `read_yaneuraou_db`（`crates/oxshogi-book/src/yaneuraou_db/expand.rs`） |
| `InvalidContent`（行の失敗） | `BookError::InvalidDbLine { line, reason }`。理由は `InvalidDbLineError` の値 |
| `InvalidContent`「局面が1つも無い」（H5） | `BookError::NoPositions` |
| `InvalidContent`「途中で切れている」（H4） | `BookError::Truncated { declared, read }` |
| `TooLarge`（H6） | `BookError::TooLarge { read_bytes }` |
| 上限の `MAX_LINE_BYTES`（H8）と `MAX_EXPANDED_BYTES`（H6） | `DbLimits` の `max_line_bytes` と `max_expanded_bytes`。呼び出し側が渡す |
| H0（ファイルの大きさ） | 検査しない。読む前に大きさが分かる呼び出し側が検査する |
| H7（`log::warn!`） | 記録しない。`ExpandedBook::last_line_terminated` で返す |
| 読めない欄の `log::warn!` | 記録しない。`ExpandedBook::dropped_fields` で返す |
| 不変条件3（失敗の文が、次にすることで終わる） | 次にすることは書かない。理由と位置を値で返し、利用者に見せる文は呼び出し側が作る |
| `BookKey` の検査（`to_book_key_in_file`） | `oxshogi` の SFEN の読み取りを使う。obs-shogi が拒否する、枚数の先頭の 0（`01P`）、0 枚（`0P`）、数字を含む手数の欄（`+1`）も、`oxshogi` が読むとおりに読む |
| 手数 | 局面の行の手数を `BookEntry::ply` に持つ（obs-shogi は捨てる）。同じ局面が2度書かれていれば、先の行の手数を持つ |

`SortedYaneuraouDb`（`sorted.rs`）は、局面の順に並んだファイルを、全体を読み込まずに引く。この表の対象ではない。行の種類の判定（E0〜E8）と
指し手の行の読み方には同じ関数を使うが、次の3つが違う。

- 失敗の位置を、行番号ではなくバイトの位置で返す
- `# NOE:` を使わず、H4 と H5 を検査しない
- 見つけた局面の行を、正規化せずに文字列のまま比べる

## 一次資料

**この文書に書くやねうら王本体（`yaneurao/YaneuraOu`）の行番号は、どれも `v9.40` のもの。** 版が変われば行番号もずれるので、書き足すときは
版も確認する。

| 出典 | 確認したこと |
| --- | --- |
| やねうら王 `source/book/book.cpp:314-320` | `#` と `//` の行を、**どの位置にあっても**読み飛ばす。`#YANEURAOU-DB` の行があるかは検査しない |
| 同 `:114-115` | `none`、`None`、`resign` は、**指し手でも応手でも**「指し手がない」を表す |
| 同 `:359`、`MemoryBook::insert`（`:166-183`）、`BookMoves::insert`（`:120-145`） | 同じ局面が再び現れたら、前の候補手に加える。同じ指し手は増やさず、**後の行で置き換え、採択回数だけを合計する**（`overwrite` の既定が `true`）。**この crate は先の行を残すので、動作が違う** |
| 同 `:422` | 「sfen 文字列は手駒の表記に揺れがある」 |
| 同 `:92-94`、`source/misc.cpp:1677-1680` | **採択回数の欄だけ**、欠けていれば `1` になる（`u64 move_count = 1`）。`none` や数値でない文字列なら `0` になる（`get_number` の `atoll`）。**評価値と深さは、欠けていても `none` でも `0`**（`:92-93`）。この crate は3つの欄を `optional_number` で読み、どちらの場合も `None` にする |
| [YaneuraOu-ScriptCollection CommonLib/YaneuraOuBookLib.py][yaneuraou-scriptcollection-booklib] の `count_yaneuraou_db_positions` | **`# NOE:N` の N は、`sfen ` で始まる行の数。** `# NOE:` がなければ、`sfen ` の行を数える |
| `user_book1.db`（peta_shock 系。無償で配布されている最大の定跡） | **493,157,464 B、2,252,118 局面、16,097,817 手、`# NOE:` なし。** 上限は、この実測を根拠に決めた。展開した後の大きさの見積もりは、`BYTES_PER_POSITION` と `BYTES_PER_MOVE` の `///` にだけ書く。2か所に書くと、片方が古くなるため |
| 確保するメモリのピークの実測（合成したデータ） | **見積もりは、定常の値ではなくピークに合わせる。`HashMap` と `Vec` が拡張した直後に測る**（拡張の前と後で、値が2倍近く違う）。1件あたりの値と根拠は、`BYTES_PER_POSITION` と `BYTES_PER_MOVE` の `///` にある。改行のない 2 GiB の1行だけのファイルでは、ピークが 4.32 GB になった（H8 の根拠） |
| [ShogiHome src/background/book/yaneuraou.ts][shogihome-yaneuraou] | 評価値と深さを省くとき、**`none` と書く**（`SCORE_NONE`、`DEPTH_NONE`）。v1.20.0 までは空の欄にしていた。「連続するスペースをまとめて読み込む」実装があるため、空の欄は非推奨になった。同じ局面が重なったら、minPly の側で**候補手を丸ごと置き換える**。この crate は、指し手ごとに先の行を残すので、置き換える単位も、残す側も違う |
| やねうら王 `source/misc.cpp:1621-1645` の `LineScanner::peek_text` | **やねうら王は、連続する空白を1つの区切りとして読む。この crate は、空白1つごとに区切る**（`splitn`）。結果が変わるのは、欄を空にして省いた v1.20.0 以前の ShogiHome の定跡だけ。書いた側は「欄を空けた」つもりなので、1つごとに区切る方が意図に合う |
| [ShogiHome src/tests/testdata/book/yaneuraou-no-header.db][shogihome-no-header-db] | **`#YANEURAOU-DB` の行がない `.db` を、開けることを確認する回帰テストの資料として持っている**（`index.spec.ts` の `sources`） |

## 状態

| 記号 | 条件 | 意味 |
| --- | --- | --- |
| S0 | `!body_started` | `#YANEURAOU-DB` の行も、局面の行も、まだ読んでいない |
| S1 | `body_started && current.is_none()` | `#YANEURAOU-DB` の行は読んだが、局面の行をまだ読んでいない |
| S2 | `body_started && current.is_some()` | 局面を読んでいる |

**S0 は「`#YANEURAOU-DB` の行をまだ読んでいない」という意味ではない。** この行はなくてもよいので、局面の行を読んだときも本体が
始まったと見なし（`body_started`）、S2 に進む。

候補手を溜める `buffered` に中身が入るのは、S2 だけである（S1 で指し手の行が来ると失敗する）。`flush` は、これを前提に、
`current` がなければ何もせずに戻る。

## 行の種類（イベント）

前後の空白を除いた行を `line` とする。上から順に判定し、最初に当てはまったものを、その行の種類にする。

| 記号 | 条件 |
| --- | --- |
| E0 | `line` が空 |
| E1 | `line` が `#YANEURAOU-DB` で始まる |
| E2 | `line` が `# NOE:` で始まり、続きを数として読める |
| E3 | `line` が `#` で始まる（E1、E2 以外。数として読めない `# NOE:` を含む） |
| E4 | `line` が `//` で始まる |
| E5 | `line` が `sfen `（`POSITION_PREFIX`。末尾に空白がある）で始まる |
| E6 | 先頭の欄が `ABSENT_MOVE`（`none`、`None`、`resign`） |
| E7 | 先頭の欄が `looks_like_a_move` を満たす |
| E8 | それ以外 |
| E9 | ファイルの終わり |

`sfen` とだけ書かれた行は E8 になる。

## 遷移表

`✓` は、そのセルを通るテストがあることを示す。失敗の `MoveBeforePosition`、`NotABookLine`、`NotAMove` は、`InvalidDbLineError` の値で、
行番号とともに `BookError::InvalidDbLine` に入る。

|  | S0（本体の前） | S1（局面なし） | S2（局面あり） |
| --- | --- | --- | --- |
| **E0** 空行 | 読み飛ばす ✓ | 読み飛ばす ✓ | 読み飛ばす ✓ |
| **E1** `#YANEURAOU-DB` | → S1 ✓ | 読み飛ばす ✓（2度目は注記と同じ） | 読み飛ばす ✓ |
| **E2** `# NOE:` | 数を覚えて、読み飛ばす ✓ | S0 と同じ ✓ | S0 と同じ ✓ |
| **E3** `#` の注記 | 読み飛ばす ✓ | 読み飛ばす ✓ | 読み飛ばす ✓ |
| **E4** `//` の注記 | 読み飛ばす ✓ | 読み飛ばす ✓ | 読み飛ばす ✓ |
| **E5** `sfen ` | 本体の始まりと見なす → S2 ✓ | → S2 ✓ | 溜めた候補手を `flush` で定跡に入れる → S2 ✓ |
| **E6** 指し手がないことを表す文字列 | `MoveBeforePosition` ✓ | S0 と同じ ✓ | 読み飛ばす（局面は数える）✓ |
| **E7** 指し手 | `MoveBeforePosition` ✓ | S0 と同じ ✓ | 候補手に加える ✓ |
| **E8** それ以外 | `NotABookLine` ✓ | S0 と同じ ✓ | `NotAMove` ✓ |
| **E9** ファイルの終わり | `NoPositions`（`# NOE:` があっても同じ）✓ | `flush` し、`# NOE:` の数と比べる（H4）。足りていれば `NoPositions`（H5）✓ | `flush` し、`# NOE:` の数と比べる（H4）✓ |

**E5 は、続きを局面として読めるかで、さらに分かれる。** 読めなければ、どの状態でも `InvalidDbLineError::InvalidPosition` になり、
**ファイル全体を拒否する** ✓。

**`#YANEURAOU-DB` の行があるかどうかで、失敗の理由を変えない。** 途中で切れて先頭の局面の行を失った定跡は、この行があれば S1 で、
なければ S0 で、同じ行に当たる。そのため、E6、E7、E8 の理由は、S0 と S1 で同じにする
（obs-shogi では、`before_any_position` の1か所で決める）。

**S0 の E6、E7、E8 は、意図して失敗にしている。** 別の形式のファイルに `.db` という名前を付けただけのものを、「0局面の定跡」として
開かないためである。開いてしまうと、空の定跡と見分けられない。

一方、**S0 でも、E5、注記（E2、E3、E4）、空行は受け入れる。** やねうら王は `#YANEURAOU-DB` の行を検査せず、この行のない `.db` も
実在する。拒否すると、「別の形式のファイルかもしれない」と案内しながら、誰が見てもやねうら王の局面の行を引用することになり、矛盾する。

**S0 の E5 で読んだ行は、捨ててはいけない。** 読み直せないため、`#YANEURAOU-DB` の行がない定跡だけ、先頭の1局面が消える。

### `✓` を守る検査はない

**テストを消しても、この表の `✓` は残る。** 表のセルとテストの対応を調べる検査は、この crate にはない。

obs-shogi でも、この表は検査の対象外だった。

- obs-shogi でセルとテストを突き合わせる Rust 側の検査は、`game-session.md` と `src/engine` の1組だけを見る（検査の一覧は、
  obs-shogi の CONTRIBUTING にある）
- obs-shogi の `yaneuraou_db/expand.rs` では、9か所のテストが `（表の (S0, E3)）` のようにセルを書いている。それを消しても、
  表の `✓` は変わらない

検査で守るなら、obs-shogi の `book-key-failures.md` のように、`✓` の隣にテストの名前を書く方法がある。そちらでは、
`src/__tests__/docsIdentifiers.ts` が、書かれた名前のテストが実在するかを調べる。

## ファイル全体に掛かる検査

行の種類とは別に、次の検査をする。**検査する時点は3つに分かれる。**

- 読む前: H0。1バイトも読まずに拒否する。obs-shogi だけにある
- 読んでいる間: H1、H2、H3、**H6**、**H8**。H6 は、局面の行と指し手の行の2か所で検査する。上限は、読み終える前に止めるためのものなので、
  最後の1回にまとめてはいけない
- 読んだ後: H4、H5、H7

| 記号 | 条件 | 結果 |
| --- | --- | --- |
| H0 | obs-shogi の `size > MAX_FILE_BYTES` | obs-shogi では `TooLarge` ✓。この crate では検査しない |
| H1 | 行を UTF-8 として読めず、空白を除いた先頭が `#` でも `//` でもない | `InvalidDbLineError::NotUtf8` ✓ |
| H2 | ファイルの先頭の3バイトが BOM | BOM を除いて読み進む ✓ |
| H3 | 行の終わりが `\r` か `\n` | 除く ✓ |
| H4 | `# NOE:` があり、`position_lines < declared` | `BookError::Truncated` ✓ |
| H5 | 局面が1つもない。局面の行が一度もないまま読み終えた場合も含む | `BookError::NoPositions` ✓ |
| H6 | 局面の数 × `BYTES_PER_POSITION` + 指し手の数 × `BYTES_PER_MOVE` が `max_expanded_bytes` を超える | `BookError::TooLarge` ✓。上限ではなく、読んだ量（`read_bytes`）を返す |
| H7 | 最後の局面か指し手の行が、改行で終わっていない（`!last_line_terminated`） | **拒否しない** ✓。`ExpandedBook::last_line_terminated` で返す |
| H8 | 1行が `max_line_bytes`（既定は 4 KiB）を超えても、改行が来ない | **注記なら**、残りを捨てて読み進む ✓。それ以外は `InvalidDbLineError::TooLong` ✓ |

**H4 で、`position_lines` の代わりに、まとめた後の局面の数を使ってはいけない。** `# NOE:` の数は `sfen ` の行の数で、まとめた後の局面の数は、
正規化して重複を除いた鍵の数である。まとめた後の数と比べると、持駒の書き方が揺れているだけの正しい定跡を、「途中で切れている」と
拒否する。利用者が何度取得し直しても、直らない。

**H5 を、`# NOE:` があるときだけの検査にしてはいけない。** `# NOE:0` と書いた 31 バイトのファイルは、`position_lines < 0` にならないため
H4 を通り、「0局面の定跡」として開けてしまう。

**H7 を拒否の理由にしない。** やねうら王は、末尾の改行を求めない（`misc.cpp:1133-1140` の `TextReader::read_line_simple`。ファイルの
終わりでも、`line_buffer` が空でなければ1行として返す）。改行がないだけの完全な定跡を拒否すると、不変条件1と3を同時に破る。
逆に、行の境目でちょうど切れたファイルは、H7 では分からない。行単位で書き出すプログラムが途中で止まると**必ず**行の境目で終わるので、
この場合は1件も検出できない。途中で切れたことを検出するのは、H4 だけである。

### obs-shogi の失敗の文

この crate は、理由を値で返す。利用者に見せる文を作るときは、obs-shogi の次の決め方が参考になる。

- H1: 「やねうら王テキスト定跡 (.db) として読めない（N行目に…）」と書き、**形式が違う可能性を先に伝える**。`.bin` のファイルの名前を
  `.db` に変えただけなら、取得し直しても直らないため
- H5: 局面の行がないまま終わったときも、終わった後に0件と分かったときも、**同じ文にする**。利用者から見れば、同じ状況のため
- H6: 「展開するとメモリに収まらない」と書き、**上限の値は出さない**。ファイルの大きさの上限より大きい値なので、並べると矛盾して見えるため
- H8: 「N行目が長すぎる」と書く

## 不変条件

1. **やねうら王が読める定跡は、この crate でも読める。** 例外は、下の表の9つだけである。

   **やねうら王は、中身を理由に失敗することがない。** `#` と `//` の行を捨て、`sfen ` の行を検証せずに鍵にし、それ以外の行を、失敗しない
   `BookMove::from_string` に渡す。局面より先の指し手は、何も知らせずに捨てる（`book.cpp:355-357` の
   `if (sfen.size() == 0) continue;`）。つまり、「やねうら王が読める」のは「`sfen ` の行が1本でもあるファイル全部」なので、
   **中身を理由に拒否すると、どれもやねうら王との差になる**。差は次の9つで、それぞれに理由を持つ。

   | 差 | 拒否する理由 |
   | --- | --- |
   | (S0/S1, E6/E7) 局面より先の指し手 | やねうら王は読み飛ばす。知らせずに捨てると、途中で切れたファイルが、「その手だけ引けない定跡」として開く |
   | (S0/S1, E8) 局面でも指し手でもない行 | 別の形式のファイルが「0局面の定跡」として開き、空の定跡と見分けられない |
   | (S2, E8) 指し手として読めない行 | やねうら王は `BookMove::from_string` に渡すだけで、失敗しない。この crate は、**1行のためにファイル全体を拒否する**。指し手の位置に別のファイルの断片があるなら、ほかの行も信用できないため。数値の欄が読めないときは拒否しない。欄を1つ捨てても、候補手は残るため |
   | `sfen ` の行を局面として読めない | やねうら王では、その1件が引けないだけで済む。この crate は、**ファイル全体**を拒否する。壊れた局面の行があるファイルは、ほかの行も信用できないため |
   | H1 注記でない行が UTF-8 でない | 文字列を復元できない。読み進めても、候補手が壊れる |
   | H8 注記でない行が 4 KiB を超える | 確保するメモリの上限（不変条件4）。注記なら、捨てて読み進む |
   | H4 局面の行が `# NOE:` の数より少ない | 途中で切れたファイルを知らせずに開くと、利用者は「この局面は定跡にない」と受け取る |
   | H5 局面が1つもない | やねうら王は、0件の定跡として成功する。拒否するのは、途中で切れたダウンロードを「0局面の定跡」として開かないため。**利用者が自分で作れる形でもある**ので、obs-shogi の文は、原因を1つに決め付けず、直す方法として「取得し直す」を挙げない |
   | H0 ファイルが大きすぎる | 確保するメモリの上限（不変条件4）。obs-shogi だけにある |

   **`#YANEURAOU-DB` の行がないことは、拒否の理由にしない。** この行のない `.db` は実在する（ShogiHome は、`yaneuraou-no-header.db` を、
   開けることを確認する回帰テストの資料にしている）。注記、空行、書き方の揺れでも拒否しない。

2. **候補手の `usi_move` は、`ABSENT_MOVE` でない、短い ASCII の文字列だけになる。** 紛れ込んだ日本語、HTML、長い文字列と、`sfen` は、
   候補手にならない。obs-shogi では、`lookup` が返す `usi_move` に当たる。

   **盤に適用できることは保証しない。** `looks_like_a_move` は形だけを見るので、`+`、`*`、`0`、`win` のような文字列も通る。その1行だけの
   定跡を作ると、候補手の先頭、つまり最善手の位置に入る。指し手の文法まで調べると、この crate が知らない書き方をした定跡を、
   ファイルごと拒否することになり、不変条件1と合わない。**`usi_move` を盤に渡す側は、検査済みの指し手として扱ってはいけない**
   （obs-shogi の #311）

3. **失敗の文は、必ず「次に何をすればよいか」で終わる。** obs-shogi の条件で、この crate では呼び出し側が受け持つ。
   ファイルが正しいのに拒否することも、あってはならない。案内のとおりにしても直らないため

4. **確保するメモリは、3つの上限で抑える。** ファイルの大きさ（H0）、1行の長さ（H8）、展開した後の大きさの見積もり（H6）である。
   **どれか1つでも欠けると、抑えられない入力が残る。** この crate は H0 を検査しないので、呼び出し側が検査する。
   - ファイルの大きさだけを調べると、1文字の指し手の行で埋めたファイルを止められない
   - **H8 がないと、改行を1つも含まないファイルを止められない。** H6 は、行を受け入れた後にしか検査しない。実測では、ピークが
     4.32 GB になった
   - **H6 は、局面と指し手の両方を数える。** 片方しか数えないと、もう片方だけのファイル（`sfen ` の行だけ、または指し手だけ）を
     止められない

## 照合

- 不変条件1: S0 の E3 と E4 のセル ✓。局面の書き方が揺れている定跡が、H4 で拒否されないこと ✓
  （`a_book_with_duplicate_positions_is_not_mistaken_for_a_truncated_one`）
- 不変条件2: S2 の E6 のセル ✓（`an_absent_move_spelling_is_not_a_candidate`）。S2 の E8 のセル ✓
  （`text_that_is_not_a_move_is_rejected`）
- 不変条件3: この crate にはテストがない。obs-shogi では、`every_failure_ends_with_something_the_user_can_do` が、失敗の分岐を並べて、
  次にすることで終わるかをまとめて調べる ✓。**obs-shogi で分岐を増やしたら、その一覧にも加える。** 個々のテストは自分が見たい語しか
  調べないので、次にすることの案内が消えても、大半は成功したままになる
- 不変条件4: H6 ✓、H8 ✓。H0 は obs-shogi で ✓。既定の上限で実在する最大の定跡を読めることは、`limits.rs` の `mod tests` にある
  コンパイル時の assert が調べる ✓。既定の上限が、その定跡の見積もりの2倍以下になると、`cargo test` が止まる。`mod tests` の中にあるので、
  `cargo build` では調べない

## 埋まっていないセル

- **H6 の既定の上限の境目**: テストは、`DbLimits` に小さい上限を渡して境目を調べている（obs-shogi では `parse_limited`）。
  **既定の上限（obs-shogi では `MAX_EXPANDED_BYTES`）そのものでは、一度も実行していない。** その大きさの入力を作るテストは、現実的でない。
  H0 は、obs-shogi の `formats.rs` の `check_file_size` に大きさを引数で渡せるので、`MAX_FILE_BYTES` ちょうどと、1 大きい値の両方を
  調べている
- **1件あたりの見積もり（`BYTES_PER_POSITION`、`BYTES_PER_MOVE`）が、実測と合っているか**: 自動では調べられない。合わなくなると、
  上限の値と、実際に使うメモリの量がずれる

## この表を消さないこと

**空のセルを消すと、表を作っただけで安心してしまう。** コードの上では同じ経路を通るセルでも、テストが通っていなければ、空のまま残す。

[shogihome-yaneuraou]: https://github.com/sunfish-shogi/shogihome/blob/v1.29.0/src/background/book/yaneuraou.ts
[shogihome-no-header-db]: https://github.com/sunfish-shogi/shogihome/blob/v1.29.0/src/tests/testdata/book/yaneuraou-no-header.db
[yaneuraou-scriptcollection-booklib]: https://github.com/yaneurao/YaneuraOu-ScriptCollection/blob/fd66f6b08bb7e6237b6404d618e71d1a1c7a8a97/CommonLib/YaneuraOuBookLib.py
