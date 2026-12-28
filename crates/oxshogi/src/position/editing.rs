//! 局面の編集。

use crate::color::Color;
use crate::piece::{Piece, PieceType};
use crate::square::Square;

use super::{is_hand_piece_type, Position};

/// 編集で動かす駒の、動かす前の場所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum EditFrom {
    /// 盤のマス目。
    Square(Square),
    /// 持ち駒。駒の `color` の側が持つ、同じ種類の駒を指す。
    Hand(Piece),
}

/// 編集で動かす駒の、動かした後の場所。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum EditTo {
    /// 盤のマス目。
    Square(Square),
    /// `Color` の側の持ち駒。
    Hand(Color),
}

/// 規則を無視して駒を1つ動かす編集。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct EditMove {
    /// 動かす前の場所。
    pub from: EditFrom,
    /// 動かした後の場所。
    pub to: EditTo,
}

/// 局面に対する1回の編集。両方を指定すると、駒を動かしてから `rotate` を行う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default)
)]
pub struct PositionChange {
    /// 駒を動かす編集。
    #[cfg_attr(feature = "tsify", serde(rename = "move"), tsify(optional))]
    pub edit_move: Option<EditMove>,
    /// このマス目の駒を [`Piece::rotate`] で切り替える。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub rotate: Option<Square>,
}

impl Position {
    /// 駒を `from` から `to` に動かせるなら真を返す。
    ///
    /// 将棋の規則は検査しない。玉は持ち駒にできない。盤のマス目どうしなら、移動先に駒があっても動かせる。
    /// 持ち駒は、駒のないマス目か、相手の持ち駒にだけ動かせる。
    pub fn is_valid_editing(&self, from: EditFrom, to: EditTo) -> bool {
        match from {
            EditFrom::Square(square) => {
                let Some(piece) = self.board().at(square) else {
                    return false;
                };
                match to {
                    EditTo::Square(to) => square != to,
                    EditTo::Hand(_) => piece.kind() != PieceType::King,
                }
            }
            EditFrom::Hand(piece) => {
                if is_hand_piece_type(piece.kind())
                    && self.hand(piece.color()).count(piece.kind()) == 0
                {
                    return false;
                }
                match to {
                    EditTo::Square(to) => self.board().at(to).is_none(),
                    EditTo::Hand(color) => piece.color() != color,
                }
            }
        }
    }

    /// 局面を編集する。駒を動かせない場合は、局面を変えずに偽を返す。
    ///
    /// 手番は変えない。盤のマス目どうしで動かすと、2つのマス目の駒が入れ替わる。持ち駒にした駒は、成る前の種類に戻る。
    pub fn edit(&mut self, change: PositionChange) -> bool {
        if let Some(EditMove { from, to }) = change.edit_move {
            if !self.is_valid_editing(from, to) {
                return false;
            }
            match (from, to) {
                (EditFrom::Hand(piece), to) => {
                    self.add_to_hand(piece.color(), piece.kind(), -1);
                    match to {
                        EditTo::Square(to) => self.board.set(to, piece),
                        EditTo::Hand(color) => self.add_to_hand(color, piece.kind(), 1),
                    }
                }
                (EditFrom::Square(from), EditTo::Hand(color)) => {
                    if let Some(piece) = self.board.remove(from) {
                        self.add_to_hand(color, piece.unpromoted().kind(), 1);
                    }
                }
                (EditFrom::Square(from), EditTo::Square(to)) => self.board.swap(from, to),
            }
        }
        if let Some(square) = change.rotate {
            if let Some(piece) = self.board.at(square) {
                self.board.set(square, piece.rotate());
            }
        }
        true
    }

