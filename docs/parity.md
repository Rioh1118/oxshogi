# tsshogi との対応表

tsshogi 2.3.4 の公開の名前の全部を、Rust の名前・受け持つ Issue・状態と並べた表。
**tsshogi の名前を Rust に移すときは、この表で Rust の名前を引く。** 進み具合も、この表の状態で測る。

- 名前は、[glossary.md](glossary.md) の「名前の決め方」で作った。規則で1つに決まらなかった名前は、備考に理由を書いた
- Rust のモジュールは [architecture.md](architecture.md) の「tsshogi のモジュールの置き場」に合わせた。モジュールから公開する名前は、crate の根からも引ける
- 表は tsshogi の型定義から抜いた一覧（`tools/tsshogi/public-names.tsv`）と、`scripts/verify.sh` の `cargo test` が突き合わせる（`tools/repo-check` の `tests/parity.rs`）。一覧にあって表に無い名前、表にあって一覧に無い名前があると落ちる
- 状態も、関数ごとの正解（`crates/oxshogi/data/tsshogi-calls/`）の呼び出しの名前と同じ検査が突き合わせる。済みの行と、作らない行でない違える行（enum・type・interface を除く）に呼び出しが無い、呼び出しに当たる行が無い、呼び出しのある行が未着手、のどれかで落ちる。書き換えられる property を済みにするときは、`set` の呼び出しも要る
- 違える行と作らない行は、違いの一覧（[tsshogi-differences.md](tsshogi-differences.md)）の件の「対応表の行」と、`tools/repo-check` の `tests/differences.rs` が突き合わせる。一覧にあって違えるでない行、違えるなのに一覧に無い行があると落ちる
- 一覧は `scripts/write-tsshogi-golden.sh` が作り直す。tsshogi の版を上げたら、作り直した一覧に合わせて表を直す

## 並べた名前

- tsshogi の `index` から公開している名前の全部。`helpers/string` は `index` から公開していないので並べない
- クラスの公開の中身。ただし `Error` を継承するクラス（`errors` の 11 種）は、中身がどれも同じ（`data` とコンストラクタ）なので並べない
- interface の公開の中身。ただし `ImmutableX` は、同じ中身を `X` が全部持つので並べない。`Node` は継承した `ImmutableNode` の中身も並べる
- enum の値、型（`type`）のフィールドは並べない。enum の値の Rust の名前は、規則の 2 でそのまま決まる

## 列

| 列 | 書くもの |
| --- | --- |
| tsshogi の名前 | クラスと interface の中身は `持ち主.名前`、静的な中身は `static 持ち主.名前`。overload は1行にする |
| 種類 | 型定義の宣言の種類。`property` は書き換えられるもの、`readonly property` は読むだけのもの |
| Rust の名前 | 中身は `型::名前`。名前が2つ以上あるときは全部書く。trait の実装にするものは `<型 as trait>::名前`。作らないと決めたものは「作らない」と書き、受け持つ Issue に #2 を入れる |
| 受け持つ Issue | その名前を Rust に作る Issue。2つの Issue に分かれるときは `#4・#6` と書く |
| 状態 | 未着手・済み・違える。済みは根の新しい型に作ったとき。違えるは、作ったうえで（または作らないと決めて）、tsshogi と違う所を [tsshogi-differences.md](tsshogi-differences.md) の件に載せたとき。受け持つ Issue に #2 を足し、備考に件の番号を書く |
| 備考 | 名前の決め方の規則で1つに決まらなかった理由、受け持つ Issue の補足 |

## 規則に足した読み方

「名前の決め方」の規則を、この表では次のように読んだ。

- 書き換えられる property（種類が `property`）は、読む名前と、規則の 7 の `set_` の名前の2つを書く。読むだけのもの（`readonly property`・`getter`）は1つ
- 読むだけの property は getter と同じに読み、真偽なら規則の 6 で `is_` を付ける（`activeBranch` → `is_active_branch`）。書き換えられる property は値の欄として読み、`is_` を付けない（`Move.promote` → `promote`）
- `get` で始まる関数も、メソッドと同じく規則の 5 で `get` を外す（`getBlackPlayerName` → `black_player_name`）
- 静的なメソッドの `newByX` は、規則の 8 の「別の値から作るもの」として `from_x` にする（`newByXY` → `from_xy`）。静的な property の `Square.all` は、変わらない一覧なので規則の 4 で `ALL` にする
- 規則の 5 で2つの名前が同じになるとき（`get sfen` と `getSFEN`）は、引数の無い方に規則どおりの名前を残し、引数を取る方に `_with_` と、引数が何かを表す語を付ける（`getSFEN(nextPly)` → `sfen_with_next_ply`、`getUSI(opts)` → `usi_with_options`）
- 値の型（`Piece`・`Square`・`Move`）の書き換えられる property にも `set_` の名前を作る。欄は公開しない。std の `SocketAddrV4`（`port`・`set_port`）と同じ形で、中の持ち方を後から変えられる。ただし tsshogi の `Board.at` は盤の中の `Piece` そのものを返し、書き換えると盤も変わる。Rust の値の型は写しを返すので、この書き換え方はできない
- 規則の 11（std の trait）は、tsshogi の `equals` が全部の欄を比べ、`copyFrom` が写し元の全部の欄を写すので当てた。tsshogi の `copyFrom` は `Piece` の参照を写すので、写し元と写し先が同じ `Piece` を共有する。Rust では値を写す
- 規則の 12（`iter`）は、tsshogi の `forEach` と同じ順に返す
- 規則の 13（読むだけの型）の行は、`X` を作ったときに済みにする

## 表を作ったときに Issue を足した名前

tsshogi の `Record` の、今の手を動かす操作と今の手から引く値には、受け持つ Issue が無かった（#4 は「置いてよい」と書くだけ、#5 は位置の並びの型と問い合わせ）。#55 を作って当てた。`Node.customData` は #4 の範囲に足した。#55 の名前は、今の手を版の外の値 `RecordCursor` に持つと決めたので（decisions.md の「今の手の型の形を決めたこと」）、`Record::` ではなく `RecordCursor::` のメソッドにした。#6 の編集は版を書き換えるので `Record::` のメソッドに残し、今の手を動かすもの・分岐の選択に関わるものはカーソルを引数に受ける（decisions.md の「棋譜の編集を置いたこと」）。#15 の千日手の回数は、今の手を動かすたびに変わるので、`RecordCursor::` のメソッドにした（decisions.md の「千日手と終局の判定を置いたこと」）。

