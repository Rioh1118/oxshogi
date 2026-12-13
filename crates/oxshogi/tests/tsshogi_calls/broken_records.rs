//! 崩した KIF・KI2・CSA を読む呼び出し（`broken-records.json`、#88 の段3）。入力を崩した文字列に戻し、
//! 読むのは `kakinoki`・`csa` の呼び出しと同じ道で行う。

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
        "importCSA" => csa::call(call, this, &args).map(keyed_by_tsshogi),
        _ => None,
    }
}

/// 読んだ木の見出しを、tsshogi のキーへ読み替える。DIFF-011: CSA の `$EVENT` は、Rust は棋戦、tsshogi は表題に入れる。
/// CSA から表題に入る見出しはほかに無いので、棋戦を表題と読み替えれば tsshogi と同じ木になる。
/// 作った入力の正解（`calls/csa.mjs`）は `$EVENT` の入力を外しているが、題材の floodgate と v22 は `$EVENT` を持つ。
fn keyed_by_tsshogi(mut outcome: Value) -> Value {
    if let Some(Value::Array(pairs)) = outcome.pointer_mut("/returns/tree/metadata/standard") {
        for pair in pairs {
            if pair[0] == "tournament" {
                pair[0] = json!("title");
            }
        }
    }
    outcome
}

/// 崩した文字列。正解は、作った入力を崩したものを文字列のまま、題材を崩したものを `{ subject, edits }` で書く。
/// `edits` の1つは [位置, 消す字の数, 差し込む文字列] で、位置と数は字で数え、順に当てる
/// （`tools/tsshogi/calls/broken-records.mjs` の `applyEdits`）。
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
