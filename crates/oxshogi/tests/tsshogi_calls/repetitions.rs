//! 差分テスト: 今の手の操作と編集の列の各操作の後に、tsshogi で千日手の判定を引いた観測（`data/tsshogi-repetitions.json`）と、
//! 同じ列を Rust の `Record` と `RecordCursor` に流した観測を比べる（#15）。正解は `bash scripts/write-tsshogi-golden.sh` が
//! 作る（`tools/tsshogi/calls/record-repetition.mjs`）。

use crate::codec::{color_json, record_arg};
use crate::record::apply_step;
use oxshogi::{Record, RecordCursor};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn read_repetitions_golden() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tsshogi-repetitions.json");
    let golden: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(golden["tsshogi"], "2.3.4");
    golden
}

/// 今の局面の SFEN と、今の局面・開始局面の回数、千日手、連続王手の千日手。
fn observe(cursor: &RecordCursor, record: &Record) -> Value {
    json!({
        "sfen": cursor.sfen(),
        "count": cursor.repetition_count(cursor.position()),
        "startCount": cursor.repetition_count(record.initial_position()),
        "repetition": cursor.is_repetition(),
        "perpetualCheck": cursor.perpetual_check().map_or(Value::Null, color_json),
    })
}

/// 列1つを Rust で流し、tsshogi と違った最初の観測を返す。違いが無ければ `None`。
fn first_difference(sequence: &Value) -> Option<String> {
    let (mut record, _) = record_arg(&sequence["this"]);
    let mut cursor = RecordCursor::new(&record);
    let start = observe(&cursor, &record);
    if start != sequence["start"] {
        return Some(format!(
            "開始局面: tsshogi {}, Rust {start}",
            sequence["start"]
        ));
    }
    let steps = sequence["steps"].as_array().unwrap();
    let observations = sequence["observations"].as_array().unwrap();
    assert_eq!(steps.len(), observations.len());
    for (at, (step, expected)) in steps.iter().zip(observations).enumerate() {
        let step = step.as_array().unwrap();
        let name = step[0].as_str().unwrap();
        let Some(mut actual) = apply_step(&mut cursor, &mut record, name, &step[1..]) else {
            return Some(format!("{at}: テストが知らない操作 {name}"));
        };
        for (key, value) in observe(&cursor, &record).as_object().unwrap() {
            actual[key] = value.clone();
        }
        if &actual != expected {
            return Some(format!(
                "{at} 番目の操作 {step:?} の後: tsshogi {expected}, Rust {actual}"
            ));
        }
    }
    None
}

fn differences(golden: &Value) -> Vec<String> {
    golden["sequences"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter_map(|(at, sequence)| {
            let name = sequence["name"].as_str().unwrap_or("");
            first_difference(sequence).map(|found| format!("列 {at} {name}: {found}"))
        })
        .collect()
}

#[test]
fn every_repetition_sequence_matches_tsshogi() {
    let golden = read_repetitions_golden();
    let sequences = golden["sequences"].as_array().unwrap();
    // 題材の棋譜の列が読めずに0件になったことを「違いが無い」と読ませないための下限。
    assert!(sequences.len() >= 70, "{}", sequences.len());
    let found = differences(&golden);
    assert!(
        found.is_empty(),
        "{} 列が違う:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn the_golden_reaches_every_kind_of_repetition() {
    let golden = read_repetitions_golden();
    let observations: Vec<&Value> = golden["sequences"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|sequence| sequence["observations"].as_array().unwrap())
        .collect();
    let seen = |field: &str, value: Value| observations.iter().any(|o| o[field] == value);
    assert!(seen("count", json!(3)));
    assert!(seen("repetition", json!(true)));
    assert!(seen("perpetualCheck", json!("black")));
    assert!(seen("perpetualCheck", json!("white")));
    assert!(observations
        .iter()
        .any(|o| o["repetition"] == true && o["perpetualCheck"].is_null()));
}

#[test]
fn a_changed_count_in_the_repetitions_golden_is_a_difference() {
    let mut golden = read_repetitions_golden();
    let sequence = golden["sequences"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|sequence| sequence["name"] == "後手が王手を続ける")
        .unwrap();
    let observed = &mut sequence["observations"][3];
    observed["count"] = json!(observed["count"].as_u64().unwrap() + 1);
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_perpetual_check_in_the_repetitions_golden_is_a_difference() {
    let mut golden = read_repetitions_golden();
    let sequences = golden["sequences"].as_array_mut().unwrap();
    let observed = sequences
        .iter_mut()
        .flat_map(|sequence| sequence["observations"].as_array_mut().unwrap())
        .find(|observed| observed["perpetualCheck"] == "black")
        .unwrap();
    observed["perpetualCheck"] = json!("white");
    assert_eq!(differences(&golden).len(), 1);
}
