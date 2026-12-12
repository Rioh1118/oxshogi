use crate::codec::{
    color_arg, color_json, move_arg, move_from_arg, move_from_json, move_json,
    move_or_special_move_arg, optional_piece_type_arg, optional_piece_type_json, piece_type_arg,
    piece_type_json, returns, special_move_arg, special_move_json, square_arg, square_json,
    str_arg, value_of, SPECIAL_MOVE_TYPE_NAMES,
};
use oxshogi::{
    any_special_move, are_same_moves, are_same_special_moves, is_known_special_move,
    parse_usi_move, special_move, Move,
};
use serde_json::{json, Value};

/// `move.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let played = || move_arg(this);
    let outcome = match call {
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
        _ => return None,
    };
    Some(outcome)
}
