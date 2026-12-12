//! 差分テスト: tsshogi の color・piece・direction・square・errors・move・hand・board・position を呼んだ結果（`data/tsshogi-calls/`）と、
//! 同じ呼び出しを Rust でした結果を比べる。違いが1つでもあれば落ちる。
//! 正解は `bash scripts/write-tsshogi-golden.sh` が作り、このテストは Node なしで読む。

// 正解をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]
// tsshogi で非推奨の `Square.sfen` などの結果も比べる。
#![allow(deprecated)]

mod board;
mod codec;
mod color;
mod direction;
mod errors;
mod hand;
mod moves;
mod piece;
mod position;
mod square;

use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;

/// 正解の1ファイル。tsshogi のモジュール1つ。
struct Golden {
    module: &'static str,
    calls: Map<String, Value>,
}

fn read_golden(module: &'static str) -> Golden {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/tsshogi-calls")
        .join(format!("{module}.json"));
    let mut golden: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(golden["tsshogi"], "2.3.4", "{module}");
    assert_eq!(golden["module"], module);
    let Value::Object(calls) = golden["calls"].take() else {
        panic!("{module}: calls が無い");
    };
    Golden { module, calls }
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
        _ => return None,
    };
    call_in_module(call, this, args)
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
            let expected = Value::Object(expected);
            match call_with_rust(golden.module, call, this, args) {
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

fn assert_same_as_tsshogi(module: &'static str) {
    let golden = read_golden(module);
    let found = differences(&golden);
    let shown: Vec<_> = found.iter().take(20).collect();
    assert!(
        found.is_empty(),
        "{}: tsshogi と {} 件違う。先頭の {} 件:\n{}",
        golden.module,
        found.len(),
        shown.len(),
        shown
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    );
}

#[test]
fn errors_match_tsshogi() {
    assert_same_as_tsshogi("errors");
}

#[test]
fn color_matches_tsshogi() {
    assert_same_as_tsshogi("color");
}

#[test]
fn piece_matches_tsshogi() {
    assert_same_as_tsshogi("piece");
}

#[test]
fn direction_matches_tsshogi() {
    assert_same_as_tsshogi("direction");
}

#[test]
fn square_matches_tsshogi() {
    assert_same_as_tsshogi("square");
}

#[test]
fn move_matches_tsshogi() {
    assert_same_as_tsshogi("move");
}

#[test]
fn hand_matches_tsshogi() {
    assert_same_as_tsshogi("hand");
}

#[test]
fn board_matches_tsshogi() {
    assert_same_as_tsshogi("board");
}

#[test]
fn a_changed_golden_value_is_a_difference() {
    let mut golden = read_golden("color");
    golden.calls["reverseColor"][0]["returns"] = json!("black");
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn position_matches_tsshogi() {
    assert_same_as_tsshogi("position");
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
