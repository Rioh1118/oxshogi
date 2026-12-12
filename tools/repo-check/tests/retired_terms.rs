//! リポジトリの文書とコメントに、用語集の使わない語が1つも無いことを見る。
// テストはリポジトリのファイルを読む。`clippy.toml` が止めるのはライブラリの入出力（要件 19）。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use repo_check::{checked_text, find_terms, retired_terms};
use std::fs;
use std::path::{Path, PathBuf};

/// 走査が壊れて0件になったことを「違反が無い」と読ませないための下限。実測より下に置く。
const MIN_FILES: usize = 40;

/// 中を見ないディレクトリ。ビルドの出力、git、手元の作業記録。
const SKIPPED_DIRS: &[&str] = &[".git", "target", "node_modules", ".claude/plans"];

/// git に載らない手元のファイル。
const SKIPPED_FILES: &[&str] = &["CLAUDE.local.md"];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `dir` の下のファイルを、リポジトリの根からの `/` 区切りのパスで集める。
fn files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let entries = fs::read_dir(dir).expect("read a directory of the repository");
    for entry in entries {
        let path = entry.expect("read a directory entry").path();
        let relative = path
            .strip_prefix(root)
            .expect("a path under the root")
            .to_string_lossy()
            .replace('\\', "/");
        if path.is_dir() {
            if !SKIPPED_DIRS.contains(&relative.as_str()) {
                files(root, &path, out);
            }
        } else if !SKIPPED_FILES.contains(&relative.as_str()) {
            out.push(relative);
        }
    }
}

#[test]
fn no_document_or_comment_uses_a_retired_term() {
    let root = repo_root();
    let glossary = fs::read_to_string(root.join("docs/glossary.md")).expect("read the glossary");
    let terms = retired_terms(&glossary);
    assert!(
        ["確かめ", "口", "包み"]
            .iter()
            .all(|term| terms.iter().any(|t| t == term)),
        "用語集の「使わない語」の列が読めていない: {terms:?}"
    );

    let mut paths = Vec::new();
    files(&root, &root, &mut paths);
    paths.sort();

    let mut checked = 0;
    let mut found = Vec::new();
    for path in &paths {
        let Ok(content) = fs::read_to_string(root.join(path)) else {
            continue;
        };
        let Some(text) = checked_text(path, &content) else {
            continue;
        };
        checked += 1;
        for hit in find_terms(&text, &terms) {
            let line = content.lines().nth(hit.line - 1).unwrap_or("").trim();
            found.push(format!("{path}:{}  {}  {line}", hit.line, hit.term));
        }
    }

    assert!(checked >= MIN_FILES, "見たファイルが {checked} 件しかない");
    assert!(
        found.is_empty(),
        "docs/glossary.md の「使わない語」を、その表の語で書き直す\n{}",
        found.join("\n")
    );
}