    /// 手番を変更する。
    pub fn set_color(&mut self, color: Color) {
        self.color = color;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::RuleViolation;

    fn moving(from: EditFrom, to: EditTo) -> PositionChange {
        PositionChange {
            edit_move: Some(EditMove { from, to }),
            rotate: None,
        }
    }

    #[test]
    fn editing_can_make_a_double_pawn_and_a_dead_piece_and_the_result_round_trips_through_sfen() {
        let mut position = Position::from_sfen("4k4/9/9/9/9/9/4P4/9/4K4 b 2P 1").unwrap();
        let black_pawn = Piece::new(Color::Black, PieceType::Pawn);
        assert!(position.edit(moving(
            EditFrom::Hand(black_pawn),
            EditTo::Square(Square::new(5, 5))
        )));
        assert!(position.edit(moving(
            EditFrom::Hand(black_pawn),
            EditTo::Square(Square::new(1, 1))
        )));
        assert_eq!(position.sfen(), "4k3P/9/9/9/4P4/9/4P4/9/4K4 b - 1");
        assert_eq!(
            position
                .list_rule_violations()
                .iter()
                .map(RuleViolation::squares)
                .collect::<Vec<_>>(),
            [
                vec![Square::new(5, 5), Square::new(5, 7)],
                vec![Square::new(1, 1)],
            ]
        );
        let read_back = Position::from_sfen(&position.sfen()).unwrap();
        assert_eq!(read_back, position);
    }

    #[test]
    fn a_king_cannot_go_to_a_hand_and_a_rejected_edit_changes_nothing() {
        let mut position = Position::new();
        let before = position.clone();
        let change = PositionChange {
            edit_move: Some(EditMove {
                from: EditFrom::Square(Square::new(5, 9)),
                to: EditTo::Hand(Color::Black),
            }),
            rotate: Some(Square::new(5, 7)),
        };
        assert!(!position.edit(change));
        assert_eq!(position, before);
    }

    #[test]
    fn a_piece_moved_to_a_hand_is_unpromoted_and_the_turn_does_not_change() {
        let mut position = Position::from_sfen("4k4/9/9/9/4+R4/9/9/9/4K4 w - 1").unwrap();
        assert!(position.edit(moving(
            EditFrom::Square(Square::new(5, 5)),
            EditTo::Hand(Color::White)
        )));
        assert_eq!(position.sfen(), "4k4/9/9/9/9/9/9/9/4K4 w r 1");
    }

    #[test]
    fn rotating_makes_the_next_piece_in_the_cycle_and_an_empty_square_is_left_alone() {
        let mut position = Position::from_sfen("4k4/9/9/9/4P4/9/9/9/4K4 b - 1").unwrap();
        let rotate = |square| PositionChange {
            edit_move: None,
            rotate: Some(square),
        };
        assert!(position.edit(rotate(Square::new(5, 5))));
        assert!(position.edit(rotate(Square::new(5, 5))));
        assert!(position.edit(rotate(Square::new(1, 1))));
        assert_eq!(position.sfen(), "4k4/9/9/9/4p4/9/9/9/4K4 b - 1");
    }

    #[test]
    fn a_promoted_pawn_can_be_placed_from_an_empty_hand_and_the_hand_is_unchanged() {
        let mut position = Position::from_sfen("4k4/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
        let tokin = Piece::new(Color::Black, PieceType::PromPawn);
        assert!(position.edit(moving(
            EditFrom::Hand(tokin),
            EditTo::Square(Square::new(5, 5))
        )));
        assert_eq!(position.sfen(), "4k4/9/9/9/4+P4/9/9/9/4K4 b - 1");
        assert_eq!(position.black_hand(), &crate::hand::Hand::new());
        assert!(!position.edit(moving(
            EditFrom::Hand(Piece::new(Color::Black, PieceType::Pawn)),
            EditTo::Square(Square::new(5, 6))
        )));
    }

    #[test]
    fn a_piece_placed_on_a_square_numbered_outside_the_board_cannot_be_moved_again() {
        let mut position = Position::from_sfen("4k4/9/9/9/9/9/9/9/4K4 b P 1").unwrap();
        let outside = Square::new(5, 10);
        assert!(position.edit(moving(
            EditFrom::Hand(Piece::new(Color::Black, PieceType::Pawn)),
            EditTo::Square(outside)
        )));
        assert_eq!(position.sfen(), "4k4/9/9/9/9/9/9/9/4K4 b - 1");
        let onto_board = EditTo::Square(Square::new(5, 5));
        assert!(!position.is_valid_editing(EditFrom::Square(outside), onto_board));
        assert!(!position.edit(moving(EditFrom::Square(outside), onto_board)));
    }

    #[test]
    fn set_color_changes_only_the_turn() {
        let mut position = Position::new();
        position.set_color(Color::White);
        assert_eq!(
            position.sfen(),
            "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1"
        );
    }
}