## `errors`（Rust: `errors`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `InvalidPieceNameError` | class | `InvalidPieceNameError` | #35 | 済み |  |
| `InvalidTurnError` | class | `InvalidTurnError` | #35 | 済み |  |
| `InvalidMoveError` | class | `InvalidMoveError` | #35 | 済み |  |
| `InvalidMoveNumberError` | class | `InvalidMoveNumberError` | #35 | 済み |  |
| `InvalidDestinationError` | class | `InvalidDestinationError` | #35 | 済み |  |
| `PieceNotExistsError` | class | `PieceNotExistsError` | #35 | 済み |  |
| `InvalidLineError` | class | `InvalidLineError` | #35 | 済み |  |
| `InvalidHandicapError` | class | `InvalidHandicapError` | #35 | 済み | `#[deprecated]`。tsshogi も非推奨で、投げる所が無い |
| `InvalidBoardError` | class | `InvalidBoardError` | #35 | 済み |  |
| `InvalidHandPieceError` | class | `InvalidHandPieceError` | #35 | 済み |  |
| `InvalidUSIError` | class | `InvalidUsiError` | #35 | 済み |  |

## `helpers/time`（Rust: `helpers::time`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `millisecondsToHHMMSS` | function | `milliseconds_to_hhmmss` | #13 | 済み |  |
| `millisecondsToMSS` | function | `milliseconds_to_mss` | #13 | 済み |  |
| `secondsToHHMMSS` | function | `seconds_to_hhmmss` | #13 | 済み |  |
| `secondsToMSS` | function | `seconds_to_mss` | #13 | 済み |  |

## `color`（Rust: `color`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `Color` | enum | `Color` | #35 | 済み |  |
| `reverseColor` | function | `reverse_color` | #35 | 済み |  |
| `colorToSFEN` | function | `color_to_sfen` | #35 | 済み |  |
| `isValidSFENColor` | function | `is_valid_sfen_color` | #35 | 済み |  |
| `parseSFENColor` | function | `parse_sfen_color` | #35 | 済み |  |

## `piece`（Rust: `piece`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `PieceType` | enum | `PieceType` | #35 | 済み |  |
| `standardPieceName` | function | `standard_piece_name` | #35 | 済み |  |
| `pieceTypes` | const | `PIECE_TYPES` | #35 | 済み |  |
| `handPieceTypes` | const | `HAND_PIECE_TYPES` | #35 | 済み |  |
| `isPromotable` | function | `is_promotable` | #35 | 済み |  |
| `promotedPieceType` | function | `promoted_piece_type` | #35 | 済み |  |
| `unpromotedPieceType` | function | `unpromoted_piece_type` | #35 | 済み |  |
| `pieceTypeToSFEN` | function | `piece_type_to_sfen` | #35 | 済み |  |
| `Piece` | class | `Piece` | #35 | 済み |  |
| `Piece.color` | property | `Piece::color`、`Piece::set_color` | #35 | 済み |  |
| `Piece.type` | property | `Piece::kind`、`Piece::set_kind` | #35 | 済み | `type` は Rust の予約語（規則の 9） |
| `Piece.constructor` | constructor | `Piece::new` | #35 | 済み |  |
| `Piece.black` | method | `Piece::black` | #35 | 済み |  |
| `Piece.white` | method | `Piece::white` | #35 | 済み |  |
| `Piece.withColor` | method | `Piece::with_color` | #35 | 済み |  |
| `Piece.equals` | method | `<Piece as PartialEq>::eq` | #35 | 済み |  |
| `Piece.promoted` | method | `Piece::promoted` | #35 | 済み |  |
| `Piece.unpromoted` | method | `Piece::unpromoted` | #35 | 済み |  |
| `Piece.isPromotable` | method | `Piece::is_promotable` | #35 | 済み |  |
| `Piece.rotate` | method | `Piece::rotate` | #35 | 済み |  |
| `Piece.id` | getter | `Piece::id` | #35 | 済み |  |
| `Piece.sfen` | getter | `Piece::sfen` | #35 | 済み |  |
| `static Piece.isValidSFEN` | method | `Piece::is_valid_sfen` | #35・#2 | 違える | tsshogi は `toString` などの `Object.prototype` の名前も真と読むが、Rust は偽を返す（`Piece::from_sfen` と同じ）。tsshogi-differences.md の DIFF-002 |
| `static Piece.newBySFEN` | method | `Piece::from_sfen` | #35・#2 | 違える | tsshogi は `toString` などの `Object.prototype` の名前も駒と読むが、その駒は Rust の型で表せないので `None` を返す。tsshogi-differences.md の DIFF-002 |

## `direction`（Rust: `direction`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `Direction` | enum | `Direction` | #35 | 済み |  |
| `reverseDirection` | function | `reverse_direction` | #35 | 済み |  |
| `directions` | const | `DIRECTIONS` | #35 | 済み |  |
| `MoveType` | enum | `MoveType` | #35 | 済み |  |
| `movableDirections` | function | `movable_directions` | #35 | 済み | `Vec<Direction>` で返す。並びは tsshogi の表の順 |
| `resolveMoveType` | function | `resolve_move_type` | #35 | 済み |  |
| `directionToDeltaMap` | const | `DIRECTION_TO_DELTA_MAP` | #35 | 済み | `DIRECTION_TO_DELTA_MAP[direction]` で `(x, y)` を引く。型は `DirectionToDeltaMap`（`Index<Direction>` を実装する） |
| `vectorToDirectionAndDistance` | function | `vector_to_direction_and_distance` | #35・#2 | 違える | `Option<(Direction, u32)>` で返す。tsshogi が `ok: false` と空の文字列の向きを返す所で `None`。tsshogi-differences.md の DIFF-005 |
| `VDirection` | enum | `VDirection` | #35 | 済み |  |
| `directionToVDirection` | function | `direction_to_v_direction` | #35 | 済み |  |
| `HDirection` | enum | `HDirection` | #35 | 済み |  |
| `directionToHDirection` | function | `direction_to_h_direction` | #35 | 済み |  |

