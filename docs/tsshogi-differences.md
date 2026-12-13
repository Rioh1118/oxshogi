# tsshogi と違える所

oxshogi は tsshogi 2.3.4 と同じ入力に同じ結果を返す（[requirements.md](requirements.md) の要件 2）。この文書は、同じにしない所の全部を1件ずつ並べる。
並べた所のほかで結果が違えば、それは oxshogi の誤りで、差分テストが落ちる。

違えるのは2つの場合だけ。Rust の型では tsshogi と同じ値を表せないときと、tsshogi の挙動が欠陥と言えるとき（[decisions.md](decisions.md) の 5）。迷ったら tsshogi に合わせる。

## 読み方

- tsshogi の名前から Rust の名前を引くのは [parity.md](parity.md)。この文書は、名前の対応ではなく結果の違いを並べる
- 次のものは違いに数えない
  - tsshogi が `undefined` か `null` を返す所で、Rust が `None` を返すこと
  - Rust の書き方に直した API の形。読むだけの型 `ImmutableX` を作らず `&X` で読むこと、`equals` を `==` にすることなど。parity.md の「名前の決め方」と備考にある
  - tsshogi に無いものを足したこと（読み飛ばした行の報告、棋譜の中の位置の型）
- 1件は、番号と見出し・対応表の行（parity.md の行）・入力・tsshogi の結果・oxshogi の結果・理由・テストを持つ
- 番号は足した順で、消した番号は使い直さない

## 件を足すとき

1. この文書に `### DIFF-番号 見出し` の件を足す
2. 違いを示すテストを置き、テストの関数の前のコメントに番号を書く（`// DIFF-010: …`）
3. parity.md の該当する行を「違える」にし、受け持つ Issue に #2 を、備考に番号を足す

`bash scripts/verify.sh` の `tools/repo-check` のテスト（`tests/differences.rs`）が、件とテストと parity.md を突き合わせる。
テストの無い件、件に書いたのに番号をコメントに書いていないテスト、一覧に無い「違える」の行、一覧に無い番号を指すコメントがあると落ちる。違いを持つのに件に書いていないテストは、検査では見つからないので、レビューで見る。

差分テストは2つある。関数ごとの差分テスト（`crates/oxshogi/tests/tsshogi_calls/`）は、正解と1つでも違えば落ちる。正解から外した入力と、値の読み替えは、全部この文書の件を指す（決まりで、検査は無い。レビューで見る）。
棋譜の差分テスト（`crates/oxshogi/tests/tsshogi_diff.rs`）は、全部の題材の木から書いた JKF と、全部の題材を形式の読み手（JKF・KIF・KI2・CSA）で読んで書いた JKF を、tsshogi の JKF と比べる。許すのは、テストの中の定数 `ALLOWED_DIFFERENCES`（読んで書く比べ方は `ALLOWED_READER_DIFFERENCES` も）に、この文書の件の番号・題材・JKF の場所・違いの種類の組で並べた違いだけで、ほかの違いが出ても、並べた組の違いが出なくても落ちる。

## 型で同じにできないもの

### DIFF-001 一度も書いていない玉と成った駒の、持ち駒の枚数

- 対応表の行: `Hand.count`・`Hand.add`・`Hand.reduce`
- 入力: `new Hand().count(PieceType.KING)`。局面で、持っていない玉を打つ手を指して戻す
- tsshogi: `NaN`。`add` と `reduce` も `NaN` を返す。局面の持ち駒の玉の枚数は、打った後も戻した後も `NaN`
- oxshogi: `0`。`add` と `reduce` は 0 に足し引きした数を返す。局面の持ち駒の玉の枚数は 0 のまま変わらない
- 理由: Rust の整数は NaN を持てない。玉と成った駒の枚数は、tsshogi では一度も書かれない。打てるかどうか（`count === 0` が偽なので打てる）は tsshogi と同じにした
- テスト: `crates/oxshogi/src/hand.rs` の `unwritten_counts_of_pieces_not_in_hand_are_zero`、`crates/oxshogi/src/position.rs` の `a_king_can_be_dropped_from_an_empty_hand_and_the_hand_is_unchanged`、`crates/oxshogi/src/position/editing.rs` の `a_promoted_pawn_can_be_placed_from_an_empty_hand_and_the_hand_is_unchanged`

### DIFF-002 `toString` などを SFEN の駒と読む

