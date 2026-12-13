//! tsshogi と違える所の一覧（`docs/tsshogi-differences.md`）を、テストのコメントと対応表（`docs/parity.md`）に突き合わせる。
//!
//! 一覧の1件は `### DIFF-001 見出し` で始まり、`- 対応表の行:` と `- テスト:` の箇条を持つ。
//! テストは、それを指すコメントに件の番号を書く。ここは文字列だけを扱い、ファイルは `tests/differences.rs` が読む。

use std::collections::BTreeSet;

use crate::parity::ParityRow;

/// 件の番号の頭。番号は `DIFF-` と3桁の数。
pub const ID_PREFIX: &str = "DIFF-";

/// 違える行の状態。
const DIFFERENT: &str = "違える";

/// まだ作っていない行の状態。
const NOT_STARTED: &str = "未着手";

/// テストの箇条に、テストを持たないことを書く語。作らない名前の件だけが使える。
const NO_TEST: &str = "なし";

/// 一覧の1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// 1 から数えた見出しの行の番号。
    pub line: usize,
    /// `DIFF-001` の形の番号。
    pub id: String,
    /// `- 対応表の行:` の箇条にある、バッククォートで囲んだ tsshogi の名前。
    pub rows: Vec<String>,
    /// `- テスト:` の箇条。
    pub test: Option<TestPlace>,
    /// `- 入力:`・`- tsshogi:`・`- oxshogi:`・`- 理由:` の箇条のうち、無いもの。作らない名前の件は入力を持たない。
    pub missing_fields: Vec<&'static str>,
}

/// 件のテストの置き場。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TestPlace {
    /// `crates/oxshogi/src/hand.rs` の `unwritten_counts_are_zero` のような、ファイルと関数の組。
    Tests(Vec<TestRef>),
    /// まだ無い実装の Issue で置く（`#8 で置く`）。
    Later(u32),
    /// テストを持たない（作らない名前）。
    None,
}

/// テストの関数1つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestRef {
    /// リポジトリの根からのパス。
    pub path: String,
    /// テストの関数の名前。
    pub function: String,
}

const REQUIRED_FIELDS: [&str; 4] = ["入力", "tsshogi", "oxshogi", "理由"];

/// 作らない名前の件が持たなくてよい箇条。
const INPUT_FIELD: &str = "入力";

/// 一覧の Markdown から件を読む。
pub fn read_differences(markdown: &str) -> Vec<Difference> {
    let mut differences: Vec<Difference> = Vec::new();
    // 読んでいる件と、その件で見つけた箇条。
    let mut open: Option<(Difference, BTreeSet<&str>)> = None;
    for (index, line) in markdown.lines().enumerate() {
        if line.starts_with("## ") || line.starts_with("### ") {
            differences.extend(open.take().map(close));
        }
        if let Some(heading) = line.strip_prefix("### ") {
            if let Some(id) = heading.split_whitespace().next().filter(|id| is_id(id)) {
                let difference = Difference {
                    line: index + 1,
                    id: id.to_owned(),
                    rows: Vec::new(),
                    test: None,
                    missing_fields: Vec::new(),
                };
                open = Some((difference, BTreeSet::new()));
            }
            continue;
        }
        let Some((difference, fields)) = open.as_mut() else {
            continue;
        };
        let Some((name, value)) = line
            .strip_prefix("- ")
            .and_then(|item| item.split_once(':'))
        else {
            continue;
        };
        let name = name.trim();
        if let Some(required) = REQUIRED_FIELDS.iter().find(|field| **field == name) {
            fields.insert(required);
        }
        match name {
            "対応表の行" => difference.rows = codes(value),
            "テスト" => difference.test = Some(test_place(value)),
            _ => {}
        }
    }
    differences.extend(open.map(close));
    differences
}

/// 読み終えた件に、無い箇条を書く。
fn close((mut difference, fields): (Difference, BTreeSet<&str>)) -> Difference {
    let not_ported = difference.test == Some(TestPlace::None);
    difference.missing_fields = REQUIRED_FIELDS
        .into_iter()
        .filter(|field| !fields.contains(field) && !(not_ported && *field == INPUT_FIELD))
        .collect();
    difference
}

fn test_place(value: &str) -> TestPlace {
    let value = value.trim();
    if value.starts_with(NO_TEST) {
        return TestPlace::None;
    }
    if let Some(issue) = value
        .strip_prefix('#')
        .and_then(|rest| rest.split_once(' '))
        .and_then(|(number, _)| number.parse().ok())
    {
        return TestPlace::Later(issue);
    }
    let codes = codes(value);
    // 組にならないバッククォートは書き損じなので、テストを1つも読まなかったことにして知らせる。
    if !codes.len().is_multiple_of(2) {
        return TestPlace::Tests(Vec::new());
    }
    TestPlace::Tests(
        codes
            .chunks(2)
            .filter_map(|pair| match pair {
                [path, function] => Some(TestRef {
                    path: path.clone(),
                    function: function.clone(),
                }),
                _ => None,
            })
            .collect(),
    )
}

