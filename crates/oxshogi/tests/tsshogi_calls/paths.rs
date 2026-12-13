//! 差分テスト: 棋譜の中の位置を tsshogi で辿った結果（`data/tsshogi-paths.json`）と、同じ位置を Rust で引いた結果を比べる。
//! 正解は `bash scripts/write-tsshogi-golden.sh` が作る。棋譜は関数ごとの正解と同じく、題材の名前か木で書く。

use crate::codec::record_arg;
use oxshogi::{BranchSelection, NodeId, NodePath, NodePathNotFoundKind, Record};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn read_paths_golden() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tsshogi-paths.json");
    let golden: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(golden["tsshogi"], "2.3.4");
    golden
}

fn path_arg(entry: &Value) -> NodePath {
    let selections = entry["selections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| BranchSelection {
            ply: pair[0].as_u64().unwrap() as usize,
            branch_index: pair[1].as_u64().unwrap() as usize,
        });
    NodePath::new(entry["ply"].as_u64().unwrap() as usize, selections).unwrap()
}

fn path_json(path: &NodePath) -> Value {
    let selections: Vec<Value> = path
        .selections()
        .iter()
        .map(|selection| json!([selection.ply, selection.branch_index]))
        .collect();
    json!({ "ply": path.ply(), "selections": selections })
}

fn index_of(ids: &[NodeId], id: NodeId) -> Value {
    ids.iter()
        .position(|held| *held == id)
        .map_or(Value::Null, |index| json!(index))
}

/// 棋譜1つの正解の全部を Rust で引き、違ったものを返す。
fn record_differences(entry: &Value) -> Vec<String> {
    let (record, ids) = record_arg(&entry["record"]);
    let name = &entry["record"];
    let mut found = Vec::new();
    let mut differ = |what: String, expected: Value, actual: Value| {
        if expected != actual {
            found.push(format!("{name} {what}: tsshogi {expected}, Rust {actual}"));
        }
    };

    for (index, expected) in entry["nodes"].as_array().unwrap().iter().enumerate() {
        let path = path_arg(expected);
        let node = record.node(ids[index]).unwrap();
        differ(
            format!("ノード {index} の位置"),
            json!({ "ply": expected["ply"], "selections": expected["selections"] }),
            path_json(&node.path()),
        );
        differ(
            format!("ノード {index} の位置で引いたノード"),
            json!(index),
            record
                .find_node(&path)
                .map_or(Value::Null, |found| index_of(&ids, found.id())),
        );
        differ(
            format!("ノード {index} の位置の局面"),
            expected["sfen"].clone(),
            record
                .position_at(&path)
                .map_or(Value::Null, |position| json!(position.sfen())),
        );
    }

    for expected in entry["notFound"].as_array().unwrap() {
        let path = path_arg(expected);
        let actual = match record.find_node(&path) {
            Ok(node) => json!({ "reachedTo": index_of(&ids, node.id()) }),
            Err(not_found) => {
                let reached = record.node(not_found.reached()).unwrap();
                let mut written = json!({
                    "reached": index_of(&ids, not_found.reached()),
                    "sfen": reached.sfen(),
                });
                match not_found.kind() {
                    NodePathNotFoundKind::NoMove { ply } => {
                        written["kind"] = json!("noMove");
                        written["atPly"] = json!(ply);
                    }
                    NodePathNotFoundKind::MissingBranch { ply, branch_index } => {
                        written["kind"] = json!("missingBranch");
                        written["atPly"] = json!(ply);
                        written["branchIndex"] = json!(branch_index);
                    }
                }
                written
            }
        };
        let mut wanted = expected.clone();
        wanted.as_object_mut().unwrap().remove("selections");
        wanted.as_object_mut().unwrap().remove("ply");
        differ(format!("着かない位置 {expected}"), wanted, actual);
        differ(
            format!("着かない位置 {expected} の局面"),
            json!(true),
            json!(record.position_at(&path).is_err() && record.line_through(&path).is_err()),
        );
    }

    for expected in entry["lines"].as_array().unwrap() {
        let index = expected["node"].as_u64().unwrap() as usize;
        let path = record.node(ids[index]).unwrap().path();
        let rows: Vec<_> = record.line_through(&path).unwrap().collect();
        differ(
            format!("ノード {index} を通る手順"),
            expected["line"].clone(),
            json!(rows
                .iter()
                .map(|row| index_of(&ids, row.node().id()))
                .collect::<Vec<_>>()),
        );
        // 行の局面は、tsshogi でそのノードの位置を辿って着いた局面と比べる。
        let nodes = entry["nodes"].as_array().unwrap();
        let wrong_positions: Vec<usize> = rows
            .iter()
            .filter(|row| {
                let index = ids.iter().position(|id| *id == row.node().id()).unwrap();
                nodes[index]["sfen"] != json!(row.position().sfen())
            })
            .map(|row| row.node().ply())
            .collect();
        differ(
            format!("ノード {index} を通る手順の、局面が違う手数"),
            json!([]),
            json!(wrong_positions),
        );
        // 行の表示の文字列は、ノードの表示の文字列（関数ごとの正解の `Node.displayText` と比べる）と同じ。
        let wrong_texts: Vec<usize> = rows
            .iter()
            .filter(|row| row.display_text() != row.node().display_text())
            .map(|row| row.node().ply())
            .collect();
        differ(
            format!("ノード {index} を通る手順の、表示の文字列が違う手数"),
            json!([]),
            json!(wrong_texts),
        );
    }
    found
}

