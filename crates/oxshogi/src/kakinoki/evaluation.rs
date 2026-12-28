//! ShogiHome（R-KIF-015）と ShogiGUI（R-KIF-016）が手のコメントに書く、評価値と読み筋の読み書き。
//!
//! コメントは、KIF と KI2 の行頭の `*`、CSA の行頭の `'*` を除いた文字列を渡す。

/// ShogiHome のコメントが、どの思考の結果かを表す値。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShogiHomeEvaluationOrigin {
    /// 対局中の思考。行頭の記号は `*`。
    Game,
    /// 検討か解析。行頭の記号は `#`。
    Analysis,
}

impl ShogiHomeEvaluationOrigin {
    fn mark(self) -> char {
        match self {
            Self::Game => '*',
            Self::Analysis => '#',
        }
    }
}

/// ShogiHome のコメントにある、1回の思考の評価値と読み筋。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShogiHomeEvaluation {
    /// どの思考の結果か。
    pub origin: ShogiHomeEvaluationOrigin,
    /// 評価値。先手が有利なら正、後手が有利なら負。
    pub score: Option<i64>,
    /// 読み筋。コメントの付いた手の次の手から始まる、KI2 の指し手（`△３四歩▲２六歩`）。
    ///
    /// 指し手の列との変換には [`parse_moves`](crate::parse_moves) と [`format_pv`](crate::format_pv) を使う。
    pub pv: Option<String>,
}

/// ShogiHome のコメントから、評価値と読み筋を順に読む。
///
/// `#評価値=92` のような行が続く範囲を、行頭の記号が変わるところで区切り、1回の思考とする。
/// 同じ項目が複数ある場合は、最初に読めた値を使う。評価値も読み筋も読めない思考は返さない。
pub fn parse_shogi_home_evaluations(comment: &str) -> Vec<ShogiHomeEvaluation> {
    let mut groups: Vec<ShogiHomeEvaluation> = Vec::new();
    let mut current: Option<ShogiHomeEvaluation> = None;
    for line in comment.split('\n') {
        let Some((origin, key, value)) = parse_key_value_line(line) else {
            groups.extend(current.take());
            continue;
        };
        if current.as_ref().is_some_and(|group| group.origin != origin) {
            groups.extend(current.take());
        }
        let group = current.get_or_insert(ShogiHomeEvaluation {
            origin,
            score: None,
            pv: None,
        });
        match key {
            "評価値" if group.score.is_none() => group.score = value.parse().ok(),
            "読み筋" if group.pv.is_none() && value.starts_with(['▲', '△']) => {
                group.pv = Some(value.to_owned());
            }
            _ => {}
        }
    }
    groups.extend(current);
    groups.retain(|group| group.score.is_some() || group.pv.is_some());
    groups
}

/// 評価値と読み筋を、ShogiHome のコメントの形にする。最後に改行を付けない。
///
/// 複数の思考を1つのコメントに書く場合は、間に空の行を入れる。
/// 改行を含む読み筋と、`▲` か `△` で始まらない読み筋は、書いても元の値に読み戻せない。
pub fn format_shogi_home_evaluation(evaluation: &ShogiHomeEvaluation) -> String {
    let mark = evaluation.origin.mark();
    let mut lines = Vec::new();
    if let Some(score) = evaluation.score {
        lines.push(format!("{mark}評価値={score}"));
    }
    if let Some(pv) = &evaluation.pv {
        lines.push(format!("{mark}読み筋={pv}"));
    }
    lines.join("\n")
}

/// 正規表現 `^[*#][^*#= ]+=.*$` に一致する行を、記号、キー、値に分ける。
fn parse_key_value_line(line: &str) -> Option<(ShogiHomeEvaluationOrigin, &str, &str)> {
    let (origin, rest) = if let Some(rest) = line.strip_prefix('*') {
        (ShogiHomeEvaluationOrigin::Game, rest)
    } else {
        (ShogiHomeEvaluationOrigin::Analysis, line.strip_prefix('#')?)
    };
    let (key, value) = rest.split_once('=')?;
    if key.is_empty() || key.contains(['*', '#', ' ']) {
        return None;
    }
    Some((origin, key, value))
}

/// ShogiGUI のコメントの1行にある評価値と読み筋。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShogiGuiEvaluation {
    /// 行頭の `*` の直後の語（`対局`、`解析`）。空の場合もある。
    pub kind: String,
    /// 評価値。先手が有利なら正、後手が有利なら負と推測している。資料には記載がない。
    pub score: Option<i64>,
    /// 読み筋。半角の空白1つで区切った、KIF の指し手（`△３四歩(33)`）。
    ///
    /// どの手から始まるかは、資料に記載がない。
    pub pv: Option<String>,
}

/// ShogiGUI のコメントから、評価値か読み筋のある行を順に読む。
///
/// 時間や深さなど、他の項目は無視する。評価値が整数でない行、評価値が複数ある行、
/// 読み筋が空か、`▲` か `△` で始まらない手を含む行は返さない。
pub fn parse_shogi_gui_evaluations(comment: &str) -> Vec<ShogiGuiEvaluation> {
    comment
        .split('\n')
        .filter_map(parse_shogi_gui_line)
        .collect()
}

/// 評価値と読み筋を、ShogiGUI のコメントの1行にする。
///
/// 種類と読み筋は検査しない。次の値は、書いても元の値に読み戻せない。
///
/// - 種類が空白か改行を含む
/// - 読み筋に、`▲` か `△` で始まらない語がある
/// - 評価値も読み筋もない
pub fn format_shogi_gui_evaluation(evaluation: &ShogiGuiEvaluation) -> String {
    let mut text = format!("*{}", evaluation.kind);
    if let Some(score) = evaluation.score {
        text.push_str(" 評価値 ");
        text.push_str(&score.to_string());
    }
    if let Some(pv) = &evaluation.pv {
        text.push_str(" 読み筋 ");
        text.push_str(pv);
    }
    text
}

fn parse_shogi_gui_line(line: &str) -> Option<ShogiGuiEvaluation> {
    let (kind, rest) = line.strip_prefix('*')?.split_once(' ')?;
    let mut score = None;
    let mut pv = None;
    let mut words = rest.split(' ').filter(|word| !word.is_empty());
    while let Some(word) = words.next() {
        match word {
            "評価値" if score.is_none() => score = Some(words.next()?.parse().ok()?),
            "評価値" => return None,
            "読み筋" => {
                let moves: Vec<&str> = words.by_ref().collect();
                if moves.is_empty() || !moves.iter().all(|m| m.starts_with(['▲', '△'])) {
                    return None;
                }
                pv = Some(moves.join(" "));
                break;
            }
            _ => {}
        }
    }
    if score.is_none() && pv.is_none() {
        return None;
    }
    Some(ShogiGuiEvaluation {
        kind: kind.to_owned(),
        score,
        pv,
    })
}
