//! ShogiHome（R-KIF-015）と ShogiGUI（R-KIF-016）が手のコメントに書く評価値と読み筋を、コメントから読む・コメントへ書く。
//!
//! 読み手と書き手はコメントの文字列を変えない（要件 4）。ここの関数は、コメントの文字列と値の間を行き来するだけ。
//! コメントの行は、KIF・KI2 の行頭の `*`（CSA では `'*`）を除いた形で扱う。

/// ShogiHome の思考コメントの組が、どの思考を書いたものか（R-KIF-015）。行頭の記号で分ける。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShogiHomeEvaluationOrigin {
    /// 対局したエンジンの思考。行頭は `*`（KIF では `**評価値=…`）。
    Game,
    /// 対局の外の検討・解析。行頭は `#`（KIF では `*#評価値=…`）。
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

/// ShogiHome の思考コメントの1つの組（続いた `#キー=値` の行）が持つ評価値と読み筋（R-KIF-015）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShogiHomeEvaluation {
    /// どの思考を書いた組か。
    pub origin: ShogiHomeEvaluationOrigin,
    /// `評価値` の値。先手が有利なら正、後手が有利なら負。
    pub score: Option<i64>,
    /// `読み筋` の値。コメントの付いた手の次の手から並べた、KI2 の指し手の表記（`△３四歩▲２六歩`）の文字列。
    /// コメントの付いた手を指した後の局面から [`parse_moves`](crate::parse_moves) で指し手にでき、指し手の並びから
    /// 作るのは [`format_pv`](crate::format_pv)。
    pub pv: Option<String>,
}

/// 手のコメント `comment` から、ShogiHome の思考コメントの組を、コメントの中の順に読む（R-KIF-015）。
///
/// `*` か `#` で始まり、空白と `*`・`#`・`=` を含まないキー、`=`、値の順に並ぶ行を `キー=値` の行と読む。続いた
/// `キー=値` の行のうち、行頭の記号が同じものを1つの組にする。組の中で、`評価値` は `+` か `-` の付きうる 10 進の
/// 整数の値を、`読み筋` は `▲` か `△` で始まる値を読み、同じキーの行が2つ以上あれば、読めた最初の値を採る。読めない
/// 値（小数の評価値、空の読み筋など）とほかのキー（`深さ`・`詰み` など）は読まない。
///
/// 評価値も読み筋も読めない組は返さない。そのような組が無ければ空の `Vec`。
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

/// ShogiHome の思考コメントの組 `evaluation` を、手のコメントの行（`#評価値=92` と `#読み筋=△８五歩▲７八金`）にする。
///
/// 評価値の行、読み筋の行の順に、値のあるものだけを改行で繋ぐ。最後の行の後ろに改行を付けない。評価値も読み筋も
/// 無ければ空の文字列。読み筋は確認せずにそのまま書くので、`▲` か `△` で始まらない読み筋と、改行を含む読み筋は
/// [`parse_shogi_home_evaluations`] で読み戻せない。2つ以上の組を1つのコメントに書くときは、組と組の間に `キー=値`
/// でない行（空の行でよい）を挟む。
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

/// ShogiHome の `キー=値` の行を、行頭の記号・キー・値に分ける。正規表現 `^[*#][^*#= ]+=.*$` の行。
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

/// ShogiGUI の思考情報コメントの1行が持つ評価値と読み筋（R-KIF-016）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ShogiGuiEvaluation {
    /// 行頭の `*` の後ろの、空白までの語（`対局`・`解析` など）。空のこともある。値の一覧は資料に無い。
    pub kind: String,
    /// `評価値` の後ろの値。先手が有利なら正、後手が有利なら負（推測。資料に無い）。
    pub score: Option<i64>,
    /// `読み筋` の後ろの、KIF の指し手の表記（`△３四歩(33)`）の並び。手と手の間は半角空白1つにし、行末の空白は
    /// 除く。どの手から始まるかは資料に無い。
    pub pv: Option<String>,
}

/// 手のコメント `comment` から、ShogiGUI の思考情報コメントの行を、コメントの中の順に読む（R-KIF-016）。
///
/// `*` で始まり、空白で区切った語の中に `評価値` か `読み筋` のある行を読む。行頭の `*` から最初の空白までを種類に
/// する。`評価値` の後ろの語を、`+` か `-` の付きうる 10 進の整数として読む。`読み筋` の後ろの語は、どれも `▲` か
/// `△` で始まる。ほかの語（`候補1`、`時間 00:01.0`、`深さ 10/17` など）は読まずに飛ばす。2つ以上続く空白は
/// 区切りの1つと読む。
///
/// 評価値の後ろが整数でない行、評価値が2つある行、読み筋の後ろに語が無いか `▲`・`△` で始まらない語のある行は
/// 読まない。そのような行しか無ければ空の `Vec`。
pub fn parse_shogi_gui_evaluations(comment: &str) -> Vec<ShogiGuiEvaluation> {
    comment
        .split('\n')
        .filter_map(parse_shogi_gui_line)
        .collect()
}

/// ShogiGUI の思考情報コメントの1行 `evaluation` を、手のコメントの1行（`*対局 評価値 34 読み筋 △３四歩(33)`）にする。
///
/// 種類、評価値、読み筋の順に、値のあるものだけを半角空白で繋ぐ。種類と読み筋は確認せずにそのまま書くので、空白か
/// 改行を含む種類と、`▲` か `△` で始まる語を半角空白1つで区切った並びでない読み筋は、[`parse_shogi_gui_evaluations`]
/// で同じ値に読み戻せない。評価値も読み筋も無ければ読み戻せない。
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
