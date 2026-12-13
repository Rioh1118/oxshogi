//! 棋譜の差分テスト: `data/tests/` の棋譜を tsshogi で読んだ結果（`data/tsshogi/`）と、Rust の結果の JKF を比べる。
//! 正解は `bash scripts/write-tsshogi-golden.sh` が作り、このテストは Node なしで読む。
//!
//! 比べ方は3つ。違いは、配列の添字を `[]` にまとめた JKF の場所と、種類で数える。
//! - 木から書く: 全部の題材で、正解のノードの行から組んだ木を `export_jkf` で書き、正解の JKF と比べる
//! - 読んで書く: 新しい読み手のある形式（いまは JKF・KIF・KI2）の題材を読み、`export_jkf` で書いて比べる。読んだ木も正解の木と比べる
//! - 取り込んだ読み手: 新しい読み手の無い形式（CSA）は、legacy で読んだ JKF との違いを数えて出し、落とさない
//!
//! 木から書く・読んで書くの2つは、`ALLOWED_DIFFERENCES` に無い違いが1つでもあれば落ちる。並べた組の違いが出なくても落ちる。
//! 取り込んだ読み手の件数は `cargo test -p oxshogi --test tsshogi_diff -- --nocapture` で見る。

// 題材と正解をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

// 正解の木を組む関数（`record_arg`）を、関数ごとの差分テストと共有する。使わない関数もある。
#[allow(dead_code)]
#[path = "tsshogi_calls/codec.rs"]
mod codec;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use oxshogi::legacy::parser;
use oxshogi::{export_jkf, import_jkf_string, import_ki2, import_kif, Record};
use serde_json::{json, Value};

const EXTENSIONS: [&str; 6] = ["kif", "kifu", "ki2", "ki2u", "csa", "json"];

/// 新しい読み手で読む形式の拡張子。#9 で CSA の読み手を置いたら、ここに足して legacy の比べ方から外す。
const READ_WITH_NEW_READER: [&str; 5] = ["json", "kif", "kifu", "ki2", "ki2u"];

/// tsshogi と違うと決めた違い。件の番号（`docs/tsshogi-differences.md`）・題材・JKF の場所・違いの種類の組。
/// 木から書く比べ方・題材を読んで書く比べ方・tsshogi の JKF を読んで書き直す比べ方の3つで許す。
///
/// DIFF-013: 直前の手と同じ升へ動く手に、Rust は必ず `same` を書く。tsshogi は升のオブジェクトが同じときだけ書くので、
/// CSA と JKF から読んだ木と、KIF に `同` と書かれていない取り返しで書かない。
const ALLOWED_DIFFERENCES: &[Allowed] = &[
    (
        "DIFF-013",
        "csa/WCSC32_F7_NBS_DLS.csa",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "csa/WCSC32_F7_NBS_DLS.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "csa/floodgate.csa",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "csa/floodgate.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "ki2/4.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "ki2/simple.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/Shogidokoro.json",
        ".moves[].forks[][].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/Shogidokoro.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/everyday_20211107.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/everyday_20220604.json",
        ".moves[].forks[][].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/everyday_20220604.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/forks.json",
        ".moves[].forks[][].forks[][].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/forks.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/oui202106290101.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/piyo-shogi_KY.json",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/piyo-shogi_KY.kif",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
    (
        "DIFF-013",
        "kif/piyo-shogi_KY.kifu",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    ),
];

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

fn is_read_with_new_reader(input: &str) -> bool {
    READ_WITH_NEW_READER.contains(&extension(input))
}

/// 正解を書き出すスクリプトと同じ規則で文字列にする。UTF-8 として読めなければ Shift_JIS。
/// 比べるのを読み手だけにするため、legacy の `parse_*_bytes` の文字コードの判定は使わない。
fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => encoding_rs::SHIFT_JIS.decode(bytes).0.into_owned(),
    }
}

fn input_text(input: &str) -> String {
    decode(&fs::read(data_dir().join("tests").join(input)).unwrap())
}

/// 新しい読み手で読んだ木。読めなければ理由の文。
fn read_with_new_reader(input: &str) -> Result<Record, String> {
    let text = input_text(input);
    match extension(input) {
        "kif" | "kifu" => import_kif(&text)
            .map(|imported| imported.record)
            .map_err(|error| error.to_string()),
        "ki2" | "ki2u" => import_ki2(&text)
            .map(|imported| imported.record)
            .map_err(|error| error.to_string()),
        _ => import_jkf_string(&text).map_err(|error| error.to_string()),
    }
}