- 対応表の行: `static Piece.isValidSFEN`・`static Piece.newBySFEN`
- 入力: `Piece.newBySFEN("toString")`。`__proto__`・`constructor`・`hasOwnProperty` も同じ
- tsshogi: 手番と種類に関数を持つ `Piece` を返す。`isValidSFEN` は `true`
- oxshogi: `None`。`is_valid_sfen` は `false`
- 理由: tsshogi は SFEN の文字の表を普通のオブジェクトで引くので、`Object.prototype` の名前も見つかる。その駒は Rust の `Piece` で表せない
- テスト: `crates/oxshogi/src/piece.rs` の `names_of_object_prototype_are_not_sfen_pieces`

### DIFF-003 `toString` などを KIF の見出しの語と読む

- 対応表の行: `kakinokiToMetadataKey`
- 入力: `kakinokiToMetadataKey("toString")`。`__proto__`・`constructor`・`hasOwnProperty` も同じ
- tsshogi: `Object.prototype` の関数を返す
- oxshogi: `None`
- 理由: DIFF-002 と同じく、語の表を普通のオブジェクトで引くため。返る関数は見出しのキーでなく、`RecordMetadataKey` で表せない
- テスト: `crates/oxshogi/src/kakinoki.rs` の `names_of_object_prototype_are_not_metadata_keys`

### DIFF-004 盤の外の段の `Square.usi`

- 対応表の行: `Square.usi`・`Square.sfen`
- 入力: `new Square(1, 0).usi`。段が 1〜9 の外の升
- tsshogi: 数の `NaN`（型は `string` と書いてある）
- oxshogi: 文字列の `"NaN"`
- 理由: Rust の `String` は数を持てない。JS で文字列にすると同じ `NaN` になる
- テスト: `crates/oxshogi/src/square.rs` の `the_usi_of_a_rank_outside_the_board_is_the_string_nan`

### DIFF-005 向きが無いときの空の文字列

- 対応表の行: `Square.directionTo`・`vectorToDirectionAndDistance`
- 入力: `new Square(5, 5).directionTo(new Square(5, 5))`。線の上にも桂馬の跳ぶ先にも無い升も同じ。`vectorToDirectionAndDistance(2, 3)`
- tsshogi: 空の文字列 `""`。`vectorToDirectionAndDistance` は `{ direction: "", distance: 0, ok: false }`
- oxshogi: `None`
- 理由: `""` は tsshogi の `Direction` の値でない。`Direction` に空の値を足さず、向きが無いことを `Option` で表す
- テスト: `crates/oxshogi/src/square.rs` の `a_square_that_is_not_in_any_direction_gives_none`

### DIFF-006 座標が `i32` の範囲を越える升

- 対応表の行: `Square.index`・`Square.x`・`Square.y`・`Square.opposite`・`Square.neighbor`・`static Square.newByXY`・`Board.at`・`Board.set`
- 入力: `new Board().at(new Square(9, 954437178))`。筋か段がおよそ ±2.4 億を越えると、番号の計算が `i32` の端を越える。`new Square(1, 2147483647).neighbor(0, 1)` のように、座標そのものが ±21 億を越える計算も同じ
- tsshogi: 番号は `8589934593` で、盤の外なので `undefined`。隣の升の段は `2147483648`
- oxshogi: 番号が回って `1` になり、8一 の桂を返す。隣の升の段は回って `-2147483648`
- 理由: 升の座標と番号を `i32` で持つ。tsshogi は `number`（`f64`）で持つ。端で panic しないように回す
- テスト: `crates/oxshogi/src/board.rs` の `a_square_whose_number_wraps_around_i32_hits_a_square_on_the_board`、`crates/oxshogi/src/square.rs` の `coordinates_at_the_ends_of_i32_wrap_around_without_panicking`

### DIFF-017 `toString` などを数と駒の名前と読む

- 対応表の行: `stringToNumber`・`stringToPieceType`
- 入力: `stringToNumber("toString")`・`stringToPieceType("toString")`。`__proto__`・`constructor`・`hasOwnProperty` も同じ
- tsshogi: `Object.prototype` の関数かオブジェクトを返す
- oxshogi: `None`
- 理由: DIFF-002 と同じく、表を普通のオブジェクトで引くため。返る値は数でも駒の種類でもなく、Rust の型で表せない。tsshogi の中で表を引く `parseMoves` は、語を正規表現で絞ってから引くので、この違いは出ない
- テスト: `crates/oxshogi/src/text.rs` の `names_of_object_prototype_are_neither_numbers_nor_pieces`

