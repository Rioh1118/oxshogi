//! 差分テスト: tsshogi の color・piece・direction・square・errors・move・hand・board・position を呼んだ結果（`data/tsshogi-calls/`）と、
//! 同じ呼び出しを Rust でした結果を比べる。違いが1つでもあれば落ちる。
//! 正解は `bash scripts/write-tsshogi-golden.sh` が作り、このテストは Node なしで読む。

// 正解をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
// tsshogi で非推奨の `Square.sfen` などの結果も比べる。
#![allow(deprecated)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use oxshogi::{
    any_special_move, are_same_moves, are_same_special_moves, color_to_sfen, count_existing_pieces,
    count_not_existing_pieces, direction_to_h_direction, direction_to_v_direction,
    initial_position_type_to_sfen, is_known_special_move, is_promotable, is_promotable_rank,
    is_valid_sfen_color, movable_directions, parse_sfen_color, parse_usi_move, piece_type_to_sfen,
    promoted_piece_type, resolve_move_type, reverse_color, reverse_direction, special_move,
    standard_piece_name, unpromoted_piece_type, vector_to_direction_and_distance, Board, Color,
    Direction, DoMoveOption, HDirection, Hand, InitialPositionSfen, InitialPositionType,
    InvalidBoardError, InvalidDestinationError, InvalidHandPieceError, InvalidHandicapError,
    InvalidLineError, InvalidMoveError, InvalidMoveNumberError, InvalidPieceNameError,
    InvalidTurnError, InvalidUsiError, Move, MoveFrom, MoveOrSpecialMove, MoveType, Piece,
    PieceCounts, PieceNotExistsError, PieceType, Position, PowerDetectionOption, SpecialMove,
    SpecialMoveType, Square, VDirection, DIRECTIONS, DIRECTION_TO_DELTA_MAP, HAND_PIECE_TYPES,
    PIECE_TYPES,
};
use serde_json::{json, Map, Value};

/// 正解の1ファイル。tsshogi のモジュール1つ。
struct Golden {
    module: &'static str,
    calls: Map<String, Value>,
}

fn read_golden(module: &'static str) -> Golden {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/tsshogi-calls")
        .join(format!("{module}.json"));
    let mut golden: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(golden["tsshogi"], "2.3.4", "{module}");
    assert_eq!(golden["module"], module);
    let Value::Object(calls) = golden["calls"].take() else {
        panic!("{module}: calls が無い");
    };
    Golden { module, calls }
}

// 値の書き方は正解を書くスクリプト（tools/tsshogi/write-call-golden.mjs）と同じ。
// enum は tsshogi の文字列、駒は [手番, 種類]、升は [筋, 段]。

const COLOR_NAMES: [(Color, &str); 2] = [(Color::Black, "black"), (Color::White, "white")];
const PIECE_TYPE_NAMES: [(PieceType, &str); 14] = [
    (PieceType::Pawn, "pawn"),
    (PieceType::Lance, "lance"),
    (PieceType::Knight, "knight"),
    (PieceType::Silver, "silver"),
    (PieceType::Gold, "gold"),
    (PieceType::Bishop, "bishop"),
    (PieceType::Rook, "rook"),
    (PieceType::King, "king"),
    (PieceType::PromPawn, "promPawn"),
    (PieceType::PromLance, "promLance"),
    (PieceType::PromKnight, "promKnight"),
    (PieceType::PromSilver, "promSilver"),
    (PieceType::Horse, "horse"),
    (PieceType::Dragon, "dragon"),
];
const DIRECTION_NAMES: [(Direction, &str); 12] = [
    (Direction::Up, "up"),
    (Direction::Down, "down"),
    (Direction::Left, "left"),
    (Direction::Right, "right"),
    (Direction::LeftUp, "left_up"),
    (Direction::RightUp, "right_up"),
    (Direction::LeftDown, "left_down"),
    (Direction::RightDown, "right_down"),
    (Direction::LeftUpKnight, "left_up_knight"),
    (Direction::RightUpKnight, "right_up_knight"),
    (Direction::LeftDownKnight, "left_down_knight"),
    (Direction::RightDownKnight, "right_down_knight"),
];

const SPECIAL_MOVE_TYPE_NAMES: [(SpecialMoveType, &str); 16] = [
    (SpecialMoveType::Start, "start"),
    (SpecialMoveType::Interrupt, "interrupt"),
    (SpecialMoveType::Resign, "resign"),
    (SpecialMoveType::MaxMoves, "maxMoves"),
    (SpecialMoveType::Impass, "impass"),
    (SpecialMoveType::Draw, "draw"),
    (SpecialMoveType::RepetitionDraw, "repetitionDraw"),
    (SpecialMoveType::Mate, "mate"),
    (SpecialMoveType::NoMate, "noMate"),
    (SpecialMoveType::Timeout, "timeout"),
    (SpecialMoveType::FoulWin, "foulWin"),
    (SpecialMoveType::FoulLose, "foulLose"),
    (SpecialMoveType::EnteringOfKing, "enteringOfKing"),
    (SpecialMoveType::WinByDefault, "winByDefault"),
    (SpecialMoveType::LoseByDefault, "loseByDefault"),
    (SpecialMoveType::Try, "try"),
];