fn read_with_legacy(input: &str) -> Result<Value, String> {
    let text = input_text(input);
    let read = match extension(input) {
        "kif" | "kifu" => parser::parse_kif_str(&text),
        "ki2" | "ki2u" => parser::parse_ki2_str(&text),
        _ => parser::parse_csa_str(&text),
    };
    read.map(|jkf| serde_json::to_value(jkf).unwrap())
        .map_err(|error| error.to_string())
}

fn golden(input: &str) -> Value {
    let path = data_dir().join("tsshogi").join(format!("{input}.json"));
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// tsshogi で読んだ結果。`error` があれば読めなかった。
fn read_with_tsshogi(input: &str) -> Result<Value, String> {
    let mut golden = golden(input);
    match golden.get("error") {
        Some(error) => Err(error.to_string()),
        None => Ok(golden["jkf"].take()),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum DifferenceKind {
    OnlyTsshogi,
    OnlyRust,
    Value,
}

impl fmt::Display for DifferenceKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::OnlyTsshogi => "tsshogi だけにある",
            Self::OnlyRust => "Rust だけにある",
            Self::Value => "値が違う",
        })
    }
}

/// 違いの種類。配列の添字は `[]` にまとめ、同じ所の違いを1種類に数える。
type DifferenceKey = (String, DifferenceKind);

