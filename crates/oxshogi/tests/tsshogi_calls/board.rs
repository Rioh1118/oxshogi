use crate::codec::{
    board_arg, board_json, color_arg, piece_arg, piece_on_board_json, power_detection_option_arg,
    returns, returns_nothing, returns_or_undefined, square_arg, square_json, squares_json, str_arg,
    with_after,
};
use oxshogi::Board;
use serde_json::{json, Value};

/// `board.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let board = || board_arg(this);
    let outcome = match call {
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
        "Board.findKing" => {
            returns_or_undefined(board().find_king(color_arg(arg(0))).map(square_json))
        }
        "Board.hasPower" => returns(json!(board().has_power(
            square_arg(arg(0)),
            color_arg(arg(1)),
            power_detection_option_arg(arg(2)),
        ))),
        "Board.isChecked" => returns(json!(
            board().is_checked(color_arg(arg(0)), power_detection_option_arg(arg(1)),)
        )),
        "static Board.isValidSFEN" => returns(json!(Board::is_valid_sfen(str_arg(arg(0))))),
        "Board.copyFrom" => {
            let mut changed = board();
            changed.clone_from(&board_arg(arg(0)));
            with_after(returns_nothing(), board_json(&changed))
        }
        _ => return None,
    };
    Some(outcome)
}
