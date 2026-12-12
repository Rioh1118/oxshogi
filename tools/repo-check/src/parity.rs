//! tsshogi の公開の名前の一覧（`tools/tsshogi/public-names.tsv`）と、対応表（`docs/parity.md`）を突き合わせる。
//!
//! 一覧は Node が tsshogi の型定義から作る。ここは文字列だけを扱い、ファイルは `tests/parity.rs` が読む。

use std::collections::{BTreeMap, BTreeSet};

/// 状態の列に書ける値。
pub const STATUSES: &[&str] = &["未着手", "済み", "違える"];

/// 同じ Rust の名前を2行に書くとき、備考に要る語。用語集の「名前の決め方」の規則の 10 を指す。
pub const SHARED_NAME_REASON: &str = "規則の 10";

/// 違える行が指す Issue。違いの一覧を持つ。
const DIFFERENCES_ISSUE: u32 = 2;

/// Rust では作らないと決めた名前の、Rust の名前の列に書く語。作らないことも tsshogi との違いなので、違いの一覧の Issue を指させる。
pub const NOT_PORTED: &str = "作らない";

/// tsshogi の公開の名前の1つ。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PublicName {
    /// 型定義のファイルの、`dist/cjs/` からのパス（`helpers/time`）。
    pub module: String,
    /// 名前。メンバーは `Owner.member`、静的なメンバーは `static Owner.member`。
    pub name: String,
    /// 宣言の種類（`class`、`getter` など）。
    pub kind: String,
}

/// 対応表の1行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParityRow {
    /// 1 から数えた行の番号。
    pub line: usize,
    /// tsshogi の名前と種類。
    pub name: PublicName,
    /// Rust の名前の列のうち、バッククォートで囲んだもの全部。
    pub rust_names: Vec<String>,
    /// Rust の名前の列が「作らない」か。
    pub not_ported: bool,
    /// 受け持つ Issue の番号。読めないセルは `None`。
    pub issues: Option<Vec<u32>>,
    /// 状態の列。
    pub status: String,
    /// 備考の列。
    pub note: String,
}

/// 一覧の TSV を読む。`#` で始まる行と見出しの行は飛ばす。列の足りない行は、行の番号つきの文で返す。
pub fn read_public_names(tsv: &str) -> Result<Vec<PublicName>, String> {
    let mut names = Vec::new();
    for (index, line) in tsv.lines().enumerate() {
        if line.starts_with('#') || line.starts_with("module\t") || line.is_empty() {
            continue;
        }
        let mut cells = line.split('\t');
        match (cells.next(), cells.next(), cells.next(), cells.next()) {
            (Some(module), Some(name), Some(kind), None) => names.push(PublicName {
                module: module.to_owned(),
                name: name.to_owned(),
                kind: kind.to_owned(),
            }),
            _ => return Err(format!("{} 行目が3列でない: {line}", index + 1)),
        }
    }
    Ok(names)
}

/// 対応表の Markdown から行を読む。
///
/// モジュールは、直前の `## ` の見出しの最初のバッククォートの中身。
/// 読むのは「tsshogi の名前」の列を持つ表だけ。
pub fn parity_rows(markdown: &str) -> Vec<ParityRow> {
    let mut rows = Vec::new();
    let mut module: Option<String> = None;
    let mut columns: Option<Vec<String>> = None;
    for (index, line) in markdown.lines().enumerate() {
        if let Some(heading) = line.strip_prefix("## ") {
            module = first_code(heading);
            columns = None;
            continue;
        }
        let Some(cells) = table_cells(line) else {
            columns = None;
            continue;
        };
        let Some(header) = &columns else {
            columns = Some(cells.iter().map(|cell| (*cell).to_owned()).collect());
            continue;
        };
        if cells
            .iter()
            .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':' | ' ')))
        {
            continue;
        }
        let Some(module) = &module else {
            continue;
        };
        let cell = |title: &str| -> &str {
            header
                .iter()
                .position(|column| column == title)
                .and_then(|position| cells.get(position).copied())
                .unwrap_or("")
        };
        if !header.iter().any(|column| column == "tsshogi の名前") {
            continue;
        }
        rows.push(ParityRow {
            line: index + 1,
            name: PublicName {
                module: module.clone(),
                name: cell("tsshogi の名前").trim_matches('`').to_owned(),
                kind: cell("種類").to_owned(),
            },
            rust_names: codes(cell("Rust の名前")),
            not_ported: cell("Rust の名前") == NOT_PORTED,
            issues: issue_numbers(cell("受け持つ Issue")),
            status: cell("状態").to_owned(),
            note: cell("備考").to_owned(),
        });
    }
    rows
}

