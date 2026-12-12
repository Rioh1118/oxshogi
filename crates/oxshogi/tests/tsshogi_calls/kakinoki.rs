use crate::codec::{metadata_key_json, returns_or_undefined, str_arg};
use oxshogi::kakinoki_to_metadata_key;
use serde_json::Value;

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "kakinokiToMetadataKey" => {
            returns_or_undefined(kakinoki_to_metadata_key(str_arg(&args[0])).map(metadata_key_json))
        }
        _ => return None,
    };
    Some(outcome)
}
