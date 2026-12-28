//! CSA V3.0 の `'**` のコメントに書かれた、評価値と読み筋の読み書き（R-CSA-010）。

use super::{csa_piece_type, export::format_csa_move, parse_csa_move};
use crate::errors::InvalidMoveError;
use crate::moves::Move;
use crate::position::{DoMoveOption, Position};

/// CSA V3.0 の `'**` のコメントにある評価値、読み筋、ノード数。
///
/// 手のコメントの中では、`'*` を除いた `* 30 +7776FU -9394FU #1234` の形の1行になる。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CsaEvaluation {
    /// 評価値。先手が有利なら正、後手が有利なら負。
    pub score: i64,
    /// 読み筋。コメントの付いた手の次の手から始まる。CSA の指し手のほか、`+PASS` や `%TORYO` を含むことがある。
    ///
    /// 指し手にするには [`parse_csa_pv`] を使う。
    pub pv: Vec<String>,
    /// 探索したノード数。
    pub nodes: Option<u64>,
}

/// 手のコメントから、評価値、読み筋、ノード数を読む。該当する行が複数あれば、最初の行を読む。
///
/// 読み筋の手を指せるかどうかは検査しない。
pub fn parse_csa_evaluation(comment: &str) -> Option<CsaEvaluation> {
    comment.split('\n').find_map(parse_evaluation_line)
}

/// 評価値、読み筋、ノード数を、手のコメントの1行にする。
///
/// 読み筋は検査しない。空白か改行を含む語は、書いても元の値に読み戻せない。
pub fn format_csa_evaluation(evaluation: &CsaEvaluation) -> String {
    let mut text = format!("* {}", evaluation.score);
    for entry in &evaluation.pv {
        text.push(' ');
        text.push_str(entry);
    }
    if let Some(nodes) = evaluation.nodes {
        text.push_str(" #");
        text.push_str(&nodes.to_string());
    }
    text
}

/// CSA の指し手の列を、`position` から順に指した指し手として読む。
///
/// 読めない手、合法手でない手、`+PASS` や `%TORYO` があればそこで終え、それより前の指し手とエラーを返す。
pub fn parse_csa_pv<S: AsRef<str>>(
    position: &Position,
    csa_moves: impl IntoIterator<Item = S>,
) -> (Vec<Move>, Option<InvalidMoveError>) {
    let mut current = position.clone();
    let mut played: Vec<Move> = Vec::new();
    for csa_move in csa_moves {
        let csa_move = csa_move.as_ref();
        let created = parse_csa_move(&current, csa_move)
            .ok()
            // `parse_csa_move` は余分な文字と空白の座標も受け付けるため、書き戻して一致するかを調べる。
            .filter(|created| format_csa_move(*created) == csa_move)
            .filter(|created| current.do_move(*created, DoMoveOption::default()));
        match created {
            Some(created) => played.push(created),
            None => return (played, Some(InvalidMoveError::new(csa_move))),
        }
    }
    (played, None)
}

fn parse_evaluation_line(line: &str) -> Option<CsaEvaluation> {
    let mut words = line
        .strip_prefix("* ")?
        .split(' ')
        .filter(|w| !w.is_empty());
    let score = words.next()?.parse().ok()?;
    let mut pv = Vec::new();
    let mut nodes = None;
    for word in words {
        if nodes.is_some() {
            return None;
        }
        if let Some(digits) = word.strip_prefix('#') {
            nodes = Some(parse_digits(digits)?);
        } else if is_pv_entry(word) {
            pv.push(word.to_owned());
        } else {
            return None;
        }
    }
    Some(CsaEvaluation { score, pv, nodes })
}

/// 数字だけの文字列を整数にする。`str::parse` は先頭の `+` も受け付けるため、先に文字を検査する。
fn parse_digits(digits: &str) -> Option<u64> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// CSA の指し手の形（R-CSA-007）か、`+PASS`、`-PASS`、`%` で始まる語なら真を返す。
fn is_pv_entry(word: &str) -> bool {
    if matches!(word, "+PASS" | "-PASS") {
        return true;
    }
    if let Some(name) = word.strip_prefix('%') {
        return !name.is_empty();
    }
    let Some(rest) = word.strip_prefix(['+', '-']) else {
        return false;
    };
    let (Some(squares), Some(piece_name)) = (rest.get(..4), rest.get(4..)) else {
        return false;
    };
    squares.bytes().all(|byte| byte.is_ascii_digit()) && csa_piece_type(piece_name).is_some()
}