## `square`（Rust: `square`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `Square` | class | `Square` | #35 | 済み |  |
| `Square.file` | property | `Square::file`、`Square::set_file` | #35 | 済み | `i32` で持つ。盤の外の値も持つ。計算は `i32` の端で反対の端へ回る |
| `Square.rank` | property | `Square::rank`、`Square::set_rank` | #35 | 済み | `Square.file` と同じく `i32` で持つ |
| `Square.constructor` | constructor | `Square::new` | #35 | 済み |  |
| `Square.x` | getter | `Square::x` | #35・#2 | 違える | tsshogi-differences.md の DIFF-006 |
| `Square.y` | getter | `Square::y` | #35・#2 | 違える | tsshogi-differences.md の DIFF-006 |
| `Square.index` | getter | `Square::index` | #35・#2 | 違える | tsshogi-differences.md の DIFF-006 |
| `Square.opposite` | getter | `Square::opposite` | #35・#2 | 違える | tsshogi-differences.md の DIFF-006 |
| `Square.neighbor` | method | `Square::neighbor`、`Square::neighbor_by_offset` | #35・#2 | 違える | 2つの overload。向きを取る方を `neighbor`、筋と段の差を取る方を `neighbor_by_offset` にする（規則の 10）。tsshogi-differences.md の DIFF-006 |
| `Square.directionTo` | method | `Square::direction_to` | #35・#2 | 違える | `Option<Direction>` で返す。tsshogi が空の文字列を返す所（線の上にも桂馬の跳ぶ先にも無い、同じ升）で `None`。tsshogi-differences.md の DIFF-005 |
| `Square.valid` | getter | `Square::is_valid` | #35 | 済み |  |
| `Square.equals` | method | `<Square as PartialEq>::eq` | #35 | 済み | tsshogi は `null` と比べると偽を返す。Rust では `Some(square) == other` で同じ結果になる（規則の 11） |
| `static Square.newByXY` | method | `Square::from_xy` | #35・#2 | 違える | tsshogi-differences.md の DIFF-006 |
| `static Square.newByIndex` | method | `Square::from_index` | #35 | 済み |  |
| `static Square.all` | property | `Square::ALL` | #35 | 済み |  |
| `Square.sfen` | getter | `Square::sfen` | #35・#2 | 違える | `#[deprecated]`。`Square::usi` と同じ。tsshogi-differences.md の DIFF-004 |
| `Square.usi` | getter | `Square::usi` | #35・#2 | 違える | 盤の外の段では、tsshogi が数の NaN を返すのに合わせて文字列の `NaN` を返す。tsshogi-differences.md の DIFF-004 |
| `static Square.parseSFENSquare` | method | `Square::parse_sfen_square` | #35 | 済み | `#[deprecated]`。`Square::from_usi` と同じ |
| `static Square.newByUSI` | method | `Square::from_usi` | #35 | 済み |  |

## `move`（Rust: `moves`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `Move` | class | `Move` | #36 | 済み |  |
| `Move.from` | property | `Move::from`、`Move::set_from` | #36 | 済み | `Move` に `From` を実装しない。固有の `Move::from` が `From::from` を隠し、`Move::from(x)` が読み違えられる。移動元は表に無い型 `MoveFrom`（升か、打つ駒の種類）で持つ。tsshogi の `Square \| PieceType` に当たる |
| `Move.to` | property | `Move::to`、`Move::set_to` | #36 | 済み |  |
| `Move.promote` | property | `Move::promote`、`Move::set_promote` | #36 | 済み |  |
| `Move.color` | property | `Move::color`、`Move::set_color` | #36 | 済み |  |
| `Move.pieceType` | property | `Move::piece_type`、`Move::set_piece_type` | #36 | 済み |  |
| `Move.capturedPieceType` | property | `Move::captured_piece_type`、`Move::set_captured_piece_type` | #36 | 済み |  |
| `Move.constructor` | constructor | `Move::new` | #36 | 済み |  |
| `Move.equals` | method | `<Move as PartialEq>::eq` | #36 | 済み | tsshogi は `null` と比べると偽を返す。Rust では `Some(m) == other` で同じ結果になる（規則の 11） |
| `Move.withPromote` | method | `Move::with_promote` | #36 | 済み |  |
| `Move.usi` | getter | `Move::usi` | #36 | 済み |  |
| `parseUSIMove` | function | `parse_usi_move` | #36 | 済み | 移動元・移動先・成るかの組を返す |
| `SpecialMoveType` | enum | `SpecialMoveType` | #36 | 済み |  |
| `PredefinedSpecialMove` | type | `PredefinedSpecialMove` | #36 | 済み |  |
| `AnySpecialMove` | type | `AnySpecialMove` | #36 | 済み |  |
| `SpecialMove` | type | `SpecialMove` | #36 | 済み |  |
| `specialMove` | function | `special_move` | #36 | 済み |  |
| `anySpecialMove` | function | `any_special_move` | #36 | 済み |  |
| `isKnownSpecialMove` | function | `is_known_special_move` | #36 | 済み | 指し手と特殊な指し手のどちら（tsshogi の `Move \| SpecialMove`）も、表に無い型 `MoveOrSpecialMove` で受ける |
| `areSameSpecialMoves` | function | `are_same_special_moves` | #36 | 済み | `SpecialMove` の `==` と同じ |
| `areSameMoves` | function | `are_same_moves` | #36 | 済み | `MoveOrSpecialMove` の `==` と同じ |

## `hand`（Rust: `hand`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `ImmutableHand` | interface | `&Hand` | #36 | 済み | 読むだけの型は作らず、借用で読む（規則の 13）。`Hand` を作ったときに済みにする |
| `Hand` | class | `Hand` | #36 | 済み |  |
| `Hand.constructor` | constructor | `Hand::new` | #36 | 済み |  |
| `Hand.counts` | getter | `Hand::counts` | #36 | 済み |  |
| `Hand.count` | method | `Hand::count` | #36・#2 | 違える | tsshogi は一度も書いていない玉と成った駒の枚数に NaN を返す。Rust は 0 を返す（整数で NaN を表せない）。tsshogi-differences.md の DIFF-001 |
| `Hand.set` | method | `Hand::set` | #36 | 済み |  |
| `Hand.add` | method | `Hand::add` | #36・#2 | 違える | 一度も書いていない玉と成った駒に足すと、tsshogi は NaN を返し、Rust は 0 に足した数を返す（`Hand.count` の行）。tsshogi-differences.md の DIFF-001 |
| `Hand.reduce` | method | `Hand::reduce` | #36・#2 | 違える | 一度も書いていない玉と成った駒から減らすと、tsshogi は NaN を返し、Rust は 0 から減らした数を返す（`Hand.count` の行）。tsshogi-differences.md の DIFF-001 |
| `Hand.forEach` | method | `Hand::iter` | #36 | 済み | 歩・香・桂・銀・金・角・飛の順に、0 枚の駒も含めて7組を返す（規則の 12）。tsshogi と同じく枚数を丸めずに返し、負の枚数もそのまま返す（`count` は負の枚数を 0 に丸める） |
| `Hand.sfenBlack` | getter | `Hand::sfen_black` | #36 | 済み |  |
| `Hand.sfenWhite` | getter | `Hand::sfen_white` | #36 | 済み |  |
| `Hand.formatSFEN` | method | `Hand::format_sfen_for` | #36 | 済み | 同じ名前の静的なメソッドがあるので、片方の持ち駒を書くこちらに、誰の持ち駒としてかを表す `_for` を付ける（`hand.format_sfen_for(Color::White)`）（規則の 10） |
| `static Hand.formatSFEN` | method | `Hand::format_sfen` | #36 | 済み | SFEN の持ち駒の欄は両者の持ち駒を書く。同じく両者を読む `Hand::parse_sfen` と対にし、こちらに規則どおりの名前を残す（規則の 10） |
| `static Hand.isValidSFEN` | method | `Hand::is_valid_sfen` | #36 | 済み |  |
| `static Hand.parseSFEN` | method | `Hand::parse_sfen` | #36 | 済み |  |
| `Hand.copyFrom` | method | `<Hand as Clone>::clone_from` | #36 | 済み |  |