/// `### ` の見出しのうち、`DIFF-` と3桁の数で始まらないもの。件として読まれず、黙って消えるので知らせる。
pub fn malformed_headings(markdown: &str) -> Vec<String> {
    markdown
        .lines()
        .enumerate()
        .filter_map(|(index, line)| Some((index, line.strip_prefix("### ")?)))
        .filter(|(_, heading)| !heading.split_whitespace().next().is_some_and(is_id))
        .map(|(index, heading)| {
            format!(
                "docs/tsshogi-differences.md:{}: 見出し `{heading}` が `DIFF-` と3桁の数で始まらない",
                index + 1
            )
        })
        .collect()
}

/// `DIFF-` と3桁の数か。
pub fn is_id(text: &str) -> bool {
    text.strip_prefix(ID_PREFIX)
        .is_some_and(|digits| digits.len() == 3 && digits.chars().all(|c| c.is_ascii_digit()))
}

/// 文字列に現れる件の番号を全部返す。3桁の数に数字が続くもの（`DIFF-0123`）は番号と読まない。
pub fn ids_in(text: &str) -> Vec<String> {
    let end = ID_PREFIX.len() + 3;
    text.match_indices(ID_PREFIX)
        .map(|(start, _)| &text[start..])
        .filter(|rest| {
            rest.get(..end).is_some_and(is_id)
                && !rest[end..].starts_with(|c: char| c.is_ascii_digit())
        })
        .map(|rest| rest[..end].to_owned())
        .collect()
}

/// 一覧そのものと、対応表との食い違いを、1件1文で返す。
///
/// 見るのは次のこと。番号が重ならない。どの件も tsshogi・oxshogi・理由・テストの箇条を持つ。
/// 対応表の行に書いた名前は表にあり、作らない行か違える行である。違える行と作らない行は、全部どれかの件に載る。
/// テストを持たない件は、対応表の行が全部作らない行である。後で置く件の行は、まだ未着手である。
/// 表の備考に書いた番号は、その行を載せた件を指す。
pub fn list_problems(differences: &[Difference], rows: &[ParityRow]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut ids = BTreeSet::new();
    let mut listed_rows = BTreeSet::new();
    for difference in differences {
        let at = format!(
            "docs/tsshogi-differences.md:{} {}",
            difference.line, difference.id
        );
        if !ids.insert(difference.id.as_str()) {
            problems.push(format!("{at}: 同じ番号の件が2つある"));
        }
        if difference.rows.is_empty() {
            problems.push(format!(
                "{at}: `- 対応表の行:` に、バッククォートで囲んだ名前が無い"
            ));
        }
        for field in &difference.missing_fields {
            problems.push(format!("{at}: `- {field}:` の箇条が無い"));
        }
        match &difference.test {
            None => problems.push(format!("{at}: `- テスト:` の箇条が無い")),
            Some(TestPlace::Tests(tests)) if tests.is_empty() => problems.push(format!(
                "{at}: テストを `パス` の `関数` の形で書く。まだ無い実装なら `#Issue で置く`"
            )),
            Some(TestPlace::None) => {
                let all_not_ported = !difference.rows.is_empty()
                    && difference.rows.iter().all(|name| {
                        rows.iter()
                            .any(|row| row.name.name == *name && row.not_ported)
                    });
                if !all_not_ported {
                    problems.push(format!(
                        "{at}: テストを持たない件は、対応表の行が全部作らない行のときだけ"
                    ));
                }
            }
            Some(_) => {}
        }
        let later = matches!(difference.test, Some(TestPlace::Later(_)));
        for name in &difference.rows {
            listed_rows.insert(name.as_str());
            match rows.iter().find(|row| row.name.name == *name) {
                None => problems.push(format!("{at}: 対応表に `{name}` の行が無い")),
                Some(row) if !later && !row.not_ported && row.status != DIFFERENT => {
                    problems.push(format!(
                        "docs/parity.md:{} `{name}`: {} に載っているので、状態を{DIFFERENT}にする",
                        row.line, difference.id
                    ));
                }
                Some(row) if later && row.status != NOT_STARTED => problems.push(format!(
                    "docs/parity.md:{} `{name}`: {} のテストがまだ無いのに{}。テストを置いて件の `- テスト:` を替える",
                    row.line, difference.id, row.status
                )),
                Some(_) => {}
            }
        }
    }
    for row in rows {
        for id in ids_in(&row.note) {
            let lists_row = differences
                .iter()
                .any(|difference| difference.id == id && difference.rows.contains(&row.name.name));
            if !lists_row {
                problems.push(format!(
                    "docs/parity.md:{} `{}`: 備考の {id} が、この行を対応表の行に載せていない",
                    row.line, row.name.name
                ));
            }
        }
        if (row.status == DIFFERENT || row.not_ported)
            && !listed_rows.contains(row.name.name.as_str())
        {
            problems.push(format!(
                "docs/parity.md:{} `{}`: 違える行と作らない行は、docs/tsshogi-differences.md のどれかの件の対応表の行に載せる",
                row.line, row.name.name
            ));
        }
    }
    problems
}