### DIFF-019 `toString` などを KIF・KI2・CSA の見出しのキー・終局の語・持ち駒の枚数と読む

- 対応表の行: `importKIF`・`importKI2`・`importCSA`
- 入力: KIF の `toString：x` の見出しの行、`   1 toString` の指し手の行、KI2 の `まで1手でtoString` の行、`先手の持駒：歩toString` の持ち駒の行、CSA の `$toString:x` の見出しの行。`__proto__`・`constructor`・`hasOwnProperty` も同じ
- tsshogi: 見出しは、`Object.prototype` の関数をキーにした標準の見出しに入れる。指し手の行と `まで` の行は、種類が関数の特殊な指し手にする。持ち駒の枚数は NaN になり、開始局面の SFEN に `NaNP` と書く
- oxshogi: 見出しは、その語をキーにした知らない見出しに入れる。指し手の行と `まで` の行は、その語を名前にした名前だけの特殊な指し手にする。持ち駒の枚数は、枚数を書いていないときと同じく 1 枚にする
- 理由: DIFF-002 と同じく、語の表を普通のオブジェクトで引くため。関数は見出しのキーでも特殊な指し手の種類でもなく、NaN は枚数の整数で表せない。ほかの知らない語と同じに読む
- テスト: `crates/oxshogi/src/kakinoki.rs` の `names_of_object_prototype_are_read_as_unknown_keys_named_special_moves_and_one_piece`、`crates/oxshogi/src/csa.rs` の `names_of_object_prototype_are_read_as_unknown_metadata_keys`

### DIFF-020 CSA の指し手の移動先の筋か段が、数字でも空白でもない

- 対応表の行: `parseCSAMove`
- 入力: 平手の開始局面で `parseCSAMove(position, "+77x6FU")`。4・5 字目が数字でも空白でもない（全角の数字も同じ）
- tsshogi: 移動先が `new Square(NaN, 6)` の指し手を返す
- oxshogi: `InvalidCsaMoveError::Move`（`InvalidMoveError`）を返す。移動元の駒の名前が合わないときは、tsshogi と同じく `PieceNotExists` を先に返す
- 理由: Rust の升の筋と段は整数で、NaN を持てない。`importCSA` は数字の文だけを指し手と読むので、棋譜を読む結果は変わらない
- テスト: `crates/oxshogi/src/csa.rs` の `a_destination_that_is_neither_a_digit_nor_a_space_is_an_invalid_move`

### DIFF-024 CSA の駒別の開始局面で切れたサロゲートペア

- 対応表の行: `importCSA`
- 入力: `P+00F𠮷`（`𠮷` は U+20BB7 で、UTF-16 の2単位）。駒別の開始局面の行を UTF-16 の 4 単位ずつ切ると、区切りの4単位目が組の1つ目になる
- tsshogi: `InvalidPieceNameError` の `data` が `00F` と片割れのサロゲート（U+D842）、`message` も同じ片割れで終わる
- oxshogi: `data` が `00F` と U+FFFD。`message` も同じ
- 理由: Rust の `String` は片割れのサロゲートを持てない。切り方（4 単位ずつ）と、どの区切りでエラーにするかは tsshogi と同じ。同じ形の切り方をするほかの所（KIF の盤面の行の段と駒の字、CSA の指し手の駒の名前）は、切った字を見比べるだけでエラーには行の全部を返すので、tsshogi と同じ結果になる（#102 で、KIF・KI2・CSA の読み手に組を切りうる入力 28 個を流して、違いはこの1つだった）。関数ごとの正解は、片割れを持つ文字列を UTF-16 の単位の並びで書き（`tools/tsshogi/calls/encode.mjs`）、比べるテストが U+FFFD に読み替える（`crates/oxshogi/tests/tsshogi_calls/main.rs` の `replace_lone_surrogates`）
- テスト: `crates/oxshogi/src/csa.rs` の `a_surrogate_pair_cut_by_a_section_of_pieces_is_replaced_in_the_error`

### DIFF-027 USEN の、升にも持ち駒の種類にも当たらない移動元の番号