/// 許す違い。件の番号・題材・JKF の場所・違いの種類。
type Allowed = (&'static str, &'static str, &'static str, DifferenceKind);

/// JKF を値で比べる。オブジェクトのキーの順は見ない。legacy の見出しは `HashMap` で、書き出すたびに
/// 順が変わるため。キーの順は、関数ごとの差分テストが `export_jkf_string` の文字列で比べる。
fn json_differences(tsshogi: &Value, rust: &Value, path: &str, found: &mut Vec<DifferenceKey>) {
    match (tsshogi, rust) {
        (Value::Object(left), Value::Object(right)) => {
            let keys: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
            for key in keys {
                let child = format!("{path}.{key}");
                match (left.get(key), right.get(key)) {
                    (Some(l), Some(r)) => json_differences(l, r, &child, found),
                    (Some(_), None) => found.push((child, DifferenceKind::OnlyTsshogi)),
                    (None, Some(_)) => found.push((child, DifferenceKind::OnlyRust)),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(left), Value::Array(right)) => {
            let child = format!("{path}[]");
            for index in 0..left.len().max(right.len()) {
                match (left.get(index), right.get(index)) {
                    (Some(l), Some(r)) => json_differences(l, r, &child, found),
                    (Some(_), None) => found.push((child.clone(), DifferenceKind::OnlyTsshogi)),
                    (None, Some(_)) => found.push((child.clone(), DifferenceKind::OnlyRust)),
                    (None, None) => {}
                }
            }
        }
        (left, right) if left == right => {}
        _ => found.push((path.to_owned(), DifferenceKind::Value)),
    }
}

/// 題材 `input` の違い `found` を、許す組 `allowed` と突き合わせる。組に無い違いと、違いの出なかった組を返す。
fn unexplained(input: &str, found: &[DifferenceKey], allowed: &[Allowed]) -> Vec<String> {
    let for_input: Vec<_> = allowed
        .iter()
        .filter(|(_, subject, _, _)| *subject == input)
        .collect();
    let mut problems = Vec::new();
    for (path, kind) in found.iter().collect::<BTreeSet<_>>() {
        let is_allowed = for_input
            .iter()
            .any(|(_, _, allowed_path, allowed_kind)| allowed_path == path && allowed_kind == kind);
        if !is_allowed {
            problems.push(format!("{input}: 一覧に無い違い {kind} {path}"));
        }
    }
    for (id, _, allowed_path, allowed_kind) in for_input {
        if !found.contains(&(allowed_path.to_string(), *allowed_kind)) {
            problems.push(format!(
                "{input}: {id} で許した {allowed_kind} {allowed_path} に違いが出ない"
            ));
        }
    }
    problems
}

fn differences_between(tsshogi: &Value, rust: &Value) -> Vec<DifferenceKey> {
    let mut found = Vec::new();
    json_differences(tsshogi, rust, "", &mut found);
    found
}

fn assert_no_unexplained_differences(problems: Vec<String>) {
    assert!(
        problems.is_empty(),
        "tsshogi と違う（{} 件）。違えると決めたなら docs/tsshogi-differences.md に件を足し、ALLOWED_DIFFERENCES に組を足す\n{}",
        problems.len(),
        problems.join("\n")
    );
}

#[test]
fn every_input_has_a_tsshogi_result_and_no_result_is_left_over() {
    let expected: BTreeSet<String> = inputs()
        .iter()
        .map(|input| format!("{input}.json"))
        .collect();
    let written = relative_paths(&data_dir().join("tsshogi"), &|path| {
        extension(&path.to_string_lossy()) == "json"
    });
    assert_eq!(
        written, expected,
        "data/tsshogi/ が data/tests/ と食い違う。`bash scripts/write-tsshogi-golden.sh` で作り直す"
    );
}

#[test]
fn every_tsshogi_result_was_written_by_the_pinned_version() {
    for input in inputs() {
        let golden = golden(&input);
        assert_eq!(golden["tsshogi"], "2.3.4", "{input}");
        assert_eq!(golden["input"], input.as_str());
        assert!(
            golden.get("error").is_none(),
            "{input}: tsshogi が読めない題材"
        );
    }
}

#[test]
fn the_jkf_written_from_every_subject_tree_matches_tsshogi() {
    let mut problems = Vec::new();
    for input in inputs() {
        let (record, _) = codec::record_arg(&json!({ "record": input }));
        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        let found = differences_between(&read_with_tsshogi(&input).unwrap(), &written);
        problems.extend(unexplained(&input, &found, ALLOWED_DIFFERENCES));
    }
    assert_no_unexplained_differences(problems);
}

#[test]
fn every_subject_read_with_a_new_reader_and_written_matches_tsshogi() {
    let mut problems = Vec::new();
    for input in inputs()
        .iter()
        .filter(|input| is_read_with_new_reader(input))
    {
        let record = read_with_new_reader(input)
            .unwrap_or_else(|error| panic!("{input}: 読めない: {error}"));
        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        let found = differences_between(&read_with_tsshogi(input).unwrap(), &written);
        problems.extend(unexplained(input, &found, ALLOWED_DIFFERENCES));
    }
    assert_no_unexplained_differences(problems);
}

/// 読んだ木を、正解の木（開始局面・見出し・ノードの入力の欄）と比べる。JKF に書かない欄（秒より細かい消費時間、
/// 名前だけの特殊な指し手の後ろ）も、ここで見る。
#[test]
fn every_subject_read_with_a_new_reader_is_the_same_tree_as_tsshogi() {
    for input in inputs()
        .iter()
        .filter(|input| is_read_with_new_reader(input))
    {
        let record = read_with_new_reader(input)
            .unwrap_or_else(|error| panic!("{input}: 読めない: {error}"));
        let golden = golden(input);
        let expected = json!({
            "initialPosition": golden["initialPosition"],
            "metadata": golden["metadata"],
            "nodes": golden["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|node| {
                    let fields = ["prev", "move", "comment", "bookmark", "elapsedMs", "customData"];
                    let kept: serde_json::Map<String, Value> = fields
                        .iter()
                        .filter_map(|field| Some((field.to_string(), node.get(*field)?.clone())))
                        .collect();
                    Value::Object(kept)
                })
                .collect::<Vec<_>>(),
        });
        assert_eq!(codec::record_json(&record)["tree"], expected, "{input}");
    }
}

/// 往復: tsshogi が書いた JKF（全部の題材の正解）を読んで書き直すと、同じ JKF になる。
/// 違うのは、書き直した側が取り返しに `same` を付けること（DIFF-013）だけ。
#[test]
fn every_jkf_written_by_tsshogi_is_written_again_unchanged_after_reading() {
    let mut problems = Vec::new();
    for input in inputs() {
        let tsshogi = read_with_tsshogi(&input).unwrap();
        let record = import_jkf_string(&tsshogi.to_string()).unwrap();
        let written = serde_json::to_value(export_jkf(&record)).unwrap();
        let found = differences_between(&tsshogi, &written);
        problems.extend(unexplained(&input, &found, ALLOWED_DIFFERENCES));
    }
    assert_no_unexplained_differences(problems);
}

/// 木のうち JKF に書かない欄を、JKF を読み直したときの値にする。tsshogi も同じく落とすもの。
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Outcome {
    Same,
    Different,
    OnlyRustFailed,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Same => "JKF が同じ",
            Self::Different => "JKF が違う",
            Self::OnlyRustFailed => "Rust だけ読めない",
        })
    }
}

#[derive(Default)]
struct Report {
    outcomes: BTreeMap<Outcome, Vec<String>>,
    /// 違いの種類ごとの、件数と、その違いが出た入力の数。
    differences: BTreeMap<DifferenceKey, (usize, BTreeSet<String>)>,
}

