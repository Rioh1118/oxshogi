//! 壊した KIF、KI2、CSA を読む呼び出しの期待値（`broken-records.json`）と比べる。

use crate::codec::str_arg;
use crate::subject_text::decode_subject;
use crate::{csa, kakinoki};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let text = broken_text(&args[0]);
    let args = [json!(text)];
    match call {
        "importKIF" | "importKI2" => kakinoki::call(call, this, &args),
        "importCSA" => csa::call(call, this, &args),
        _ => None,
    }
}

/// 期待値の入力から、壊した文字列を作る。
///
/// 入力は、文字列そのものか `{ subject, edits }`。`edits` の要素は、位置、消す文字数、加える文字列の順に並び、
/// 前から順に適用する。
fn broken_text(input: &Value) -> String {
    let Some(subject) = input.get("subject") else {
        return str_arg(input).to_owned();
    };
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("data/tests")
            .join(str_arg(subject)),
    )
    .unwrap();
    let mut chars: Vec<char> = decode_subject(&bytes).0.chars().collect();
    for edit in input["edits"].as_array().unwrap() {
        let at = edit[0].as_u64().unwrap() as usize;
        let removed = edit[1].as_u64().unwrap() as usize;
        let end = (at + removed).min(chars.len());
        chars.splice(at..end, str_arg(&edit[2]).chars());
    }
    chars.into_iter().collect()
}