- 対応表の行: `static Record.newByUSEN`
- 入力: `Record.newByUSEN("~0.a4i.")`。指し手の3字の数を 162 で割った移動元の番号が 81・82・97 以上（`a4i` は 81、`c4i` は 97、`zzz` は 287）の手と、base36 で読めない字の手（`!!!`）
- tsshogi: 移動元と駒の種類が `undefined` の手を作って足し、棋譜を返す。手を足すときに表記を作れず `TypeError` を投げることもある（`~0.+P*toStrring7` など）
- oxshogi: `InvalidUsenError::InvalidMove`（tsshogi の `Invalid move in USEN.` と同じ文）
- 理由: 番号 0〜80 は升、83〜96 は持ち駒の駒の種類で、ほかの番号に当たる駒の種類は無い。移動元か駒の種類が `undefined` の手は Rust の `Move` で表せない。関数ごとの正解は、その手を足そうとした読みを外す（`tools/tsshogi/calls/record-usen.mjs` の `readExcludingDifferences`）
- テスト: `crates/oxshogi/src/record/usen.rs` の `a_from_number_outside_the_board_and_the_hand_table_is_an_invalid_move`

## tsshogi の欠陥として違えるもの

### DIFF-007 番号が 0〜80 の外の升に置いた駒

- 対応表の行: `Board.at`・`Board.set`・`importCSA`・`Position.isValidEditing`・`Position.edit`・`static Record.newByUSEN`
- 入力: `board.set(new Square(10, 1), piece)` の後に `board.at(new Square(10, 1))`。CSA の `PI`・`+`・`+7770FU`・`-3370FU`（段 0 の升へ動かし、その升で取る）。USEN の `~0.-7k-32.`（筋 0・段 -6 の升へ桂を動かし、その升で取る）。局面の編集で、駒台の歩を `new Square(5, 10)` へ置いた後に、その升から５五へ動かす
- tsshogi: 置いた駒を返す。CSA では、段 0 や `09` の升へ動かした駒を盤に持ち続け、後の手でその駒を取り（持ち駒に足す）、その升から動かせる。編集でも、置いた駒をその升から動かせる（`isValidEditing`・`edit` が `true`）
- oxshogi: `None`。駒は置かれない。CSA では、その升へ動かした駒が消え、取る手は何も取らず、その升から動かす手は `InvalidMoveError` になる。編集では、置いた駒が消え、その升から動かす編集は `false`
- 理由: tsshogi は配列の外に駒を持つが、`clear`・`resetBySFEN`・`copyFrom` はその駒を扱わない。`clear` の後も読み戻せるので、盤の操作が食い違う
- テスト: `crates/oxshogi/src/board.rs` の `a_piece_set_on_a_square_numbered_outside_the_board_is_not_kept`、`crates/oxshogi/src/csa.rs` の `a_piece_moved_to_a_square_numbered_outside_the_board_is_not_kept`、`crates/oxshogi/src/position/editing.rs` の `a_piece_placed_on_a_square_numbered_outside_the_board_cannot_be_moved_again`、`crates/oxshogi/src/record/usen.rs` の `a_piece_moved_to_a_square_outside_the_board_is_not_kept`

### DIFF-008 `toString` などの名前のしおり

- 対応表の行: `Record.bookmarks`
- 入力: ノードに `toString` か `__proto__` のしおりを付けて、`record.bookmarks` を読む
- tsshogi: そのしおりを一覧から落とす
- oxshogi: 一覧に返す
- 理由: tsshogi は重複を普通のオブジェクトで見るので、その名前を初めから在るものとして扱う。しおりは利用者が付ける文字列で、名前によって消えるのは欠陥
- テスト: `crates/oxshogi/src/record.rs` の `bookmarks_named_like_object_prototype_members_are_kept`

### DIFF-018 特殊な指し手の後に足した手の「同」

- 対応表の行: `Node.displayText`
- 入力: ▲７六歩△３四歩▲２二角成の後に投了を足し、投了のノードの後に△２二銀を足す（特殊な指し手の後には続かないので、▲２二角成の次の分岐になる）
- tsshogi: `☖２二銀`。同じ棋譜を KIF に書いて読み直すと `☖同　銀`
- oxshogi: `☖同　銀`
- 理由: tsshogi は表示の文字列を手を足すときに1度だけ作り、今のノードが特殊な指し手なら直前の手を空にする。同じ木でも、足した順で「同」が付いたり付かなかったりし、保存して開き直すと変わるのは欠陥。oxshogi はノードに文字列を持たず（[decisions.md](decisions.md) の「表記を置いたこと」）、ノードの前の手から作る。obs-shogi が `displayText` を読むのは USI から組んだ棋譜（特殊な指し手が無い）だけで、画面の表記は変わらない
- テスト: `crates/oxshogi/src/record.rs` の `a_move_appended_after_a_special_move_is_displayed_from_its_previous_move`

