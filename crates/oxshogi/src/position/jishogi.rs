//! 持将棋の点数と入玉宣言、トライルール。
//!
//! 点数と入玉宣言は tsshogi 2.3.4 の `countJishogiPoint`・`countJishogiDeclarationPoint`・`judgeJishogiDeclaration`
//! と同じ結果を返す。トライルールは tsshogi に無い。

use crate::board::{Board, PowerDetectionOption};
use crate::color::Color;
use crate::moves::{Move, MoveFrom};
use crate::piece::{Piece, PieceType};
use crate::square::Square;

use super::{count_not_existing_pieces, is_promotable_rank, Position};

/// 入玉宣言の規則。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "lowercase")
)]
pub enum JishogiDeclarationRule {
    /// 24 点法。31 点以上で勝ち、24〜30 点で引き分け、24 点未満で負け
    General24,
    /// 27 点法。先手は 28 点以上、後手は 27 点以上で勝ち、足りなければ負け
    General27,
}

/// 入玉宣言の結果。宣言した側から見た勝ち・負け・引き分け。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "lowercase")
)]
pub enum JishogiDeclarationResult {
    /// 宣言した側の勝ち
    Win,
    /// 宣言した側の負け。条件を満たさない宣言も負け
    Lose,
    /// 引き分け。24 点法だけ
    Draw,
}

/// 大駒（角・飛と、その成った駒）は 5 点、ほかの駒は 1 点。
fn piece_point(piece: Piece) -> i64 {
    match piece.unpromoted().kind() {
        PieceType::Bishop | PieceType::Rook => 5,
        _ => 1,
    }
}

/// 盤の外の駒（持ち駒と、後手なら落とした駒）の点数。
///
/// 後手には、局面に無い駒（駒落ちで上手が落とした駒）を足す。tsshogi は手合割を見ず、駒が足りなければ後手に足す。
fn off_board_point(position: &Position, color: Color) -> i64 {
    let hand = position.hand(color);
    let mut point = hand_point(|kind| hand.count(kind));
    if color == Color::White {
        let not_existing = count_not_existing_pieces(position);
        point += hand_point(|kind| not_existing[kind]);
    }
    point
}

/// 持ち駒になる7種の枚数 `count` を点数にする。
fn hand_point(count: impl Fn(PieceType) -> i32) -> i64 {
    [
        (PieceType::Pawn, 1),
        (PieceType::Lance, 1),
        (PieceType::Knight, 1),
        (PieceType::Silver, 1),
        (PieceType::Gold, 1),
        (PieceType::Bishop, 5),
        (PieceType::Rook, 5),
    ]
    .into_iter()
    .map(|(kind, point)| i64::from(count(kind)) * point)
    .sum()
}

/// `color` の駒のうち、敵陣（成れる段）にある玉でない駒を、[`Square::ALL`] の順に返す。
fn invading_pieces(board: &Board, color: Color) -> Vec<Piece> {
    board
        .list_squares_by_color(color)
        .into_iter()
        .filter(|square| is_promotable_rank(color, square.rank()))
        .filter_map(|square| board.at(square))
        .filter(|piece| piece.kind() != PieceType::King)
        .collect()
}

/// 持将棋の点数。盤の `color` の駒（玉を除き、敵陣かを問わない）と持ち駒を、大駒 5 点・小駒 1 点で数える。
///
/// 後手は、局面に無い駒（駒落ちで上手が落とした駒）も持ち駒と同じく数える。持ち駒の負の枚数は 0 と数え、
/// 局面に無い駒の負の枚数（駒が1組より多い局面）は負のまま足す。
pub fn count_jishogi_point(position: &Position, color: Color) -> i64 {
    let on_board: i64 = position
        .board()
        .list_squares_by_color(color)
        .into_iter()
        .filter_map(|square| position.board().at(square))
        .filter(|piece| piece.kind() != PieceType::King)
        .map(piece_point)
        .sum();
    on_board + off_board_point(position, color)
}

/// 入玉宣言の点数。盤の駒は敵陣（成れる段）にある `color` の駒（玉を除く）だけを数え、持ち駒と、後手なら局面に無い駒を
/// [`count_jishogi_point`] と同じく数える。
pub fn count_jishogi_declaration_point(position: &Position, color: Color) -> i64 {
    let invading: i64 = invading_pieces(position.board(), color)
        .into_iter()
        .map(piece_point)
        .sum();
    invading + off_board_point(position, color)
}

