use crate::codec::{
    metadata_key_arg, metadata_key_json, move_arg, optional_arg, returns, returns_or_undefined,
    str_arg,
};
use oxshogi::{
    format_kif_move, kakinoki_to_metadata_key, metadata_key_to_kakinoki, FormatKifMoveOptions,
};
use serde_json::{json, Value};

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
        _ => return None,
    };
    Some(outcome)
}