### DIFF-022 確認で弾かれる手の先のしおりへ飛ぶ

- 対応表の行: `Record.jumpToBookmark`
- 入力: 平手の開始局面から、▲２七の歩を５五へ動かす手（確認で弾かれる手）を確認せずに足し、そのノードにしおり `X` を付け、開始局面で `jumpToBookmark("X")`
- tsshogi: 返らない。しおりまでの手を確認して指す（`append`）ので、弾かれる手を指そうとし続ける
- oxshogi: しおりのノードへ着いて `true`。進む手は確認せずに指す
- 理由: 止まらないのは欠陥。反則手が記録された棋譜は正常な入力で（R-RULE-002）、読み手は確認せずに木に足す。確認を通る手では、確認せずに指しても tsshogi と同じ局面になる。確認で弾かれる手を戻した後は今の局面がずれている（DIFF-023 と同じずれ）ので、そのノードでは確認を通る手でも tsshogi は弾いて返らなくなる。oxshogi は着き、局面は tsshogi が `goForward` で進んだときと同じずれを持つ
- テスト: `crates/oxshogi/src/record/cursor.rs` の `a_bookmark_past_an_invalid_move_is_reached`

### DIFF-023 読んだ直後の今の局面

- 対応表の行: `Record.position`・`Record.sfen`・`Record.repetition`・`Record.getRepetitionCount`・`Record.perpetualCheck`
- 入力: KIF の `1 ２七飛(28)`（自分の歩を取る手）・`2 ３四歩(33)`・`3 ２六歩(27)` を読み、開始局面の今の局面を引く
- tsshogi: ２七に後手の歩がある局面（`…/PPPPPPPpP/…`）。読み手は読み終えると開始局面まで1手ずつ戻し（`goto(0)`）、自分の駒を取る手は戻しても元の局面にならないので、局面がずれている
- oxshogi: `RecordCursor::new` の局面は開始局面そのもの。千日手の回数も、開始局面を1回と数えて始める（tsshogi はずれた局面を数えないので、今の局面の回数が 0）
- 理由: 版は読み手が指して戻した歴史を持たないので、同じずれを作れない。開始局面のノードの局面が開始局面と違うのは欠陥でもある。カーソルを作った後の操作のずれは、tsshogi と同じく作る（[decisions.md](decisions.md) の「今の手の型の形を決めたこと」）。関数ごとの正解は、tsshogi の今の局面を開始局面に戻してから操作の列を流す（`tools/tsshogi/calls/record-cursor.mjs` の `freshCopy`）
- テスト: `crates/oxshogi/src/kakinoki.rs` の `a_new_cursor_starts_from_the_initial_position_even_after_an_invalid_capture`、`crates/oxshogi/src/kakinoki.rs` の `a_new_cursor_counts_the_initial_position_once_even_after_an_invalid_capture`

## 形式の読み書きで違えるもの

DIFF-010〜DIFF-013 と DIFF-016 は obs-shogi の表示と保存を変えるので、利用者が選んだ（DIFF-010〜DIFF-012 は 2026-12-13、DIFF-013 と DIFF-016 は #7 で）。DIFF-021 は、tsshogi の読み手と書き手で見出しの対応が食い違う欠陥として違える（#11）。

### DIFF-010 名前だけの特殊な手（`封じ手` など）を JKF に書く

