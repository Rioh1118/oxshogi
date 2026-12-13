use crate::codec::{returns, str_arg};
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

/// tsshogi の `RecordFormatType` の値の名前。正解は数の enum の値を名前で書く。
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

/// 題材 `data/tests/<input>` を、正解を書き出すスクリプト（`tools/tsshogi/subjects.mjs`）と同じ規則で文字列にする。
/// UTF-8 として読めれば UTF-8（先頭の BOM は除く）、読めなければ元のバイト列を Shift_JIS。JS の `TextDecoder` と同じく、
/// UTF-8 のときだけ BOM を見る（`encoding_rs` の `decode` は Shift_JIS でも BOM を見て文字コードを替えるので使わない）。
fn subject_text(input: &str) -> String {
    let bytes = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("data/tests")
            .join(input),
    )
    .unwrap();
    match std::str::from_utf8(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)) {
        Ok(text) => text.to_owned(),
        Err(_) => encoding_rs::SHIFT_JIS
            .decode_without_bom_handling(&bytes)
            .0
            .into_owned(),
    }
}
