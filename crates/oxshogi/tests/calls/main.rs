//! 呼び出しの回帰のテスト: 期待値のファイル（`data/expected/calls/`）の呼び出しを oxshogi で行い、結果が期待値と
//! 同じかを見る。違いが1つでもあれば落ちる。期待値を書き直すときは `OXSHOGI_UPDATE_EXPECTED=1` を付けて流す
//! （`tests/support/expected.rs`）。

// 期待値をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
// 非推奨の `Square::sfen` などの結果も比べる。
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
#[path = "../support/expected.rs"]
mod expected;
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

use expected::Layout;
use serde_json::{json, Map, Value};
use std::fs;

/// 期待値の1ファイル。呼び出しを、受け持つモジュールごとに分けたもの。
struct ExpectedCalls {
    module: String,
    /// ファイルの残りの欄（`module` と、入力を作った乱数の種の `random`）。書き直すときにそのまま書く。
    file: Value,
    calls: Map<String, Value>,
}

/// 1つの手か1つの呼び出しが1行になる深さ。
const LAYOUT: Layout = Layout {
    arrays: 2,
    objects: 1,
};

fn read_expected(module: &str) -> ExpectedCalls {
    let mut file = expected::read(&format!("calls/{module}.json"));
    assert_eq!(file["module"], module);
    let Value::Object(calls) = file["calls"].take() else {
        panic!("{module}: calls が無い");
    };
    ExpectedCalls {
        module: module.to_owned(),
        file,
        calls,
    }
}

/// 呼び出し1つを oxshogi で行い、期待値と同じ形（`returns` か `undefined`）で返す。
/// 期待値のファイル `<module>.json` の呼び出しは、同じ名前のモジュール（`move` は `moves`）が受け持つ。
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

/// 期待値の全部の呼び出しを oxshogi で行い、結果の違ったものと、結果で書き直した呼び出しを返す。
/// テストが知らない呼び出しも違いに数え、書き直さずに残す。
fn run(expected: &ExpectedCalls) -> (Vec<String>, Map<String, Value>) {
    let mut found = Vec::new();
    let mut updated = Map::new();
    for (call, entries) in &expected.calls {
        let mut updated_entries = Vec::new();
        for entry in entries.as_array().unwrap() {
            let this = &entry["this"];
            let args = entry["args"].as_array().unwrap();
            let mut outcome = entry.as_object().unwrap().clone();
            outcome.remove("this");
            outcome.remove("args");
            let outcome = Value::Object(outcome);
            match call_with_rust(&expected.module, call, this, args) {
                Some(actual) => {
                    if actual != outcome {
                        found.push(format!(
                            "{call} this={this} args={args:?}: 期待値 {outcome}, oxshogi {actual}"
                        ));
                    }
                    let mut written = actual;
                    for key in ["args", "this"] {
                        if let Some(input) = entry.get(key) {
                            written[key] = input.clone();
                        }
                    }
                    updated_entries.push(written);
                }
                None => {
                    found.push(format!("{call}: テストが知らない呼び出し"));
                    updated_entries.push(entry.clone());
                }
            }
        }
        updated.insert(call.clone(), Value::Array(updated_entries));
    }
    (found, updated)
}

fn differences(expected: &ExpectedCalls) -> Vec<String> {
    run(expected).0
}

/// 期待値のフォルダにある全部の `<module>.json` を比べる。`call_with_rust` に振り分けを書き忘れたモジュールは、
/// 全部の呼び出しが「テストが知らない呼び出し」になって落ちる。
#[test]
fn every_call_returns_the_expected_result() {
    let dir = expected::path("calls");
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
    assert!(modules.len() >= MIN_EXPECTED_FILES, "{modules:?}");

    let failures: Vec<String> = modules
        .iter()
        .filter_map(|module| {
            let expected = read_expected(module);
            let (found, updated) = run(&expected);
            if expected::is_updating() {
                let mut file = expected.file.clone();
                file["calls"] = Value::Object(updated);
                expected::write(&format!("calls/{module}.json"), &file, LAYOUT);
                return found
                    .iter()
                    .any(|difference| difference.ends_with("テストが知らない呼び出し"))
                    .then(|| format!("{module}: テストが知らない呼び出しがある"));
            }
            let shown: Vec<&str> = found.iter().take(20).map(String::as_str).collect();
            (!found.is_empty()).then(|| {
                format!(
                    "{module}: 期待値と {} 件違う。先頭の {} 件:\n{}",
                    found.len(),
                    shown.len(),
                    shown.join("\n")
                )
            })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// 期待値のフォルダの読みが壊れて0件になったことを「違いが無い」と読ませないための下限。
const MIN_EXPECTED_FILES: usize = 19;

#[test]
fn a_changed_expected_value_is_a_difference() {
    let mut expected = read_expected("color");
    expected.calls["reverseColor"][0]["returns"] = json!("black");
    assert_eq!(differences(&expected).len(), 1);
}

#[test]
fn a_changed_position_after_a_call_is_a_difference() {
    let mut expected = read_expected("position");
    let after = &mut expected.calls["Position.doMove"][0]["after"];
    let sfen = after.as_str().unwrap();
    let changed = if sfen.contains(" b ") {
        sfen.replacen(" b ", " w ", 1)
    } else {
        sfen.replacen(" w ", " b ", 1)
    };
    *after = json!(changed);
    assert_eq!(differences(&expected).len(), 1);
}

#[test]
fn a_changed_state_after_a_call_is_a_difference() {
    let mut expected = read_expected("hand");
    let after = &mut expected.calls["Hand.add"][0]["after"]["pawn"];
    *after = json!(after.as_i64().unwrap() + 1);
    assert_eq!(differences(&expected).len(), 1);
}

#[test]
fn a_changed_current_node_after_a_cursor_call_is_a_difference() {
    let mut expected = read_expected("record");
    expected.calls.retain(|call, _| call == "Record.goForward");
    let after = &mut expected.calls["Record.goForward"][0]["after"]["current"];
    *after = json!(after.as_u64().unwrap() + 1);
    assert_eq!(differences(&expected).len(), 1);
}

/// 崩した題材の入力は、崩し方を当てて読む。崩し方を外すと、崩す前の題材（全部が読める）を読み、読めなかった期待値と違う。
#[test]
fn a_removed_edit_of_a_broken_subject_is_a_difference() {
    let mut expected = read_expected("broken-records");
    let entries = expected.calls["importKIF"].as_array_mut().unwrap();
    let unreadable = entries
        .iter()
        .position(|entry| {
            entry["args"][0].get("subject").is_some() && entry["returns"].get("tree").is_none()
        })
        .unwrap();
    let mut entry = entries.swap_remove(unreadable);
    entry["args"][0]["edits"] = json!([]);
    expected.calls.retain(|call, _| call == "importKIF");
    expected.calls["importKIF"] = json!([entry]);
    assert_eq!(differences(&expected).len(), 1);
}

#[test]
fn a_changed_usi_written_or_read_is_a_difference() {
    let mut expected = read_expected("record");
    expected
        .calls
        .retain(|call, _| call == "Record.getUSI" || call == "static Record.newByUSI");
    let written = &mut expected.calls["Record.getUSI"][0]["returns"];
    *written = json!(format!("{} 7g7f", written.as_str().unwrap()));
    let read = expected.calls["static Record.newByUSI"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["returns"].get("ply").is_some())
        .unwrap();
    read["returns"]["ply"] = json!(read["returns"]["ply"].as_u64().unwrap() + 1);
    assert_eq!(differences(&expected).len(), 2);
}
