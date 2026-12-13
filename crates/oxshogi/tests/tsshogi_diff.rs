//! 差分テスト: `data/tests/` の棋譜を tsshogi で読んだ結果（`data/tsshogi/`）と、Rust で読んだ JKF を比べる。
//! 正解は `bash scripts/write-tsshogi-golden.sh` が作り、このテストは Node なしで読む。
//! いまの Rust の読み手は legacy なので、違いは落とさずに種類ごとの件数を出す。読み手（#7〜#9）に替える段で、
//! `docs/tsshogi-differences.md` の件だけを許して落とす形にする（`docs/decisions.md` の「違いの一覧を置いたこと」）。
//! 件数は `cargo test -p oxshogi --test tsshogi_diff -- --nocapture` で見る。

// 題材と正解をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use oxshogi::legacy::parser;
use serde_json::Value;

const EXTENSIONS: [&str; 6] = ["kif", "kifu", "ki2", "ki2u", "csa", "json"];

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

/// 正解を書き出すスクリプトと同じ規則で文字列にする。UTF-8 として読めなければ Shift_JIS。
/// 比べるのを読み手だけにするため、legacy の `parse_*_bytes` の文字コードの判定は使わない。
fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => encoding_rs::SHIFT_JIS.decode(bytes).0.into_owned(),
    }
}

fn read_with_rust(input: &str) -> Result<Value, String> {
    let text = decode(&fs::read(data_dir().join("tests").join(input)).unwrap());
    let read = match extension(input) {
        "kif" | "kifu" => parser::parse_kif_str(&text),
        "ki2" | "ki2u" => parser::parse_ki2_str(&text),
        "csa" => parser::parse_csa_str(&text),
        _ => parser::parse_jkf_str(&text),
    };
    read.map(|jkf| serde_json::to_value(jkf).unwrap())
        .map_err(|error| error.to_string())
}

/// tsshogi で読んだ結果。`error` があれば読めなかった。
fn read_with_tsshogi(input: &str) -> Result<Value, String> {
    let path = data_dir().join("tsshogi").join(format!("{input}.json"));
    let mut golden: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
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

/// JKF を値で比べる。オブジェクトのキーの順は見ない。legacy の見出しは `HashMap` で、書き出すたびに
/// 順が変わるため。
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Outcome {
    Same,
    Different,
    OnlyTsshogiFailed,
    OnlyRustFailed,
    BothFailed,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Same => "JKF が同じ",
            Self::Different => "JKF が違う",
            Self::OnlyTsshogiFailed => "tsshogi だけ読めない",
            Self::OnlyRustFailed => "Rust だけ読めない",
            Self::BothFailed => "両方読めない",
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
        let outcome = match (read_with_tsshogi(input), read_with_rust(input)) {
            (Ok(tsshogi), Ok(rust)) => {
                let mut found = Vec::new();
                json_differences(&tsshogi, &rust, "", &mut found);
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
            (Err(_), Ok(_)) => Outcome::OnlyTsshogiFailed,
            (Ok(_), Err(_)) => Outcome::OnlyRustFailed,
            (Err(_), Err(_)) => Outcome::BothFailed,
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
        writeln!(f, "tsshogi と Rust（legacy）の JKF の違い: 入力 {total} 件")?;
        for (outcome, inputs) in &self.outcomes {
            writeln!(f, "  {outcome}: {} 件", inputs.len())?;
            if *outcome != Outcome::Same && *outcome != Outcome::Different {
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
        let path = data_dir().join("tsshogi").join(format!("{input}.json"));
        let golden: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(golden["tsshogi"], "2.3.4", "{input}");
        assert_eq!(golden["input"], input.as_str());
    }
}

#[test]
fn differences_from_tsshogi_are_counted_by_kind_without_failing() {
    let mut report = Report::default();
    for input in inputs() {
        report.add(&input);
    }
    println!("{report}");
}

#[test]
fn key_order_is_not_a_difference() {
    let tsshogi = serde_json::json!({ "header": { "先手": "a", "後手": "b" } });
    let rust: Value =
        serde_json::from_str(r#"{ "header": { "後手": "b", "先手": "a" } }"#).unwrap();
    let mut found = Vec::new();
    json_differences(&tsshogi, &rust, "", &mut found);
    assert_eq!(found, vec![]);
}

#[test]
fn differences_at_every_index_of_an_array_fall_into_one_kind() {
    let tsshogi = serde_json::json!({ "moves": [{ "move": { "same": true } }, { "move": { "same": true } }] });
    let rust = serde_json::json!({ "moves": [{ "move": {} }, { "move": {} }, {}] });
    let mut found = Vec::new();
    json_differences(&tsshogi, &rust, "", &mut found);
    assert_eq!(
        found,
        vec![
            (".moves[].move.same".to_owned(), DifferenceKind::OnlyTsshogi),
            (".moves[].move.same".to_owned(), DifferenceKind::OnlyTsshogi),
            (".moves[]".to_owned(), DifferenceKind::OnlyRust),
        ]
    );
}

#[test]
fn a_value_of_another_type_is_a_value_difference() {
    let mut found = Vec::new();
    json_differences(
        &serde_json::json!({ "color": 0 }),
        &serde_json::json!({ "color": "0" }),
        "",
        &mut found,
    );
    assert_eq!(found, vec![(".color".to_owned(), DifferenceKind::Value)]);
}