const INITIAL_POSITION_TYPE_NAMES: [(InitialPositionType, &str); 14] = [
    (InitialPositionType::Standard, "standard"),
    (InitialPositionType::Empty, "empty"),
    (InitialPositionType::HandicapLance, "handicapLance"),
    (
        InitialPositionType::HandicapRightLance,
        "handicapRightLance",
    ),
    (InitialPositionType::HandicapBishop, "handicapBishop"),
    (InitialPositionType::HandicapRook, "handicapRook"),
    (InitialPositionType::HandicapRookLance, "handicapRookLance"),
    (InitialPositionType::Handicap2Pieces, "handicap2Pieces"),
    (InitialPositionType::Handicap4Pieces, "handicap4Pieces"),
    (InitialPositionType::Handicap6Pieces, "handicap6Pieces"),
    (InitialPositionType::Handicap8Pieces, "handicap8Pieces"),
    (InitialPositionType::Handicap10Pieces, "handicap10Pieces"),
    (InitialPositionType::TsumeShogi, "tsumeShogi"),
    (InitialPositionType::TsumeShogi2Kings, "tsumeShogi2Kings"),
];

/// tsshogi の `InitialPositionSFEN` の鍵と、Rust の定数。
const INITIAL_POSITION_SFENS: [(&str, &str); 14] = [
    ("STANDARD", InitialPositionSfen::STANDARD),
    ("EMPTY", InitialPositionSfen::EMPTY),
    ("HANDICAP_LANCE", InitialPositionSfen::HANDICAP_LANCE),
    (
        "HANDICAP_RIGHT_LANCE",
        InitialPositionSfen::HANDICAP_RIGHT_LANCE,
    ),
    ("HANDICAP_BISHOP", InitialPositionSfen::HANDICAP_BISHOP),
    ("HANDICAP_ROOK", InitialPositionSfen::HANDICAP_ROOK),
    (
        "HANDICAP_ROOK_LANCE",
        InitialPositionSfen::HANDICAP_ROOK_LANCE,
    ),
    ("HANDICAP_2PIECES", InitialPositionSfen::HANDICAP_2PIECES),
    ("HANDICAP_4PIECES", InitialPositionSfen::HANDICAP_4PIECES),
    ("HANDICAP_6PIECES", InitialPositionSfen::HANDICAP_6PIECES),
    ("HANDICAP_8PIECES", InitialPositionSfen::HANDICAP_8PIECES),
    ("HANDICAP_10PIECES", InitialPositionSfen::HANDICAP_10PIECES),
    ("TSUME_SHOGI", InitialPositionSfen::TSUME_SHOGI),
    (
        "TSUME_SHOGI_2KINGS",
        InitialPositionSfen::TSUME_SHOGI_2KINGS,
    ),
];

