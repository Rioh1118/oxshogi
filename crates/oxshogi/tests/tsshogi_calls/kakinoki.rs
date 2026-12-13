use crate::codec::{
    error_json, metadata_key_arg, metadata_key_json, move_arg, optional_arg, record_json, returns,
    returns_or_undefined, str_arg,
};
use oxshogi::{
    format_kif_move, import_ki2, import_kif, kakinoki_to_metadata_key, metadata_key_to_kakinoki,
    FormatKifMoveOptions, ImportedRecord, InvalidKakinokiError, InvalidKakinokiReason,
};
use serde_json::{json, Value};

/// 読んだ木か、tsshogi と同じ name・message・data のエラー。読み飛ばした行は tsshogi に無いので比べない。
fn imported(result: Result<ImportedRecord, InvalidKakinokiError>) -> Value {
    returns(match result {
        Ok(imported) => record_json(&imported.record),
        Err(error) => {
            let message = error.to_string();
            let (name, data) = match &error.reason {
                InvalidKakinokiReason::Line(e) => ("InvalidLineError", e.data()),
                InvalidKakinokiReason::Board(e) => ("InvalidBoardError", e.data()),
                InvalidKakinokiReason::HandPiece(e) => ("InvalidHandPieceError", e.data()),
                InvalidKakinokiReason::Move(e) => ("InvalidMoveError", e.data()),
                InvalidKakinokiReason::MoveNumber(e) => ("InvalidMoveNumberError", e.data()),
                InvalidKakinokiReason::Destination(e) => ("InvalidDestinationError", e.data()),
            };
            error_json(name, message, data)
        }
    })
}

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "kakinokiToMetadataKey" => {
            returns_or_undefined(kakinoki_to_metadata_key(str_arg(&args[0])).map(metadata_key_json))
        }
        "metadataKeyToKakinoki" => {
            returns(json!(metadata_key_to_kakinoki(metadata_key_arg(&args[0]))))
        }
        "formatKIFMove" => {
            let options = args.get(1).filter(|options| !options.is_null());
            let options = FormatKifMoveOptions {
                prev: optional_arg(options.and_then(|o| o.get("prev")), move_arg),
                padding: options
                    .and_then(|o| o.get("padding"))
                    .is_some_and(|padding| padding.as_bool().unwrap()),
            };
            returns(json!(format_kif_move(move_arg(&args[0]), options)))
        }
        "importKIF" => imported(import_kif(str_arg(&args[0]))),
        "importKI2" => imported(import_ki2(str_arg(&args[0]))),
        _ => return None,
    };
    Some(outcome)
}
