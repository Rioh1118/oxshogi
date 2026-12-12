use crate::codec::{error_json, returns, str_arg};
use oxshogi::{
    InvalidBoardError, InvalidDestinationError, InvalidHandPieceError, InvalidHandicapError,
    InvalidLineError, InvalidMoveError, InvalidMoveNumberError, InvalidPieceNameError,
    InvalidTurnError, InvalidUsiError, PieceNotExistsError,
};
use serde_json::Value;

/// `errors.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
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
        _ => return None,
    };
    Some(outcome)
}