/// `color` がこの局面で入玉宣言したときの結果を、規則 `rule` で返す。
///
/// 手番が `color` でない、`color` の玉が盤に無いか敵陣に無い、王手がかかっている、敵陣にある玉でない駒が 10 枚未満、
/// のどれかなら負け。玉が2枚以上あれば [`Square::ALL`] の順で最初の玉を見る。そのうえで
/// [`count_jishogi_declaration_point`] の点数を `rule` で判定する。持ち時間は見ない。
pub fn judge_jishogi_declaration(
    rule: JishogiDeclarationRule,
    position: &Position,
    color: Color,
) -> JishogiDeclarationResult {
    use JishogiDeclarationResult::{Draw, Lose, Win};
    if position.color() != color {
        return Lose;
    }
    let board = position.board();
    let Some(king) = board.find_king(color) else {
        return Lose;
    };
    if !is_promotable_rank(color, king.rank()) {
        return Lose;
    }
    if board.is_checked(color, PowerDetectionOption::default()) {
        return Lose;
    }
    if invading_pieces(board, color).len() < 10 {
        return Lose;
    }
    let point = count_jishogi_declaration_point(position, color);
    match (rule, color) {
        (JishogiDeclarationRule::General24, _) if point >= 31 => Win,
        (JishogiDeclarationRule::General24, _) if point >= 24 => Draw,
        (JishogiDeclarationRule::General24, _) => Lose,
        (JishogiDeclarationRule::General27, Color::Black) if point >= 28 => Win,
        (JishogiDeclarationRule::General27, Color::White) if point >= 27 => Win,
        (JishogiDeclarationRule::General27, _) => Lose,
    }
}

/// トライルールで `color` の玉が着けば勝ちになる升。相手の玉の平手の初期位置で、先手は５一、後手は５九。
pub const fn try_square(color: Color) -> Square {
    match color {
        Color::Black => Square::new(5, 1),
        Color::White => Square::new(5, 9),
    }
}

