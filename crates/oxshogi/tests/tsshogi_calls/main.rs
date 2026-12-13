//! 差分テスト: tsshogi の関数と中身を呼んだ結果（`data/tsshogi-calls/`）と、
//! 同じ呼び出しを Rust でした結果を比べる。違いが1つでもあれば落ちる。
//! 正解は `bash scripts/write-tsshogi-golden.sh` が作り、このテストは Node なしで読む。

// 正解をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
// tsshogi で非推奨の `Square.sfen` などの結果も比べる。
#![allow(deprecated)]

mod board;
mod broken_records;
mod codec;
mod color;
mod csa;
mod detect;
mod direction;
mod edits;
mod errors;
mod hand;
mod jkf;
mod kakinoki;
mod moves;
mod paths;
mod piece;
mod position;
mod record;
mod record_merge;
mod record_usen;
mod repetitions;
mod square;
#[path = "../support/subject_text.rs"]
mod subject_text;
mod text;
mod time;

use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

/// 正解の1ファイル。tsshogi のモジュール1つ。
struct Golden {
    module: String,
    calls: Map<String, Value>,
}

fn read_golden(module: &str) -> Golden {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/tsshogi-calls")
        .join(format!("{module}.json"));
    let mut golden: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(golden["tsshogi"], "2.3.4", "{module}");
    assert_eq!(golden["module"], module);
    let Value::Object(calls) = golden["calls"].take() else {
        panic!("{module}: calls が無い");
    };
    Golden {
        module: module.to_owned(),
        calls,
    }
}

/// 呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 正解のファイル `<module>.json` の呼び出しは、同じ名前のモジュール（`move` は `moves`）が受け持つ。
/// 知らない名前の呼び出しは `None`。
fn call_with_rust(module: &str, call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let call_in_module = match module {
        "errors" => errors::call,
        "color" => color::call,
        "piece" => piece::call,
        "direction" => direction::call,
        "square" => square::call,
        "move" => moves::call,
        "hand" => hand::call,
        "board" => board::call,
        "position" => position::call,
        "text" => text::call,
        "time" => time::call,
        "record" => record::call,
        "kakinoki" => kakinoki::call,
        "csa" => csa::call,
        "jkf" => jkf::call,
        "detect" => detect::call,
        "broken-records" => broken_records::call,
        "record-usen" => record_usen::call,
        "record-merge" => record_merge::call,
        _ => return None,
    };
    call_in_module(call, this, args)
}

/// 正解が UTF-16 の単位の並び（`{ "utf16": [...] }`）で書いた文字列を、片割れのサロゲートを U+FFFD に替えた文字列にする。
/// DIFF-024: Rust の文字列は片割れのサロゲートを持てず、tsshogi が片割れを返す所で U+FFFD を返す。
fn replace_lone_surrogates(value: &mut Value) {
    match value {
        Value::Object(map) => match map.get("utf16") {
            Some(Value::Array(units)) if map.len() == 1 => {
                let units: Vec<u16> = units
                    .iter()
                    .map(|unit| u16::try_from(unit.as_u64().unwrap()).unwrap())
                    .collect();
                *value = json!(String::from_utf16_lossy(&units));
            }
            _ => map.values_mut().for_each(replace_lone_surrogates),
        },
        Value::Array(items) => items.iter_mut().for_each(replace_lone_surrogates),
        _ => {}
    }
}

/// 正解の全部の呼び出しを Rust で行い、結果が違ったものを返す。テストが知らない呼び出しも違いに数える。
fn differences(golden: &Golden) -> Vec<String> {
    let mut found = Vec::new();
    for (call, entries) in &golden.calls {
        for entry in entries.as_array().unwrap() {
            let this = &entry["this"];
            let args = entry["args"].as_array().unwrap();
            let mut expected = entry.as_object().unwrap().clone();
            expected.remove("this");
            expected.remove("args");
            let mut expected = Value::Object(expected);
            replace_lone_surrogates(&mut expected);
            match call_with_rust(&golden.module, call, this, args) {
                Some(actual) if actual == expected => {}
                Some(actual) => found.push(format!(
                    "{call} this={this} args={args:?}: tsshogi {expected}, Rust {actual}"
                )),
                None => found.push(format!("{call}: テストが知らない呼び出し")),
            }
        }
    }
    found
}

