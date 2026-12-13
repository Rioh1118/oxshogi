//! 編集の回帰のテスト: 種を固定した乱数で作った、棋譜の編集と今の手の操作の列（`data/expected/edits.json`）を
//! `Record` と `RecordCursor` に流し、各操作の後の観測を期待値と比べる。

use crate::codec::position_arg;
use crate::expected::{self, Layout};
use crate::record::{active_branch_json, add_current_flags, apply_step, usi_json};
use oxshogi::{export_jkf_string, NodeId, Record, RecordCursor};
use serde_json::{json, Value};

const FILE: &str = "edits.json";

/// 1つの操作と1つの観測が1行になる深さ。
const LAYOUT: Layout = Layout {
    arrays: 3,
    objects: 2,
};

fn read_edits_expected() -> Value {
    expected::read(FILE)
}

/// 列1つを流した各操作の後の観測。JKF は、前の観測から変わったときだけ `jkf` に書く。
/// テストが知らない操作があれば、その操作の番号と名前の文。
fn observe_sequence(sequence: &Value) -> Result<Vec<Value>, String> {
    let mut record = Record::new(position_arg(&sequence["initialPosition"]));
    let mut cursor = RecordCursor::new(&record);
    let mut last_jkf = jkf_of(&record);
    let mut observations = Vec::new();
    for (at, step) in sequence["steps"].as_array().unwrap().iter().enumerate() {
        let step = step.as_array().unwrap();
        let name = step[0].as_str().unwrap();
        let Some(mut observed) = apply_step(&mut cursor, &mut record, name, &step[1..]) else {
            return Err(format!("{at}: テストが知らない操作 {name}"));
        };
        let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
        observed["current"] = json!(ids.iter().position(|id| *id == cursor.current()));
        observed["sfen"] = json!(cursor.sfen());
        add_current_flags(&mut observed, &cursor, &record);
        observed["usi"] = usi_json(&cursor, &record);
        observed["activeBranch"] = active_branch_json(&cursor, &record);
        let jkf = jkf_of(&record);
        if jkf != last_jkf {
            observed["jkf"] = jkf.clone();
            last_jkf = jkf;
        }
        observations.push(observed);
    }
    Ok(observations)
}

/// 列1つを流し、期待値と違った最初の観測を返す。違いが無ければ `None`。
fn first_difference(sequence: &Value) -> Option<String> {
    let steps = sequence["steps"].as_array().unwrap();
    let expected = sequence["observations"].as_array().unwrap();
    assert_eq!(steps.len(), expected.len());
    let actual = match observe_sequence(sequence) {
        Ok(actual) => actual,
        Err(unknown) => return Some(unknown),
    };
    let at = (0..steps.len()).find(|at| actual[*at] != expected[*at])?;
    Some(format!(
        "{at} 番目の操作 {:?} の後: 期待値 {}, oxshogi {}",
        steps[at], expected[at], actual[at]
    ))
}

fn jkf_of(record: &Record) -> Value {
    serde_json::from_str(&export_jkf_string(record)).unwrap()
}

fn differences(expected: &Value) -> Vec<String> {
    expected["sequences"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter_map(|(at, sequence)| {
            first_difference(sequence).map(|found| format!("列 {at}: {found}"))
        })
        .collect()
}

#[test]
fn every_random_edit_sequence_makes_the_expected_observations() {
    let expected = read_edits_expected();
    let random = &expected["random"];
    let sequences = expected["sequences"].as_array().unwrap();
    assert_eq!(
        sequences.len() as u64,
        random["sequences"].as_u64().unwrap()
    );
    if expected::is_updating() {
        let mut updated = expected.clone();
        for (at, sequence) in sequences.iter().enumerate() {
            updated["sequences"][at]["observations"] = json!(observe_sequence(sequence).unwrap());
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
fn a_changed_observation_in_the_expected_edits_is_a_difference() {
    let mut expected = read_edits_expected();
    let observed = &mut expected["sequences"][0]["observations"][5];
    observed["current"] = json!(observed["current"].as_u64().unwrap() + 1);
    assert_eq!(differences(&expected).len(), 1);
}

#[test]
fn a_changed_jkf_in_the_expected_edits_is_a_difference() {
    let mut expected = read_edits_expected();
    let sequence = &mut expected["sequences"][0];
    let at = sequence["observations"]
        .as_array()
        .unwrap()
        .iter()
        .position(|observed| observed.get("jkf").is_some())
        .unwrap();
    sequence["observations"][at]["jkf"]["header"] = json!({ "棋戦": "書き換えた" });
    assert_eq!(differences(&expected).len(), 1);
}

#[test]
fn a_changed_result_in_the_expected_edits_is_a_difference() {
    let mut expected = read_edits_expected();
    let observations = expected["sequences"][1]["observations"]
        .as_array_mut()
        .unwrap();
    let observed = observations
        .iter_mut()
        .find(|observed| observed.get("returns").is_some())
        .unwrap();
    let flipped = !observed["returns"].as_bool().unwrap();
    observed["returns"] = json!(flipped);
    assert_eq!(differences(&expected).len(), 1);
}
