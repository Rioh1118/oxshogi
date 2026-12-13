//! tsshogi と違える所の一覧（`docs/tsshogi-differences.md`）が、対応表と食い違わず、全部の件のテストが件の番号を指していること、
//! コードとスクリプトが指す番号が全部一覧にあることを見る。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use repo_check::differences::{
    ids_in, list_problems, malformed_headings, read_differences, test_problem, TestPlace,
};
use repo_check::parity::parity_rows;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// 一覧の読みが壊れて0件になったことを「食い違いが無い」と読ませないための下限。実測より下に置く。
const MIN_DIFFERENCES: usize = 12;

/// 件の番号を探す場所。テストのほかに、正解の入力から外した理由（`tools/tsshogi/calls/`）と、
/// 差分テストの値の読み替え（`tests/tsshogi_calls/codec.rs`）も番号を指す。
const SEARCHED: [&str; 2] = ["crates", "tools/tsshogi"];

/// 探さない場所。`data/` は棋譜と正解で、`node_modules` は外のコード。
const SKIPPED_DIRS: [&str; 3] = ["data", "node_modules", "target"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// `dir` の下の `.rs` と `.mjs` を、根からの相対パス（区切りは `/`）と中身の組で返す。
fn sources(dir: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut pending = vec![root().join(dir)];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if !SKIPPED_DIRS.contains(&name.as_str()) {
                    pending.push(path);
                }
            } else if name.ends_with(".rs") || name.ends_with(".mjs") {
                let relative = path.strip_prefix(root()).unwrap();
                let parts: Vec<_> = relative.iter().map(|part| part.to_string_lossy()).collect();
                found.push((parts.join("/"), fs::read_to_string(&path).unwrap()));
            }
        }
    }
    found
}

#[test]
fn every_difference_has_a_test_that_names_it_and_matches_the_parity_table() {
    let list = read("docs/tsshogi-differences.md");
    let differences = read_differences(&list);
    assert!(
        differences.len() >= MIN_DIFFERENCES,
        "一覧の件が {} 件しかない",
        differences.len()
    );

    let mut problems = malformed_headings(&list);
    problems.extend(list_problems(
        &differences,
        &parity_rows(&read("docs/parity.md")),
    ));
    for difference in &differences {
        let Some(TestPlace::Tests(tests)) = &difference.test else {
            continue;
        };
        for test in tests {
            let source = fs::read_to_string(root().join(&test.path)).ok();
            problems.extend(test_problem(&difference.id, test, source.as_deref()));
        }
    }
    assert!(
        problems.is_empty(),
        "docs/tsshogi-differences.md が対応表かテストと食い違う\n{}",
        problems.join("\n")
    );
}

#[test]
fn every_id_in_the_code_is_in_the_list() {
    let listed: BTreeSet<String> = read_differences(&read("docs/tsshogi-differences.md"))
        .into_iter()
        .map(|difference| difference.id)
        .collect();
    let mut problems = Vec::new();
    for dir in SEARCHED {
        for (path, source) in sources(dir) {
            for (index, line) in source.lines().enumerate() {
                for id in ids_in(line) {
                    if !listed.contains(&id) {
                        problems.push(format!("{path}:{}: {id} が一覧に無い", index + 1));
                    }
                }
            }
        }
    }
    assert!(
        problems.is_empty(),
        "docs/tsshogi-differences.md に無い番号を指している\n{}",
        problems.join("\n")
    );
}