## `board`（Rust: `board`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `ImmutableBoard` | interface | `&Board` | #36 | 済み | 読むだけの型は作らず、借用で読む（規則の 13）。`Board` を作ったときに済みにする |
| `Board` | class | `Board` | #36 | 済み |  |
| `Board.constructor` | constructor | `Board::new` | #36 | 済み |  |
| `Board.at` | method | `Board::at` | #36・#2 | 違える | 番号（`Square::index`）が 0〜80 の外の升は `None`。tsshogi はその升に置いた駒を読み戻せるが、Rust は置かない（`Board::set` の行）。tsshogi-differences.md の DIFF-006・DIFF-007 |
| `Board.set` | method | `Board::set` | #36・#2 | 違える | 番号が 0〜80 の外の升には置かない。tsshogi-differences.md の DIFF-006・DIFF-007 |
| `Board.swap` | method | `Board::swap` | #36 | 済み |  |
| `Board.remove` | method | `Board::remove` | #36 | 済み |  |
| `Board.listNonEmptySquares` | method | `Board::list_non_empty_squares` | #36 | 済み |  |
| `Board.listSquaresByColor` | method | `Board::list_squares_by_color` | #36 | 済み |  |
| `Board.listSquaresByPiece` | method | `Board::list_squares_by_piece` | #36 | 済み |  |
| `Board.clear` | method | `Board::clear` | #36 | 済み |  |
| `Board.sfen` | getter | `Board::sfen` | #36 | 済み |  |
| `Board.resetBySFEN` | method | `Board::reset_by_sfen` | #36 | 済み |  |
| `Board.findKing` | method | `Board::find_king` | #36 | 済み |  |
| `Board.hasPower` | method | `Board::has_power` | #37 | 済み | `doMove` の確認が使うので #14 から移した（判断ログ「局面を置いたこと」）。3つ目の引数（tsshogi の `index` から公開していない型 `PowerDetectionOption`）は、表に無い struct `PowerDetectionOption` で受ける。省くときは `PowerDetectionOption::default()` |
| `Board.isChecked` | method | `Board::is_checked` | #37 | 済み | `Board.hasPower` と同じく #14 から移した |
| `static Board.isValidSFEN` | method | `Board::is_valid_sfen` | #36 | 済み |  |
| `Board.copyFrom` | method | `<Board as Clone>::clone_from` | #36 | 済み |  |

## `position`（Rust: `position`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `InitialPositionType` | enum | `InitialPositionType` | #37 | 済み | 14 種（平手・空の盤・駒落ち 10・詰将棋 2）。tsshogi のソースのコメントは非推奨と書くが、型定義に `@deprecated` が無いので `#[deprecated]` を付けない |
| `InitialPositionSFEN` | enum | `InitialPositionSfen` | #37 | 済み | 値が SFEN の文字列の enum なので、値の無い struct に `&str` の定数を置く（`InitialPositionSfen::STANDARD`）。定数の名前は enum の鍵のまま（規則の 4） |
| `initialPositionTypeToSFEN` | function | `initial_position_type_to_sfen` | #37 | 済み |  |
| `isPromotableRank` | function | `is_promotable_rank` | #37 | 済み |  |
| `PositionChange` | type | `PositionChange` | #17 | 済み | `move` は Rust の予約語（規則の 9）なので、欄の名前を `edit_move` にした。`move` の中身（`{ from: Square \| Piece; to: Square \| Color }`）は、表に無い struct `EditMove` と enum `EditFrom`・`EditTo` で持つ |
| `ImmutablePosition` | interface | `&Position` | #37 | 済み | 読むだけの型は作らず、借用で読む（規則の 13）。`Position` を作ったときに済みにする |
| `DoMoveOption` | type | `DoMoveOption` | #37 | 済み | 欄を公開した struct（`ignore_validation`）。`Default` が tsshogi で省いたときと同じ |
| `Position` | class | `Position` | #37 | 済み |  |
| `Position.constructor` | constructor | `Position::new` | #37 | 済み | |
| `Position.board` | getter | `Position::board` | #37 | 済み | `&Board` を返す。tsshogi は書き換えられる `Board` を返すが、Rust では局面の盤を外から書き換える道を作っていない（`blackHand`・`whiteHand`・`hand` も同じ） |
| `Position.color` | getter | `Position::color` | #37 | 済み |  |
| `Position.blackHand` | getter | `Position::black_hand` | #37 | 済み |  |
| `Position.whiteHand` | getter | `Position::white_hand` | #37 | 済み |  |
| `Position.hand` | method | `Position::hand` | #37 | 済み |  |
| `Position.checked` | getter | `Position::is_checked` | #37 | 済み | `board.isChecked(color)` を呼ぶだけなので、`Board.isChecked` と一緒に #14 から移した |
| `Position.createMove` | method | `Position::create_move` | #37 | 済み |  |
| `Position.createMoveByUSI` | method | `Position::create_move_by_usi` | #37 | 済み |  |
| `Position.isPawnDropMate` | method | `Position::is_pawn_drop_mate` | #37 | 済み | `isValidMove` が使うので #14 から移した |
| `Position.listAttackers` | method | `Position::list_attackers` | #14 | 済み |  |
| `Position.listAttackersByPiece` | method | `Position::list_attackers_by_piece` | #14 | 済み |  |
| `Position.isValidMove` | method | `Position::is_valid_move` | #37 | 済み | `doMove` が既定で先に呼ぶので #14 から移した。打つ手の枚数の確認は、玉と成った駒では tsshogi と同じく行わない（tsshogi ではその枚数が NaN で 0 と等しくない） |
| `Position.doMove` | method | `Position::do_move` | #37 | 済み | 2つ目の引数は省けないので、tsshogi で省くときは `DoMoveOption::default()` を渡す。玉と成った駒の持ち駒は足し引きしない（tsshogi では NaN のまま変わらない） |
| `Position.undoMove` | method | `Position::undo_move` | #37 | 済み |  |
| `Position.isValidEditing` | method | `Position::is_valid_editing` | #17・#2 | 違える | 駒台の玉と成った駒は、tsshogi と同じく枚数を見ない（tsshogi ではその枚数が NaN で 0 と等しくない）。番号が 0〜80 の外の升に編集で置いた駒は残らないので、その升から動かす編集は偽。tsshogi-differences.md の DIFF-007 |
| `Position.edit` | method | `Position::edit` | #17・#2 | 違える | 駒台の玉と成った駒の枚数は足し引きしない（tsshogi では NaN のまま変わらない）。番号が 0〜80 の外の升へ置いた駒は残らない。tsshogi-differences.md の DIFF-007 |
| `Position.reset` | method | `Position::reset` | #37 | 済み | `InitialPositionType` と同じく、tsshogi のソースのコメントは非推奨と書くが `#[deprecated]` を付けない |
| `Position.sfen` | getter | `Position::sfen` | #37 | 済み | 手数の欄を 1 にした SFEN。手数を取る方は `sfen_with_next_ply` |
| `Position.getSFEN` | method | `Position::sfen_with_next_ply` | #37 | 済み | 規則の 5 で `get sfen` と同じ名前になるので、引数を取るこちらに `_with_next_ply` を付ける（規則の 10）。引数は SFEN の手数の欄に書く「次の手」の手数で、今のノードの手数ではない（tsshogi の `Record.sfen` は今の手数に 1 を足して渡す） |
| `Position.resetBySFEN` | method | `Position::reset_by_sfen` | #37 | 済み |  |
| `Position.setColor` | method | `Position::set_color` | #17 | 済み |  |
| `static Position.isValidSFEN` | method | `Position::is_valid_sfen` | #37 | 済み | 前置きの `sfen` の欄と、手数の欄の省略を受ける。手数の欄は数字を1つ含めばよい。`resetBySFEN`・`newBySFEN` と同じ読み手を使う（要件 16） |
| `static Position.newBySFEN` | method | `Position::from_sfen` | #37 | 済み |  |
| `Position.copyFrom` | method | `<Position as Clone>::clone_from` | #37 | 済み |  |
| `Position.clone` | method | `<Position as Clone>::clone` | #37 | 済み |  |
| `countExistingPieces` | function | `count_existing_pieces` | #37 | 済み | 駒の種類を鍵にしたオブジェクト（tsshogi の `index` から公開していない型 `PieceCounts`）は、表に無い struct `PieceCounts` で返し、`counts[PieceType::Pawn]` で引く |
| `countNotExistingPieces` | function | `count_not_existing_pieces` | #37 | 済み |  |
| `JishogiDeclarationRule` | enum | `JishogiDeclarationRule` | #16 | 済み |  |
| `JishogiDeclarationResult` | enum | `JishogiDeclarationResult` | #16 | 済み |  |
| `countJishogiPoint` | function | `count_jishogi_point` | #16 | 済み |  |
| `countJishogiDeclarationPoint` | function | `count_jishogi_declaration_point` | #16 | 済み |  |
| `judgeJishogiDeclaration` | function | `judge_jishogi_declaration` | #16 | 済み |  |