fn differences(golden: &Value) -> Vec<String> {
    golden["records"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(record_differences)
        .collect()
}

/// 正解の読みが壊れて0件になったことを「違いが無い」と読ませないための下限。実測より下に置く。
const MIN_NODES: usize = 2_600;
const MIN_NOT_FOUND: usize = 140;
const MIN_LINES: usize = 140;

#[test]
fn every_path_reaches_the_same_node_and_position_as_tsshogi() {
    let golden = read_paths_golden();
    let records = golden["records"].as_array().unwrap();
    let count = |field: &str| -> usize {
        records
            .iter()
            .map(|entry| entry[field].as_array().unwrap().len())
            .sum()
    };
    assert!(count("nodes") >= MIN_NODES, "{}", count("nodes"));
    assert!(count("notFound") >= MIN_NOT_FOUND, "{}", count("notFound"));
    assert!(count("lines") >= MIN_LINES, "{}", count("lines"));

    let found = differences(&golden);
    let shown: Vec<&str> = found.iter().take(20).map(String::as_str).collect();
    assert!(
        found.is_empty(),
        "tsshogi と {} 件違う。先頭の {} 件:\n{}",
        found.len(),
        shown.len(),
        shown.join("\n")
    );
}

#[test]
fn a_changed_position_in_the_paths_golden_is_a_difference() {
    let mut golden = read_paths_golden();
    let sfen = &mut golden["records"][1]["nodes"][1]["sfen"];
    *sfen = json!(sfen.as_str().unwrap().replacen(" w ", " b ", 1));
    // 位置で引いた局面と、そのノードを通る手順の行の局面の両方が違いになる。
    let found = differences(&golden);
    assert!(
        found
            .iter()
            .any(|difference| difference.contains("ノード 1 の位置の局面")),
        "{found:?}"
    );
    assert!(found
        .iter()
        .all(|difference| difference.contains("ノード 1 の位置の局面")
            || difference.contains("局面が違う手数")));
}

#[test]
fn a_changed_reached_node_in_the_paths_golden_is_a_difference() {
    let mut golden = read_paths_golden();
    let reached = &mut golden["records"][1]["notFound"][0]["reached"];
    *reached = json!(reached.as_u64().unwrap() + 1);
    assert_eq!(differences(&golden).len(), 1);
}

/// 形式の読み手（#7〜#9）がまだ無いので、「読み直す」は、同じ題材の正解から木を2回組むことで示す。
/// 2回目の木のノードは別の `NodeId` を持つが、同じ位置は同じ手数・同じ手・同じ局面のノードを指す。
#[test]
fn the_same_path_points_to_the_same_place_in_a_record_built_twice() {
    let golden = read_paths_golden();
    let mut compared = 0;
    for entry in golden["records"].as_array().unwrap() {
        let (first, first_ids): (Record, Vec<NodeId>) = record_arg(&entry["record"]);
        let (second, second_ids) = record_arg(&entry["record"]);
        for (first_id, second_id) in first_ids.iter().zip(&second_ids) {
            assert_ne!(first_id, second_id);
            let path = first.node(*first_id).unwrap().path();
            let in_second = second.find_node(&path).unwrap();
            assert_eq!(in_second.id(), *second_id);
            assert_eq!(in_second.path(), path);
            assert_eq!(
                second.position_at(&path).unwrap().sfen(),
                first.position_at(&path).unwrap().sfen()
            );
            compared += 1;
        }
    }
    assert!(compared >= MIN_NODES, "{compared}");
}