- 対応表の行: `exportJKF`・`exportJKFString`・`importJKF`・`importJKFString`
- 入力: KIF の `   2 封じ手` の後に `   3 ３四歩(33)` が続く棋譜。読むと、2手目が名前だけの特殊な手「封じ手」で、３四歩はその分岐になる（ここは tsshogi と同じ）。JKF の `{"special": "FUUJITE"}`
- tsshogi: 書くときは、CSA の語の無い特殊な手に当たると、そこで書くのをやめる。封じ手のノード、そのコメント、後ろの分岐（３四歩）を書かない。読むときは、`FUUJITE` を名前が `FUUJITE` の特殊な手にする
- oxshogi: 書くときは、封じ手を `{"special": "FUUJITE"}` と、ほかの名前だけの特殊な手をその名前で書き、コメントと後ろの分岐も書く。名前が空の名前だけの特殊な指し手（KI2 の `まで` だけの行から作られる）は、そのノードとその後ろを書かず、兄弟の手は書く（残った兄弟の1つ目が、読み直したときの最初の分岐になる）。読むときは、`FUUJITE` を名前だけの特殊な手「封じ手」にする
- 理由: tsshogi の書き方は、棋譜の一部を報告せずに落とす（要件 3・4）。`FUUJITE` は JKF の標準の語でなく、取り込んだ読み手が足した語で、obs-shogi の表示もこの語を読む。読むときも替えるのは、書いた JKF を読み直して同じ木に戻すため。決まった特殊な手のうち CSA の語の無いもの（不戦勝・不戦敗・トライ）は、tsshogi と同じくそこで書くのをやめる（[decisions.md](decisions.md) の「JKF を置いたこと」）。名前が空の名前だけの特殊な指し手は、JKF の読み手が tsshogi と同じく空の語を特殊な指し手と読まないので書けない（書くと、そのコメントと時間が1つ前の手に付く）。そのノードだけを飛ばし、兄弟の手は落とさない（[decisions.md](decisions.md) の「名前が空の特殊な指し手を JKF に書かないこと」）
- テスト: `crates/oxshogi/src/jkf.rs` の `a_sealed_move_is_written_as_fuujite_with_its_comment_and_forks`、`crates/oxshogi/src/jkf.rs` の `a_special_move_with_only_a_name_is_written_under_that_name`、`crates/oxshogi/src/jkf.rs` の `fuujite_is_read_as_the_sealed_move`、`crates/oxshogi/src/jkf.rs` の `the_siblings_of_a_special_move_with_an_empty_name_are_written`

### DIFF-011 CSA の `$EVENT`

- 対応表の行: `importCSA`
- 入力: `$EVENT:第1期テスト戦`
- tsshogi: 見出しの「表題」に入れる
- oxshogi: 見出しの「棋戦」に入れる
- 理由: tsshogi の `exportCSA` は `$EVENT` に棋戦を先に書くので、KIF の `棋戦：` を CSA に書いて読み直すと、tsshogi の中だけで表題に移る。CSA の仕様が `$EVENT` を何と定めるかは確認していない（[decisions.md](decisions.md) の「違いの一覧を置いたこと」）
- テスト: `crates/oxshogi/src/csa.rs` の `event_is_read_as_the_tournament`

### DIFF-012 tsshogi の知らない手合割5種

- 対応表の行: `importKIF`・`importKI2`
- 入力: `手合割：三枚落ち`。五枚落ち・左五枚落ち・右七枚落ち・左七枚落ちも同じ
- tsshogi: 手合割の行を黙って無視し、平手の盤・先手番で読む
- oxshogi: [spec/40-handicap.md](spec/40-handicap.md) の配置と手番で読む
- 理由: 黙って別の開始局面にし、保存すると棋譜の手合割が変わる
- テスト: `crates/oxshogi/src/kakinoki.rs` の `the_five_handicaps_unknown_to_tsshogi_are_read_with_the_layout_of_the_spec`

### DIFF-013 直前の手と同じ升へ動く手の `same`

- 対応表の行: `exportJKF`・`exportJKFString`
- 入力: CSA か JKF から読んだ棋譜で、直前の手の移動先へ動く手（取り返し）。KIF に `同` と書かず升で書いた手も同じ
- tsshogi: 直前の手と移動先の升のオブジェクトが同じときだけ `"same": true` を書く。升のオブジェクトを共有するのは KIF・KI2 の `同` から読んだ手だけなので、同じ手でも読んだ形式で書く書かないが変わる
- oxshogi: 升の値で比べ、直前の手と同じ升へ動く手には必ず `"same": true` を書く。題材のうちこの違いが出るもの（17 組）は、`crates/oxshogi/tests/tsshogi_diff.rs` の `ALLOWED_DIFFERENCES` に並べた
- 理由: 同じ棋譜が、どの形式から読んだかで違う JKF になる。obs-shogi は書いた JKF を、値で比べて `same` を足す正規化に通しており、値で比べる書き方はその結果と同じになる（利用者が選んだ。[decisions.md](decisions.md) の「JKF を置いたこと」）
- テスト: `crates/oxshogi/src/jkf.rs` の `a_move_to_the_square_of_the_previous_move_is_written_as_same`

### DIFF-014 tsshogi の JKF の型に合わない値

