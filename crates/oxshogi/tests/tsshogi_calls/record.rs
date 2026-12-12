use crate::codec::{
    metadata_arg, metadata_json, metadata_key_arg, metadata_key_json, returns,
    returns_or_undefined, str_arg, with_after, RECORD_METADATA_KEY_NAMES,
};
use oxshogi::{
    black_player_name, black_player_name_prefer_short, white_player_name,
    white_player_name_prefer_short, RecordMetadata,
};
use serde_json::{json, Map, Value};

pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let metadata = || metadata_arg(this);
    let name = |found: Option<&str>| returns_or_undefined(found.map(|name| json!(name)));
    let outcome = match call {
        "RecordMetadataKey" => returns(
            RECORD_METADATA_KEY_NAMES
                .iter()
                .map(|&(_, key, name)| (key.to_owned(), json!(name)))
                .collect::<Map<_, _>>()
                .into(),
        ),
        "getBlackPlayerName" => name(black_player_name(&metadata_arg(arg(0)))),
        "getWhitePlayerName" => name(white_player_name(&metadata_arg(arg(0)))),
        "getBlackPlayerNamePreferShort" => {
            name(black_player_name_prefer_short(&metadata_arg(arg(0))))
        }
        "getWhitePlayerNamePreferShort" => {
            name(white_player_name_prefer_short(&metadata_arg(arg(0))))
        }
        "RecordMetadata.constructor" => returns(metadata_json(&RecordMetadata::new())),
        "RecordMetadata.standardMetadataKeys" => returns(
            metadata()
                .standard_metadata_keys()
                .map(metadata_key_json)
                .collect(),
        ),
        "RecordMetadata.getStandardMetadata" => {
            name(metadata().standard_metadata(metadata_key_arg(arg(0))))
        }
        "RecordMetadata.setStandardMetadata" => {
            let mut changed = metadata();
            changed.set_standard_metadata(metadata_key_arg(arg(0)), str_arg(arg(1)));
            with_after(json!({ "undefined": true }), metadata_json(&changed))
        }
        "RecordMetadata.customMetadataKeys" => returns(
            metadata()
                .custom_metadata_keys()
                .map(|key| json!(key))
                .collect(),
        ),
        "RecordMetadata.getCustomMetadata" => name(metadata().custom_metadata(str_arg(arg(0)))),
        "RecordMetadata.setCustomMetadata" => {
            let mut changed = metadata();
            changed.set_custom_metadata(str_arg(arg(0)), str_arg(arg(1)));
            with_after(json!({ "undefined": true }), metadata_json(&changed))
        }
        _ => return None,
    };
    Some(outcome)
}
