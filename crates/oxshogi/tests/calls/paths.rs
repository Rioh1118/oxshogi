//! 棋譜の中の位置の回帰のテスト: 期待値（`data/expected/paths.json`）の位置を oxshogi で引き、着くノードと局面を比べる。
//! 棋譜は呼び出しの期待値と同じく、題材の名前か木で書く。

use crate::codec::record_arg;
use crate::expected::{self, Layout};
use oxshogi::{BranchSelection, NodeId, NodePath, NodePathNotFoundKind, Record};
use serde_json::{json, Value};

const FILE: &str = "paths.json";

/// 1つの位置が1行になる深さ。
const LAYOUT: Layout = Layout {
    arrays: 3,
    objects: 2,
};

fn read_paths_expected() -> Value {
    expected::read(FILE)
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

/// 棋譜1つの期待値の全部を oxshogi で引き、違ったものと、引いた結果で書き直した期待値を返す。
fn check_record(entry: &Value) -> (Vec<String>, Value) {
    let (record, ids) = record_arg(&entry["record"]);
    let name = &entry["record"];
    let mut updated = entry.clone();
    let mut found = Vec::new();
    let mut differ = |what: String, expected: Value, actual: Value| {
        if expected != actual {
            found.push(format!(
                "{name} {what}: 期待値 {expected}, oxshogi {actual}"
            ));
        }
    };

    for (index, expected) in entry["nodes"].as_array().unwrap().iter().enumerate() {
        let path = path_arg(expected);
        let own_path = record.node(ids[index]).unwrap().path();
        let node_path = path_json(&own_path);
        differ(
            format!("ノード {index} の位置"),
            json!({ "ply": expected["ply"], "selections": expected["selections"] }),
            node_path.clone(),
        );
        differ(
            format!("ノード {index} の位置で引いたノード"),
            json!(index),
            record
                .find_node(&path)
                .map_or(Value::Null, |found| index_of(&ids, found.id())),
        );
        let sfen = record
            .position_at(&own_path)
            .map_or(Value::Null, |position| json!(position.sfen()));
        differ(
            format!("ノード {index} の位置の局面"),
            expected["sfen"].clone(),
            record
                .position_at(&path)
                .map_or(Value::Null, |position| json!(position.sfen())),
        );
        let mut written = node_path;
        written["sfen"] = sfen;
        updated["nodes"][index] = written;
    }

    for (at, expected) in entry["notFound"].as_array().unwrap().iter().enumerate() {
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
        let mut written = actual.clone();
        written["ply"] = expected["ply"].clone();
        written["selections"] = expected["selections"].clone();
        updated["notFound"][at] = written;
        differ(format!("着かない位置 {expected}"), wanted, actual);
        differ(
            format!("着かない位置 {expected} の局面"),
            json!(true),
            json!(record.position_at(&path).is_err() && record.line_through(&path).is_err()),
        );
    }

    for (at, expected) in entry["lines"].as_array().unwrap().iter().enumerate() {
        let index = expected["node"].as_u64().unwrap() as usize;
        let path = record.node(ids[index]).unwrap().path();
        let rows: Vec<_> = record.line_through(&path).unwrap().collect();
        let line = json!(rows
            .iter()
            .map(|row| index_of(&ids, row.node().id()))
            .collect::<Vec<_>>());
        updated["lines"][at]["line"] = line.clone();
        differ(
            format!("ノード {index} を通る手順"),
            expected["line"].clone(),
            line,
        );
        // 行の局面は、期待値のそのノードの位置の局面と比べる。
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
        // 行の表示の文字列は、ノードの表示の文字列（呼び出しの期待値の `Node.displayText` と比べる）と同じ。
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
    (found, updated)
}

fn differences(expected: &Value) -> Vec<String> {
    expected["records"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|entry| check_record(entry).0)
        .collect()
}

/// 期待値の読みが壊れて0件になったことを「違いが無い」と読ませないための下限。実測より下に置く。
const MIN_NODES: usize = 2_600;
const MIN_NOT_FOUND: usize = 140;
const MIN_LINES: usize = 140;

#[test]
fn every_path_reaches_the_expected_node_and_position() {
    let expected = read_paths_expected();
    let records = expected["records"].as_array().unwrap();
    let count = |field: &str| -> usize {
        records
            .iter()
            .map(|entry| entry[field].as_array().unwrap().len())
            .sum()
    };
    assert!(count("nodes") >= MIN_NODES, "{}", count("nodes"));
    assert!(count("notFound") >= MIN_NOT_FOUND, "{}", count("notFound"));
    assert!(count("lines") >= MIN_LINES, "{}", count("lines"));

    if expected::is_updating() {
        let mut updated = expected.clone();
        updated["records"] = records.iter().map(|entry| check_record(entry).1).collect();
        expected::write(FILE, &updated, LAYOUT);
        return;
    }
    let found = differences(&expected);
    let shown: Vec<&str> = found.iter().take(20).map(String::as_str).collect();
    assert!(
        found.is_empty(),
        "期待値と {} 件違う。先頭の {} 件:\n{}",
        found.len(),
        shown.len(),
        shown.join("\n")
    );
}

#[test]
fn a_changed_position_in_the_expected_paths_is_a_difference() {
    let mut expected = read_paths_expected();
    let sfen = &mut expected["records"][1]["nodes"][1]["sfen"];
    *sfen = json!(sfen.as_str().unwrap().replacen(" w ", " b ", 1));
    // 位置で引いた局面と、そのノードを通る手順の行の局面の両方が違いになる。
    let found = differences(&expected);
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
fn a_changed_reached_node_in_the_expected_paths_is_a_difference() {
    let mut expected = read_paths_expected();
    let reached = &mut expected["records"][1]["notFound"][0]["reached"];
    *reached = json!(reached.as_u64().unwrap() + 1);
    assert_eq!(differences(&expected).len(), 1);
}

/// 「読み直す」を、同じ題材の期待値から木を2回組むことで示す。
/// 2回目の木のノードは別の `NodeId` を持つが、同じ位置は同じ手数・同じ手・同じ局面のノードを指す。
#[test]
fn the_same_path_points_to_the_same_place_in_a_record_built_twice() {
    let expected = read_paths_expected();
    let mut compared = 0;
    for entry in expected["records"].as_array().unwrap() {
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
