use crate::codec::{metadata_key_arg, metadata_key_json, returns, returns_or_undefined, str_arg};
use oxshogi::{kakinoki_to_metadata_key, metadata_key_to_kakinoki};
use serde_json::{json, Value};

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "kakinokiToMetadataKey" => {
            returns_or_undefined(kakinoki_to_metadata_key(str_arg(&args[0])).map(metadata_key_json))
        }
        "metadataKeyToKakinoki" => {
            returns(json!(metadata_key_to_kakinoki(metadata_key_arg(&args[0]))))
        }
        _ => return None,
    };
    Some(outcome)
}
