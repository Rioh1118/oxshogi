use crate::codec::{returns, str_arg};
use crate::subject_text::decode_subject;
use oxshogi::{detect_record_format, RecordFormatType};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    match call {
        "detectRecordFormat" => {
            let text = match args[0].get("subject") {
                Some(input) => subject_text(str_arg(input)),
                None => str_arg(&args[0]).to_owned(),
            };
            Some(returns(json!(format_name(detect_record_format(&text)))))
        }
        _ => None,
    }
}

/// `RecordFormatType` の値の名前。期待値は数の enum の値を名前で書く。
fn format_name(format: RecordFormatType) -> &'static str {
    match format {
        RecordFormatType::Usi => "USI",
        RecordFormatType::Sfen => "SFEN",
        RecordFormatType::Kif => "KIF",
        RecordFormatType::Ki2 => "KI2",
        RecordFormatType::Csa => "CSA",
        RecordFormatType::Jkf => "JKF",
        RecordFormatType::Usen => "USEN",
    }
}

/// 題材 `data/tests/<input>` を、題材の期待値と同じ規則（`support/subject_text.rs`）で文字列にする。
fn subject_text(input: &str) -> String {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("data/tests")
            .join(input),
    )
    .unwrap();
    decode_subject(&bytes).0
}
