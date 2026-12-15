//! 文書とコメントが、用語集（`docs/glossary.md`）の「使わない語」を書いていないかを見る検査。
//!
//! 使わない語の正本は用語集の表で、ここは表を読むだけ。ここが持つのは、1字の語を含む別の語
//! （`口` に対する `入口`）を数えないための例外だけ。
//! リポジトリのファイルを読むのは `tests/` の側で、ここは文字列だけを扱う。

const RETIRED_COLUMN: &str = "使わない語";

/// 使わない語を含むが、別の意味の語。語ごとに、数えない語を並べる。
/// 使わない語の1字が、一般の語の一部として現れるものだけを置く。
const EXCEPTIONS: &[(&str, &[&str])] = &[
    (
        "口",
        &[
            "入口",
            "出口",
            "人口",
            "窓口",
            "利口",
            "切り口",
            "糸口",
            "手口",
            "河口",
            "火口",
            "閉口",
            "口頭",
            "口調",
        ],
    ),
    ("門", &["専門", "部門", "名門", "入門"]),
    ("殻", &["甲殻", "地殻", "貝殻", "卵殻", "籾殻", "抜け殻"]),
    // 値を積み上げる「畳み込み」（fold）は比喩ではない。
    ("畳", &["畳み込"]),
    ("控え", &["差し控え", "控えめ"]),
    ("窓", &["窓口"]),
    ("糸", &["綿糸", "毛糸", "糸口"]),
    ("鎖", &["連鎖", "閉鎖", "封鎖"]),
    ("網", &["網羅"]),
    ("器", &["器用", "器量"]),
    ("握", &["把握"]),
    (
        "根",
        &[
            "根拠",
            "根本",
            "根元",
            "根底",
            "根源",
            "根幹",
            "根気",
            "根強",
            "根付",
            "根差",
            "根回し",
            "屋根",
            "垣根",
            "羽根",
            "尾根",
            "大根",
            "球根",
        ],
    ),
];

/// 漢字に続くときは道具の名前の一部（再生器、容器）なので数えない語。
const LITERAL_AFTER_KANJI: &[&str] = &["器"];

/// 見ない場所。`docs/legacy/` は converter の時点の記録で、その時点の語のまま残す。
/// 用語集は使わない語を名指しする。
const SKIPPED: &[&str] = &["docs/legacy/", "docs/glossary.md"];

/// 文書やコメントの中で見つけた、使わない語の1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// 1 から数えた行の番号。
    pub line: usize,
    /// 見つけた使わない語。
    pub term: String,
}

/// 用語集の Markdown から、「使わない語」の列にある語を全部返す。
///
/// 列の1つのセルは `、` で区切った語の並び。`—` は語が無いことを表す。
/// 語の後ろの括弧（`枝（比喩）`）とバッククォートは、語に含めない。
pub fn retired_terms(glossary: &str) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    let mut column: Option<usize> = None;
    for line in glossary.lines() {
        let Some(cells) = table_cells(line) else {
            column = None;
            continue;
        };
        if cells
            .iter()
            .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':' | ' ')))
        {
            continue;
        }
        match column {
            None => column = cells.iter().position(|cell| *cell == RETIRED_COLUMN),
            Some(index) => {
                let Some(cell) = cells.get(index) else {
                    continue;
                };
                for word in cell.split('、') {
                    let word = word.split('（').next().unwrap_or("");
                    let word = word.trim().trim_matches('`');
                    if !word.is_empty() && word != "—" && !terms.iter().any(|t| t == word) {
                        terms.push(word.to_owned());
                    }
                }
            }
        }
    }
    terms
}

/// Markdown の表の行なら、セルの中身を返す。表の行でなければ `None`。
fn table_cells(line: &str) -> Option<Vec<&str>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(str::trim).collect())
}

/// `path` のファイルのうち、語を見る部分を返す。見ないファイルなら `None`。
///
/// Markdown は全文、Rust はコメントだけ、シェル・TOML・YAML は `#` のコメントだけを見る。
/// 返す文字列は元と同じ行数で、行の番号がそのまま使える。
pub fn checked_text(path: &str, content: &str) -> Option<String> {
    if SKIPPED.iter().any(|skipped| path.starts_with(skipped)) || is_test_data(path) {
        return None;
    }
    let extension = path.rsplit_once('.').map(|(_, extension)| extension);
    match extension {
        Some("md") => Some(content.to_owned()),
        Some("rs") => Some(rust_comments(content)),
        Some("sh" | "toml" | "yml" | "yaml") => Some(hash_comments(content)),
        _ => None,
    }
}