- 対応表の行: `importJKF`・`importJKFString`
- 入力: 文字列でない見出しの値、同じオブジェクトの中の同じキー、手番が 0・1 でない手、`piece` の無い手、`total` の無い消費時間、整数でない座標や枚数など、tsshogi の JKF の型（`JKF` など）に合わない JSON
- tsshogi: 型を見ずに読む。使わない欄は無視し、使う欄はその値のまま使う（同じキーは後の値、筋 7.5 の升へも指す）
- oxshogi: 読まない（`InvalidJkfError::Json`）
- 理由: Rust の JKF の型はその値を持てない。型に合わない値を読める所まで使うと、どこまで読んだかを報告できない（要件 3・4）
- テスト: `crates/oxshogi/src/jkf.rs` の `values_outside_the_jkf_types_are_not_read`

### DIFF-015 JKF を読めなかった理由

- 対応表の行: `importJKF`・`importJKFString`
- 入力: tsshogi も oxshogi も読めない JKF（知らない手合割、壊れた JSON など）
- tsshogi: `Error` を返す。文は `failed to parse JSON: …` など、JS の例外の文を含む
- oxshogi: 理由の種類を持つ `InvalidJkfError` を返す。文は tsshogi と同じとは限らない
- 理由: 例外の文は JS の実行系の文で、同じにできない。関数ごとの差分テストは、読めたかどうかだけを比べる（正解を `{ error: true }` と書く）
- テスト: `crates/oxshogi/src/jkf.rs` の `a_reason_is_returned_when_the_jkf_is_not_read`

### DIFF-016 41 段より深い分岐の入れ子

- 対応表の行: `importJKF`・`importJKFString`
- 入力: 分岐（`forks`）の中の手がまた分岐を持ち、それが 41 段より深い JKF
- tsshogi: 読む
- oxshogi: 読まない（`InvalidJkfError::Json`）。Rust が書いた JKF も、木の分岐が 41 段より深いと読み直せない
- 理由: serde_json は JSON の入れ子を 128 段までしか読まない（分岐1段で3段使う）。上限を外すと、深い JSON を読む再帰でスタックが溢れ、WASM のインスタンスや Tauri のアプリが落ちる。上限の無い読み方は別の Issue で作る（利用者が選んだ。[decisions.md](decisions.md) の「JKF を置いたこと」）
- テスト: `crates/oxshogi/src/jkf.rs` の `forks_nested_deeper_than_forty_levels_are_not_read`

### DIFF-021 CSA の `$START_TIME`・`$END_TIME` を書く

- 対応表の行: `exportCSA`
- 入力: 見出しの開始日時 `2024/01/02 10:00:00`・終了日時 `2024/01/02 18:30:00`・対局日 `2024/01/02 10:00:00` を持つ棋譜
- tsshogi: `$START_TIME:` に開始日時（無ければ対局日）の 11 字目から後ろ（` 10:00:00`）を書く。`$END_TIME:` に、終了日時ではなく対局日の 11 字目から後ろを書く
- oxshogi: `$START_TIME:` に開始日時（無ければ対局日）を、`$END_TIME:` に終了日時を、そのまま書く
- 理由: tsshogi の読み手は `$START_TIME` を開始日時に、`$END_TIME` を終了日時にそのまま読む。書き手だけが日付を落とし、終了日時の代わりに対局日を書くので、tsshogi の中で書いて読み直すと日付が消え、終了日時が対局日の時刻になる（要件 4）。取り込んだ書き手（obs-shogi がいま保存に使う）も日付を落とさない
- テスト: `crates/oxshogi/src/csa/export.rs` の `start_and_end_datetimes_are_written_with_their_dates`、`crates/oxshogi/src/csa/export.rs` の `the_date_is_written_as_the_start_time_without_a_start_datetime`

### DIFF-025 USEN の手順の欄の終わりの字と、特殊な指し手の兄弟

