use crate::codec::{
    error_json, metadata_key_arg, metadata_key_json, move_arg, optional_arg, record_arg,
    record_json, return_code_arg, returns, returns_or_undefined, str_arg,
};
use oxshogi::{
    export_bod, export_ki2, export_kif, format_kif_move, import_ki2, import_kif,
    kakinoki_to_metadata_key, metadata_key_to_kakinoki, FormatKifMoveOptions, ImportedRecord,
    InvalidKakinokiError, InvalidKakinokiReason, Ki2ExportOptions, KifExportOptions,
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
        "exportKIF" => {
            let options = args.get(1);
            let options = KifExportOptions {
                return_code: return_code_arg(options),
                comment: options
                    .and_then(|o| o.get("comment"))
                    .map_or_else(String::new, |comment| str_arg(comment).to_owned()),
            };
            returns(json!(export_kif(&record_arg(&args[0]).0, &options)))
        }
        "exportKI2" => {
            let options = Ki2ExportOptions {
                return_code: return_code_arg(args.get(1)),
            };
            returns(json!(export_ki2(&record_arg(&args[0]).0, options)))
        }
        "exportBOD" => {
            let (record, ids) = record_arg(&args[0]);
            let index = args[1].as_u64().unwrap() as usize;
            let node = record.node(ids[index]).unwrap();
            returns(json!(export_bod(node, return_code_arg(args.get(2)))))
        }
        _ => return None,
    };
    Some(outcome)
}
