//! 局面が規則に反している所の一覧。tsshogi に無く、obs-shogi の局面の編集の画面が出す断り（`inspectPosition.ts`）と
//! 同じ所を同じ順に挙げる。

use crate::board::PowerDetectionOption;
use crate::color::{reverse_color, Color};
use crate::piece::{Piece, PieceType};
use crate::square::Square;

use super::{is_invalid_rank, Position};

/// 局面が規則に反している所。[`Position::list_rule_violations`] が返す。
///
/// 玉の枚数は挙げない。詰将棋は攻め方の玉が無く、挙げると正しい局面に断りが出続ける。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(tag = "type", rename_all = "camelCase")
)]
pub enum RuleViolation {
    /// 盤に駒が1枚も無い。持ち駒だけがあっても挙げる
    EmptyBoard,
    /// 二歩。同じ筋に同じ側の成っていない歩が2枚以上ある
    DoublePawn {
        /// 歩の手番
        color: Color,
        /// 筋
        file: i32,
        /// 歩の升。段の小さい順
        squares: Vec<Square>,
    },
    /// 行き所のない駒。成らずにそこにいると、この先どこへも動けない（歩・香が最も奥の段、桂が奥の2段）
    DeadPiece {
        /// 駒の升
        square: Square,
        /// 駒
        piece: Piece,
    },
    /// 王手の放置。手番でない側の玉に、手番の側の駒が利いている。両方の側に玉が1枚ずつあるときだけ挙げる
    CheckIgnored {
        /// 王手がかかっている玉の手番（手番でない側）
        color: Color,
        /// その玉の升
        king: Square,
    },
}

impl RuleViolation {
    /// 規則に反している駒の升。盤が空なら空。
    pub fn squares(&self) -> Vec<Square> {
        match self {
            Self::EmptyBoard => Vec::new(),
            Self::DoublePawn { squares, .. } => squares.clone(),
            Self::DeadPiece { square, .. } => vec![*square],
            Self::CheckIgnored { king, .. } => vec![*king],
        }
    }
}

/// 筋 1〜9 と、筋ごとの段 1〜9 の順の升。obs-shogi の断りの並びと同じにする。
fn squares_by_file() -> impl Iterator<Item = Square> {
    (1..=9).flat_map(|file| (1..=9).map(move |rank| Square::new(file, rank)))
}

