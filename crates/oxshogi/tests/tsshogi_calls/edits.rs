//! 差分テスト: 種を固定した乱数で作った棋譜の編集と今の手の操作の列を tsshogi に流した観測（`data/tsshogi-edits.json`）と、
//! 同じ列を Rust の `Record` と `RecordCursor` に流した観測を比べる（#88 の段2）。正解は `bash scripts/write-tsshogi-golden.sh` が
//! 作る（`tools/tsshogi/write-edit-golden.mjs`）。

use crate::codec::position_arg;
use crate::record::{active_branch_json, apply_step, usi_json};
use oxshogi::{export_jkf_string, NodeId, Record, RecordCursor};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn read_edits_golden() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tsshogi-edits.json");
    let golden: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(golden["tsshogi"], "2.3.4");
    golden
}

/// 列1つを Rust で流し、tsshogi と違った最初の観測を返す。違いが無ければ `None`。JKF は、正解に書いた所でだけ比べる
/// （正解は変わったときだけ書く。変わっていないのに Rust の JKF が変われば、次に正解に書いた所か最後で違いになる）。
fn first_difference(sequence: &Value) -> Option<String> {
    let mut record = Record::new(position_arg(&sequence["initialPosition"]));
    let mut cursor = RecordCursor::new(&record);
    let steps = sequence["steps"].as_array().unwrap();
    let observations = sequence["observations"].as_array().unwrap();
    assert_eq!(steps.len(), observations.len());
    let mut last_jkf = None;
    for (at, (step, expected)) in steps.iter().zip(observations).enumerate() {
        let step = step.as_array().unwrap();
        let name = step[0].as_str().unwrap();
        let Some(outcome) = apply_step(&mut cursor, &mut record, name, &step[1..]) else {
            return Some(format!("{at}: テストが知らない操作 {name}"));
        };
        let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
        let mut actual = outcome;
        actual["current"] = json!(ids.iter().position(|id| *id == cursor.current()));
        actual["sfen"] = json!(cursor.sfen());
        actual["usi"] = usi_json(&cursor, &record);
        actual["activeBranch"] = active_branch_json(&cursor, &record);
        let jkf: Value = serde_json::from_str(&export_jkf_string(&record)).unwrap();
        if expected.get("jkf").is_some() {
            actual["jkf"] = jkf.clone();
        }
        if &actual != expected {
            return Some(format!(
                "{at} 番目の操作 {step:?} の後: tsshogi {expected}, Rust {actual}"
            ));
        }
        last_jkf = Some(jkf);
    }
    // 最後の操作で JKF を書いていなくても、最後に書いた JKF と同じはず。
    let written = observations
        .iter()
        .rev()
        .find_map(|observed| observed.get("jkf"));
    match (written, last_jkf) {
        (Some(written), Some(last)) if *written != last => {
            Some(format!("最後の JKF: tsshogi {written}, Rust {last}"))
        }
        _ => None,
    }
}

fn differences(golden: &Value) -> Vec<String> {
    golden["sequences"]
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
fn every_random_edit_sequence_matches_tsshogi() {
    let golden = read_edits_golden();
    let random = &golden["random"];
    let sequences = golden["sequences"].as_array().unwrap();
    assert_eq!(
        sequences.len() as u64,
        random["sequences"].as_u64().unwrap()
    );
    let found = differences(&golden);
    assert!(
        found.is_empty(),
        "{} 列が違う:\n{}",
        found.len(),
        found.join("\n")
    );
}

#[test]
fn a_changed_observation_in_the_edits_golden_is_a_difference() {
    let mut golden = read_edits_golden();
    let observed = &mut golden["sequences"][0]["observations"][5];
    observed["current"] = json!(observed["current"].as_u64().unwrap() + 1);
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_jkf_in_the_edits_golden_is_a_difference() {
    let mut golden = read_edits_golden();
    let sequence = &mut golden["sequences"][0];
    let at = sequence["observations"]
        .as_array()
        .unwrap()
        .iter()
        .position(|observed| observed.get("jkf").is_some())
        .unwrap();
    sequence["observations"][at]["jkf"]["header"] = json!({ "棋戦": "書き換えた" });
    assert_eq!(differences(&golden).len(), 1);
}

#[test]
fn a_changed_result_in_the_edits_golden_is_a_difference() {
    let mut golden = read_edits_golden();
    let observations = golden["sequences"][1]["observations"]
        .as_array_mut()
        .unwrap();
    let observed = observations
        .iter_mut()
        .find(|observed| observed.get("returns").is_some())
        .unwrap();
    let flipped = !observed["returns"].as_bool().unwrap();
    observed["returns"] = json!(flipped);
    assert_eq!(differences(&golden).len(), 1);
}