fn name_of<T: PartialEq + Copy>(names: &[(T, &'static str)], value: T) -> &'static str {
    names.iter().find(|(v, _)| *v == value).unwrap().1
}

fn value_of<T: Copy>(names: &[(T, &'static str)], json: &Value) -> T {
    let name = json.as_str().unwrap();
    names
        .iter()
        .find(|(_, n)| *n == name)
        .unwrap_or_else(|| panic!("知らない名前: {name}"))
        .0
}

fn color_json(color: Color) -> Value {
    json!(name_of(&COLOR_NAMES, color))
}

fn piece_type_json(kind: PieceType) -> Value {
    json!(name_of(&PIECE_TYPE_NAMES, kind))
}

fn direction_json(direction: Direction) -> Value {
    json!(name_of(&DIRECTION_NAMES, direction))
}

fn move_type_json(move_type: MoveType) -> Value {
    json!(match move_type {
        MoveType::Short => "short",
        MoveType::Long => "long",
    })
}

fn piece_json(piece: Piece) -> Value {
    json!([color_json(piece.color()), piece_type_json(piece.kind())])
}

fn square_json(square: Square) -> Value {
    json!([square.file(), square.rank()])
}

fn color_arg(json: &Value) -> Color {
    value_of(&COLOR_NAMES, json)
}

fn piece_type_arg(json: &Value) -> PieceType {
    value_of(&PIECE_TYPE_NAMES, json)
}

fn direction_arg(json: &Value) -> Direction {
    value_of(&DIRECTION_NAMES, json)
}

fn piece_arg(json: &Value) -> Piece {
    Piece::new(color_arg(&json[0]), piece_type_arg(&json[1]))
}

fn square_arg(json: &Value) -> Square {
    Square::new(int_arg(&json[0]), int_arg(&json[1]))
}

fn int_arg(json: &Value) -> i32 {
    i32::try_from(json.as_i64().unwrap()).unwrap()
}

fn str_arg(json: &Value) -> &str {
    json.as_str().unwrap()
}

fn squares_json(squares: Vec<Square>) -> Value {
    squares.into_iter().map(square_json).collect()
}

fn optional_piece_type_json(kind: Option<PieceType>) -> Value {
    kind.map_or(Value::Null, piece_type_json)
}

fn optional_piece_type_arg(json: &Value) -> Option<PieceType> {
    (!json.is_null()).then(|| piece_type_arg(json))
}

/// 盤は盤の SFEN で書く。
fn board_json(board: &Board) -> Value {
    json!(board.sfen())
}

fn board_arg(json: &Value) -> Board {
    let mut board = Board::new();
    assert!(board.reset_by_sfen(str_arg(json)), "{json}");
    board
}

/// 持ち駒は、持ち駒になる駒の種類ごとの丸めない枚数で書く。
///
/// 玉と成った駒の枚数は書かないので、`Hand.set` でそれらに書いた後の値はここでは比べない。
/// tsshogi は一度も書いていないそれらの枚数を NaN と返し、Rust の 0 と比べられない。`hand.rs` のユニットテストが見る。
fn hand_json(hand: &Hand) -> Value {
    hand.iter()
        .map(|(kind, n)| (name_of(&PIECE_TYPE_NAMES, kind).to_owned(), json!(n)))
        .collect::<Map<_, _>>()
        .into()
}

fn hand_arg(json: &Value) -> Hand {
    let mut hand = Hand::new();
    for (kind, n) in json.as_object().unwrap() {
        hand.set(value_of(&PIECE_TYPE_NAMES, &json!(kind)), int_arg(n));
    }
    hand
}

/// 移動元は、升なら [筋, 段]、打つ手なら駒の種類。
fn move_from_json(from: MoveFrom) -> Value {
    match from {
        MoveFrom::Square(square) => square_json(square),
        MoveFrom::Drop(kind) => piece_type_json(kind),
    }
}

fn move_from_arg(json: &Value) -> MoveFrom {
    if json.is_array() {
        MoveFrom::Square(square_arg(json))
    } else {
        MoveFrom::Drop(piece_type_arg(json))
    }
}

fn move_json(played: Move) -> Value {
    json!({
        "from": move_from_json(played.from()),
        "to": square_json(played.to()),
        "promote": played.promote(),
        "color": color_json(played.color()),
        "pieceType": piece_type_json(played.piece_type()),
        "capturedPieceType": optional_piece_type_json(played.captured_piece_type()),
    })
}

fn move_arg(json: &Value) -> Move {
    Move::new(
        move_from_arg(&json["from"]),
        square_arg(&json["to"]),
        json["promote"].as_bool().unwrap(),
        color_arg(&json["color"]),
        piece_type_arg(&json["pieceType"]),
        optional_piece_type_arg(&json["capturedPieceType"]),
    )
}

/// 特殊な指し手は、決まった種類なら { type }、名前だけなら { type: "any", name }。
fn special_move_json(special: &SpecialMove) -> Value {
    match special {
        SpecialMove::Predefined(predefined) => {
            json!({ "type": name_of(&SPECIAL_MOVE_TYPE_NAMES, predefined.kind()) })
        }
        SpecialMove::Any(any) => json!({ "type": "any", "name": any.name() }),
    }
}

fn special_move_arg(json: &Value) -> SpecialMove {
    if json["type"] == "any" {
        any_special_move(str_arg(&json["name"])).into()
    } else {
        special_move(value_of(&SPECIAL_MOVE_TYPE_NAMES, &json["type"])).into()
    }
}

/// 指し手は `from` を持ち、特殊な指し手は持たない。
fn move_or_special_move_arg(json: &Value) -> MoveOrSpecialMove {
    if json.get("from").is_some() {
        MoveOrSpecialMove::Move(move_arg(json))
    } else {
        MoveOrSpecialMove::Special(special_move_arg(json))
    }
}

/// 局面は、手数の欄を 1 にした局面の SFEN で書く。
fn position_json(position: &Position) -> Value {
    json!(position.sfen())
}

fn position_arg(json: &Value) -> Position {
    Position::from_sfen(str_arg(json)).unwrap_or_else(|| panic!("読めない局面: {json}"))
}

/// 利きを調べるときに仮に変える升。tsshogi で省いた引数は `null`。
fn power_detection_option_arg(json: &Value) -> PowerDetectionOption {
    let square = |key: &str| json.get(key).map(square_arg);
    PowerDetectionOption {
        filled: square("filled"),
        ignore: square("ignore"),
    }
}

/// `doMove` の2つ目の引数。省いたときは引数が1つ。
fn do_move_option_arg(json: Option<&Value>) -> DoMoveOption {
    DoMoveOption {
        ignore_validation: json.is_some_and(|option| option["ignoreValidation"] == true),
    }
}

/// 駒の種類ごとの枚数は、駒の種類を鍵にしたオブジェクトで書く。
fn piece_counts_json(counts: PieceCounts) -> Value {
    PIECE_TYPES
        .iter()
        .map(|&kind| {
            (
                name_of(&PIECE_TYPE_NAMES, kind).to_owned(),
                json!(counts[kind]),
            )
        })
        .collect::<Map<_, _>>()
        .into()
}

fn returns(value: Value) -> Value {
    json!({ "returns": value })
}

/// 値を返さない呼び出し。tsshogi の `void` は `undefined` を返す。
fn returns_nothing() -> Value {
    json!({ "undefined": true })
}

/// 中身を書き換える呼び出しの結果に、呼んだ後の値を足す。
fn with_after(outcome: Value, after: Value) -> Value {
    let mut outcome = outcome;
    outcome["after"] = after;
    outcome
}

/// 盤の升の駒。番号が 0〜80 の外の升は、tsshogi では配列の外を読んで `undefined` になる。Rust は `None` を返す。
fn piece_on_board_json(square: Square, piece: Option<Piece>) -> Value {
    match piece {
        Some(piece) => returns(piece_json(piece)),
        None if (0..81).contains(&square.index()) => returns(Value::Null),
        None => returns_nothing(),
    }
}

/// tsshogi が `undefined` を返す所で、Rust は `None` を返す。
fn returns_or_undefined(value: Option<Value>) -> Value {
    value.map_or_else(|| json!({ "undefined": true }), returns)
}

/// tsshogi が向きの代わりに空の文字列を返す所で、Rust は `None` を返す。
fn direction_or_empty(direction: Option<Direction>) -> Value {
    direction.map_or_else(|| json!(""), direction_json)
}

/// 盤の外の段の `Square.usi` は、tsshogi では数の NaN で、Rust では文字列の `NaN`。
fn usi_json(usi: String) -> Value {
    if usi == "NaN" {
        json!({ "number": "NaN" })
    } else {
        json!(usi)
    }
}

fn error_json(name: &str, message: String, data: &str) -> Value {
    json!({ "name": name, "message": message, "data": data })
}

/// 呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
fn call_with_rust(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let piece = || piece_arg(this);
    let square = || square_arg(this);
    let board = || board_arg(this);
    let hand = || hand_arg(this);
    let played = || move_arg(this);
    let position = || position_arg(this);
    let error = |name: &str, message: String, data: &str| returns(error_json(name, message, data));
    let outcome = match call {
        "InvalidPieceNameError.constructor" => {
            let e = InvalidPieceNameError::new(str_arg(arg(0)));
            error("InvalidPieceNameError", e.to_string(), e.data())
        }
        "InvalidTurnError.constructor" => {
            let e = InvalidTurnError::new(str_arg(arg(0)));
            error("InvalidTurnError", e.to_string(), e.data())
        }
        "InvalidMoveError.constructor" => {
            let e = InvalidMoveError::new(str_arg(arg(0)));
            error("InvalidMoveError", e.to_string(), e.data())
        }
        "InvalidMoveNumberError.constructor" => {
            let e = InvalidMoveNumberError::new(str_arg(arg(0)));
            error("InvalidMoveNumberError", e.to_string(), e.data())
        }
        "InvalidDestinationError.constructor" => {
            let e = InvalidDestinationError::new(str_arg(arg(0)));
            error("InvalidDestinationError", e.to_string(), e.data())
        }
        "PieceNotExistsError.constructor" => {
            let e = PieceNotExistsError::new(str_arg(arg(0)));
            error("PieceNotExistsError", e.to_string(), e.data())
        }
        "InvalidLineError.constructor" => {
            let e = InvalidLineError::new(str_arg(arg(0)));
            error("InvalidLineError", e.to_string(), e.data())
        }
        "InvalidHandicapError.constructor" => {
            let e = InvalidHandicapError::new(str_arg(arg(0)));
            error("InvalidHandicapError", e.to_string(), e.data())
        }
        "InvalidBoardError.constructor" => {
            let e = InvalidBoardError::new(str_arg(arg(0)));
            error("InvalidBoardError", e.to_string(), e.data())
        }
        "InvalidHandPieceError.constructor" => {
            let e = InvalidHandPieceError::new(str_arg(arg(0)));
            error("InvalidHandPieceError", e.to_string(), e.data())
        }
        "InvalidUSIError.constructor" => {
            let e = InvalidUsiError::new(str_arg(arg(0)));
            error("InvalidUSIError", e.to_string(), e.data())
        }

        "reverseColor" => returns(color_json(reverse_color(color_arg(arg(0))))),
        "colorToSFEN" => returns(json!(color_to_sfen(color_arg(arg(0))))),
        "isValidSFENColor" => returns(json!(is_valid_sfen_color(str_arg(arg(0))))),
        "parseSFENColor" => returns(color_json(parse_sfen_color(str_arg(arg(0))))),

        "standardPieceName" => returns(json!(standard_piece_name(piece_type_arg(arg(0))))),
        "pieceTypes" => returns(PIECE_TYPES.map(piece_type_json).into()),
        "handPieceTypes" => returns(HAND_PIECE_TYPES.map(piece_type_json).into()),
        "isPromotable" => returns(json!(is_promotable(piece_type_arg(arg(0))))),
        "promotedPieceType" => {
            returns(piece_type_json(promoted_piece_type(piece_type_arg(arg(0)))))
        }
        "unpromotedPieceType" => returns(piece_type_json(unpromoted_piece_type(piece_type_arg(
            arg(0),
        )))),
        "pieceTypeToSFEN" => returns(json!(piece_type_to_sfen(piece_type_arg(arg(0))))),
        "Piece.constructor" => returns(piece_json(Piece::new(
            color_arg(arg(0)),
            piece_type_arg(arg(1)),
        ))),
        "Piece.color" => returns(color_json(piece().color())),
        "set Piece.color" => {
            let mut changed = piece();
            changed.set_color(color_arg(arg(0)));
            returns(piece_json(changed))
        }
        "Piece.type" => returns(piece_type_json(piece().kind())),
        "set Piece.type" => {
            let mut changed = piece();
            changed.set_kind(piece_type_arg(arg(0)));
            returns(piece_json(changed))
        }
        "Piece.black" => returns(piece_json(piece().black())),
        "Piece.white" => returns(piece_json(piece().white())),
        "Piece.withColor" => returns(piece_json(piece().with_color(color_arg(arg(0))))),
        "Piece.equals" => returns(json!(piece() == piece_arg(arg(0)))),
        "Piece.promoted" => returns(piece_json(piece().promoted())),
        "Piece.unpromoted" => returns(piece_json(piece().unpromoted())),
        "Piece.isPromotable" => returns(json!(piece().is_promotable())),
        "Piece.rotate" => returns(piece_json(piece().rotate())),
        "Piece.id" => returns(json!(piece().id())),
        "Piece.sfen" => returns(json!(piece().sfen())),
        "static Piece.isValidSFEN" => returns(json!(Piece::is_valid_sfen(str_arg(arg(0))))),
        "static Piece.newBySFEN" => {
            returns(Piece::from_sfen(str_arg(arg(0))).map_or(Value::Null, piece_json))
        }

        "reverseDirection" => returns(direction_json(reverse_direction(direction_arg(arg(0))))),
        "directions" => returns(DIRECTIONS.map(direction_json).into()),
        "movableDirections" => returns(
            movable_directions(piece_arg(arg(0)))
                .into_iter()
                .map(direction_json)
                .collect(),
        ),
        "resolveMoveType" => returns_or_undefined(
            resolve_move_type(piece_arg(arg(0)), direction_arg(arg(1))).map(move_type_json),
        ),
        "directionToDeltaMap" => returns(
            DIRECTIONS
                .iter()
                .map(|&direction| {
                    let (x, y) = DIRECTION_TO_DELTA_MAP[direction];
                    (
                        name_of(&DIRECTION_NAMES, direction).to_owned(),
                        json!({ "x": x, "y": y }),
                    )
                })
                .collect::<Map<_, _>>()
                .into(),
        ),
        "vectorToDirectionAndDistance" => returns(
            match vector_to_direction_and_distance(int_arg(arg(0)), int_arg(arg(1))) {
                Some((direction, distance)) => {
                    json!({ "direction": direction_json(direction), "distance": distance, "ok": true })
                }
                None => json!({ "direction": "", "distance": 0, "ok": false }),
            },
        ),
        "directionToVDirection" => returns(json!(
            match direction_to_v_direction(direction_arg(arg(0))) {
                VDirection::Up => "up",
                VDirection::None => "none",
                VDirection::Down => "down",
            }
        )),
        "directionToHDirection" => returns(json!(
            match direction_to_h_direction(direction_arg(arg(0))) {
                HDirection::Left => "left",
                HDirection::None => "none",
                HDirection::Right => "right",
            }
        )),

        "Square.constructor" => returns(square_json(Square::new(int_arg(arg(0)), int_arg(arg(1))))),
        "Square.file" => returns(json!(square().file())),
        "set Square.file" => {
            let mut changed = square();
            changed.set_file(int_arg(arg(0)));
            returns(square_json(changed))
        }
        "Square.rank" => returns(json!(square().rank())),
        "set Square.rank" => {
            let mut changed = square();
            changed.set_rank(int_arg(arg(0)));
            returns(square_json(changed))
        }
        "Square.x" => returns(json!(square().x())),
        "Square.y" => returns(json!(square().y())),
        "Square.index" => returns(json!(square().index())),
        "Square.opposite" => returns(square_json(square().opposite())),
        "Square.neighbor(direction)" => {
            returns(square_json(square().neighbor(direction_arg(arg(0)))))
        }
        "Square.neighbor(dx, dy)" => returns(square_json(
            square().neighbor_by_offset(int_arg(arg(0)), int_arg(arg(1))),
        )),
        "Square.directionTo" => returns(direction_or_empty(
            square().direction_to(square_arg(arg(0))),
        )),
        "Square.valid" => returns(json!(square().is_valid())),
        // tsshogi の `equals(null)` は、Rust では `Some(square) == None`。
        "Square.equals" => {
            let other = (!arg(0).is_null()).then(|| square_arg(arg(0)));
            returns(json!(Some(square()) == other))
        }
        "static Square.newByXY" => returns(square_json(Square::from_xy(
            int_arg(arg(0)),
            int_arg(arg(1)),
        ))),
        "static Square.newByIndex" => returns(square_json(Square::from_index(int_arg(arg(0))))),
        "static Square.all" => returns(Square::ALL.map(square_json).into()),
        "Square.sfen" => returns(usi_json(square().sfen())),
        "Square.usi" => returns(usi_json(square().usi())),
        "static Square.parseSFENSquare" => {
            returns(Square::parse_sfen_square(str_arg(arg(0))).map_or(Value::Null, square_json))
        }
        "static Square.newByUSI" => {
            returns(Square::from_usi(str_arg(arg(0))).map_or(Value::Null, square_json))
        }

        "Board.constructor" => returns(board_json(&Board::new())),
        "Board.at" => {
            let square = square_arg(arg(0));
            piece_on_board_json(square, board().at(square))
        }
        "Board.set" => {
            let mut changed = board();
            changed.set(square_arg(arg(0)), piece_arg(arg(1)));
            with_after(returns_nothing(), board_json(&changed))
        }
        "Board.swap" => {
            let mut changed = board();
            changed.swap(square_arg(arg(0)), square_arg(arg(1)));
            with_after(returns_nothing(), board_json(&changed))
        }
        "Board.remove" => {
            let square = square_arg(arg(0));
            let mut changed = board();
            let removed = changed.remove(square);
            with_after(piece_on_board_json(square, removed), board_json(&changed))
        }
        "Board.listNonEmptySquares" => returns(squares_json(board().list_non_empty_squares())),
        "Board.listSquaresByColor" => returns(squares_json(
            board().list_squares_by_color(color_arg(arg(0))),
        )),
        "Board.listSquaresByPiece" => returns(squares_json(
            board().list_squares_by_piece(piece_arg(arg(0))),
        )),
        "Board.clear" => {
            let mut changed = board();
            changed.clear();
            with_after(returns_nothing(), board_json(&changed))
        }
        "Board.sfen" => returns(json!(board().sfen())),
        "Board.resetBySFEN" => {
            let mut changed = board();
            let reset = changed.reset_by_sfen(str_arg(arg(0)));
            with_after(returns(json!(reset)), board_json(&changed))
        }
        "Board.findKing" => returns_or_undefined(
            board()
                .find_king(color_arg(arg(0)))
                .map(square_json),
        ),
        "Board.hasPower" => returns(json!(board().has_power(
            square_arg(arg(0)),
            color_arg(arg(1)),
            power_detection_option_arg(arg(2)),
        ))),
        "Board.isChecked" => returns(json!(board().is_checked(
            color_arg(arg(0)),
            power_detection_option_arg(arg(1)),
        ))),
        "static Board.isValidSFEN" => returns(json!(Board::is_valid_sfen(str_arg(arg(0))))),
        "Board.copyFrom" => {
            let mut changed = board();
            changed.clone_from(&board_arg(arg(0)));
            with_after(returns_nothing(), board_json(&changed))
        }

        "Hand.constructor" => returns(hand_json(&Hand::new())),
        "Hand.counts" => returns(
            hand()
                .counts()
                .into_iter()
                .map(|(kind, count)| json!({ "type": piece_type_json(kind), "count": count }))
                .collect(),
        ),
        "Hand.count" => returns(json!(hand().count(piece_type_arg(arg(0))))),
        "Hand.set" => {
            let mut changed = hand();
            changed.set(piece_type_arg(arg(0)), int_arg(arg(1)));
            with_after(returns_nothing(), hand_json(&changed))
        }
        "Hand.add" => {
            let mut changed = hand();
            let count = changed.add(piece_type_arg(arg(0)), int_arg(arg(1)));
            with_after(returns(json!(count)), hand_json(&changed))
        }
        "Hand.reduce" => {
            let mut changed = hand();
            let count = changed.reduce(piece_type_arg(arg(0)), int_arg(arg(1)));
            with_after(returns(json!(count)), hand_json(&changed))
        }
        "Hand.forEach" => returns(
            hand()
                .iter()
                .map(|(kind, n)| json!([piece_type_json(kind), n]))
                .collect(),
        ),
        "Hand.sfenBlack" => returns(json!(hand().sfen_black())),
        "Hand.sfenWhite" => returns(json!(hand().sfen_white())),
        "Hand.formatSFEN" => returns(json!(hand().format_sfen_for(color_arg(arg(0))))),
        "static Hand.formatSFEN" => returns(json!(Hand::format_sfen(
            &hand_arg(arg(0)),
            &hand_arg(arg(1)),
        ))),
        "static Hand.isValidSFEN" => returns(json!(Hand::is_valid_sfen(str_arg(arg(0))))),
        "static Hand.parseSFEN" => returns(Hand::parse_sfen(str_arg(arg(0))).map_or(
            Value::Null,
            |(black, white)| json!({ "black": hand_json(&black), "white": hand_json(&white) }),
        )),
        "Hand.copyFrom" => {
            let mut changed = hand();
            changed.clone_from(&hand_arg(arg(0)));
            with_after(returns_nothing(), hand_json(&changed))
        }

        "Move.constructor" => returns(move_json(Move::new(
            move_from_arg(arg(0)),
            square_arg(arg(1)),
            arg(2).as_bool().unwrap(),
            color_arg(arg(3)),
            piece_type_arg(arg(4)),
            optional_piece_type_arg(arg(5)),
        ))),
        "Move.from" => returns(move_from_json(played().from())),
        "set Move.from" => {
            let mut changed = played();
            changed.set_from(move_from_arg(arg(0)));
            returns(move_json(changed))
        }
        "Move.to" => returns(square_json(played().to())),
        "set Move.to" => {
            let mut changed = played();
            changed.set_to(square_arg(arg(0)));
            returns(move_json(changed))
        }
        "Move.promote" => returns(json!(played().promote())),
        "set Move.promote" => {
            let mut changed = played();
            changed.set_promote(arg(0).as_bool().unwrap());
            returns(move_json(changed))
        }
        "Move.color" => returns(color_json(played().color())),
        "set Move.color" => {
            let mut changed = played();
            changed.set_color(color_arg(arg(0)));
            returns(move_json(changed))
        }
        "Move.pieceType" => returns(piece_type_json(played().piece_type())),
        "set Move.pieceType" => {
            let mut changed = played();
            changed.set_piece_type(piece_type_arg(arg(0)));
            returns(move_json(changed))
        }
        "Move.capturedPieceType" => returns(optional_piece_type_json(
            played().captured_piece_type(),
        )),
        "set Move.capturedPieceType" => {
            let mut changed = played();
            changed.set_captured_piece_type(optional_piece_type_arg(arg(0)));
            returns(move_json(changed))
        }
        // tsshogi の `equals(null)` は、Rust では `Some(played) == None`。
        "Move.equals" => {
            let other = (!arg(0).is_null()).then(|| move_arg(arg(0)));
            returns(json!(Some(played()) == other))
        }
        "Move.withPromote" => returns(move_json(played().with_promote())),
        "Move.usi" => returns(json!(played().usi())),
        "parseUSIMove" => returns(parse_usi_move(str_arg(arg(0))).map_or(
            Value::Null,
            |(from, to, promote)| {
                json!({ "from": move_from_json(from), "to": square_json(to), "promote": promote })
            },
        )),
        "specialMove" => returns(special_move_json(
            &special_move(value_of(&SPECIAL_MOVE_TYPE_NAMES, arg(0))).into(),
        )),
        "anySpecialMove" => returns(special_move_json(
            &any_special_move(str_arg(arg(0))).into(),
        )),
        "isKnownSpecialMove" => returns(json!(is_known_special_move(
            &move_or_special_move_arg(arg(0))
        ))),
        "areSameSpecialMoves" => returns(json!(are_same_special_moves(
            &special_move_arg(arg(0)),
            &special_move_arg(arg(1)),
        ))),
        "areSameMoves" => returns(json!(are_same_moves(
            &move_or_special_move_arg(arg(0)),
            &move_or_special_move_arg(arg(1)),
        ))),

        "InitialPositionSFEN" => returns(
            INITIAL_POSITION_SFENS
                .iter()
                .map(|&(key, sfen)| (key.to_owned(), json!(sfen)))
                .collect::<Map<_, _>>()
                .into(),
        ),
        "initialPositionTypeToSFEN" => returns(json!(initial_position_type_to_sfen(value_of(
            &INITIAL_POSITION_TYPE_NAMES,
            arg(0)
        )))),
        "isPromotableRank" => returns(json!(is_promotable_rank(
            color_arg(arg(0)),
            int_arg(arg(1))
        ))),
        "Position.constructor" => returns(position_json(&Position::new())),
        "Position.board" => returns(board_json(position().board())),
        "Position.color" => returns(color_json(position().color())),
        "Position.blackHand" => returns(hand_json(position().black_hand())),
        "Position.whiteHand" => returns(hand_json(position().white_hand())),
        "Position.hand" => returns(hand_json(position().hand(color_arg(arg(0))))),
        "Position.checked" => returns(json!(position().is_checked())),
        "Position.createMove" => returns(
            position()
                .create_move(move_from_arg(arg(0)), square_arg(arg(1)))
                .map_or(Value::Null, move_json),
        ),
        "Position.createMoveByUSI" => returns(
            position()
                .create_move_by_usi(str_arg(arg(0)))
                .map_or(Value::Null, move_json),
        ),
        "Position.isPawnDropMate" => returns(json!(position().is_pawn_drop_mate(move_arg(arg(0))))),
        "Position.isValidMove" => returns(json!(position().is_valid_move(move_arg(arg(0))))),
        "Position.doMove" => {
            let mut changed = position();
            let done = changed.do_move(move_arg(arg(0)), do_move_option_arg(args.get(1)));
            with_after(returns(json!(done)), position_json(&changed))
        }
        "Position.undoMove" => {
            let mut changed = position();
            changed.undo_move(move_arg(arg(0)));
            with_after(returns_nothing(), position_json(&changed))
        }
        "Position.reset" => {
            let mut changed = position();
            changed.reset(value_of(&INITIAL_POSITION_TYPE_NAMES, arg(0)));
            with_after(returns_nothing(), position_json(&changed))
        }
        "Position.sfen" => returns(json!(position().sfen())),
        "Position.getSFEN" => returns(json!(position().sfen_with_next_ply(int_arg(arg(0))))),
        "Position.resetBySFEN" => {
            let mut changed = position();
            let reset = changed.reset_by_sfen(str_arg(arg(0)));
            with_after(returns(json!(reset)), position_json(&changed))
        }
        "static Position.isValidSFEN" => returns(json!(Position::is_valid_sfen(str_arg(arg(0))))),
        "static Position.newBySFEN" => returns(
            Position::from_sfen(str_arg(arg(0))).map_or(Value::Null, |parsed| position_json(&parsed)),
        ),
        "Position.copyFrom" => {
            let mut changed = position();
            changed.clone_from(&position_arg(arg(0)));
            with_after(returns_nothing(), position_json(&changed))
        }
        "Position.clone" => returns(position_json(&position().clone())),
        "countExistingPieces" => returns(piece_counts_json(count_existing_pieces(&position_arg(
            arg(0)
        )))),
        "countNotExistingPieces" => returns(piece_counts_json(count_not_existing_pieces(
            &position_arg(arg(0)),
        ))),
        _ => return None,
    };
    Some(outcome)
}

/// 正解の全部の呼び出しを Rust で行い、結果が違ったものを返す。テストが知らない呼び出しも違いに数える。
fn differences(golden: &Golden) -> Vec<String> {
    let mut found = Vec::new();
    for (call, entries) in &golden.calls {
        for entry in entries.as_array().unwrap() {
            let this = &entry["this"];
            let args = entry["args"].as_array().unwrap();
            let mut expected = entry.as_object().unwrap().clone();
            expected.remove("this");
            expected.remove("args");
            let expected = Value::Object(expected);
            match call_with_rust(call, this, args) {
                Some(actual) if actual == expected => {}
                Some(actual) => found.push(format!(
                    "{call} this={this} args={args:?}: tsshogi {expected}, Rust {actual}"
                )),
                None => found.push(format!("{call}: テストが知らない呼び出し")),
            }
        }
    }
    found
}

fn assert_same_as_tsshogi(module: &'static str) {
    let golden = read_golden(module);
    let found = differences(&golden);
    let shown: Vec<_> = found.iter().take(20).collect();
    assert!(
        found.is_empty(),
        "{}: tsshogi と {} 件違う。先頭の {} 件:\n{}",
        golden.module,
        found.len(),
        shown.len(),
        shown
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn errors_match_tsshogi() {
    assert_same_as_tsshogi("errors");
}

#[test]
fn color_matches_tsshogi() {
    assert_same_as_tsshogi("color");
}

#[test]
fn piece_matches_tsshogi() {
    assert_same_as_tsshogi("piece");
}

#[test]
fn direction_matches_tsshogi() {
    assert_same_as_tsshogi("direction");
}

#[test]
fn square_matches_tsshogi() {
    assert_same_as_tsshogi("square");
}

#[test]
fn move_matches_tsshogi() {
    assert_same_as_tsshogi("move");
}

#[test]
fn hand_matches_tsshogi() {
    assert_same_as_tsshogi("hand");
}

#[test]
fn board_matches_tsshogi() {
    assert_same_as_tsshogi("board");
}

/// 正解から呼び出しが抜けたら落ちる。
///
/// 68 は、`docs/parity.md` で #35 が受け持つ 71 行から型と enum の 8 行を除き、書き換えられる property の
/// `set` の 4 つと、`Square.neighbor` の2つ目の形を足した数。型と enum は、呼び出しの引数と結果で比べる。
#[test]
fn every_name_of_the_parts_is_called_in_the_golden_files() {
    let called: BTreeSet<String> = ["errors", "color", "piece", "direction", "square"]
        .into_iter()
        .flat_map(|module| read_golden(module).calls.into_iter().map(|(call, _)| call))
        .collect();
    assert_eq!(called.len(), 68, "{called:#?}");
}

#[test]
fn a_changed_golden_value_is_a_difference() {
    let mut golden = read_golden("color");
    golden.calls["reverseColor"][0]["returns"] = json!("black");
    assert_eq!(differences(&golden).len(), 1);
}

/// 盤・持ち駒・指し手の正解から呼び出しが抜けたら落ちる。
///
/// 50 は、`docs/parity.md` で #36 が受け持つ 53 行から型の 9 行（`Move`・`SpecialMoveType`・
/// `PredefinedSpecialMove`・`AnySpecialMove`・`SpecialMove`・`Hand`・`ImmutableHand`・`Board`・`ImmutableBoard`）を除き、
/// `Move` の書き換えられる property の `set` の 6 つを足した数。型は、呼び出しの引数と結果で比べる。
/// board の正解には #37 の `Board.hasPower`・`Board.isChecked` もあり、それは局面のテストで数える。
#[test]
fn every_name_of_the_board_hand_and_move_is_called_in_the_golden_files() {
    let called: BTreeSet<String> = ["move", "hand", "board"]
        .into_iter()
        .flat_map(|module| read_golden(module).calls.into_iter().map(|(call, _)| call))
        .filter(|call| !POSITION_NAMES_IN_THE_BOARD_GOLDEN.contains(&call.as_str()))
        .collect();
    assert_eq!(called.len(), 50, "{called:#?}");
}

/// board の正解にある、#37 が受け持つ呼び出し。
const POSITION_NAMES_IN_THE_BOARD_GOLDEN: [&str; 2] = ["Board.hasPower", "Board.isChecked"];

/// 局面の正解から呼び出しが抜けたら落ちる。
///
/// 28 は、`docs/parity.md` で #37 が受け持つ 32 行から型と enum の 4 行（`InitialPositionType`・`ImmutablePosition`・
/// `DoMoveOption`・`Position`）を除いた数。`InitialPositionSFEN` は値が文字列なので、定数として呼ぶ。
#[test]
fn every_name_of_the_position_is_called_in_the_golden_files() {
    let mut called: BTreeSet<String> = read_golden("position")
        .calls
        .into_iter()
        .map(|(call, _)| call)
        .collect();
    let board = read_golden("board");
    called.extend(
        POSITION_NAMES_IN_THE_BOARD_GOLDEN
            .into_iter()
            .filter(|call| board.calls.contains_key(*call))
            .map(str::to_owned),
    );
    assert_eq!(called.len(), 28, "{called:#?}");
}

#[test]
fn position_matches_tsshogi() {
    assert_same_as_tsshogi("position");
}

#[test]
fn a_changed_position_after_a_call_is_a_difference() {
    let mut golden = read_golden("position");
    let after = &mut golden.calls["Position.doMove"][0]["after"];
    let sfen = after.as_str().unwrap();
    let changed = if sfen.contains(" b ") {
        sfen.replacen(" b ", " w ", 1)
    } else {
        sfen.replacen(" w ", " b ", 1)
    };
    *after = json!(changed);
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_state_after_a_call_is_a_difference() {
    let mut golden = read_golden("hand");
    let after = &mut golden.calls["Hand.add"][0]["after"]["pawn"];
    *after = json!(after.as_i64().unwrap() + 1);
    assert_eq!(differences(&golden).len(), 1);
}
