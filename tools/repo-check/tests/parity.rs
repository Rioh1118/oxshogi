//! tsshogi の公開の名前が、全部 `docs/parity.md` の表にあることと、表で済みの名前が関数ごとの正解で呼ばれていることを見る。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use repo_check::parity::{golden_call_problems, parity_problems, parity_rows, read_public_names};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// 一覧の読みが壊れて0件になったことを「食い違いが無い」と読ませないための下限。実測より下に置く。
const MIN_NAMES: usize = 250;

/// 正解の読みが壊れて0件になったことを「食い違いが無い」と読ませないための下限。実測より下に置く。
const MIN_GOLDEN_CALLS: usize = 140;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn parity_table() -> String {
    fs::read_to_string(root().join("docs/parity.md")).expect("read docs/parity.md")
}

#[test]
fn every_public_name_of_tsshogi_has_a_row_in_the_parity_table() {
    let list = fs::read_to_string(root().join("tools/tsshogi/public-names.tsv"))
        .expect("read tools/tsshogi/public-names.tsv");

    let names = read_public_names(&list).unwrap_or_else(|message| panic!("{message}"));
    assert!(
        names.len() >= MIN_NAMES,
        "一覧の名前が {} 個しかない",
        names.len()
    );

    let problems = parity_problems(&names, &parity_rows(&parity_table()));
    assert!(
        problems.is_empty(),
        "docs/parity.md が tools/tsshogi/public-names.tsv と食い違う。\
         一覧は scripts/write-tsshogi-golden.sh が作り直す\n{}",
        problems.join("\n")
    );
}

/// 正解の JSON から読むのは、呼び出しの名前（`calls` の鍵）だけ。値は `crates/oxshogi/tests/tsshogi_calls.rs` が比べる。
#[test]
fn every_done_name_is_called_in_the_golden_files_and_every_call_has_a_row() {
    let dir = root().join("crates/oxshogi/data/tsshogi-calls");
    let mut calls = BTreeSet::new();
    for entry in fs::read_dir(&dir).expect("read crates/oxshogi/data/tsshogi-calls") {
        let path = entry.expect("read an entry").path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        let golden: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).expect("read a golden file"))
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let module_calls = golden["calls"]
            .as_object()
            .unwrap_or_else(|| panic!("{}: calls が無い", path.display()));
        calls.extend(module_calls.keys().cloned());
    }
    assert!(
        calls.len() >= MIN_GOLDEN_CALLS,
        "正解の呼び出しの名前が {} 個しかない",
        calls.len()
    );

    let problems = golden_call_problems(&parity_rows(&parity_table()), &calls);
    assert!(
        problems.is_empty(),
        "docs/parity.md の状態が、crates/oxshogi/data/tsshogi-calls/ の呼び出しと食い違う\n{}",
        problems.join("\n")
    );
}