- 対応表の行: `Record.usen`
- 入力: 平手で ７六歩・３四歩・２六歩 と指し、３四歩の後ろに投了の分岐を、７六歩の後ろに８四歩の分岐を足した棋譜（`~0.7ku2jm6y2.~2..r~1.36e.`）。７六歩の後ろに投了と３四歩を兄弟に持つ棋譜（`~0.7ku.r~1.2jm.`）
- tsshogi: `~0.7ku2jm6y2.~2..r~1.36e.r` と `~0.7ku2jm.r`。手順の欄を替えても終わりの字を空にしないので、投了の無い８四歩の欄にも `r` を書く。特殊な指し手では最後の手数を進めないので、投了の次の兄弟の３四歩を前の欄の続きに書き、投了を３四歩の後ろへ移す。読み戻すと、８四歩の後ろに投了が増え、７六歩・３四歩・投了の1本になる
- oxshogi: `~0.7ku2jm6y2.~2..r~1.36e.` と `~0.7ku.r~1.2jm.`。欄ごとに、その欄の特殊な指し手の字だけを書き、特殊な指し手の後ろの兄弟を新しい欄にする。分岐の番号も、新しい欄で数える
- 理由: 書いた USEN が、元の棋譜と違う木を表す（要件 4）。題材と作った棋譜 56 のうち 8 が当たる（変化を持ち、本譜が投了で終わる棋譜の全部）。oxshogi の書き方の USEN は、tsshogi の `newByUSEN` でも元の木に読める（55 で、残る1つは反則勝ちと反則負けがどちらも中断の `p` になる、USEN の形式の限り）。関数ごとの正解は、Rust の書いた USEN と欄の番号を tsshogi の書き方に読み替えて比べる（`crates/oxshogi/tests/tsshogi_calls/record_usen.rs` の `as_tsshogi_writes`）。oxshogi の書き方の文字列を tsshogi で読んだ結果も正解に入れる
- テスト: `crates/oxshogi/src/record/usen.rs` の `a_move_beside_a_special_move_starts_its_own_section`、`crates/oxshogi/src/record/usen.rs` の `an_end_mark_is_not_carried_over_to_the_next_section`

### DIFF-026 USEN の `.` の無い手順の欄

- 対応表の行: `static Record.newByUSEN`
- 入力: `Record.newByUSEN("~0")`、`Record.newByUSEN("~0.7ku.~1")`
- tsshogi: `TypeError: Cannot read properties of undefined (reading 'length')` を投げる。読めない USEN のほかの形では `Error` を返す
- oxshogi: `InvalidUsenError::MissingMoves` を返す
- 理由: tsshogi は欄を `.` で分けた2つ目を指し手として読み、無いことを見ない。読めない入力に `Error` を返すという `newByUSEN` の約束から外れた欠陥で、Rust で投げる（panic する）と WASM ではインスタンスごと止まる（要件 17）。関数ごとの正解は、投げた `TypeError` と `MissingMoves` を同じと読む
- テスト: `crates/oxshogi/src/record/usen.rs` の `a_section_without_a_dot_is_an_error`

### DIFF-028 USEN を読んだ後、確認で弾かれる手の先の今の手へ進む

- 対応表の行: `static Record.newByUSEN`
- 入力: 平手の開始局面から５五飛打（持ち駒に無い飛車を打つ手）で始まる手順と、その分岐を持つ USEN `~0.c28832.~1.2jm6y2.~0.6y2.` を、`newByUSEN(usen, 0, 1)` で読む
- tsshogi: 返らない。読み終えた後、今の手（５五飛打）へ進む手順の手を確認して指し（`append`）、弾かれる５五飛打を指そうとし続ける
- oxshogi: 棋譜を返し、今の手は５五飛打。進む手は確認せずに指す
- 理由: 止まらないのは欠陥（DIFF-022 と同じ形）。反則手が記録された棋譜は正常な入力で（R-RULE-002）、読み手は確認せずに木に足す。確認を通る手では、確認せずに指しても tsshogi と同じ局面と分岐の選択になる。関数ごとの正解は、`append` が偽を返す読みを外す（`tools/tsshogi/calls/record-usen.mjs` の `readExcludingDifferences`）
- テスト: `crates/oxshogi/src/record/usen.rs` の `the_current_move_is_reached_past_a_move_that_fails_validation`

## 作らない名前

### DIFF-009 棋譜の変更の通知（`Record.on`）

- 対応表の行: `Record.on`
- tsshogi: 今の手の変化などを、登録した関数に通知する
- oxshogi: 作らない
- 理由: oxshogi の棋譜は変わらない値（版）で、変更は呼んだ側が戻り値で受け取る（[decisions.md](decisions.md) の 1、「対応表の確認事項を決めたこと」）。通知する変更が無い
- テスト: なし（作らない名前。parity.md の行と、この件の対応表の行を `tests/differences.rs` が突き合わせる）