## `text`（Rust: `text`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `stringToNumber` | function | `string_to_number` | #13・#2 | 違える | tsshogi は `toString` などの `Object.prototype` の名前に関数を返すが、Rust は `None` を返す。tsshogi-differences.md の DIFF-017 |
| `stringToPieceType` | function | `string_to_piece_type` | #13・#2 | 違える | tsshogi は `toString` などの `Object.prototype` の名前に関数を返すが、Rust は `None` を返す。tsshogi-differences.md の DIFF-017 |
| `numberToKanji` | function | `number_to_kanji` | #13 | 済み |  |
| `fileToMultiByteChar` | function | `file_to_multi_byte_char` | #13 | 済み |  |
| `rankToKanji` | function | `rank_to_kanji` | #13 | 済み |  |
| `pieceTypeToStringForMove` | function | `piece_type_to_string_for_move` | #13 | 済み |  |
| `pieceTypeToStringForBoard` | function | `piece_type_to_string_for_board` | #13 | 済み |  |
| `formatSpecialMove` | function | `format_special_move` | #13 | 済み |  |
| `getDirectionModifier` | function | `direction_modifier` | #7 | 済み | JKF の書き手（`relative`）が使うので、#13 から前倒しした |
| `formatMove` | function | `format_move` | #13 | 済み | 引数 `opt` は名前の無い型なので、`FormatMoveOptions` と名付けた |
| `formatPV` | function | `format_pv` | #22 | 済み |  |
| `parsePV` | function | `parse_pv` | #22 | 済み | tsshogi と同じく日本語の読み筋（`▲７六歩△３四歩`）を読む。エンジンが送る USI の読み筋は、表の外の `parse_usi_pv` で読み、止まった理由も返す（decisions.md の「読み筋を読み書きすること」） |
| `parseMoves` | function | `parse_moves` | #13 | 済み | tsshogi と同じく、読めた手の並びと、読めなかったときの `InvalidMoveError` の組を返す |

