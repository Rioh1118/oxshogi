//! tsshogi の公開の名前が、全部 `docs/parity.md` の表にあることを見る。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use repo_check::parity::{parity_problems, parity_rows, read_public_names};
use std::fs;
use std::path::Path;

/// 一覧の読みが壊れて0件になったことを「食い違いが無い」と読ませないための下限。実測より下に置く。
const MIN_NAMES: usize = 250;

#[test]
fn every_public_name_of_tsshogi_has_a_row_in_the_parity_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let list = fs::read_to_string(root.join("tools/tsshogi/public-names.tsv"))
        .expect("read tools/tsshogi/public-names.tsv");
    let table = fs::read_to_string(root.join("docs/parity.md")).expect("read docs/parity.md");

    let names = read_public_names(&list).unwrap_or_else(|message| panic!("{message}"));
    assert!(
        names.len() >= MIN_NAMES,
        "一覧の名前が {} 個しかない",
        names.len()
    );

    let problems = parity_problems(&names, &parity_rows(&table));
    assert!(
        problems.is_empty(),
        "docs/parity.md が tools/tsshogi/public-names.tsv と食い違う。\
         一覧は scripts/write-tsshogi-golden.sh が作り直す\n{}",
        problems.join("\n")
    );
}
