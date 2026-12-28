//! `data/tests/` の棋譜を読み、読んだ棋譜と、それを書いた JKF を、`data/expected/subjects/` と比べる。
//!
//! 期待値を更新する方法は `tests/support/expected.rs` を参照。

// 棋譜と期待値をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

#[allow(dead_code)]
#[path = "calls/codec.rs"]
// 期待値から棋譜を作る処理を、`calls` のテストと共有する。
mod codec;
#[path = "support/expected.rs"]
mod expected;
#[path = "support/subject_text.rs"]
mod subject_text;

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use expected::Layout;
use oxshogi::{
    export_jkf, import_csa, import_jkf_string, import_ki2, import_kif, MoveOrSpecialMove, Node,
    Record,
};
use serde_json::{json, Value};

const EXTENSIONS: [&str; 6] = ["kif", "kifu", "ki2", "ki2u", "csa", "json"];

/// 1つの手を1行にする。
const LAYOUT: Layout = Layout {
    arrays: 2,
    objects: 1,
};

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

/// `root` にあるファイルの相対パスを、`/` 区切りで返す。
fn relative_paths(root: &Path, keep: &dyn Fn(&Path) -> bool) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if keep(&path) {
                let relative = path.strip_prefix(root).unwrap();
                let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
                found.insert(parts.join("/"));
            }
        }
    }
    found
}

fn extension(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, extension)| extension)
}

fn inputs() -> BTreeSet<String> {
    relative_paths(&data_dir().join("tests"), &|path| {
        EXTENSIONS.contains(&extension(&path.to_string_lossy()))
    })
}

/// 棋譜を文字列にする。読み込みだけを検査するため、`detect` の判定は使わない。
fn input_text(input: &str) -> String {
    subject_text::decode_subject(&fs::read(data_dir().join("tests").join(input)).unwrap()).0
}

fn read_with_new_reader(input: &str) -> Result<Record, String> {
    let text = input_text(input);
    match extension(input) {
        "kif" | "kifu" => import_kif(&text)
            .map(|imported| imported.record)
            .map_err(|error| error.to_string()),
        "ki2" | "ki2u" => import_ki2(&text)
            .map(|imported| imported.record)
            .map_err(|error| error.to_string()),
        "csa" => import_csa(&text)
            .map(|imported| imported.record)
            .map_err(|error| error.to_string()),
        _ => import_jkf_string(&text).map_err(|error| error.to_string()),
    }
}

fn expected_file(input: &str) -> String {
    format!("subjects/{input}.json")
}

fn read_expected(input: &str) -> Value {
    expected::read(&expected_file(input))
}

/// ノードの手数、分岐の番号、局面、手。
fn node_place_json(node: &Node) -> Value {
    let mut route = Vec::new();
    let mut current = Some(*node);
    while let Some(at) = current.filter(|at| at.ply() > 0) {
        route.push(at.branch_index());
        current = at.prev();
    }
    route.reverse();
    let mut written = json!({ "ply": node.ply(), "route": route, "sfen": node.sfen() });
    match node.recorded_move() {
        MoveOrSpecialMove::Move(played) => written["usi"] = json!(played.usi()),
        special @ MoveOrSpecialMove::Special(_) => {
            written["special"] = codec::move_or_special_move_json(special)["type"].clone();
        }
    }
    written
}

fn expected_json(input: &str, record: &Record) -> Value {
    let tree = codec::record_json(record)["tree"].take();
    let nodes: Vec<Value> = record
        .iter()
        .zip(tree["nodes"].as_array().unwrap())
        .map(|(node, fields)| {
            let mut written = node_place_json(&node);
            for (key, value) in fields.as_object().unwrap() {
                written[key] = value.clone();
            }
            written
        })
        .collect();
    json!({
        "input": input,
        "jkf": serde_json::to_value(export_jkf(record)).unwrap(),
        "initialPosition": tree["initialPosition"],
        "metadata": tree["metadata"],
        "nodes": nodes,
    })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum DifferenceKind {
    OnlyExpected,
    OnlyActual,
    Value,
}

impl fmt::Display for DifferenceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OnlyExpected => "期待値だけにある",
            Self::OnlyActual => "oxshogi の結果だけにある",
            Self::Value => "値が違う",
        })
    }
}

