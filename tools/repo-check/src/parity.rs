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

/// JS の名前の列で、JS に出さない名前に書く語の頭。後ろに `（理由）` を付ける。
pub const NOT_EXPOSED: &str = "出さない";

/// JS に出さない理由として書ける語。`docs/parity.md` の「JS に出さない名前」の表と同じ並び。
pub const NOT_EXPOSED_REASONS: &[&str] = &[
    "値の計算",
    "局面の部品",
    "形式の部品",
    "例外の name",
    NOT_PORTED,
];

/// JS の名前の列。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsColumn {
    /// JS に出す名前（バッククォートで囲んだもの全部）。
    Exposed(Vec<String>),
    /// `出さない（理由）` の理由。
    NotExposed(String),
    /// どちらでもない、または空。
    Unreadable(String),
}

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
    /// JS の名前の列。
    pub js: JsColumn,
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
            js: js_column(cell("JS の名前")),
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
        match &row.js {
            JsColumn::Exposed(_) if row.not_ported => problems.push(format!(
                "{at}: Rust で{NOT_PORTED}名前に JS の名前がある。{NOT_EXPOSED}（{NOT_PORTED}）にする"
            )),
            JsColumn::NotExposed(reason) if !NOT_EXPOSED_REASONS.contains(&reason.as_str()) => {
                problems.push(format!(
                    "{at}: JS に出さない理由が `{reason}`。{} のどれかにする",
                    NOT_EXPOSED_REASONS.join("・")
                ))
            }
            JsColumn::NotExposed(reason) if (reason == NOT_PORTED) != row.not_ported => {
                problems.push(format!(
                    "{at}: JS に出さない理由の{NOT_PORTED}は、Rust の名前が{NOT_PORTED}の行だけに書く"
                ))
            }
            JsColumn::Unreadable(cell) => problems.push(format!(
                "{at}: JS の名前が `{cell}`。バッククォートで囲んだ名前か、{NOT_EXPOSED}（理由）にする"
            )),
            _ => {}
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

/// 済みにしても、関数ごとの正解に呼び出しが無くてよい種類。値を作って渡すだけのもので、
/// ほかの呼び出しの引数と結果として比べる。
pub const KINDS_COMPARED_THROUGH_OTHER_CALLS: &[&str] = &["enum", "type", "interface"];

/// 関数ごとの正解（`crates/oxshogi/data/tsshogi-calls/`）の呼び出しの名前と、表の状態の食い違いを、1件1文で返す。
///
/// 見るのは4つ。済みの行と、作らない行でない違える行は、上の種類を除いて呼び出しを持つ。済みの書き換えられる property（種類が `property`）は、
/// 書き換えの呼び出し（`set Piece.color`）も持つ。静的な property（`static Square.all`）は定数として作るので除く。呼び出しの名前は、全部が表の行に当たる。呼び出しを持つ行は、未着手でない。
pub fn golden_call_problems(rows: &[ParityRow], calls: &BTreeSet<String>) -> Vec<String> {
    let mut problems = Vec::new();
    let rows_by_name: BTreeMap<&str, &ParityRow> = rows
        .iter()
        .map(|row| (row.name.name.as_str(), row))
        .collect();
    let mut called: BTreeSet<&str> = BTreeSet::new();
    for call in calls {
        let names = names_of_call(call);
        let found: Vec<&ParityRow> = names
            .iter()
            .filter_map(|name| rows_by_name.get(name.as_str()).copied())
            .collect();
        if found.is_empty() {
            problems.push(format!(
                "正解の呼び出し `{call}` に当たる行が docs/parity.md に無い"
            ));
        }
        for row in found {
            called.insert(&row.name.name);
            if row.status == "未着手" {
                problems.push(format!(
                    "docs/parity.md:{} `{}`: 正解で呼んでいるのに未着手。済みにする",
                    row.line, row.name.name
                ));
            }
        }
    }
    for row in rows {
        // 違える行は、作った上で一覧の件だけ tsshogi と違う行なので、済みと同じく呼び出しを求める。
        let built = row.status == "済み" || (row.status == "違える" && !row.not_ported);
        if built
            && !KINDS_COMPARED_THROUGH_OTHER_CALLS.contains(&row.name.kind.as_str())
            && !called.contains(row.name.name.as_str())
        {
            problems.push(format!(
                "docs/parity.md:{} `{}`: {}なのに、関数ごとの正解に呼び出しが無い",
                row.line, row.name.name, row.status
            ));
        }
        if built
            && row.name.kind == "property"
            && !row.name.name.starts_with("static ")
            && !calls.contains(&format!("set {}", row.name.name))
        {
            problems.push(format!(
                "docs/parity.md:{} `{}`: 済みの書き換えられる property なのに、正解に `set {}` の呼び出しが無い",
                row.line, row.name.name, row.name.name
            ));
        }
    }
    problems
}

/// 正解の呼び出しの名前が当たる、表の tsshogi の名前。
///
/// 書き換えられる property の書き換えは `set Piece.color`、overload は `Square.neighbor(dx, dy)` と書く。
/// `X.constructor` は、コンストラクタの行と、クラス `X` の行の両方に当たる（`Error` を継承するクラスは
/// コンストラクタの行を持たない）。
fn names_of_call(call: &str) -> Vec<String> {
    let name = call.strip_prefix("set ").unwrap_or(call);
    let name = match name.find('(') {
        Some(open) if name.ends_with(')') => &name[..open],
        _ => name,
    };
    let mut names = vec![name.to_owned()];
    if let Some(class) = name.strip_suffix(".constructor") {
        names.push(class.to_owned());
    }
    names
}

/// JS の名前の列のセルを読む。
fn js_column(cell: &str) -> JsColumn {
    if let Some(reason) = cell
        .strip_prefix(NOT_EXPOSED)
        .and_then(|rest| rest.strip_prefix('（'))
        .and_then(|rest| rest.strip_suffix('）'))
    {
        return JsColumn::NotExposed(reason.to_owned());
    }
    let names = codes(cell);
    // 名前を読点で並べたセルだけを読む。名前の外に語があれば読めない。
    let rest: String = cell.split('`').step_by(2).collect();
    if names.is_empty() || rest.chars().any(|c| !matches!(c, '、' | ' ')) {
        return JsColumn::Unreadable(cell.to_owned());
    }
    JsColumn::Exposed(names)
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

| tsshogi の名前 | 種類 | Rust の名前 | JS の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- | --- |
| `Color` | enum | `Color` | `Color` | #35 | 未着手 | |
| `reverseColor` | function | `reverse_color` | 出さない（値の計算） | #35 | 未着手 | |

## `square`（Rust: `square`）

| tsshogi の名前 | 種類 | Rust の名前 | JS の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- | --- |
| `Square` | class | `Square` | `Square` | #35 | 未着手 | |
| `Square.neighbor` | method | `Square::neighbor`、`Square::neighbor_by_offset` | 出さない（値の計算） | #35 | 未着手 | 規則の 10 |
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
            "| `reverseColor` | function | `reverse_color` | 出さない（値の計算） | #35 | 未着手 | |\n",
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
            "| `Color` | enum | `Color` | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` | `Color` |  | 着手 | |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn a_different_row_must_point_to_the_list_of_differences() {
        let table = TABLE.replace(
            "| `Color` | enum | `Color` | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` | `Color` | #35 | 違える | |",
        );
        assert_eq!(problems(LIST, &table).len(), 1);
        let table = TABLE.replace(
            "| `Color` | enum | `Color` | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` | `Color` | #35・#2 | 違える | |",
        );
        assert_eq!(problems(LIST, &table), Vec::<String>::new());
    }

    #[test]
    fn a_name_not_ported_points_to_the_list_of_differences_and_is_never_done() {
        let table = TABLE.replace(
            "| `reverseColor` | function | `reverse_color` | 出さない（値の計算） | #35 | 未着手 | |",
            "| `reverseColor` | function | 作らない | 出さない（作らない） | #35 | 未着手 | |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(NOT_PORTED), "{found:?}");
        let table = table.replace(
            "| 作らない | 出さない（作らない） | #35 |",
            "| 作らない | 出さない（作らない） | #2 |",
        );
        assert_eq!(problems(LIST, &table), Vec::<String>::new());
        let table = table.replace(
            "| 出さない（作らない） | #2 | 未着手 |",
            "| 出さない（作らない） | #2 | 済み |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("済みにならない"), "{found:?}");
    }

    #[test]
    fn a_rust_name_on_two_rows_needs_the_reason_of_rule_10_on_both() {
        let table = TABLE.replace("`reverse_color`", "`Color`");
        assert_eq!(problems(LIST, &table).len(), 2);
        let table = table.replace(
            "| `reverseColor` | function | `Color` | 出さない（値の計算） | #35 | 未着手 | |",
            "| `reverseColor` | function | `Color` | 出さない（値の計算） | #35 | 未着手 | 規則の 10 |",
        );
        assert_eq!(problems(LIST, &table).len(), 1);
        let table = table.replace(
            "| `Color` | enum | `Color` | `Color` | #35 | 未着手 | |",
            "| `Color` | enum | `Color` | `Color` | #35 | 未着手 | 規則の 10 |",
        );
        assert_eq!(problems(LIST, &table), Vec::<String>::new());
    }

    #[test]
    fn rows_are_read_with_the_js_names_or_the_reason_not_to_expose() {
        let rows = parity_rows(TABLE);
        assert_eq!(rows[0].js, JsColumn::Exposed(vec!["Color".to_owned()]));
        assert_eq!(rows[1].js, JsColumn::NotExposed("値の計算".to_owned()));
        assert_eq!(
            js_column("`NodeView`、`Record.setComment`"),
            JsColumn::Exposed(vec!["NodeView".to_owned(), "Record.setComment".to_owned()])
        );
    }

    #[test]
    fn an_empty_or_unknown_js_column_is_a_problem() {
        for cell in [
            "",
            "出さない",
            "出さない（JS で要らない）",
            "`Color` で引く",
        ] {
            let table = TABLE.replace(
                "| `Color` | enum | `Color` | `Color` |",
                &format!("| `Color` | enum | `Color` | {cell} |"),
            );
            let found = problems(LIST, &table);
            assert_eq!(found.len(), 1, "{cell}: {found:?}");
            assert!(found[0].contains("JS"), "{found:?}");
        }
    }

    #[test]
    fn only_a_name_not_ported_is_not_exposed_because_it_is_not_ported() {
        let table = TABLE.replace("出さない（値の計算）", "出さない（作らない）");
        assert_eq!(problems(LIST, &table).len(), 2);
        let table = TABLE.replace(
            "| `reverseColor` | function | `reverse_color` | 出さない（値の計算） | #35 | 未着手 | |",
            "| `reverseColor` | function | 作らない | `reverseColor` | #2 | 未着手 | |",
        );
        let found = problems(LIST, &table);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("JS の名前がある"), "{found:?}");
    }

    #[test]
    fn a_kind_that_differs_from_the_list_is_a_problem() {
        let table = TABLE.replace("| `Square` | class |", "| `Square` | interface |");
        assert_eq!(problems(LIST, &table).len(), 1);
    }

    fn golden_problems(table: &str, calls: &[&str]) -> Vec<String> {
        let calls = calls.iter().map(|call| (*call).to_owned()).collect();
        golden_call_problems(&parity_rows(table), &calls)
    }

    const DONE_CALLS: [&str; 3] = [
        "reverseColor",
        "Square.constructor",
        "Square.neighbor(direction)",
    ];

    #[test]
    fn done_rows_with_calls_and_calls_with_rows_have_no_problem() {
        let done = TABLE.replace("未着手", "済み");
        assert_eq!(golden_problems(&done, &DONE_CALLS), Vec::<String>::new());
    }

    #[test]
    fn a_done_row_without_a_call_is_a_problem_except_for_an_enum() {
        let done = TABLE.replace("未着手", "済み");
        let found = golden_problems(&done, &DONE_CALLS[1..]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`reverseColor`"), "{found:?}");
    }

    #[test]
    fn a_different_row_without_a_call_is_a_problem_unless_not_ported() {
        let different = TABLE.replace("未着手", "済み").replace(
            "| `reverseColor` | function | `reverse_color` | 出さない（値の計算） | #35 | 済み |",
            "| `reverseColor` | function | `reverse_color` | 出さない（値の計算） | #35・#2 | 違える |",
        );
        let found = golden_problems(&different, &DONE_CALLS[1..]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("違えるなのに"), "{found:?}");
        let not_ported = different.replace(
            "| `reverse_color` | 出さない（値の計算） | #35・#2 |",
            "| 作らない | 出さない（作らない） | #35・#2 |",
        );
        assert_eq!(
            golden_problems(&not_ported, &DONE_CALLS[1..]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_constructor_call_covers_the_class_row() {
        let done = TABLE.replace("未着手", "済み");
        let found = golden_problems(&done, &["reverseColor", "Square.neighbor(dx, dy)"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`Square`"), "{found:?}");
    }

    #[test]
    fn a_setter_and_an_overload_name_the_row_of_the_member() {
        assert_eq!(names_of_call("set Piece.color"), ["Piece.color"]);
        assert_eq!(
            names_of_call("Square.neighbor(dx, dy)"),
            ["Square.neighbor"]
        );
        assert_eq!(
            names_of_call("static Square.newByXY"),
            ["static Square.newByXY"]
        );
    }

    #[test]
    fn a_done_property_needs_the_call_that_sets_it() {
        let table = "\
## `piece`（Rust: `piece`）

| tsshogi の名前 | 種類 | Rust の名前 | JS の名前 | 受け持つ Issue | 状態 | 備考 |
| --- | --- | --- | --- | --- | --- | --- |
| `Piece.color` | property | `Piece::color`、`Piece::set_color` | `Piece` | #35 | 済み | |
";
        let found = golden_problems(table, &["Piece.color"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`set Piece.color`"), "{found:?}");
        assert_eq!(
            golden_problems(table, &["Piece.color", "set Piece.color"]),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_call_without_a_row_is_a_problem() {
        let done = TABLE.replace("未着手", "済み");
        let mut calls = DONE_CALLS.to_vec();
        calls.push("Square.unknown");
        let found = golden_problems(&done, &calls);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("`Square.unknown`"), "{found:?}");
    }

    #[test]
    fn a_called_row_left_not_started_is_a_problem() {
        let found = golden_problems(TABLE, &["reverseColor"]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("未着手"), "{found:?}");
    }

    #[test]
    fn a_short_line_in_the_list_is_an_error() {
        assert!(read_public_names("color\tColor\n").is_err());
    }
}
