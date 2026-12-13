//! 題材の回帰のテスト: `data/tests/` の棋譜を形式の読み手（JKF・KIF・KI2・CSA）で読み、読んだ木と、`export_jkf` で書いた
//! JKF を、題材ごとの期待値（`data/expected/subjects/<題材>.json`）と比べる。期待値の木から書いた JKF と、期待値の JKF を
//! 読み直して書いた JKF も、期待値の JKF と同じかを見る。
//!
//! 期待値を書き直すときは `OXSHOGI_UPDATE_EXPECTED=1` を付けて流す（`tests/support/expected.rs`）。

// 題材と期待値をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

// 期待値の木を組む関数（`record_arg`）を、呼び出しの回帰のテストと共有する。使わない関数もある。
#[allow(dead_code)]
#[path = "calls/codec.rs"]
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

/// 1つの手（JKF の `moves` の要素と `nodes` の要素）が1行になる深さ。
const LAYOUT: Layout = Layout {
    arrays: 2,
    objects: 1,
};

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

/// `root` の下の題材を、`root` からの相対パス（区切りは `/`）で返す。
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

/// 期待値を書いたときと同じ規則で文字列にする。UTF-8 として読めなければ Shift_JIS。
/// 比べるのを読み手だけにするため、`detect` の文字コードの判定は使わない。
fn input_text(input: &str) -> String {
    subject_text::decode_subject(&fs::read(data_dir().join("tests").join(input)).unwrap()).0
}

/// 形式の読み手で読んだ木。読めなければ理由の文。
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

/// ノード `node` の、手数・分岐の番号の並び・局面と、指し手の USI か特殊な指し手の種類。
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

/// 題材 `input` を読んだ木 `record` の期待値のファイルの中身。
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

/// 違いの種類。配列の添字は `[]` にまとめ、同じ所の違いを1種類に数える。
type DifferenceKey = (String, DifferenceKind);

/// JKF を値で比べる。オブジェクトのキーの順は見ない。キーの順は、呼び出しの回帰のテストが `export_jkf_string` の
/// 文字列で比べる。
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

/// 題材 `input` の期待値 `expected` と結果 `actual` が違えば、違う所を並べた文を返す。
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

/// 読んだ木（開始局面・見出し・ノード）と書いた JKF を、期待値と比べる。JKF に書かない欄（秒より細かい消費時間、
/// 名前だけの特殊な指し手の後ろ）も、木で見る。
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

/// 往復: 期待値の JKF を読んで書き直すと、同じ JKF になる。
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

/// 木のうち JKF に書かない欄を、JKF を読み直したときの値にする。
/// コメントの末尾の空白と改行、しおり、利用者のデータ、秒より細かい消費時間、開始局面のノードの消費時間。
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

/// 往復: 全部の題材の木を JKF に書いて読み直すと、JKF に書かない欄（`as_carried_by_jkf`）のほかは同じ木になる。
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