impl Position {
    /// 局面が規則に反している所を返す。反していなければ空。
    ///
    /// 並びは、盤が空、二歩（先手・後手の順に、筋の小さい順）、行き所のない駒（筋・段の小さい順）、王手の放置。
    /// 規則に反した局面も [`Position::edit`] と SFEN で作れ、この一覧は断りとして見せるためのもの。
    pub fn list_rule_violations(&self) -> Vec<RuleViolation> {
        let board = self.board();
        let mut violations = Vec::new();
        if board.list_non_empty_squares().is_empty() {
            violations.push(RuleViolation::EmptyBoard);
        }
        for color in [Color::Black, Color::White] {
            let pawn = Piece::new(color, PieceType::Pawn);
            for file in 1..=9 {
                let squares: Vec<Square> = (1..=9)
                    .map(|rank| Square::new(file, rank))
                    .filter(|&square| board.at(square) == Some(pawn))
                    .collect();
                if squares.len() >= 2 {
                    violations.push(RuleViolation::DoublePawn {
                        color,
                        file,
                        squares,
                    });
                }
            }
        }
        for square in squares_by_file() {
            if let Some(piece) = board.at(square) {
                if is_invalid_rank(piece.color(), piece.kind(), square.rank()) {
                    violations.push(RuleViolation::DeadPiece { square, piece });
                }
            }
        }
        let passive = reverse_color(self.color());
        let kings = |color: Color| board.list_squares_by_piece(Piece::new(color, PieceType::King));
        if let ([king], [_]) = (kings(passive).as_slice(), kings(self.color()).as_slice()) {
            if board.is_checked(passive, PowerDetectionOption::default()) {
                violations.push(RuleViolation::CheckIgnored {
                    color: passive,
                    king: *king,
                });
            }
        }
        violations
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::InitialPositionSfen;

    fn violations(sfen: &str) -> Vec<RuleViolation> {
        Position::from_sfen(sfen).unwrap().list_rule_violations()
    }

    #[test]
    fn the_standard_and_handicap_positions_have_no_violations() {
        for sfen in [
            InitialPositionSfen::STANDARD,
            InitialPositionSfen::HANDICAP_LANCE,
            InitialPositionSfen::HANDICAP_2PIECES,
            InitialPositionSfen::HANDICAP_6PIECES,
            InitialPositionSfen::HANDICAP_10PIECES,
            InitialPositionSfen::TSUME_SHOGI,
        ] {
            assert_eq!(violations(sfen), [], "{sfen}");
        }
    }

    #[test]
    fn an_empty_board_is_a_violation_even_with_pieces_in_hand() {
        assert_eq!(
            violations("9/9/9/9/9/9/9/9/9 b 18P 1"),
            [RuleViolation::EmptyBoard]
        );
        assert_eq!(RuleViolation::EmptyBoard.squares(), []);
    }

    #[test]
    fn two_unpromoted_pawns_of_the_same_color_on_a_file_are_a_double_pawn() {
        assert_eq!(
            violations("4k4/9/4P4/9/4P4/9/4P4/9/4K4 b - 1"),
            [RuleViolation::DoublePawn {
                color: Color::Black,
                file: 5,
                squares: vec![Square::new(5, 3), Square::new(5, 5), Square::new(5, 7)],
            }]
        );
        assert_eq!(
            violations("4k4/9/6p2/9/9/6p2/9/9/4K4 b - 1"),
            [RuleViolation::DoublePawn {
                color: Color::White,
                file: 3,
                squares: vec![Square::new(3, 3), Square::new(3, 6)],
            }]
        );
    }

    #[test]
    fn pawns_of_different_colors_or_files_and_a_promoted_pawn_are_not_a_double_pawn() {
        assert_eq!(violations("4k4/9/9/4p4/4P4/9/9/9/4K4 b - 1"), []);
        assert_eq!(violations("4k4/9/9/9/4PP3/9/9/9/4K4 b - 1"), []);
        assert_eq!(violations("4k4/9/9/9/4P4/9/4+P4/9/4K4 b - 1"), []);
    }

    #[test]
    fn a_piece_that_can_never_move_again_is_a_dead_piece() {
        let black_pawn = Piece::new(Color::Black, PieceType::Pawn);
        assert_eq!(
            violations("4P4/9/9/9/9/9/9/9/k3K4 b - 1"),
            [RuleViolation::DeadPiece {
                square: Square::new(5, 1),
                piece: black_pawn,
            }]
        );
        let white_knight = Piece::new(Color::White, PieceType::Knight);
        assert_eq!(
            violations("k3K4/9/9/9/9/9/9/7n1/9 b - 1"),
            [RuleViolation::DeadPiece {
                square: Square::new(2, 8),
                piece: white_knight,
            }]
        );
        assert_eq!(violations("k3K4/9/9/9/9/9/7n1/9/9 b - 1"), []);
        assert_eq!(violations("4+P4/9/9/9/9/9/9/9/k3K4 b - 1"), []);
        assert_eq!(violations("4G4/9/9/9/9/9/9/9/k3K4 b - 1"), []);
    }

    #[test]
    fn the_king_of_the_side_not_to_move_in_check_is_check_ignored() {
        let sfen = "8R/9/9/9/9/9/9/9/K7k b - 1";
        assert_eq!(
            violations(sfen),
            [RuleViolation::CheckIgnored {
                color: Color::White,
                king: Square::new(1, 9),
            }]
        );
        // 手番の側の玉の王手は、次に逃げられるので反していない。
        assert_eq!(violations("8R/9/9/9/9/9/9/9/K7k w - 1"), []);
    }

    #[test]
    fn check_ignored_needs_exactly_one_king_on_each_side() {
        assert_eq!(violations("8R/9/9/9/9/9/9/9/8k b - 1"), []);
        assert_eq!(violations("7R1/9/9/9/9/9/9/9/K6kk b - 1"), []);
    }

    #[test]
    fn violations_are_listed_in_the_order_of_empty_board_double_pawn_dead_piece_and_check() {
        let listed = violations("P7R/9/9/9/P8/9/9/9/K7k b - 1");
        let squares: Vec<Vec<Square>> = listed.iter().map(RuleViolation::squares).collect();
        assert_eq!(
            squares,
            [
                vec![Square::new(9, 1), Square::new(9, 5)],
                vec![Square::new(9, 1)],
                vec![Square::new(1, 9)],
            ]
        );
    }

    #[test]
    fn dead_pieces_are_listed_by_file_and_then_by_rank() {
        let listed = violations("P8/8N/9/9/9/9/9/9/k3K4 b - 1");
        let squares: Vec<Vec<Square>> = listed.iter().map(RuleViolation::squares).collect();
        assert_eq!(squares, [vec![Square::new(1, 2)], vec![Square::new(9, 1)]]);
    }

    #[test]
    fn a_position_with_violations_round_trips_through_sfen() {
        for sfen in [
            "9/9/9/9/9/9/9/9/9 b 18P 1",
            "4k4/9/4P4/9/4P4/9/4P4/9/4K4 b - 1",
            "4P4/9/9/9/9/9/9/9/k3K4 b - 1",
            "8R/9/9/9/9/9/9/9/K7k b - 1",
            "P7R/9/9/9/P8/9/9/9/K7k b - 1",
        ] {
            let position = Position::from_sfen(sfen).unwrap();
            let written = position.sfen();
            assert_eq!(written, sfen);
            let read_back = Position::from_sfen(&written).unwrap();
            assert_eq!(read_back, position);
            assert_eq!(
                read_back.list_rule_violations(),
                position.list_rule_violations()
            );
        }
    }
}