## `record`（Rust: `record`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `RecordMetadataKey` | enum | `RecordMetadataKey` | #4 | 済み |  |
| `ImmutableRecordMetadata` | interface | `&RecordMetadata` | #4 | 済み | 読むだけの型は作らず、借用で読む（規則の 13）。`RecordMetadata` を作ったときに済みにする |
| `getBlackPlayerName` | function | `black_player_name` | #4 | 済み |  |
| `getWhitePlayerName` | function | `white_player_name` | #4 | 済み |  |
| `getBlackPlayerNamePreferShort` | function | `black_player_name_prefer_short` | #4 | 済み |  |
| `getWhitePlayerNamePreferShort` | function | `white_player_name_prefer_short` | #4 | 済み |  |
| `RecordMetadata` | class | `RecordMetadata` | #4 | 済み |  |
| `RecordMetadata.constructor` | constructor | `RecordMetadata::new` | #4 | 済み | |
| `RecordMetadata.standardMetadataKeys` | getter | `RecordMetadata::standard_metadata_keys` | #4 | 済み |  |
| `RecordMetadata.getStandardMetadata` | method | `RecordMetadata::standard_metadata` | #4 | 済み |  |
| `RecordMetadata.setStandardMetadata` | method | `RecordMetadata::set_standard_metadata` | #4 | 済み | 読み手が見出しを組むのに使うので、#6 から移した |
| `RecordMetadata.customMetadataKeys` | getter | `RecordMetadata::custom_metadata_keys` | #4 | 済み |  |
| `RecordMetadata.getCustomMetadata` | method | `RecordMetadata::custom_metadata` | #4 | 済み |  |
| `RecordMetadata.setCustomMetadata` | method | `RecordMetadata::set_custom_metadata` | #4 | 済み | 読み手が見出しを組むのに使うので、#6 から移した |
| `ImmutableNode` | interface | `Node` | #4 | 済み | 読むだけの型は作らない（規則の 13）。`Node<'_>` は版を借りてノードを指す値で、書き換えられないので、`Node` と同じ Rust の名前にする（規則の 10）。`Node` を作ったときに済みにする。中身は `Node` の行にある |
| `Node` | interface | `Node` | #4 | 済み | 版（`Record`）を借りてノードを指す値 `Node<'_>`。書き換えられないので、`ImmutableNode` と同じ Rust の名前にする（規則の 10）。書き換えは `Record::node_mut` が返す `NodeMut<'_>` で行う（decisions.md の「木の型の形を決めたこと」） |
| `Node.prev` | readonly property | `Node::prev` | #4 | 済み |  |
| `Node.next` | readonly property | `Node::next` | #4 | 済み |  |
| `Node.branch` | readonly property | `Node::branch` | #4 | 済み |  |
| `Node.comment` | property | `Node::comment`、`NodeMut::set_comment` | #4 | 済み | 書き換えは `NodeMut`。読み手が木を組むのに使うので、setter も #4 で作る |
| `Node.bookmark` | property | `Node::bookmark`、`NodeMut::set_bookmark` | #4 | 済み | 書き換えは `NodeMut`。読み手が木を組むのに使うので、setter も #4 で作る |
| `Node.customData` | property | `Node::custom_data`、`NodeMut::set_custom_data` | #4 | 済み | 中身は `serde_json::Value`（decisions.md の「木の型の形を決めたこと」）。書き換えは `NodeMut` |
| `Node.setElapsedMs` | method | `NodeMut::set_elapsed_ms` | #4 | 済み | 読み手が木を組むのに使うので、#6 から移した |
| `Node.ply` | readonly property | `Node::ply` | #4 | 済み |  |
| `Node.branchIndex` | readonly property | `Node::branch_index` | #4 | 済み |  |
| `Node.activeBranch` | readonly property | `RecordCursor::is_active_branch` | #55 | 済み |  |
| `Node.nextColor` | readonly property | `Node::next_color` | #4 | 済み |  |
| `Node.move` | readonly property | `Node::recorded_move` | #4 | 済み | `move` は Rust の予約語（規則の 9）。指し手と特殊な指し手のどちらかを持つ |
| `Node.isCheck` | readonly property | `Node::is_check` | #4 | 済み | ノードが持つ値で、手を足すときに #37 の `Position::is_checked` で求める。#14 から移した |
| `Node.sfen` | readonly property | `Node::sfen` | #5 | 済み | ノードに持たず、開始局面から指し直して求める（decisions.md の「位置の型の形を決めたこと」）。局面そのものは `Node::position` |
| `Node.displayText` | readonly property | `Node::display_text` | #13・#2 | 違える | ノードに持たず、引くたびに作る。1本の手順の全部は `LineRow::display_text`（decisions.md の「表記を置いたこと」）。特殊な指し手の後に足した手の「同」が違う。tsshogi-differences.md の DIFF-018 |
| `Node.timeText` | readonly property | `Node::time_text` | #13 | 済み |  |
| `Node.hasBranch` | readonly property | `Node::has_branch` | #4 | 済み |  |
| `Node.isFirstBranch` | readonly property | `Node::is_first_branch` | #4 | 済み |  |
| `Node.isLastMove` | readonly property | `Node::is_last_move` | #4 | 済み |  |
| `Node.elapsedMs` | readonly property | `Node::elapsed_ms` | #4 | 済み |  |
| `Node.totalElapsedMs` | readonly property | `Node::total_elapsed_ms` | #4 | 済み |  |
| `USIFormatOptions` | type | `UsiFormatOptions` | #10 | 済み | 名前の無い欄の型。`break` は Rust の予約語なので、特殊な指し手の種類の名前で `interrupt` にした（規則の 9） |
| `ImmutableRecord` | interface | `&Record` | #4 | 済み | 読むだけの型は作らず、借用で読む（規則の 13）。`Record` を作ったときに済みにする |
| `Record` | class | `Record` | #4 | 済み |  |
| `Record.metadata` | property | `Record::metadata`、`Record::set_metadata` | #4 | 済み | 読み手が見出しを組むのに使うので、setter も #4 で作る |
| `Record.constructor` | constructor | `Record::new` | #4 | 済み |  |
| `Record.initialPosition` | getter | `Record::initial_position` | #4 | 済み |  |
| `Record.position` | getter | `RecordCursor::position` | #55・#2 | 違える | tsshogi は読み終えた直後の今の局面が、確認で弾かれる手を戻したずれを持つことがある。カーソルは開始局面から始める。tsshogi-differences.md の DIFF-023 |
| `Record.first` | getter | `Record::first` | #4 | 済み |  |
| `Record.current` | getter | `RecordCursor::current` | #55 | 済み | ノードを持ち運ぶ値 `NodeId` を返す。ノードは `Record::node` で引く |
| `Record.moves` | getter | `RecordCursor::moves` | #55 | 済み |  |
| `Record.movesBefore` | getter | `RecordCursor::moves_before` | #55 | 済み |  |
| `Record.length` | getter | `RecordCursor::length` | #55 | 済み | 今の手から選んでいる分岐を末端まで辿った手数で、要素の数ではない。要素の数を表す `len` にはしない |
| `Record.branchBegin` | getter | `RecordCursor::branch_begin` | #55 | 済み |  |
| `Record.clear` | method | `Record::clear` | #4 | 済み |  |
| `Record.goBack` | method | `RecordCursor::go_back` | #55 | 済み |  |
| `Record.goForward` | method | `RecordCursor::go_forward` | #55 | 済み |  |
| `Record.goto` | method | `RecordCursor::goto` | #55 | 済み |  |
| `Record.gotoNode` | method | `RecordCursor::goto_node` | #55 | 済み |  |
| `Record.resetAllBranchSelection` | method | `RecordCursor::reset_all_branch_selection` | #55 | 済み |  |
| `Record.switchBranchByIndex` | method | `RecordCursor::switch_branch_by_index` | #55 | 済み | `_switchBranchByIndex` と同じ Rust の名前にする（規則の 10）。tsshogi での違いは `changePosition` の通知を出すかだけで、oxshogi は通知を持たない（`Record.on`） |
| `Record._switchBranchByIndex` | method | `RecordCursor::switch_branch_by_index` | #55 | 済み | `switchBranchByIndex` と同じ Rust の名前にする（規則の 10）。名前の頭の `_` は TS で内向きの印だが、型定義では公開 |
| `Record.append` | method | `Record::append` | #6 | 済み | 今の手を版の外に持つので（#55）、カーソル `RecordCursor` を受けて動かす。今の手を除いて木に手を足す部分は、#4 の `Record::append_after` |
| `Record.swapWithNextBranch` | method | `Record::swap_with_next_branch` | #6 | 済み | 今の手でなく、渡したノードを並べ替える。分岐の選択をノードに保つために、カーソルを受ける（decisions.md の「棋譜の編集を置いたこと」） |
| `Record.swapWithPreviousBranch` | method | `Record::swap_with_previous_branch` | #6 | 済み | `swapWithNextBranch` と同じく、渡したノードを並べ替え、カーソルを受ける |
| `Record.removeCurrentMove` | method | `Record::remove_current_move` | #6 | 済み | カーソルを受けて1手前へ戻す |
| `Record.removeNextMove` | method | `Record::remove_next_move` | #6 | 済み | 今の手でなく、渡したノードの次の手を消す。カーソルは動かさない |
| `Record.merge` | method | `Record::merge` | #39 | 済み | `append` と同じくカーソルを受け、元の今の手へ戻す。開始局面が違うときの `false` は `RecordMergeError::InitialPositionMismatch` にし、足した手と飛ばした手の数（`MergeCounts`）を返す |
| `Record.mergeIntoCurrentPosition` | method | `Record::merge_into_current_position` | #39 | 済み | カーソルを受け、カーソルの今の手から足す。戻り値の `{successCount, skipCount}` は `MergeCounts` |
| `Record.jumpToBookmark` | method | `RecordCursor::jump_to_bookmark` | #55・#2 | 違える | 確認で弾かれる手の先のしおりへ、tsshogi は返らなくなる。oxshogi は確認せずに指して着く。tsshogi-differences.md の DIFF-022 |
| `Record.repetition` | getter | `RecordCursor::is_repetition` | #15・#2 | 違える | 回数は今の手と一緒に動くので、カーソルに持つ。tsshogi は読み終えた直後の回数が、確認で弾かれる手を戻したずれた局面で数えたものになることがある。カーソルは開始局面を1回数えて始める。tsshogi-differences.md の DIFF-023 |
| `Record.getRepetitionCount` | method | `RecordCursor::repetition_count` | #15・#2 | 違える | 数を `usize` で返す。数えていない局面は 0。読み終えた直後の回数は DIFF-023 |
| `Record.perpetualCheck` | getter | `RecordCursor::perpetual_check` | #15・#2 | 違える | 王手を続けた側を `Option<Color>` で返す。読み終えた直後の回数は DIFF-023 |
| `Record.usi` | getter | `RecordCursor::usi` | #10 | 済み | 選択肢を既定にした USI。選択肢を取る方は `usi_with_options`。tsshogi は分岐点ごとに選んでいる分岐を辿って書き、その選択はカーソルが持つので（#55）、`RecordCursor::` のメソッドにして版を受ける。位置 `NodePath` から書く `Record::usi_at` は表の外（decisions.md の「棋譜の USI を読み書きすること」） |
| `Record.getUSI` | method | `RecordCursor::usi_with_options` | #10 | 済み | 規則の 5 で `get usi` と同じ名前になるので、選択肢を取るこちらを `usi_with_options` にする（規則の 10）。`Record.usi` と同じく `RecordCursor::` のメソッド |
| `Record.sfen` | getter | `RecordCursor::sfen` | #55・#2 | 違える | tsshogi は読み終えた直後の今の局面が、確認で弾かれる手を戻したずれを持つことがある。カーソルは開始局面から始める。tsshogi-differences.md の DIFF-023 |
| `Record.usen` | getter | `RecordCursor::usen` | #38・#2 | 違える | 今のノードが入る欄の番号を返し、今の手はカーソルが持つので（#55）、`Record.usi` と同じく `RecordCursor::` のメソッドにして版を受ける。tsshogi は欄を替えても終わりの字を持ち越し、特殊な指し手の兄弟を前の欄の続きに書く。tsshogi-differences.md の DIFF-025 |
| `Record.bookmarks` | getter | `Record::bookmarks` | #4・#2 | 違える | tsshogi は `toString` などの `Object.prototype` の名前のしおりを落とすが、Rust は返す。tsshogi-differences.md の DIFF-008 |
| `Record.forEach` | method | `Record::iter` | #4 | 済み | 全部のノード（`Node<'_>`）を tsshogi の `forEach` と同じ順に返す（規則の 12）。tsshogi の handler は書き換えられる `Node` を受け取るが、版は変わらない値なので（decisions.md の 1）、書き換えは #6 の編集で行い、`iter_mut` は作らない |
| `Record.getSubtree` | method | `RecordCursor::subtree` | #39 | 済み | 今の手と今の局面から切り出すので、`Record.usi` と同じく `RecordCursor::` のメソッドにして版を受ける。tsshogi が返す棋譜の今の手（開始局面と、分岐点ごとに最後に足した分岐の選択）を、新しい棋譜と組の `RecordCursor` で返す |
| `Record.on` | method | 作らない | #2 | 違える | 版は変わらない値で（decisions.md の 1）、変更は呼んだ側が戻り値で受け取るので、通知が伝えることが無い。tsshogi-differences.md の DIFF-009 |
| `static Record.newByUSI` | method | `import_usi` | #10 | 済み | tsshogi が黙って捨てる欄を読み飛ばした行として返すので、ほかの形式の読み手（`import_kif` など）と同じく `ImportedRecord` を返す `import_` にした。規則の 8 の `from_` は、その型の値を返すものに使う |
| `static Record.newByUSEN` | method | `import_usen` | #38・#2 | 違える | `newByUSI` と同じく、読まなかった字を読み飛ばした行として返すので `import_` にした。棋譜（`ImportedRecord`）と、欄の番号と手数の所にいる今の手（`RecordCursor`）の組を返す。tsshogi は `.` の無い欄で投げ、升にも持ち駒にも当たらない移動元の手を足し、確認で弾かれる手の先の今の手へ進めずに返らない。盤の外の升へ動かした駒を持たない。tsshogi-differences.md の DIFF-007・DIFF-026・DIFF-027・DIFF-028 |
| `getNextColorFromUSI` | function | `next_color_from_usi` | #10 | 済み |  |

