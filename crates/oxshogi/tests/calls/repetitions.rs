//! 千日手の回帰のテスト: 今の手の操作と編集の列（`data/expected/repetitions.json`）を `Record` と `RecordCursor` に
//! 流し、各操作の後の千日手の判定を期待値と比べる。

use crate::codec::{color_json, record_arg};
use crate::expected::{self, Layout};
use crate::record::apply_step;
use oxshogi::{Record, RecordCursor};
use serde_json::{json, Value};

const FILE: &str = "repetitions.json";

/// 1つの操作と1つの観測が1行になる深さ。
const LAYOUT: Layout = Layout {
    arrays: 3,
    objects: 2,
};

fn read_repetitions_expected() -> Value {
    expected::read(FILE)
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

/// 列1つを流した、開始局面の観測と各操作の後の観測。テストが知らない操作があれば、その操作の番号と名前の文。
fn observe_sequence(sequence: &Value) -> Result<(Value, Vec<Value>), String> {
    let (mut record, _) = record_arg(&sequence["this"]);
    let mut cursor = RecordCursor::new(&record);
    let start = observe(&cursor, &record);
    let mut observations = Vec::new();
    for (at, step) in sequence["steps"].as_array().unwrap().iter().enumerate() {
        let step = step.as_array().unwrap();
        let name = step[0].as_str().unwrap();
        let Some(mut observed) = apply_step(&mut cursor, &mut record, name, &step[1..]) else {
            return Err(format!("{at}: テストが知らない操作 {name}"));
        };
        for (key, value) in observe(&cursor, &record).as_object().unwrap() {
            observed[key] = value.clone();
        }
        observations.push(observed);
    }
    Ok((start, observations))
}

/// 列1つを流し、期待値と違った最初の観測を返す。違いが無ければ `None`。
fn first_difference(sequence: &Value) -> Option<String> {
    let steps = sequence["steps"].as_array().unwrap();
    let expected = sequence["observations"].as_array().unwrap();
    assert_eq!(steps.len(), expected.len());
    let (start, actual) = match observe_sequence(sequence) {
        Ok(observed) => observed,
        Err(unknown) => return Some(unknown),
    };
    if start != sequence["start"] {
        return Some(format!(
            "開始局面: 期待値 {}, oxshogi {start}",
            sequence["start"]
        ));
    }
    let at = (0..steps.len()).find(|at| actual[*at] != expected[*at])?;
    Some(format!(
        "{at} 番目の操作 {:?} の後: 期待値 {}, oxshogi {}",
        steps[at], expected[at], actual[at]
    ))
}

fn differences(expected: &Value) -> Vec<String> {
    expected["sequences"]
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
fn every_repetition_sequence_makes_the_expected_observations() {
    let expected = read_repetitions_expected();
    let sequences = expected["sequences"].as_array().unwrap();
    // 題材の棋譜の列が読めずに0件になったことを「違いが無い」と読ませないための下限。
    assert!(sequences.len() >= 70, "{}", sequences.len());
    if expected::is_updating() {
        let mut updated = expected.clone();
        for (at, sequence) in sequences.iter().enumerate() {
            let (start, observations) = observe_sequence(sequence).unwrap();
            updated["sequences"][at]["start"] = start;
            updated["sequences"][at]["observations"] = json!(observations);
        }
        expected::write(FILE, &updated, LAYOUT);
        return;
    }
    let found = differences(&expected);
    assert!(
        found.is_empty(),
        "{} 列が違う:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn the_expected_observations_reach_every_kind_of_repetition() {
    let expected = read_repetitions_expected();
    let observations: Vec<&Value> = expected["sequences"]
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
fn a_changed_count_in_the_expected_repetitions_is_a_difference() {
    let mut expected = read_repetitions_expected();
    let sequence = expected["sequences"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|sequence| sequence["name"] == "後手が王手を続ける")
        .unwrap();
    let observed = &mut sequence["observations"][3];
    observed["count"] = json!(observed["count"].as_u64().unwrap() + 1);
    assert_eq!(differences(&expected).len(), 1);
}

#[test]
fn a_changed_perpetual_check_in_the_expected_repetitions_is_a_difference() {
    let mut expected = read_repetitions_expected();
    let sequences = expected["sequences"].as_array_mut().unwrap();
    let observed = sequences
        .iter_mut()
        .flat_map(|sequence| sequence["observations"].as_array_mut().unwrap())
        .find(|observed| observed["perpetualCheck"] == "black")
        .unwrap();
    observed["perpetualCheck"] = json!("white");
    assert_eq!(differences(&expected).len(), 1);
}