/// 正解のフォルダにある全部の `<module>.json` を比べる。`call_with_rust` に振り分けを書き忘れたモジュールは、
/// 全部の呼び出しが「テストが知らない呼び出し」になって落ちる。
#[test]
fn every_golden_file_matches_tsshogi() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tsshogi-calls");
    let mut modules: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    modules.sort();
    assert!(modules.len() >= MIN_GOLDEN_FILES, "{modules:?}");

    let failures: Vec<String> = modules
        .iter()
        .filter_map(|module| {
            let found = differences(&read_golden(module));
            let shown: Vec<&str> = found.iter().take(20).map(String::as_str).collect();
            (!found.is_empty()).then(|| {
                format!(
                    "{module}: tsshogi と {} 件違う。先頭の {} 件:\n{}",
                    found.len(),
                    shown.len(),
                    shown.join("\n")
                )
            })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// 正解のフォルダの読みが壊れて0件になったことを「違いが無い」と読ませないための下限。
const MIN_GOLDEN_FILES: usize = 19;

#[test]
fn a_changed_golden_value_is_a_difference() {
    let mut golden = read_golden("color");
    golden.calls["reverseColor"][0]["returns"] = json!("black");
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_position_after_a_call_is_a_difference() {
    let mut golden = read_golden("position");
    let after = &mut golden.calls["Position.doMove"][0]["after"];
    let sfen = after.as_str().unwrap();
    let changed = if sfen.contains(" b ") {
        sfen.replacen(" b ", " w ", 1)
    } else {
        sfen.replacen(" w ", " b ", 1)
    };
    *after = json!(changed);
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_state_after_a_call_is_a_difference() {
    let mut golden = read_golden("hand");
    let after = &mut golden.calls["Hand.add"][0]["after"]["pawn"];
    *after = json!(after.as_i64().unwrap() + 1);
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_current_node_after_a_cursor_call_is_a_difference() {
    let mut golden = read_golden("record");
    golden.calls.retain(|call, _| call == "Record.goForward");
    let after = &mut golden.calls["Record.goForward"][0]["after"]["current"];
    *after = json!(after.as_u64().unwrap() + 1);
    assert_eq!(differences(&golden).len(), 1);
}

/// 崩した題材の入力は、崩し方を当てて読む。崩し方を外すと、崩す前の題材（全部が読める）を読み、読めなかった正解と違う。
#[test]
fn a_removed_edit_of_a_broken_subject_is_a_difference() {
    let mut golden = read_golden("broken-records");
    let entries = golden.calls["importKIF"].as_array_mut().unwrap();
    let unreadable = entries
        .iter()
        .position(|entry| {
            entry["args"][0].get("subject").is_some() && entry["returns"].get("tree").is_none()
        })
        .unwrap();
    let mut entry = entries.swap_remove(unreadable);
    entry["args"][0]["edits"] = json!([]);
    golden.calls.retain(|call, _| call == "importKIF");
    golden.calls["importKIF"] = json!([entry]);
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_usi_written_or_read_is_a_difference() {
    let mut golden = read_golden("record");
    golden
        .calls
        .retain(|call, _| call == "Record.getUSI" || call == "static Record.newByUSI");
    let written = &mut golden.calls["Record.getUSI"][0]["returns"];
    *written = json!(format!("{} 7g7f", written.as_str().unwrap()));
    let read = golden.calls["static Record.newByUSI"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["returns"].get("ply").is_some())
        .unwrap();
    read["returns"]["ply"] = json!(read["returns"]["ply"].as_u64().unwrap() + 1);
    assert_eq!(differences(&golden).len(), 2);
}