## `kakinoki`（Rust: `kakinoki`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `KakinokiFormatType` | enum | `KakinokiFormatType` | #8 | 済み |  |
| `kakinokiToMetadataKey` | function | `kakinoki_to_metadata_key` | #4・#2 | 違える | tsshogi は `toString` などの `Object.prototype` の名前に関数を返すが、Rust は `None` を返す。tsshogi-differences.md の DIFF-003 |
| `metadataKeyToKakinoki` | function | `metadata_key_to_kakinoki` | #7 | 済み | JKF の書き手（見出しのキー）が使うので、#11 から前倒しした |
| `importKIF` | function | `import_kif` | #8・#2 | 違える | 読み飛ばした行も返す（`ImportedRecord`）。tsshogi の知らない手合割5種を spec の配置で読む。`toString` などの見出しのキー・終局の語・持ち駒の枚数を、知らないキー・名前だけの特殊な指し手・1 枚にする。tsshogi-differences.md の DIFF-012・DIFF-019 |
| `importKI2` | function | `import_ki2` | #8・#2 | 違える | `importKIF` と同じ。tsshogi-differences.md の DIFF-012・DIFF-019 |
| `formatKIFMove` | function | `format_kif_move` | #13 | 済み | 引数 `options` は名前の無い型なので、`FormatKifMoveOptions` と名付けた |
| `exportKIF` | function | `export_kif` | #11 | 済み | 引数 `options` の型は tsshogi が公開していない `KIFExportOptions` で、`KifExportOptions` として公開する。改行は `ReturnCode` |
| `exportKI2` | function | `export_ki2` | #11 | 済み | 引数 `options` の型は tsshogi が公開していない `KI2ExportOptions` で、`Ki2ExportOptions` として公開する |
| `exportBOD` | function | `export_bod` | #11 | 済み | tsshogi は棋譜の今の局面を書く。木は今の位置を持たない（#55）ので、書くノード（`Node`）と改行を受ける |

