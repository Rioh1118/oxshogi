use crate::codec::{
    color_arg, error_json, move_arg, move_json, position_arg, record_arg, record_json,
    return_code_arg, returns, returns_or_undefined, special_move_arg, special_move_json, str_arg,
};
use oxshogi::{
    csa_special_move_name, export_csa, format_csa_move, import_csa, parse_csa_move,
    special_move_by_name, CsaExportOptions, CsaV3Encoding, CsaV3Options, ImportedRecord,
    InvalidCsaError, InvalidCsaMoveError, InvalidCsaReason, RecordMetadataKey,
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

/// `exportCSA` の引数の書き方の指定。tsshogi の `v3.encoding` が無ければ `UTF-8`。
fn csa_export_options(options: Option<&Value>) -> CsaExportOptions {
    let v3 = options.and_then(|o| o.get("v3")).map(|v3| CsaV3Options {
        encoding: match v3.get("encoding").and_then(Value::as_str) {
            None | Some("UTF-8") => CsaV3Encoding::Utf8,
            Some("SHIFT_JIS") => CsaV3Encoding::ShiftJis,
            Some(other) => panic!("正解に無いはずの文字コード: {other:?}"),
        },
        milliseconds: v3
            .get("milliseconds")
            .is_some_and(|milliseconds| milliseconds.as_bool().unwrap()),
    });
    CsaExportOptions {
        return_code: return_code_arg(options),
        v3,
        comment: options
            .and_then(|o| o.get("comment"))
            .map_or_else(String::new, |comment| str_arg(comment).to_owned()),
    }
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
        "formatCSAMove" => returns(json!(format_csa_move(move_arg(&args[0])))),
        "exportCSA" => {
            let (mut record, _) = record_arg(&args[0]);
            // DIFF-021: 正解は、tsshogi と違えて書く3つのキーを消した棋譜で書いている（calls/csa.mjs）。同じキーを消す。
            let mut metadata = record.metadata().clone();
            for key in [
                RecordMetadataKey::StartDatetime,
                RecordMetadataKey::EndDatetime,
                RecordMetadataKey::Date,
            ] {
                metadata.set_standard_metadata(key, "");
            }
            record.set_metadata(metadata);
            returns(json!(export_csa(&record, &csa_export_options(args.get(1)))))
        }
        _ => return None,
    };
    Some(outcome)
}
