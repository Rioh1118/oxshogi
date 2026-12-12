use crate::codec::{
    color_arg, color_json, piece_arg, piece_json, piece_type_arg, piece_type_json, returns, str_arg,
};
use oxshogi::{
    is_promotable, piece_type_to_sfen, promoted_piece_type, standard_piece_name,
    unpromoted_piece_type, Piece, HAND_PIECE_TYPES, PIECE_TYPES,
};
use serde_json::{json, Value};

/// `piece.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let piece = || piece_arg(this);
    let outcome = match call {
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
        _ => return None,
    };
    Some(outcome)
}
