//! `clippy.toml` の一覧を作った標準ライブラリのバージョンが、`rust-toolchain.toml` と一致することを検査する。

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use repo_check::hash_comments;
use std::fs;
use std::path::Path;

#[test]
fn clippy_toml_lists_the_ways_in_of_the_pinned_std() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let toolchain =
        fs::read_to_string(root.join("rust-toolchain.toml")).expect("read rust-toolchain.toml");
    let channel = toolchain
        .lines()
        .find_map(|line| line.trim().strip_prefix("channel = \"")?.strip_suffix('"'))
        .expect("rust-toolchain.toml の channel が読めない");
    let clippy = fs::read_to_string(root.join("clippy.toml")).expect("read clippy.toml");

    assert!(
        hash_comments(&clippy).contains(&format!("std {channel} の入口")),
        "Rust の版が {channel} になったが、clippy.toml の一覧は別の版の std から作ってある。\n\
         {channel} の std::fs・std::path・std::env・std::os・std::net・std::process を読み、\
         ファイル・ネットワーク・プロセスへの新しい入口があれば一覧に足してから、\
         clippy.toml のコメントの版を「std {channel} の入口」に直す"
    );
}
