//! 局面の編集。駒を升から升へ動かす・駒台へ載せる・駒台から置く、駒を回す、手番を変える。
//!
//! tsshogi 2.3.4 の `Position.isValidEditing`・`edit`・`setColor` と同じ結果を返す。編集は規則を見ないので、行き所のない駒や
//! 二歩、王手を放置した局面も作れる。どこが規則に反するかは [`Position::list_rule_violations`] で引く。

use crate::color::Color;
use crate::piece::{Piece, PieceType};
use crate::square::Square;

use super::{is_hand_piece_type, Position};

/// 編集で動かす駒の元。盤の升か、駒台の駒。
///
/// tsshogi の `PositionChange` の `move.from`（`Square | Piece`）に当たる。駒台の駒は、どちらの駒台の何の駒かを駒で表す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum EditFrom {
    /// 盤の升にある駒
    Square(Square),
    /// 駒の手番の側の駒台にある、その種類の駒
    Hand(Piece),
}

/// 編集で動かす駒の先。盤の升か、どちらかの駒台。
///
/// tsshogi の `PositionChange` の `move.to`（`Square | Color`）に当たる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(untagged)
)]
pub enum EditTo {
    /// 盤の升
    Square(Square),
    /// その手番の側の駒台
    Hand(Color),
}

/// 編集で駒を動かすこと。元と先の組。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct EditMove {
    /// 動かす駒の元
    pub from: EditFrom,
    /// 動かす駒の先
    pub to: EditTo,
}

/// [`Position::edit`] に渡す編集。駒を動かすことと、駒を回すことのどちらか、または両方。
///
/// tsshogi の `PositionChange` に当たる。`move` は Rust の予約語なので、欄の名前を `edit_move` にした。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default)
)]
pub struct PositionChange {
    /// 駒を動かす。`None` なら動かさない
    #[cfg_attr(feature = "tsify", serde(rename = "move"), tsify(optional))]
    pub edit_move: Option<EditMove>,
    /// この升の駒を [`Piece::rotate`] で回す。`None` なら回さない。動かした後に回す
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub rotate: Option<Square>,
}

impl Position {
    /// `from` から `to` へ駒を動かす編集ができるなら真を返す。
    ///
    /// 盤の升からは、升に駒があり、先が同じ升でなく、駒台へ載せるなら玉でないとき。駒台からは、その駒台にその駒があり
    /// （玉と成った駒は枚数を見ない）、先の升が空いているか、先がほかの側の駒台のとき。規則に反する局面になるかは見ない。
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
                // 玉と成った駒は tsshogi で枚数が NaN になり、`count(type) === 0` が偽なので、この確認を通る（DIFF-001）。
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

    /// 局面を `change` のとおりに編集する。編集できたら真を返す。
    ///
    /// 駒を動かす編集が [`Position::is_valid_editing`] で偽なら、何も変えずに偽を返す。盤の升から升へは2つの升の駒を
    /// 入れ替え、盤から駒台へは成る前の種類で載せ、駒台からはその駒を1枚減らして置く。駒を回す升に駒が無ければ、
    /// 回さずに真を返す。手番は変えない。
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

    /// 手番を `color` にする。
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

    // DIFF-001: tsshogi は駒台の成った駒と玉の枚数が NaN で、`count(type) === 0` が偽なので、持っていない と金も盤に置ける。
    // 置いた後の枚数も NaN のまま。Rust は置けることを同じにし、枚数は 0 のまま変えない。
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

    // DIFF-007: tsshogi は番号が 0〜80 の外の升へ置いた駒を配列の外に持ち、その升から動かす編集も通す。Rust は置いた駒を
    // 持たないので、見える局面は同じだが、その升から動かす編集は偽になる。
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
