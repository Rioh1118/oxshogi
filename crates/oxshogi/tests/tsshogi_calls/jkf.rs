use crate::codec::{record_arg, record_json, returns, str_arg};
use oxshogi::{
    export_jkf, export_jkf_string, import_jkf, import_jkf_string, InvalidJkfError, Jkf, Record,
};
use serde_json::{json, Value};

// DIFF-015: 読めなかったときは、読めなかったことだけを比べる。正解の側も `{ error: true }` と書く。
fn imported(result: Result<Record, InvalidJkfError>) -> Value {
    returns(match result {
        Ok(record) => record_json(&record),
        Err(_) => json!({ "error": true }),
    })
}

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "exportJKF" => returns(serde_json::to_value(export_jkf(&record_arg(&args[0]).0)).unwrap()),
        "exportJKFString" => returns(json!(export_jkf_string(&record_arg(&args[0]).0))),
        // 見出しのキーの順を変えずに渡すため、正解は JKF を文字列で書く。
        "importJKF" => imported(
            serde_json::from_str::<Jkf>(str_arg(&args[0]))
                .map_err(|error| InvalidJkfError::Json(error.to_string()))
                .and_then(|jkf| import_jkf(&jkf)),
        ),
        "importJKFString" => imported(import_jkf_string(str_arg(&args[0]))),
        _ => return None,
    };
    Some(outcome)
}
