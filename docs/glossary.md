# 用語集

oxshogi の用語の正本。同じ概念を同じ語で書くための表と、Rust の名前を作る決め方を持つ。
**新しい語は、コードより先にここへ足す。** 中身は語の定義だけで、仕様は [spec/](spec/)、設計の判断は [decisions.md](decisions.md) にある。

**「使わない語」の列に書いた語は、検査が文書とコメントで止める**（`tools/repo-check`、`scripts/verify.sh` の `cargo test`）。列に書くのは、どこで使っても誤りになる語だけ。「」とバッククォートの中は語への言及なので数えない。`docs/legacy/`、crate のテストのデータ（`crates/*/data/`）、この文書は見ない。

- 日本語は、このリポジトリの文書が使ってきた語を選ぶ
- 開発の語は、開発者が口に出して言う語にする。迷ったら日本語の公式文書（Rust、Pro Git、MDN）が使う語を選ぶ。カタカナのままで通じる語（テスト、ブランチ、スレッド、リクエスト、ルート、ラッパー）を訳さず、漢字1字も当てず、比喩にも置き換えない。開発の語の表と根拠は、同じ作者の obs-shogi の `CONTEXT.md` から移した。根拠の調査は [obs-shogi の `research/dev-terms/`](https://github.com/Rioh1118/obs-shogi/tree/65c81b287d950e49f13616e4e32b9f32eb403281/research/dev-terms) にある
- `docs/legacy/` は converter の時点の語で書かれている。ここの語は当てない

## 表の列

| 列 | 書くもの |
| --- | --- |
| 語 | 文書とコメントで書く日本語 |
| コードの名前 | JS の API（`oxshogi-wasm`）が使う形の名前。Rust の名前は、これを下の「名前の決め方」で直したもの。コードに出ない語は `—` |
| 意味 | 1文の定義 |
| 使わない語 | 同じ意味で使わない語 |

JS に出す名前の一覧は `crates/oxshogi-wasm/js/js-names.json` にある。

## 将棋の語

### 駒と盤

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| 先手・後手 | `Color`（`BLACK`・`WHITE`） | 先に指す側と後に指す側 | — |
| 手番 | `Position.color` | 次に指す側 | — |
| 上手・下手 | — | 駒落ちで駒を落とす側と落とされる側 | — |
| マス目 | `Square` | 盤の1マス。筋（`file`）と段（`rank`）で指す | — |
| 駒の種類 | `PieceType` | 先後を含まない駒の種類。成った駒は別の種類 | — |
| 駒 | `Piece` | 先後を含む駒 | — |
| 持ち駒 | `Hand` | 片方の対局者が盤の外に持つ駒 | — |
| 盤面 | `Board` | 81 マスと、そこにある駒 | — |
| 局面 | `Position` | 盤面・両者の持ち駒・手番の組 | — |

**上手・下手と先手・後手は別の軸。** 駒落ちでは上手が後手、下手が先手で、上手が先に指す（R-HC-001、R-RULE-006）。

### 指し手と棋譜

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| 指し手 | `Move` | 駒を動かすか打つ1手 | — |
| 移動元・移動先 | `from`・`to` | 駒が動く前と後のマス目 | — |
| 打つ | `from` が `PieceType` | 持ち駒を盤に置くこと | — |
| 成る | `promote` | 駒を成った種類に替えること | — |
| 特殊な指し手 | `SpecialMove` | 駒を動かさずに棋譜に書く手（投了・千日手など） | — |
| 棋譜 | `Record` | 開始局面・指し手の木・見出しの組 | — |
| ノード | `Node` | 棋譜の木の1手と、それに付くコメントなど | — |
| 手数 | `ply` | ノードが何手目か。最初のノードは 0 | — |
| 分岐 | `branch` | 同じ局面から指せる、別の指し手の並び | — |
| 本譜 | — | どの手でも最初の分岐を選んだ手順 | — |
| 見出し | `RecordMetadata` | 棋譜に付く、対局者・棋戦・日時などの欄 | — |
| コメント | `comment` | ノードに付く文 | — |
| しおり | `bookmark` | ノードに付ける名前。定跡とは別 | — |
| 消費時間 | `elapsedMs` | その手に使った時間 | — |
| 合計の消費時間 | `totalElapsedMs`・`ElapsedTotals` | その手を指した側の、その手までの消費時間の和。`ElapsedTotals` は、求めた和を手数ごとに覚えて、多くのノードの和を求める値 | — |
| 読み筋 | `formatPV`・`parsePV` | 局面から先の指し手の並び（PV） | — |
| 評価値 | `score` | 局面がどちらにどれだけ有利かを表す数。CSA の `'**` の行と ShogiHome の `評価値=` の行では先手から見た値、USI の `info score` では手番の側から見た値 | — |
| ノード数 | `nodes` | エンジンが探索で調べた局面の数。棋譜の木のノード（`Node`）の数ではない | — |
| 評価値の行 | `CsaEvaluation` | CSA V3.0 の `'**` で始まるコメントの行。`CsaEvaluation` は、その行から読んだ評価値・読み筋・ノード数の組 | — |
| 思考コメント | `ShogiHomeEvaluation`・`ShogiGuiEvaluation` | ShogiHome（`#評価値=92`）と ShogiGUI（`*対局 … 評価値 34 読み筋 …`）が手のコメントに書く、評価値と読み筋の行。`ShogiHomeEvaluation` は続いた `キー=値` の行の1つの組から、`ShogiGuiEvaluation` は1行から読んだ値 | — |
| 対局の思考・検討の思考 | `ShogiHomeEvaluationOrigin`（`Game`・`Analysis`） | ShogiHome の思考コメントの組が、対局したエンジンの思考（行頭の `*`）か、対局の外の検討・解析（行頭の `#`）か | — |
| 今の手 | `current` | 棋譜を辿るときに今いるノード | — |
| 選んでいる分岐 | `activeBranch` | 分岐点ごとに、今の手が進むときに辿る子。今の手順の外の分岐点のものも覚えておく | — |

- 最初のノードは指し手を持たず、特殊な指し手の「開始」（`SpecialMoveType.START`）を持つ。コメントは持てる
- 分岐は KIF では「変化」と書く。KIF の見出し語を引くときは「変化」のまま書く

### 規則

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| 利き | `listAttackers` | 駒がその向きに届く升。自分の駒のある升も含む。飛ぶ駒は、最初に駒のある升まで | — |
| 王手 | `checked` | 手番の側の玉に、相手の駒が利いていること | — |
| 合法手 | `list_legal_moves` | 手番の側が指せる手。`isValidMove` が真になる手のうち、持ち駒にある駒を打つ手と盤の駒を動かす手。千日手は見ない | — |
| 詰み | `is_checkmate` | 王手がかかっていて、合法手が無いこと | — |
| 敵陣 | `isPromotableRank` | 駒が成れる段。先手は1〜3段目、後手は7〜9段目 | — |
| 持将棋の点数 | `countJishogiPoint` | 盤の玉でない駒と持ち駒を、大駒（角・飛と、その成った駒）5 点・ほかの駒 1 点で数えた点数。後手は局面に無い駒も数える | — |
| 入玉宣言 | `judgeJishogiDeclaration` | 玉が敵陣にある側が、敵陣の駒と持ち駒の点数で勝ちを申し出ること。点数の境目は規則（24 点法・27 点法）で決まる | — |
| トライルール | `is_try_move` | 玉が相手の玉の初期位置（先手は５一、後手は５九）へ合法に着いた側の勝ちとする規則 | — |
| 千日手 | `repetition` | 同じ局面（手番・盤・持ち駒が同じ）が、開始局面から今の手までの手順に4回現れること。引き分け | — |
| 連続王手の千日手 | `perpetualCheck` | 千日手で、その局面が最初に現れてから一方の側の手が全て王手であること。王手を続けた側の反則負け | — |
| 手詰まり | `Stalemate` | 手番の側に合法手が無く、王手はかかっていないこと。勝ち負けは詰みと同じ | — |
| 最大手数 | `max_moves` | この手数に達したら引き分けにする、対局の決まり | — |
| 終局 | `GameOutcome` | 対局が終わったこと。詰み・手詰まり・トライ・千日手・連続王手の千日手・最大手数で、局面と手順から決まるもの | — |
| 局面の編集 | `edit` | 規則を見ずに、駒を升から升へ動かす・駒台へ載せる・駒台から置く、駒を回す、手番を変えること | — |
| 規則に反した所 | `RuleViolation` | 局面が規則に反している所。盤が空、二歩、行き所のない駒、王手の放置の4つ | — |
| 二歩 | `DoublePawn` | 同じ筋に、同じ側の成っていない歩が2枚以上あること | — |
| 行き所のない駒 | `DeadPiece` | 成らずにそこにいると、この先どこへも動けない駒。歩・香が最も奥の段、桂が奥の2段にいるとき | — |
| 王手の放置 | `CheckIgnored` | 手番でない側の玉に、手番の側の駒が利いていること | — |

合法手・詰み・トライルール・規則に反した所・手詰まり・最大手数・終局のコードの名前は、`list_legal_moves`・`is_checkmate`・`is_try_move`・`RuleViolation` とその値・`Stalemate`・`max_moves`・`GameOutcome` は Rust の名前。

### 局面の始まり

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| 開始局面 | `initialPosition` | 棋譜が始まる局面 | — |
| 手合割 | `InitialPositionType` | 名前の付いた開始局面 | — |
| 平手 | `STANDARD` | 駒を落とさない手合割 | — |
| 駒落ち | `HANDICAP_*` | 上手が駒を落とす手合割 | — |

`InitialPositionType` は、平手と駒落ちのほかに、空の盤（`EMPTY`）と詰将棋（`TSUME_SHOGI`、`TSUME_SHOGI_2KINGS`）も持つ。

### 形式と表記

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| 形式 | `RecordFormatType` | 棋譜を文字列にする決まり（KIF など） | — |
| 柿木形式 | `kakinoki` | KIF と KI2 の総称 | — |
| 表記 | `text`（モジュール） | 指し手を人が読む文字列にする書き方 | — |
| SFEN | `sfen` | 局面を1行で書く USI の文字列 | — |
| USEN | `usen` | 棋譜を URL に使える1行で書く文字列 | — |
| 文字コード | `TextEncoding` | 文字列をバイト列にする決まり（UTF-8、Shift_JIS など） | — |
| 名乗り | — | バイト列が自分の文字コードを示す印。BOM とエスケープ `ESC $ B` | — |
| 定跡 | — | 局面ごとに候補の指し手を引く表とそのファイル | ブック |

### エンジンとのやりとり

USI の語のコードの名前は、`oxshogi-usi` の Rust の名前。

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| エンジン | — | USI で GUI と行をやりとりし、局面から指し手を探す別のプログラム | — |
| メッセージ | — | GUI とエンジンがやりとりする USI の1行。命令と返事の総称 | — |
| 命令 | `GuiCommand` | GUI からエンジンへ書くメッセージ（`usi`、`position`、`go` など） | — |
| 返事 | `EngineCommand` | エンジンから GUI へ返るメッセージ（`id`、`info`、`bestmove` など） | — |
| 設定 | `OptionDefinition`・`SetOption` | エンジンが `option` で定義を宣言し、GUI が `setoption` で値を送る、エンジンの動きを変える項目 | — |
| 探索 | `go` | エンジンが局面から指し手を探すこと。`bestmove`（詰み探索は `checkmate`）で終わる | — |
| 先読み | `ponder` | 相手の手番の間に、相手の手を仮に決めて行う探索。`ponderhit` で本番の探索になる | — |
| 詰み探索 | `go mate` | 詰み手順だけを探す探索 | — |
| 名前の問い合わせ | `identify` | `usi` を書き、`usiok` までの `id` と `option` の行からエンジンの名前と設定の定義を集めること。「名乗り」は文字コードの印の語なので、この意味に使わない | — |
| 準備 | `prepare` | `setoption` を並べ、`isready` を書いて `readyok` を待つこと | — |
| 値の確認 | `check_value` | `setoption` と `usi` を書き、`usiok` までの `info string` で、エンジンが値を受けたかを見ること | — |
| 状態機械 | `UsiMachine` | エンジン1本とのやりとりの状態を持ち、入力ごとにしてほしいことを返すもの。時計とプロセスを持たない | — |

### 定跡

コードの名前は `oxshogi-book` の Rust の名前。

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| 定跡の鍵 | `BookKey` | 局面を定跡で引く文字列。SFEN から手数を落とした、盤・手番・持ち駒の3つの欄 | — |
| 候補手 | `BookMove` | 定跡が局面ごとに持つ指し手と、応手・評価値・深さ・回数 | — |
| 定跡の項目 | `BookEntry` | 1局面ぶんの候補手の並びと手数。並びの先頭がその局面の最善手 | — |
| テキスト定跡 | `yaneuraou_db` | やねうら王の `#YANEURAOU-DB2016` の形式（拡張子 `.db`） | — |
| 展開 | `read_yaneuraou_db` | 定跡のファイルの全体をメモリの `Book` に読み込むこと | — |
| バイナリ定跡 | `yaneuraou_ybb` | やねうら王の `.ybb` の形式。詰めた局面の順に並んだ索引と、指し手の並び | — |
| Apery の定跡 | `apery_bin` | Apery の `.bin` の形式。局面の 64 ビットの鍵（Zobrist ハッシュ）の順に並んだ、16 バイトの項目の列 | — |
| ShogiGUI の定跡 | `shogigui_sbk` | ShogiGUI の `.sbk` の形式。Protocol Buffers のメッセージ1つで、局面（`SBookState`）の並びと、局面ごとの指し手（`SBookMove`）。指し手は指した先の局面の番号を持つ | — |
| 詰めた局面 | `pack` | やねうら王が局面を 256 ビットに詰めた形（`SfenPacker::pack`）。`.ybb` の索引の鍵 | — |
| 線 | `BookLine` | 候補手1本から、定跡に書かれた順の先頭の手を続けて指していった手の並び | — |
| 反転 | `FlippedBook`・`BookHit` | 盤を 180 度回し、駒の先後・両者の持ち駒・手番を入れ替えた局面にすること。`FlippedBook` は、局面が定跡に無ければ反転した局面で引き、候補手の升を戻して返す（やねうら王の `FlippedBook`）。`BookHit` は引けた項目と、反転して引いたか | ミラー |
| 並んだ定跡 | `SortedYaneuraouDb` | 局面の行が定跡の鍵の順に並んだテキスト定跡。丸読みせずに二分探索で引ける | — |

## 外部の語との対応

形式の仕様の語と、英語で書かれた資料の語。形式の文字列や型を引くときは、その形式の名前のまま書く。

| 語 | コードの名前 | USI | JKF | 英語 |
| --- | --- | --- | --- | --- |
| 先手・後手 | `BLACK`・`WHITE` | `b`・`w` | `color` の 0・1 | black・white |
| 指し手 | `Move` | `moves`、`bestmove` | `move` | move |
| 局面 | `Position` | `position`、`sfen` | — | position |
| 持ち駒 | `Hand` | SFEN の欄 | `hands` | pieces in hand |
| 打つ | `from` が駒の種類 | `G*5b` | `from` が無い | drop |
| 成る | `promote` | 末尾の `+` | `promote` | promotion |
| 分岐 | `branch` | — | `forks` | variation |
| 読み筋 | `PV` | `pv` | — | principal variation |
| 開始局面 | `initialPosition` | `startpos`、`sfen` | `initial` | initial position |
| 手合割 | `InitialPositionType` | — | `initial.preset` | handicap |
| 見出し | `RecordMetadata` | — | `header` | metadata |
| 特殊な指し手 | `SpecialMove` | `resign` など | `special` | special move |

JKF の `moves[0]` は棋譜の最初のノード（開始局面のノード）に当たる（R-JKF-001）。`forks[k][0]` はその手の代わりの手で、次の手ではない（R-JKF-004）。

## 名前の決め方

コードの名前（JS の API の形の名前）を、Rust API Guidelines の慣例で直す。同じコードの名前からは、同じ Rust の名前ができる。

1. 型（クラス、enum、interface、エラー）は同じ名前にする。頭字語は1語として扱う: `USIFormatOptions` → `UsiFormatOptions`、`InvalidUSIError` → `InvalidUsiError`〔C-CASE〕
2. enum の値は UpperCamelCase にする: `Color.BLACK` → `Color::Black`、`HANDICAP_2PIECES` → `Handicap2Pieces`〔C-CASE〕
3. 関数・メソッド・プロパティは snake_case にし、頭字語は小文字の1語にする: `importKIF` → `import_kif`、`parseUSIMove` → `parse_usi_move`〔C-CASE〕
4. 定数は SCREAMING_SNAKE_CASE にする: `pieceTypes` → `PIECE_TYPES`〔C-CASE〕
5. 値を返すだけのものは `get` を外す。getter（`get color()`）も、`get` で始まるメソッド（`getRepetitionCount`）も同じ: `color()`、`repetition_count()`。Guidelines は、取れるものが1つしか無いときだけ `get` 単独の名前を使う〔C-GETTER〕
6. 真偽を返す getter で、`is`・`has`・`can` で始まらないものは `is_` を付ける: `Square.valid` → `is_valid()`。標準ライブラリの `is_empty` と同じ形（Guidelines には規定が無く、このリポジトリの決まり）
7. 値を書き換えるメソッドは `set_` を付ける: `setColor(c)` → `set_color(c)`。TS の setter（`set x(v)`）も同じ形にする
8. コンストラクタは `new`、別の値から作るものは `from_` にする: `constructor` → `new`、`newBySFEN` → `from_sfen`〔C-CTOR〕
9. Rust の予約語に当たる名前は、`r#` を付けずに別の語にする: モジュールの `move` → `moves`（[architecture.md](architecture.md)）、`type` → `kind`
10. 上の規則で2つの名前が同じ Rust の名前になるとき（`get sfen` と `getSFEN()`、オーバーロード）は、どちらかを別の名前にし、判断ログ（[decisions.md](decisions.md)）に理由を書く
11. std の trait に同じ契約のものがあるメソッドは、その trait の実装にする: `equals` → `PartialEq`、`clone` → `Clone`、`copyFrom` → `Clone::clone_from`〔C-COMMON-TRAITS〕
12. 要素ごとに関数を呼ぶ `forEach` は、イテレータを返す `iter` にする〔C-ITER〕
13. 読むだけの型（`ImmutableBoard` など）は作らず、借用（`&Board`）で読む。借用は書き換えられないので、同じことが型で言える

出典: [Rust API Guidelines: Naming](https://rust-lang.github.io/api-guidelines/naming.html)（C-CASE、C-GETTER）、[Predictability](https://rust-lang.github.io/api-guidelines/predictability.html)（C-CTOR）、[Interoperability](https://rust-lang.github.io/api-guidelines/interoperability.html)（C-COMMON-TRAITS、C-ITER）。

## 動詞

名前の頭の動詞が持つ意味。JS の API の動詞に、Rust の慣例を足した。

| 動詞 | 意味 |
| --- | --- |
| `import`・`export` | 形式の文字列と棋譜を行き来する（`importKIF`） |
| `parse` | 文字列を値にする。失敗しうる（`parseUSIMove`） |
| `format` | 値を表示の文字列にする（`formatMove`） |
| `detect` | 文字列から形式や文字コードを見分ける |
| `decode` | バイト列を、文字コードを決めて文字列にする |
| `encode` | 文字列を、渡された文字コードのバイト列にする |
| `create` | 局面の上で値を作る（`createMove`） |
| `do`・`undo` | 局面に指し手を当てる・戻す（`doMove`） |
| `append`・`remove` | 棋譜にノードを足す・消す |
| `merge` | 別の棋譜の手を、この棋譜に足す。同じ手は足さずにそのノードへ進む（`mergeIntoCurrentPosition`） |
| `go`・`goto` | 棋譜の中の今の手を動かす。木は変えない |
| `reset`・`clear` | 初めの状態に戻す・空にする |
| `list`・`count`・`find` | 条件に合うものを並べる・数える・探す |
| `is`・`has`・`can` | 真偽を返す。値を変えない |
| `as`・`to`・`into` | 型を変える。費用が無い・ある・所有を移す〔C-CONV〕 |
| `read`・`write` | 渡された `Read`・`Write` から読む・へ書く |
| `walk` | 定跡に沿って局面を進め、線がどこまで続くかを数える。定跡は変えない |

`read`・`write` はファイルを開かない。ライブラリはファイル・ネットワーク・プロセスに触らない（要件 19）。

## oxshogi の設計の語

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| 版 | — | 棋譜の変わらない値（decisions.md の 1） | — |
| 位置 | `NodePath` | 手数と分岐の選び方の並び（decisions.md の 4）。1つの値がノード1つを指す | — |
| 分岐の選択 | `BranchSelection` | 位置の中の、ある手数で選んだ分岐の番号（JS の `branchIndex`） | — |
| 手順 | `line` | 開始局面から末端までの、ノードの1本の並び | — |
| カーソル | `RecordCursor` | 今の手・その局面・分岐点ごとの選んでいる分岐を持つ、版の外の値（decisions.md の「今の手の型の形を決めたこと」） | — |
| 行 | `LineRow` | 手順の中の1つのノードと、その局面と、その手を指す前の局面の組 | — |
| 読み飛ばした行 | `SkippedLine` | 形式の読み手が書かれた意味のとおりに読めなかった、入力の文字列の1行と、その行番号。飛ばした行と、木に別の意味で残した行（名前だけの特殊な指し手にした、指し手の形の行など）を含む（要件 3） | — |
| パッケージ | `oxshogi-wasm` | JS から使う WASM と TS の型の配布物 | 包み |
| 回帰のテスト | — | 決まった入力の結果を、期待値と比べるテスト | — |
| 期待値 | `expected` | 回帰のテストで、題材や呼び出しの結果を書き出したファイル（`crates/oxshogi/data/expected/`）。振る舞いを変えると決めたら書き直す | — |
| 利用者 | — | ライブラリを使うプログラム。第一は obs-shogi | — |
| converter | — | 取り込んだ shogi-kifu-converter-obsshogi | — |

## 開発の語

| 語 | コードの名前 | 意味 | 使わない語 |
| --- | --- | --- | --- |
| テスト | `#[test]` | テストランナーが走らせて合否を出すコード | 試験、確かめ |
| 確認 | — | 人か AI が見て判断すること | 確かめ |
| 検査 | — | コードや仕組みが条件を見て、通すか止めるか決めること | 確かめ |
| ゲート | `verify-gate.sh` | commit の前に検査を走らせ、落ちたら止める仕組み | 関門 |
| ガード | — | 処理を先へ進めるかを、その場で決める分岐 | 関門、番人 |
| ブランチ | — | git のブランチ | 枝 |
| ルート | — | 木の最上位のノード。crate・workspace・リポジトリの最上位の場所も指す | 根 |
| マッチアーム | — | `match` の1つのパターンと、それに続く式 | 枝、腕 |
| スレッド | — | OS のスレッド | 糸 |
| チェーン | — | メソッドを順に繋いだもの | 鎖 |
| 呼び出し側 | — | 関数を呼ぶコード | 呼び手 |
| リクエスト | — | 呼び出し側から相手へ渡す依頼 | 頼み |
| 一覧 | — | 並べて持つもの | 名簿 |
| 文字列 | — | 値として書いた文字の並び（SFEN の文字列） | 綴 |
| 保持する | — | 値や参照を持ち続けること | 握 |

## 比喩の語

指している実物の語で書く。1字の語は、同じ字を含む別の語（`入口`、`網羅`）を巻き込まないよう、検査が例外を持つ。

| 使わない語 | 代わりに書く語の例 |
| --- | --- |
| 口 | 関数、API、入口 |
| 門 | ガード、ゲート |
| 殻 | アクター、ハンドル |
| 畳 | まとめる、終える、直す |
| 受け皿 | 受ける型、catch-all |
| 控え | 予備、待機 |
| 窓 | ウィンドウ、ダイアログ |
| 網 | catch-all |
| 器 | 型、置き場 |
| 素通し | そのまま渡す |

## 別の意味で使われている語

| 語 | 注意 |
| --- | --- |
| 分岐 | 棋譜の分岐を指す。コードの道の分かれ目は「条件分岐」と書く |
| 版 | 棋譜の版を指す。ソフトの版（v0.1.0 など）と紛れる所は「棋譜の版」と書く |
| 変化 | KIF の見出し語。概念は「分岐」と書く |

## 揺れが残っているもの

見つけたら行を足し、直したら消す。

| 語 | 直す先 |
| --- | --- |
| ヘッダ、対局情報 | 見出し |
| 初期局面（開始局面の意味で） | 開始局面 |
| 特殊な手 | 特殊な指し手 |
| fork（分岐の意味で） | 分岐。JKF の `forks` はそのまま |

converter の時点の用語集（`docs/legacy/decisions.md` の D27 が指すもの）は、`git show 3bfcca9:docs/spec/glossary.md` で読める。