/// 一覧と表の食い違いを、1件1文で返す。食い違いが無ければ空。
pub fn parity_problems(names: &[PublicName], rows: &[ParityRow]) -> Vec<String> {
    let mut problems = Vec::new();

    let mut listed: BTreeMap<(&str, &str), &PublicName> = BTreeMap::new();
    for name in names {
        listed.insert((&name.module, &name.name), name);
    }
    let mut seen: BTreeSet<(&str, &str)> = BTreeSet::new();
    for row in rows {
        let key = (row.name.module.as_str(), row.name.name.as_str());
        let at = format!("docs/parity.md:{} `{}`", row.line, row.name.name);
        if !seen.insert(key) {
            problems.push(format!("{at}: 同じ名前の行が2つある"));
        }
        match listed.get(&key) {
            None => problems.push(format!(
                "{at}: tsshogi の一覧の `{}` に無い名前",
                row.name.module
            )),
            Some(name) if name.kind != row.name.kind => problems.push(format!(
                "{at}: 種類が一覧では `{}`、表では `{}`",
                name.kind, row.name.kind
            )),
            Some(_) => {}
        }
        if row.rust_names.is_empty() && !row.not_ported {
            problems.push(format!("{at}: Rust の名前が無い"));
        }
        match &row.issues {
            None => problems.push(format!("{at}: 受け持つ Issue が `#数字` の並びでない")),
            Some(issues) => {
                if row.status == "違える" && !issues.contains(&DIFFERENCES_ISSUE) {
                    problems.push(format!(
                        "{at}: 違える行は、違いの一覧の #{DIFFERENCES_ISSUE} を指す"
                    ));
                }
                if row.not_ported && !issues.contains(&DIFFERENCES_ISSUE) {
                    problems.push(format!(
                        "{at}: {NOT_PORTED}行は、違いの一覧の #{DIFFERENCES_ISSUE} を指す"
                    ));
                }
            }
        }
        if row.not_ported && row.status == "済み" {
            problems.push(format!("{at}: {NOT_PORTED}行は済みにならない"));
        }
        if !STATUSES.contains(&row.status.as_str()) {
            problems.push(format!(
                "{at}: 状態が `{}`。{} のどれかにする",
                row.status,
                STATUSES.join("・")
            ));
        }
    }
    for name in names {
        if !seen.contains(&(name.module.as_str(), name.name.as_str())) {
            problems.push(format!(
                "docs/parity.md に行が無い: `{}` の `{}`（{}）",
                name.module, name.name, name.kind
            ));
        }
    }

    let mut rows_by_rust_name: BTreeMap<&str, Vec<&ParityRow>> = BTreeMap::new();
    for row in rows {
        for rust_name in &row.rust_names {
            rows_by_rust_name.entry(rust_name).or_default().push(row);
        }
    }
    for (rust_name, sharing) in rows_by_rust_name {
        if sharing.len() < 2 {
            continue;
        }
        for row in sharing
            .iter()
            .filter(|row| !row.note.contains(SHARED_NAME_REASON))
        {
            problems.push(format!(
                "docs/parity.md:{} `{}`: Rust の名前 `{rust_name}` がほかの行にもある。備考に{SHARED_NAME_REASON}による理由を書く",
                row.line, row.name.name
            ));
        }
    }
    problems
}