/// テストの関数の前のコメントと属性（`#[test]` から上の、`//` と `#[` で始まる行）を返す。
/// 関数が無ければ `None`。
pub fn comments_before_function<'a>(source: &'a str, function: &str) -> Option<Vec<&'a str>> {
    let lines: Vec<&str> = source.lines().collect();
    let signature = format!("fn {function}(");
    let at = lines.iter().position(|line| {
        line.trim_start()
            .split_once(&signature)
            .is_some_and(|(before, _)| before.trim().is_empty() || before.trim() == "pub")
    })?;
    Some(
        lines[..at]
            .iter()
            .rev()
            .take_while(|line| {
                let line = line.trim_start();
                line.starts_with("//") || line.starts_with("#[")
            })
            .copied()
            .collect(),
    )
}

/// 件のテストが、置き場のファイルにあり、前のコメントで件の番号を指しているか。`source` は `path` のファイルの中身。
pub fn test_problem(id: &str, test: &TestRef, source: Option<&str>) -> Option<String> {
    let at = format!("{id} のテスト `{}` の `{}`", test.path, test.function);
    let Some(source) = source else {
        return Some(format!("{at}: ファイルが無い"));
    };
    match comments_before_function(source, &test.function) {
        None => Some(format!("{at}: 関数が無い")),
        Some(comments)
            if !comments
                .iter()
                .any(|line| line.trim_start().starts_with("#[test]")) =>
        {
            Some(format!("{at}: `#[test]` の関数でない"))
        }
        Some(comments)
            if !comments
                .iter()
                .any(|line| ids_in(line).iter().any(|found| found == id)) =>
        {
            Some(format!("{at}: 関数の前のコメントに {id} が無い"))
        }
        Some(_) => None,
    }
}