## `csa`（Rust: `csa`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `getSpecialMoveByName` | function | `special_move_by_name` | #7 | 済み | JKF の読み手（`special`）が使うので、#9 から前倒しした |
| `parseCSAMove` | function | `parse_csa_move` | #9・#2 | 違える | 理由は `InvalidCsaMoveError` で返す。移動先の筋か段が数字でも空白でもない文は、指せない手にする。tsshogi-differences.md の DIFF-020 |
| `importCSA` | function | `import_csa` | #9・#2 | 違える | 読み飛ばした行も返す（`ImportedRecord`）。読めなかった行は行番号と理由（`InvalidCsaError`）で返す。`$EVENT` を棋戦に入れる。`toString` などの `$` のキーを、知らないキーにする。盤の外の升へ動かした駒を持たない。切れたサロゲートペアの片割れを U+FFFD にする。tsshogi-differences.md の DIFF-007・DIFF-011・DIFF-019・DIFF-024 |
| `CSAV3Options` | type | `CsaV3Options` | #11 | 済み | `encoding` は文字列ではなく `CsaV3Encoding` で受ける |
| `CSAExportOptions` | type | `CsaExportOptions` | #11 | 済み | `comment` は `String` で、空なら書かない |
| `getCSASpecialMoveName` | function | `csa_special_move_name` | #7 | 済み | JKF の書き手（`special`）が使うので、#11 から前倒しした |
| `formatCSAMove` | function | `format_csa_move` | #11 | 済み |  |
| `exportCSA` | function | `export_csa` | #11・#2 | 違える | `$START_TIME` に開始日時を日付ごと、`$END_TIME` に終了日時を書く。tsshogi は今選んでいる分岐を本譜として書くが、木は分岐の選択を持たない（#55）ので、最初の分岐を辿る。tsshogi-differences.md の DIFF-021 |

## `jkf`（Rust: `jkf`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `JKF` | type | `Jkf` | #7 | 済み | 見出しは `JkfHeader` で、JS のオブジェクトと同じ順にキーを並べる |
| `JKFInitial` | type | `JkfInitial` | #7 | 済み |  |
| `JKFInitialData` | type | `JkfInitialData` | #7 | 済み |  |
| `JKFSquare` | type | `JkfSquare` | #7 | 済み |  |
| `JKFHands` | type | `JkfHands` | #7 | 済み |  |
| `JKFHand` | type | `JkfHand` | #7 | 済み | 読むとき、玉と成った駒の枚数は使わない（局面はそれらの枚数を持たない） |
| `JKFColor` | enum | `JkfColor` | #7 | 済み |  |
| `JKFMoveWithForksAndInfo` | type | `JkfMoveWithForksAndInfo` | #7 | 済み | `move` は Rust の予約語なので、欄の名前を `recorded_move` にした（JSON のキーは `move`） |
| `JKFSpecial` | enum | `JkfSpecial` | #7 | 済み | tsshogi の 15 語に、封じ手の `FUUJITE` と、ほかの語を持つ `Other` を足した |
| `JKFForks` | type | `JkfForks` | #7 | 済み |  |
| `JKFFork` | type | `JkfFork` | #7 | 済み |  |
| `JKFConsumption` | type | `JkfConsumption` | #7 | 済み |  |
| `JKFMove` | type | `JkfMove` | #7 | 済み |  |
| `JKFTime` | type | `JkfTime` | #7 | 済み |  |
| `JKFPlaceFormat` | type | `JkfPlaceFormat` | #7 | 済み |  |
| `JKFKind` | enum | `JkfKind` | #7 | 済み |  |
| `importJKFString` | function | `import_jkf_string` | #7・#2 | 違える | tsshogi の JKF の型に合わない値と、41 段より深い分岐を読まない。読めなかった理由の文は tsshogi と違う。`FUUJITE` を「封じ手」と読む。tsshogi-differences.md の DIFF-010・DIFF-014・DIFF-015・DIFF-016 |
| `importJKF` | function | `import_jkf` | #7・#2 | 違える | `importJKFString` と同じ。型に合わない値は、`Jkf` へ読む段（serde）で弾く。tsshogi-differences.md の DIFF-010・DIFF-014・DIFF-015・DIFF-016 |
| `exportJKFString` | function | `export_jkf_string` | #7・#2 | 違える | `exportJKF` と同じ。空白を入れずに書き、キーの順も tsshogi と同じ。tsshogi-differences.md の DIFF-010・DIFF-013 |
| `exportJKF` | function | `export_jkf` | #7・#2 | 違える | 名前だけの特殊な手を書き、`same` を升の値で決める。tsshogi-differences.md の DIFF-010・DIFF-013 |

## `detect`（Rust: `detect`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `RecordFormatType` | enum | `RecordFormatType` | #12 | 済み | tsshogi は数の enum。関数ごとの正解は値の名前（`KIF` など）で書いて比べる |
| `detectRecordFormat` | function | `detect_record_format` | #12 | 済み |  |