impl Position {
    /// 指し手 `played` がトライの手なら真を返す。トライの手は、手番の側の玉を [`try_square`] へ動かす合法な手
    /// （[`Position::is_valid_move`] が真）。指す前の局面で呼ぶ。
    ///
    /// 玉がその升に既にあることは、トライにならない。着いた手で決まるので、途中の局面から始めた対局で、開始局面の
    /// 玉がその升にあっても勝ちにしない。
    pub fn is_try_move(&self, played: Move) -> bool {
        matches!(played.from(), MoveFrom::Square(_))
            && played.piece_type() == PieceType::King
            && played.to() == try_square(self.color())
            && self.is_valid_move(played)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use JishogiDeclarationResult::{Draw, Lose, Win};
    use JishogiDeclarationRule::{General24, General27};

    /// 先手の玉が５二、敵陣に と金が 10 枚。持ち駒 `hand` の先手の分で点数を決め、残りの駒は後手の持ち駒にする。
    fn black_entered(hand: &str) -> Position {
        Position::from_sfen(&format!(
            "9/+P3K4/+P+P+P+P+P+P+P+P+P/9/9/9/9/9/4k4 b {hand} 1"
        ))
        .unwrap()
    }

    fn judge_both(position: &Position, color: Color) -> [JishogiDeclarationResult; 2] {
        [General24, General27].map(|rule| judge_jishogi_declaration(rule, position, color))
    }

    #[test]
    fn black_declares_with_28_points_wins_by_27_points_and_draws_by_24_points() {
        let position = black_entered("2RB3Pb4g4s4n4l5p");
        assert_eq!(count_jishogi_declaration_point(&position, Color::Black), 28);
        assert_eq!(judge_both(&position, Color::Black), [Draw, Win]);
    }

    #[test]
    fn black_needs_28_points_and_27_points_loses_by_27_points() {
        let position = black_entered("2RB2Pb4g4s4n4l6p");
        assert_eq!(count_jishogi_declaration_point(&position, Color::Black), 27);
        assert_eq!(judge_both(&position, Color::Black), [Draw, Lose]);
    }

    #[test]
    fn under_24_points_loses_by_both_rules_and_31_points_wins_by_both() {
        let under = black_entered("2R3P2b4g4s4n4l5p");
        assert_eq!(count_jishogi_declaration_point(&under, Color::Black), 23);
        assert_eq!(judge_both(&under, Color::Black), [Lose, Lose]);
        let over = black_entered("2R2BP4g4s4n4l7p");
        assert_eq!(count_jishogi_declaration_point(&over, Color::Black), 31);
        assert_eq!(judge_both(&over, Color::Black), [Win, Win]);
    }

    #[test]
    fn white_wins_by_27_points_with_27_points() {
        let position =
            Position::from_sfen("4K4/9/9/9/9/9/+p+p+p+p+p+p+p+p+p/4k3+p/9 w B4G4S4N4L6P2rb2p 1")
                .unwrap();
        assert_eq!(count_jishogi_declaration_point(&position, Color::White), 27);
        assert_eq!(judge_both(&position, Color::White), [Draw, Win]);
    }

    #[test]
    fn white_counts_pieces_missing_from_the_position_like_a_handicap() {
        // 先手の持ち駒が空で、局面に無い駒（飛2・角2・金4・銀4・桂4・香4・歩8）を後手に足す。
        let position =
            Position::from_sfen("4K4/9/9/9/9/9/+p+p+p+p+p+p+p+p+p/4k3+p/9 w - 1").unwrap();
        assert_eq!(
            count_jishogi_declaration_point(&position, Color::White),
            10 + 20 + 16 + 8
        );
        assert_eq!(count_jishogi_point(&position, Color::Black), 0);
    }

    #[test]
    fn declaration_loses_when_a_condition_other_than_points_fails() {
        let hand = "2R2BP4g4s4n4l7p";
        let king_outside = Position::from_sfen(&format!(
            "9/+P8/+P+P+P+P+P+P+P+P+P/4K4/9/9/9/9/4k4 b {hand} 1"
        ))
        .unwrap();
        let checked =
            Position::from_sfen("5g3/+P3K4/+P+P+P+P+P+P+P+P+P/9/9/9/9/9/4k4 b 2R2BP3g4s4n4l7p 1")
                .unwrap();
        let nine_invading =
            Position::from_sfen("9/4K4/+P+P+P+P+P+P+P+P+P/9/9/9/9/9/4k4 b 2R2B2P4g4s4n4l7p 1")
                .unwrap();
        let no_king = Position::from_sfen(&format!(
            "9/+P8/+P+P+P+P+P+P+P+P+P/9/9/9/9/9/4k4 b {hand} 1"
        ))
        .unwrap();
        for position in [king_outside, checked, nine_invading, no_king] {
            assert!(count_jishogi_declaration_point(&position, Color::Black) >= 31);
            assert_eq!(
                judge_both(&position, Color::Black),
                [Lose, Lose],
                "{}",
                position.sfen()
            );
        }
        let not_my_turn = Position::from_sfen(&format!(
            "9/+P3K4/+P+P+P+P+P+P+P+P+P/9/9/9/9/9/4k4 w {hand} 1"
        ))
        .unwrap();
        assert_eq!(judge_both(&not_my_turn, Color::Black), [Lose, Lose]);
        assert_eq!(judge_both(&black_entered(hand), Color::Black), [Win, Win]);
    }

    #[test]
    fn jishogi_point_counts_pieces_outside_the_enemy_camp_but_the_declaration_point_does_not() {
        let position = Position::new();
        assert_eq!(count_jishogi_point(&position, Color::Black), 27);
        assert_eq!(count_jishogi_point(&position, Color::White), 27);
        assert_eq!(count_jishogi_declaration_point(&position, Color::Black), 0);
    }

    fn try_move(position: &Position, usi: &str) -> bool {
        position.is_try_move(position.create_move_by_usi(usi).unwrap())
    }

    #[test]
    fn a_king_reaching_the_opponent_kings_initial_square_is_a_try() {
        let black = Position::from_sfen("9/4K4/9/9/9/9/9/9/k8 b - 1").unwrap();
        assert!(try_move(&black, "5b5a"));
        assert!(!try_move(&black, "5b4a"));
        let white = Position::from_sfen("8K/9/9/9/9/9/9/4k4/9 w - 1").unwrap();
        assert!(try_move(&white, "5h5i"));
    }

    #[test]
    fn a_king_already_on_the_try_square_or_another_piece_reaching_it_is_not_a_try() {
        let staying = Position::from_sfen("4K4/9/9/9/9/9/9/9/k8 b - 1").unwrap();
        assert!(!try_move(&staying, "5a4a"));
        let gold = Position::from_sfen("5G3/9/9/9/9/9/9/9/k3K4 b - 1").unwrap();
        assert!(!try_move(&gold, "4a5a"));
    }

    #[test]
    fn a_king_moving_into_check_on_the_try_square_is_not_a_try() {
        let position = Position::from_sfen("r8/4K4/9/9/9/9/9/9/k8 b - 1").unwrap();
        assert!(!try_move(&position, "5b5a"));
    }
}