/// Markdown の表の行なら、セルの中身を返す。表の行でなければ `None`。
fn table_cells(line: &str) -> Option<Vec<&str>> {
    let inner = line.trim().strip_prefix('|')?.strip_suffix('|')?;
    Some(inner.split('|').map(str::trim).collect())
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

fn first_code(text: &str) -> Option<String> {
    codes(text).into_iter().next()
}

/// `#4`、`#4・#6` のようなセルを番号の並びにする。空や `#` で始まらない語があれば `None`。
fn issue_numbers(cell: &str) -> Option<Vec<u32>> {
    let numbers: Option<Vec<u32>> = cell
        .split('・')
        .map(|issue| issue.trim().strip_prefix('#')?.parse().ok())
        .collect();
    numbers.filter(|numbers| !numbers.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "\
# tsshogi 2.3.4
module\tname\tkind
color\tColor\tenum
color\treverseColor\tfunction
square\tSquare\tclass
square\tSquare.neighbor\tmethod
";

    const TABLE: &str = "\
## `color`（Rust: `color`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `Color` | enum | `Color` | #35 | 未着手 | |
| `reverseColor` | function | `reverse_color` | #35 | 未着手 | |

## `square`（Rust: `square`）

| tsshogi の名前 | 種類 | Rust の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- |
| `Square` | class | `Square` | #35 | 未着手 | |
| `Square.neighbor` | method | `Square::neighbor`、`Square::neighbor_by_offset` | #35 | 未着手 | 規則の 10 |
";

    fn problems(list: &str, table: &str) -> Vec<String> {
        let names = read_public_names(list).unwrap();
        parity_problems(&names, &parity_rows(table))
    }

    #[test]
    fn a_table_with_every_listed_name_has_no_problem() {
        assert_eq!(problems(LIST, TABLE), Vec::<String>::new());
    }

    #[test]
    fn rows_are_read_with_the_module_of_their_heading() {
        let rows = parity_rows(TABLE);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[3].name.module, "square");
        assert_eq!(rows[3].name.name, "Square.neighbor");
        assert_eq!(
            rows[3].rust_names,
            vec!["Square::neighbor", "Square::neighbor_by_offset"]
        );
        assert_eq!(rows[3].issues, Some(vec![35]));
        assert_eq!(rows[3].line, 13);
    }

    #[test]
    fn a_listed_name_without_a_row_is_a_problem() {
        let table = TABLE.replace(
            "| `reverseColor` | function | `reverse_color` | #35 | 未着手 | |\n",
            "",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`reverseColor`"), "{found:?}");
    }

    #[test]
    fn a_row_not_in_the_list_is_a_problem() {
        let list = LIST.replace("color\treverseColor\tfunction\n", "");
        let found = problems(&list, TABLE);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("一覧の `color` に無い"), "{found:?}");
    }

    #[test]
    fn a_row_under_another_module_is_a_problem() {
        let list = LIST.replace("color\treverseColor", "square\treverseColor");
        assert_eq!(problems(&list, TABLE).len(), 2);
    }

    #[test]
    fn an_empty_issue_or_an_unknown_status_is_a_problem() {
        let table = TABLE.replace(
            "| `Color` | enum | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` |  | 着手 | |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn a_different_row_must_point_to_the_list_of_differences() {
        let table = TABLE.replace(
            "| `Color` | enum | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` | #35 | 違える | |",
        );
        assert_eq!(problems(LIST, &table).len(), 1);
        let table = TABLE.replace(
            "| `Color` | enum | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` | #35・#2 | 違える | |",
        );
        assert_eq!(problems(LIST, &table), Vec::<String>::new());
    }

    #[test]
    fn a_name_not_ported_points_to_the_list_of_differences_and_is_never_done() {
        let table = TABLE.replace(
            "| `reverseColor` | function | `reverse_color` | #35 | 未着手 | |",
            "| `reverseColor` | function | 作らない | #35 | 未着手 | |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(NOT_PORTED), "{found:?}");
        let table = table.replace("| 作らない | #35 |", "| 作らない | #2 |");
        assert_eq!(problems(LIST, &table), Vec::<String>::new());
        let table = table.replace("| 作らない | #2 | 未着手 |", "| 作らない | #2 | 済み |");
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("済みにならない"), "{found:?}");
    }

    #[test]
    fn a_rust_name_on_two_rows_needs_the_reason_of_rule_10_on_both() {
        let table = TABLE.replace("`reverse_color`", "`Color`");
        assert_eq!(problems(LIST, &table).len(), 2);
        let table = table.replace(
            "| `reverseColor` | function | `Color` | #35 | 未着手 | |",
            "| `reverseColor` | function | `Color` | #35 | 未着手 | 規則の 10 |",
        );
        assert_eq!(problems(LIST, &table).len(), 1);
        let table = table.replace(
            "| `Color` | enum | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` | #35 | 未着手 | 規則の 10 |",
        );
        assert_eq!(problems(LIST, &table), Vec::<String>::new());
    }

    #[test]
    fn a_kind_that_differs_from_the_list_is_a_problem() {
        let table = TABLE.replace("| `Square` | class |", "| `Square` | interface |");
        assert_eq!(problems(LIST, &table).len(), 1);
    }

    #[test]
    fn a_short_line_in_the_list_is_an_error() {
        assert!(read_public_names("color\tColor\n").is_err());
    }
}
