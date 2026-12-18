//! CSA V3.0 の `'**` のコメント（評価値・読み筋・ノード数）を、手のコメントから読む・コメントへ書く（R-CSA-010）。
//!
//! 読み手と書き手はコメントの文字列を変えない（要件 4）。ここの関数は、コメントの文字列と値の間を行き来するだけ。

use super::{csa_piece_type, export::format_csa_move, parse_csa_move};
use crate::errors::InvalidMoveError;
use crate::moves::Move;
use crate::position::{DoMoveOption, Position};

/// CSA V3.0 の `'**` の行が持つ評価値・読み筋・ノード数（R-CSA-010）。
///
/// 手のコメントの中では、行頭の `'*` を除いた `* 30 +7776FU -9394FU #1234` の形の1行になる。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CsaEvaluation {
    /// 評価値。先手が有利なら正、後手が有利なら負。
    pub score: i64,
    /// 読み筋。直前の手の次の手から並べた、CSA の指し手の文（`+7776FU`）と、`+PASS`・`-PASS`・`%TORYO` などの語。
    /// 局面の上の指し手にするのは [`parse_csa_pv`]。
    pub pv: Vec<String>,
    /// `#` の後ろのノード数。
    pub nodes: Option<u64>,
}

/// 手のコメント `comment` から、`'**` の行の評価値・読み筋・ノード数を読む。
///
/// コメントの行のうち、`* ` で始まり、後ろが評価値の整数・読み筋の語の並び・`#` とノード数の数の順に半角空白で区切って
/// 並ぶ最初の行を読む。`* ` の後ろに続く空白、2つ以上続く空白、行末の空白は、区切りの1つと読む。読み筋の語は、
/// CSA の指し手の文の形（先後の記号、4 桁の数、駒の名前）か、`+PASS`・`-PASS`、`%` で始まる語。指せる手かは見ない。
///
/// その形の行が無ければ `None`。
pub fn parse_csa_evaluation(comment: &str) -> Option<CsaEvaluation> {
    comment.split('\n').find_map(parse_evaluation_line)
}

/// 評価値・読み筋・ノード数 `evaluation` を、手のコメントの1行（`* 30 +7776FU #1234`）にする。
///
/// CSA に書くと `'** 30 +7776FU #1234` の行になる。読み筋の語は確認せずにそのまま繋ぐ。空白か改行を含む語は、
/// [`parse_csa_evaluation`] で読み戻せない。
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

/// CSA の指し手の文の並び `csa_moves`（[`CsaEvaluation::pv`]）を、局面 `position` から読む。
///
/// 1手ずつ CSA の指し手の文として読み、[`Position::do_move`] で合法かを見て指す。返すのは、読めた手の並びと、
/// 読めなかったときのエラー。エラーは読めなかった1つの語を持ち、並びはその手の前までの手。CSA の指し手の文の形でない
/// （`+PASS`・`%TORYO` を含む）、手番が合わない、移動元に駒が無い、その局面で指せない、のどれでも止め、どれだったかは分けない。
pub fn parse_csa_pv<S: AsRef<str>>(
    position: &Position,
    csa_moves: impl IntoIterator<Item = S>,
) -> (Vec<Move>, Option<InvalidMoveError>) {
    let mut current = position.clone();
    let mut played: Vec<Move> = Vec::new();
    for csa_move in csa_moves {
        let csa_move = csa_move.as_ref();
        // `parse_csa_move` は8字目より後ろを読まず、空白の筋と段を 0 と読むので、書き戻した文と同じかを見る（`+7776FUx`）。
        let created = parse_csa_move(&current, csa_move)
            .ok()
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

/// 符号の無い 10 進の数字だけの並び。`str::parse` は先頭の `+` を受けるので、字を見てから読む。
fn parse_digits(digits: &str) -> Option<u64> {
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// 読み筋の1つの語。CSA の指し手の文の形（R-CSA-007）か、パス、`%` で始まる語（R-CSA-010）。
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
