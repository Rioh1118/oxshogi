use crate::codec::{
    color_arg, error_json, move_json, position_arg, record_json, returns, returns_or_undefined,
    special_move_arg, special_move_json, str_arg,
};
use oxshogi::{
    csa_special_move_name, import_csa, parse_csa_move, special_move_by_name, ImportedRecord,
    InvalidCsaError, InvalidCsaMoveError, InvalidCsaReason,
};
use serde_json::{json, Value};

/// 読んだ木か、tsshogi と同じ name・message・data のエラー。読み飛ばした行は tsshogi に無いので比べない。
fn imported(result: Result<ImportedRecord, InvalidCsaError>) -> Value {
    returns(match result {
        Ok(imported) => record_json(&imported.record),
        Err(error) => {
            let message = error.to_string();
            let (name, data) = match &error.reason {
                InvalidCsaReason::Line(e) => ("InvalidLineError", e.data()),
                InvalidCsaReason::PieceName(e) => ("InvalidPieceNameError", e.data()),
                InvalidCsaReason::Turn(e) => ("InvalidTurnError", e.data()),
                InvalidCsaReason::Move(e) => ("InvalidMoveError", e.data()),
                InvalidCsaReason::PieceNotExists(e) => ("PieceNotExistsError", e.data()),
            };
            error_json(name, message, data)
        }
    })
}

/// 指し手か、tsshogi と同じ name・message・data のエラー。
fn parsed_move(result: Result<oxshogi::Move, InvalidCsaMoveError>) -> Value {
    returns(match result {
        Ok(played) => move_json(played),
        Err(error) => {
            let message = error.to_string();
            let (name, data) = match &error {
                InvalidCsaMoveError::Turn(e) => ("InvalidTurnError", e.data()),
                InvalidCsaMoveError::PieceName(e) => ("InvalidPieceNameError", e.data()),
                InvalidCsaMoveError::Move(e) => ("InvalidMoveError", e.data()),
                InvalidCsaMoveError::PieceNotExists(e) => ("PieceNotExistsError", e.data()),
            };
            error_json(name, message, data)
        }
    })
}

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "getSpecialMoveByName" => returns(special_move_json(&special_move_by_name(
            str_arg(&args[0]),
            color_arg(&args[1]),
        ))),
        "getCSASpecialMoveName" => returns_or_undefined(
            csa_special_move_name(&special_move_arg(&args[0]), color_arg(&args[1]))
                .map(|name| json!(name)),
        ),
        "parseCSAMove" => parsed_move(parse_csa_move(&position_arg(&args[0]), str_arg(&args[1]))),
        "importCSA" => imported(import_csa(str_arg(&args[0]))),
        _ => return None,
    };
    Some(outcome)
}