impl Report {
    fn add(&mut self, input: &str) {
        let outcome = match read_with_legacy(input) {
            Ok(rust) => {
                let found = differences_between(&read_with_tsshogi(input).unwrap(), &rust);
                for key in &found {
                    let (count, inputs) = self.differences.entry(key.clone()).or_default();
                    *count += 1;
                    inputs.insert(input.to_owned());
                }
                if found.is_empty() {
                    Outcome::Same
                } else {
                    Outcome::Different
                }
            }
            Err(_) => Outcome::OnlyRustFailed,
        };
        self.outcomes
            .entry(outcome)
            .or_default()
            .push(input.to_owned());
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let total: usize = self.outcomes.values().map(Vec::len).sum();
        writeln!(
            f,
            "tsshogi と取り込んだ読み手（legacy）の JKF の違い: 入力 {total} 件"
        )?;
        for (outcome, inputs) in &self.outcomes {
            writeln!(f, "  {outcome}: {} 件", inputs.len())?;
            if *outcome == Outcome::OnlyRustFailed {
                for input in inputs {
                    writeln!(f, "    {input}")?;
                }
            }
        }
        writeln!(f, "違いの種類: {} 種類", self.differences.len())?;
        writeln!(f, "  件数\t入力\t種類\t場所")?;
        for ((path, kind), (count, inputs)) in &self.differences {
            writeln!(f, "  {count}\t{}\t{kind}\t{path}", inputs.len())?;
        }
        Ok(())
    }
}

#[test]
fn differences_of_the_legacy_readers_are_counted_by_kind_without_failing() {
    let mut report = Report::default();
    for input in inputs()
        .iter()
        .filter(|input| !is_read_with_new_reader(input))
    {
        report.add(input);
    }
    println!("{report}");
}

#[test]
fn every_allowed_difference_names_a_subject() {
    let inputs = inputs();
    for (id, input, path, _) in ALLOWED_DIFFERENCES {
        assert!(inputs.contains(*input), "{id} {input} {path}: 題材に無い");
    }
}

#[test]
fn a_difference_that_is_not_allowed_is_reported() {
    let found = vec![(".moves[].move.same".to_owned(), DifferenceKind::OnlyRust)];
    assert_eq!(
        unexplained("kif/a.kif", &found, &[]),
        vec!["kif/a.kif: 一覧に無い違い Rust だけにある .moves[].move.same"]
    );
}

#[test]
fn an_allowed_difference_that_does_not_occur_is_reported() {
    let allowed = [(
        "DIFF-013",
        "kif/a.kif",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    )];
    assert_eq!(
        unexplained("kif/a.kif", &[], &allowed),
        vec!["kif/a.kif: DIFF-013 で許した Rust だけにある .moves[].move.same に違いが出ない"]
    );
}

#[test]
fn an_allowed_difference_is_not_reported_and_is_scoped_to_its_subject() {
    let found = vec![(".moves[].move.same".to_owned(), DifferenceKind::OnlyRust)];
    let allowed = [(
        "DIFF-013",
        "kif/a.kif",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    )];
    assert!(unexplained("kif/a.kif", &found, &allowed).is_empty());
    assert_eq!(unexplained("kif/b.kif", &found, &allowed).len(), 1);
}

#[test]
fn an_allowed_place_with_a_difference_of_another_kind_is_reported() {
    let found = vec![(".moves[].move.same".to_owned(), DifferenceKind::OnlyTsshogi)];
    let allowed = [(
        "DIFF-013",
        "kif/a.kif",
        ".moves[].move.same",
        DifferenceKind::OnlyRust,
    )];
    assert_eq!(unexplained("kif/a.kif", &found, &allowed).len(), 2);
}

#[test]
fn key_order_is_not_a_difference() {
    let tsshogi = serde_json::json!({ "header": { "先手": "a", "後手": "b" } });
    let rust: Value =
        serde_json::from_str(r#"{ "header": { "後手": "b", "先手": "a" } }"#).unwrap();
    assert_eq!(differences_between(&tsshogi, &rust), vec![]);
}

#[test]
fn differences_at_every_index_of_an_array_fall_into_one_kind() {
    let tsshogi = serde_json::json!({ "moves": [{ "move": { "same": true } }, { "move": { "same": true } }] });
    let rust = serde_json::json!({ "moves": [{ "move": {} }, { "move": {} }, {}] });
    assert_eq!(
        differences_between(&tsshogi, &rust),
        vec![
            (".moves[].move.same".to_owned(), DifferenceKind::OnlyTsshogi),
            (".moves[].move.same".to_owned(), DifferenceKind::OnlyTsshogi),
            (".moves[]".to_owned(), DifferenceKind::OnlyRust),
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