/// バッククォートで囲んだ部分を全部返す。
fn codes(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .filter(|code| !code.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parity::parity_rows;

    const TABLE: &str = "\
## `hand`（Rust: `hand`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `Hand.count` | method | `Hand::count` | #36・#2 | 違える | |
| `Hand.set` | method | `Hand::set` | #36 | 済み | |
| `Record.on` | method | 作らない | #2 | 未着手 | |
| `importKIF` | function | `import_kif` | #8 | 未着手 | |
";

    const LIST: &str = "\
# 一覧

## 型で同じにできないもの

### DIFF-001 枚数

- 対応表の行: `Hand.count`
- 入力: `count`
- tsshogi: `NaN`
- oxshogi: `0`
- 理由: 型
- テスト: `crates/oxshogi/src/hand.rs` の `unwritten_counts_are_zero`

## 作らない名前

### DIFF-002 通知

- 対応表の行: `Record.on`
- tsshogi: ある
- oxshogi: 無い
- 理由: 版
- テスト: なし（作らない名前）

### DIFF-003 封じ手

- 対応表の行: `importKIF`
- 入力: 封じ手
- tsshogi: 捨てる
- oxshogi: 残す
- 理由: 欠陥
- テスト: #8 で置く
";

    fn problems(list: &str, table: &str) -> Vec<String> {
        list_problems(&read_differences(list), &parity_rows(table))
    }

    #[test]
    fn a_list_that_matches_the_table_has_no_problem() {
        assert_eq!(problems(LIST, TABLE), Vec::<String>::new());
    }

    #[test]
    fn entries_are_read_with_their_rows_and_tests() {
        let differences = read_differences(LIST);
        let ids: Vec<&str> = differences.iter().map(|d| d.id.as_str()).collect();
        assert_eq!(ids, ["DIFF-001", "DIFF-002", "DIFF-003"]);
        assert_eq!(
            differences[0].test,
            Some(TestPlace::Tests(vec![TestRef {
                path: "crates/oxshogi/src/hand.rs".to_owned(),
                function: "unwritten_counts_are_zero".to_owned(),
            }]))
        );
        assert_eq!(differences[1].test, Some(TestPlace::None));
        assert_eq!(differences[2].test, Some(TestPlace::Later(8)));
    }

    #[test]
    fn a_different_row_missing_from_the_list_is_a_problem() {
        let table = TABLE.replace(
            "| `Hand.set` | method | `Hand::set` | #36 | 済み |",
            "| `Hand.set` | method | `Hand::set` | #36・#2 | 違える |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`Hand.set`"), "{found:?}");
    }

    #[test]
    fn a_listed_row_that_is_not_different_is_a_problem() {
        let list = LIST.replace(
            "- 対応表の行: `Hand.count`",
            "- 対応表の行: `Hand.count`・`Hand.set`",
        );
        let found = problems(&list, TABLE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("違えるにする"), "{found:?}");
    }

    #[test]
    fn a_row_of_an_entry_tested_later_may_stay_not_started() {
        let list = LIST.replace(
            "- テスト: #8 で置く",
            "- テスト: `crates/oxshogi/src/kif.rs` の `fuuji`",
        );
        let found = problems(&list, TABLE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`importKIF`"), "{found:?}");
    }

    #[test]
    fn only_an_entry_of_names_not_ported_may_have_no_test() {
        let list = LIST.replace(
            "- テスト: `crates/oxshogi/src/hand.rs` の `unwritten_counts_are_zero`",
            "- テスト: なし",
        );
        let found = problems(&list, TABLE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("作らない行"), "{found:?}");
    }

    #[test]
    fn a_missing_field_or_a_repeated_id_is_a_problem() {
        let list = LIST
            .replace("- 理由: 型\n", "")
            .replace("DIFF-002", "DIFF-001");
        let found = problems(&list, TABLE);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found.iter().any(|p| p.contains("`- 理由:`")), "{found:?}");
        assert!(found.iter().any(|p| p.contains("同じ番号")), "{found:?}");
    }

    #[test]
    fn a_test_must_name_its_entry_in_the_comments_before_it() {
        let test = TestRef {
            path: "a.rs".to_owned(),
            function: "kept".to_owned(),
        };
        let pointing = "fn other() {}\n\n// DIFF-001: 理由\n#[test]\nfn kept() {}\n";
        assert_eq!(test_problem("DIFF-001", &test, Some(pointing)), None);
        let silent = "// DIFF-002: 別の件\n#[test]\nfn kept() {}\n";
        assert!(test_problem("DIFF-001", &test, Some(silent)).is_some());
        let not_a_test = "// DIFF-001\nfn kept() {}\n";
        assert!(test_problem("DIFF-001", &test, Some(not_a_test)).is_some());
        assert!(test_problem("DIFF-001", &test, Some("")).is_some());
        assert!(test_problem("DIFF-001", &test, None).is_some());
    }

    #[test]
    fn a_row_of_an_entry_tested_later_must_stay_not_started() {
        let table = TABLE.replace(
            "| `import_kif` | #8 | 未着手 |",
            "| `import_kif` | #8 | 済み |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("テストがまだ無い"), "{found:?}");
    }

    #[test]
    fn an_entry_without_rows_or_with_a_broken_test_field_is_a_problem() {
        let list = LIST.replace("- 対応表の行: `Hand.count`\n", "- 対応表の行: Hand.count\n");
        let found = problems(&list, TABLE);
        assert!(found.iter().any(|p| p.contains("名前が無い")), "{found:?}");
        let list = LIST.replace(
            "`crates/oxshogi/src/hand.rs` の `unwritten_counts_are_zero`",
            "`crates/oxshogi/src/hand.rs` の `unwritten_counts_are_zero`・`other`",
        );
        let found = problems(&list, TABLE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`パス` の `関数`"), "{found:?}");
    }

    #[test]
    fn only_an_entry_of_names_not_ported_may_leave_out_the_input() {
        let found = problems(&LIST.replace("- 入力: `count`\n", ""), TABLE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`- 入力:`"), "{found:?}");
    }

    #[test]
    fn a_heading_that_is_not_an_id_is_reported() {
        assert_eq!(malformed_headings(LIST), Vec::<String>::new());
        let found = malformed_headings("### DIFF-13 崩れた番号\n### DIFF-0010 x\n");
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn an_id_in_a_note_must_point_to_an_entry_that_lists_the_row() {
        let table = TABLE.replace(
            "| `Hand::set` | #36 | 済み | |",
            "| `Hand::set` | #36 | 済み | DIFF-001 |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`Hand.set`"), "{found:?}");
    }

    #[test]
    fn ids_are_found_only_with_three_digits() {
        assert_eq!(ids_in("DIFF-001 と DIFF-12 と DIFF-0123"), ["DIFF-001"]);
    }
}
