//! 差分テスト: tsshogi の color・piece・direction・square・errors を呼んだ結果（`data/tsshogi-calls/`）と、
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
    color_to_sfen, direction_to_h_direction, direction_to_v_direction, is_promotable,
    is_valid_sfen_color, movable_directions, parse_sfen_color, piece_type_to_sfen,
    promoted_piece_type, resolve_move_type, reverse_color, reverse_direction, standard_piece_name,
    unpromoted_piece_type, vector_to_direction_and_distance, Color, Direction, HDirection,
    InvalidBoardError, InvalidDestinationError, InvalidHandPieceError, InvalidHandicapError,
    InvalidLineError, InvalidMoveError, InvalidMoveNumberError, InvalidPieceNameError,
    InvalidTurnError, InvalidUsiError, MoveType, Piece, PieceNotExistsError, PieceType, Square,
    VDirection, DIRECTIONS, DIRECTION_TO_DELTA_MAP, HAND_PIECE_TYPES, PIECE_TYPES,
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

fn returns(value: Value) -> Value {
    json!({ "returns": value })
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