/// 異なる箇所のパスと種類。配列の番号は `[]` に置き換え、同じ箇所をまとめる。
type DifferenceKey = (String, DifferenceKind);

/// オブジェクトのキーの順は比べない。順序は `calls` のテストで検査する。
fn json_differences(expected: &Value, actual: &Value, path: &str, found: &mut Vec<DifferenceKey>) {
    match (expected, actual) {
        (Value::Object(left), Value::Object(right)) => {
            let keys: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
            for key in keys {
                let child = format!("{path}.{key}");
                match (left.get(key), right.get(key)) {
                    (Some(l), Some(r)) => json_differences(l, r, &child, found),
                    (Some(_), None) => found.push((child, DifferenceKind::OnlyExpected)),
                    (None, Some(_)) => found.push((child, DifferenceKind::OnlyActual)),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(left), Value::Array(right)) => {
            let child = format!("{path}[]");
            for index in 0..left.len().max(right.len()) {
                match (left.get(index), right.get(index)) {
                    (Some(l), Some(r)) => json_differences(l, r, &child, found),
                    (Some(_), None) => found.push((child.clone(), DifferenceKind::OnlyExpected)),
                    (None, Some(_)) => found.push((child.clone(), DifferenceKind::OnlyActual)),
                    (None, None) => {}
                }
            }
        }
        (left, right) if left == right => {}
        _ => found.push((path.to_owned(), DifferenceKind::Value)),
    }
}

fn differences_between(expected: &Value, actual: &Value) -> Vec<DifferenceKey> {
    let mut found = Vec::new();
    json_differences(expected, actual, "", &mut found);
    found
}

/// 期待値と異なる箇所があれば、その一覧の文字列を返す。
fn difference_report(input: &str, what: &str, expected: &Value, actual: &Value) -> Option<String> {
    if expected == actual {
        return None;
    }
    let places: BTreeSet<String> = differences_between(expected, actual)
        .into_iter()
        .map(|(path, kind)| format!("  {kind} {path}"))
        .collect();
    Some(format!(
        "{input}: {what}が期待値と違う\n{}",
        places.into_iter().collect::<Vec<_>>().join("\n")
    ))
}

fn assert_no_differences(problems: Vec<String>) {
    assert!(
        problems.is_empty(),
        "期待値と違う（{} 件）。振る舞いを変えると決めたなら、`OXSHOGI_UPDATE_EXPECTED=1` で期待値を書き直す\n{}",
        problems.len(),
        problems.join("\n")
    );
}

#[test]
fn every_subject_has_an_expected_result_and_no_expected_result_is_left_over() {
    let inputs = inputs();
    let wanted: BTreeSet<String> = inputs.iter().map(|input| format!("{input}.json")).collect();
    let written = relative_paths(&expected::path("subjects"), &|path| {
        extension(&path.to_string_lossy()) == "json"
    });
    assert_eq!(
        written, wanted,
        "data/expected/subjects/ が data/tests/ と食い違う"
    );
    for input in inputs {
        assert_eq!(read_expected(&input)["input"], input.as_str());
    }
}

#[test]
fn every_subject_is_read_to_the_expected_tree_and_written_to_the_expected_jkf() {
    let mut problems = Vec::new();
    for input in inputs() {
        let record = read_with_new_reader(&input)
            .unwrap_or_else(|error| panic!("{input}: 読めない: {error}"));
        let actual = expected_json(&input, &record);
        if expected::is_updating() {
            expected::write(&expected_file(&input), &actual, LAYOUT);
            continue;
        }
        problems.extend(difference_report(
            &input,
            "読んで書いた結果",
            &read_expected(&input),
            &actual,
        ));
    }
    assert_no_differences(problems);
}

#[test]
fn the_jkf_written_from_every_expected_tree_is_the_expected_jkf() {
    let mut problems = Vec::new();
    for input in inputs() {
        let (record, _) = codec::record_arg(&json!({ "record": input }));
        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        problems.extend(difference_report(
            &input,
            "期待値の木から書いた JKF ",
            &read_expected(&input)["jkf"],
            &written,
        ));
    }
    assert_no_differences(problems);
}

#[test]
fn every_expected_jkf_is_written_again_unchanged_after_reading() {
    let mut problems = Vec::new();
    for input in inputs() {
        let jkf = read_expected(&input)["jkf"].take();
        let record = import_jkf_string(&jkf.to_string()).unwrap();
        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        problems.extend(difference_report(
            &input,
            "読み直して書いた JKF ",
            &jkf,
            &written,
        ));
    }
    assert_no_differences(problems);
}

/// JKF に書かれない情報を、棋譜から除く。
fn as_carried_by_jkf(tree: &mut Value) {
    let nodes = tree["tree"]["nodes"].as_array_mut().unwrap();
    for (index, node) in nodes.iter_mut().enumerate() {
        let node = node.as_object_mut().unwrap();
        node.remove("bookmark");
        node.remove("customData");
        if let Some(comment) = node.remove("comment") {
            let trimmed = comment.as_str().unwrap().trim_end_matches(|c: char| {
                c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
            });
            if !trimmed.is_empty() {
                node.insert("comment".to_owned(), json!(trimmed));
            }
        }
        if let Some(elapsed_ms) = node.remove("elapsedMs") {
            let seconds = (elapsed_ms.as_f64().unwrap() / 1000.0).floor();
            if index != 0 && seconds != 0.0 {
                node.insert("elapsedMs".to_owned(), codec::number_json(seconds * 1000.0));
            }
        }
    }
}

#[test]
fn every_subject_tree_is_read_back_from_the_jkf_it_is_written_to() {
    for input in inputs() {
        let (record, _) = codec::record_arg(&json!({ "record": input }));
        let read_back = import_jkf_string(&serde_json::to_string(&export_jkf(&record)).unwrap())
            .unwrap_or_else(|error| panic!("{input}: 読めない: {error}"));
        let mut expected = codec::record_json(&record);
        as_carried_by_jkf(&mut expected);
        assert_eq!(codec::record_json(&read_back), expected, "{input}");
    }
}

#[test]
fn the_layout_writes_values_deeper_than_its_depth_on_one_line() {
    let layout = Layout {
        arrays: 1,
        objects: 0,
    };
    assert_eq!(
        expected::text(&json!({ "b": [{ "y": 1, "x": [2] }], "a": [] }), layout),
        "{\n  \"a\": [],\n  \"b\": [\n    {\"x\":[2],\"y\":1}\n  ]\n}\n"
    );
}

#[test]
fn key_order_is_not_a_difference() {
    let expected = serde_json::json!({ "header": { "先手": "a", "後手": "b" } });
    let actual: Value =
        serde_json::from_str(r#"{ "header": { "後手": "b", "先手": "a" } }"#).unwrap();
    assert_eq!(differences_between(&expected, &actual), vec![]);
}

#[test]
fn differences_at_every_index_of_an_array_fall_into_one_kind() {
    let expected = serde_json::json!({ "moves": [{ "move": { "same": true } }, { "move": { "same": true } }] });
    let actual = serde_json::json!({ "moves": [{ "move": {} }, { "move": {} }, {}] });
    assert_eq!(
        differences_between(&expected, &actual),
        vec![
            (
                ".moves[].move.same".to_owned(),
                DifferenceKind::OnlyExpected
            ),
            (
                ".moves[].move.same".to_owned(),
                DifferenceKind::OnlyExpected
            ),
            (".moves[]".to_owned(), DifferenceKind::OnlyActual),
        ]
    );
}

#[test]
fn a_value_of_another_type_is_a_value_difference() {
    assert_eq!(
        differences_between(
            &serde_json::json!({ "color": 0 }),
            &serde_json::json!({ "color": "0" }),
        ),
        vec![(".color".to_owned(), DifferenceKind::Value)]
    );
}