/// crate のテストが読む棋譜と期待値（`crates/<crate>/data/` の下）か。外から写したもので、語を直せない。
fn is_test_data(path: &str) -> bool {
    path.strip_prefix("crates/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, inside)| inside.starts_with("data/"))
}

/// `text` の中の使わない語を、行ごとに返す。
///
/// 語に言及しているだけの部分（バッククォート、「」、コードの囲み）は数えない。
/// 語を直す文書が、直した語を書けるようにするため。
pub fn find_terms(text: &str, terms: &[String]) -> Vec<Hit> {
    let mut hits = Vec::new();
    let mut in_fence = false;
    for (index, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let line = without_mentions(line);
        for term in terms {
            if contains_term(&line, term) {
                hits.push(Hit {
                    line: index + 1,
                    term: term.clone(),
                });
            }
        }
    }
    hits
}

/// 例外の語を除いてから、`term` を含むかを見る。
fn contains_term(line: &str, term: &str) -> bool {
    let exceptions = EXCEPTIONS
        .iter()
        .find(|(word, _)| *word == term)
        .map_or(&[][..], |(_, exceptions)| *exceptions);
    let mut rest = line.to_owned();
    for exception in exceptions {
        rest = rest.replace(exception, " ");
    }
    if !LITERAL_AFTER_KANJI.contains(&term) {
        return rest.contains(term);
    }
    rest.match_indices(term)
        .any(|(index, _)| !rest[..index].chars().next_back().is_some_and(is_kanji))
}

/// CJK 統合漢字の基本の範囲にあるか。
fn is_kanji(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
}

/// バッククォートと「」で囲んだ部分を消す。閉じていない囲みは残す。
fn without_mentions(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(start) = rest.find(['`', '「']) {
        let close = if rest[start..].starts_with('`') {
            '`'
        } else {
            '」'
        };
        let open_len = rest[start..].chars().next().map_or(1, char::len_utf8);
        let after_open = &rest[start + open_len..];
        let Some(end) = after_open.find(close) else {
            break;
        };
        out.push_str(&rest[..start]);
        rest = &after_open[end + close.len_utf8()..];
    }
    out.push_str(rest);
    out
}

/// Rust のソースから、コメントだけを残す。改行は全て残し、行の番号を保つ。
///
/// 文字列と文字のリテラルの中の `//` をコメントと読まないよう、リテラルを読み飛ばす。
pub fn rust_comments(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(chars[i]);
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("/*");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("*/");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(chars[i]);
                    i += 1;
                }
            }
        } else if let Some(hashes) = raw_string_start(&chars, i) {
            // r"…" と r#"…"#。中の `"` と `\` は終わりの印ではない。
            i += 2 + hashes;
            while i < chars.len() {
                if chars[i] == '"' && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#')) {
                    i += 1 + hashes;
                    break;
                }
                push_newline(&mut out, chars[i]);
                i += 1;
            }
        } else if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    push_newline(&mut out, chars[i]);
                    i += 1;
                }
                if let Some(&escaped) = chars.get(i) {
                    push_newline(&mut out, escaped);
                }
                i += 1;
            }
            i += 1;
        } else if c == '\'' {
            // 文字のリテラル（'a'、'\n'）は読み飛ばす。ライフタイム（'a）は `'` だけ進める。
            if next == Some('\\') {
                i += 2;
                while i < chars.len() && chars[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if chars.get(i + 2) == Some(&'\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else {
            push_newline(&mut out, c);
            i += 1;
        }
    }
    out
}

/// `i` が生の文字列（`r"`、`r#"`、`br"`）の `r` なら、`#` の数を返す。
fn raw_string_start(chars: &[char], i: usize) -> Option<usize> {
    if chars[i] != 'r' {
        return None;
    }
    let before = match i.checked_sub(1).map(|k| chars[k]) {
        Some('b') => i.checked_sub(2).map(|k| chars[k]),
        other => other,
    };
    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
    (chars.get(i + 1 + hashes) == Some(&'"')).then_some(hashes)
}

/// コメントの外の文字は、改行だけを残す。
fn push_newline(out: &mut String, c: char) {
    if c == '\n' {
        out.push('\n');
    }
}

/// シェル・TOML・YAML の行から、`#` のコメントだけを残す。
///
/// 行の頭か空白の後の `#` をコメントの始まりと読む。`$#` や `${#x}` はコメントではない。
/// 引用符の中の `#` も読み飛ばす。
pub fn hash_comments(source: &str) -> String {
    let mut out = String::new();
    for line in source.lines() {
        let mut quote: Option<char> = None;
        let mut previous = ' ';
        for (index, c) in line.char_indices() {
            match quote {
                Some(q) if c == q => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if c == '#' && previous.is_whitespace() => {
                    out.push_str(&line[index..]);
                    break;
                }
                None => {}
            }
            previous = c;
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terms(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| (*word).to_owned()).collect()
    }

    #[test]
    fn retired_terms_are_read_from_the_column_of_every_table() {
        let glossary = "\
| 語 | 意味 | 使わない語 |
| --- | --- | --- |
| テスト | 合否を出す | 試験、確かめ |
| 確認 | 人が見る | — |

| 使わない語 | 代わり |
| --- | --- |
| 枝（比喩） | ブランチ |
| `口` | 関数 |
";
        assert_eq!(
            retired_terms(glossary),
            terms(&["試験", "確かめ", "枝", "口"])
        );
    }

    #[test]
    fn a_table_without_the_column_gives_no_terms() {
        let glossary = "| 語 | 意味 |\n| --- | --- |\n| 確かめ | 例 |\n";
        assert_eq!(retired_terms(glossary), Vec::<String>::new());
    }

    #[test]
    fn a_retired_term_in_a_document_is_found_and_removing_it_passes() {
        let terms = terms(&["確かめ"]);
        let with = checked_text("docs/requirements.md", "一行目\n動くことを確かめる\n").unwrap();
        let without = checked_text("docs/requirements.md", "一行目\n動くことを確認する\n").unwrap();
        assert_eq!(
            find_terms(&with, &terms),
            vec![Hit {
                line: 2,
                term: "確かめ".to_owned()
            }]
        );
        assert_eq!(find_terms(&without, &terms), vec![]);
    }

    #[test]
    fn a_retired_term_in_a_rust_comment_is_found() {
        let source = "fn f() {}\n// 動くことを確かめる\nfn g() {} /* 確かめ */\n";
        let text = checked_text("crates/oxshogi/src/record.rs", source).unwrap();
        let lines: Vec<usize> = find_terms(&text, &terms(&["確かめ"]))
            .iter()
            .map(|hit| hit.line)
            .collect();
        assert_eq!(lines, vec![2, 3]);
    }

    #[test]
    fn rust_code_and_literals_are_not_comments() {
        let source = "let 確かめ = \"// 確かめ\";\nlet c = '/';\nlet r = r#\"// 確かめ\"#;\nfn f<'a>(x: &'a str) {} // 理由\n";
        assert_eq!(rust_comments(source), "\n\n\n// 理由\n");
    }

    #[test]
    fn a_retired_term_in_a_shell_comment_is_found() {
        let text = checked_text("scripts/verify.sh", "echo \"# 確かめ\" $#\n# 確かめる\n").unwrap();
        assert_eq!(find_terms(&text, &terms(&["確かめ"]))[0].line, 2);
        assert_eq!(find_terms(&text, &terms(&["確かめ"])).len(), 1);
    }

    #[test]
    fn the_converter_records_and_the_glossary_are_not_checked() {
        for path in ["docs/legacy/decisions.md", "docs/glossary.md"] {
            assert_eq!(checked_text(path, "// 確かめる"), None, "{path}");
        }
    }

    #[test]
    fn other_files_are_not_checked() {
        assert_eq!(
            checked_text("crates/oxshogi/data/tests/kif/a.json", "確かめ"),
            None
        );
        assert_eq!(checked_text("Cargo.lock", "確かめ"), None);
    }

    #[test]
    fn test_data_of_any_crate_is_not_checked() {
        assert_eq!(
            checked_text("crates/oxshogi-book/data/tests/a.md", "確かめ"),
            None
        );
        assert!(checked_text("crates/oxshogi-book/src/a.rs", "// 確かめ").is_some());
    }

    #[test]
    fn mentions_of_a_term_are_not_counted() {
        let text = "`確かめ` を「確かめ」に\n```\n確かめ\n```\n確かめ";
        let lines: Vec<usize> = find_terms(text, &terms(&["確かめ"]))
            .iter()
            .map(|hit| hit.line)
            .collect();
        assert_eq!(lines, vec![5]);
    }

    #[test]
    fn an_unclosed_mention_is_still_checked() {
        assert_eq!(find_terms("`確かめ", &terms(&["確かめ"])).len(), 1);
    }

    #[test]
    fn words_that_contain_a_one_character_term_are_not_counted() {
        let terms = terms(&["口", "網", "畳", "器", "根"]);
        assert_eq!(
            find_terms(
                "std の入口と、網羅した表と、畳み込みと、再生器と、器用と、根拠と根本",
                &terms
            ),
            vec![]
        );
        assert_eq!(find_terms("結果を入れる器", &terms).len(), 1);
        assert_eq!(find_terms("同期で初期化できる口", &terms).len(), 1);
        assert_eq!(find_terms("名前に畳む", &terms).len(), 1);
        assert_eq!(find_terms("木の根から指し直す", &terms).len(), 1);
    }
}
