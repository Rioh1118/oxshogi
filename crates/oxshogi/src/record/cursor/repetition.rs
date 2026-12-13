//! 千日手（同一局面の回数と連続王手の千日手。tsshogi の `Record` の `repetition`・`getRepetitionCount`・`perpetualCheck`）。
//!
//! カーソルが進む・戻る・分岐を選ぶたびに、前の回数から次の回数を求める。形の理由は `docs/decisions.md` の
//! 「千日手と終局の判定を置いたこと」にある。

use super::RecordCursor;
use crate::board::Board;
use crate::color::{reverse_color, Color};
use crate::moves::{Move, MoveOrSpecialMove};
use crate::piece::PieceType;
use crate::position::Position;
use crate::record::Node;
use std::collections::HashMap;

/// 千日手で同じと数える局面。tsshogi は局面の SFEN（手数の欄は 1）で数えるので、SFEN に書く欄だけを持つ。
/// 持ち駒の負の枚数は SFEN に書かないので 0 にする（[`crate::hand::Hand::counts`]）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PositionKey {
    board: Board,
    color: Color,
    black_hand: [(PieceType, i32); 7],
    white_hand: [(PieceType, i32); 7],
}

impl PositionKey {
    fn of(position: &Position) -> Self {
        Self {
            board: position.board().clone(),
            color: position.color(),
            black_hand: position.black_hand().counts(),
            white_hand: position.white_hand().counts(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Occurrence {
    count: usize,
    // 回数が 0 から 1 になったときのノードの手数（tsshogi の `repetitionStart`）。
    first_ply: usize,
}

#[derive(Debug, Clone, Copy)]
struct PlayedNode {
    // 特殊な指し手と開始局面のノードは `None`。
    played: Option<Move>,
    is_check: bool,
}

/// 開始局面から今のノードまでの手順で、局面ごとの回数と、ノードごとの指し手と王手の印。
///
/// tsshogi と同じく、開始局面と、指し手（特殊な指し手でない）で着いた局面を数える。カーソルの局面で数えるので、
/// 確認せずに指した手のある棋譜では [`Node::position`] で数えた回数と違うことがある。
#[derive(Debug, Clone)]
pub(super) struct PlayedLine {
    occurrences: HashMap<PositionKey, Occurrence>,
    // 添字はノードの手数。開始局面のノードから今のノードまで。
    nodes: Vec<PlayedNode>,
}

impl PlayedLine {
    /// 開始局面のノード `first` にいる手順。局面 `start` を1回数える。
    pub(super) fn new(first: Node<'_>, start: &Position) -> Self {
        let mut line = Self {
            occurrences: HashMap::new(),
            nodes: Vec::new(),
        };
        line.nodes.push(PlayedNode {
            played: None,
            is_check: first.is_check(),
        });
        line.count_up(start);
        line
    }

    /// 子のノード `child` へ進んだ後に呼ぶ。`after` はその手を指した後の局面。
    pub(super) fn enter(&mut self, child: Node<'_>, after: &Position) {
        let played = match child.recorded_move() {
            MoveOrSpecialMove::Move(played) => Some(*played),
            MoveOrSpecialMove::Special(_) => None,
        };
        self.nodes.push(PlayedNode {
            played,
            is_check: child.is_check(),
        });
        if played.is_some() {
            self.count_up(after);
        }
    }

    /// 今のノードから親のノードへ戻る前に呼ぶ。`current` は今の手を戻す前の局面。
    pub(super) fn leave(&mut self, current: &Position) {
        let Some(left) = self.nodes.pop() else {
            return;
        };
        if left.played.is_some() {
            self.count_down(current);
        }
    }

    /// 今のノードの指し手。特殊な指し手と開始局面のノードは `None`。
    pub(super) fn last_move(&self) -> Option<Move> {
        self.nodes.last().and_then(|node| node.played)
    }

    fn count(&self, position: &Position) -> Option<Occurrence> {
        self.occurrences.get(&PositionKey::of(position)).copied()
    }

    fn count_up(&mut self, position: &Position) {
        let ply = self.nodes.len().saturating_sub(1);
        self.occurrences
            .entry(PositionKey::of(position))
            .and_modify(|occurrence| occurrence.count += 1)
            .or_insert(Occurrence {
                count: 1,
                first_ply: ply,
            });
    }

    // 数えていない局面は何もしない。tsshogi は回数を NaN にするが、NaN は数えていないのと同じに読まれる。
    fn count_down(&mut self, position: &Position) {
        let key = PositionKey::of(position);
        if let Some(occurrence) = self.occurrences.get_mut(&key) {
            occurrence.count -= 1;
            if occurrence.count == 0 {
                self.occurrences.remove(&key);
            }
        }
    }
}

impl RecordCursor {
    /// 今の局面が、開始局面から今のノードまでの手順で4回目以上に現れた局面なら真（千日手。tsshogi の `Record.repetition`）。
    pub fn is_repetition(&self) -> bool {
        self.repetition_count(&self.position) >= 4
    }

    /// 局面 `position` が、開始局面から今のノードまでの手順（今の手を指した後の局面を含む）に現れた回数。
    ///
    /// 手番・盤・持ち駒が同じ局面を同じと数える（tsshogi と同じく、局面の SFEN が同じ局面）。
    pub fn repetition_count(&self, position: &Position) -> usize {
        self.line
            .count(position)
            .map_or(0, |occurrence| occurrence.count)
    }

    /// 連続王手の千日手なら、王手を続けた側（反則負けになる側）を返す（tsshogi の `Record.perpetualCheck`）。
    ///
    /// 千日手（[`RecordCursor::is_repetition`]）で、今の局面が最初に現れたノードから今のノードまでの手が、どれも同じ側の
    /// 王手なら、その側。両方の側がそうなら先手。どちらでもなければ `None`。
    ///
    /// tsshogi と同じく、最初に現れたノードの手（その局面へ着いた手）も数え、特殊な指し手も、王手でない手として
    /// 手番を入れ替えながら数える。今の手が特殊な指し手なら、王手を続けた側がいても `None` になりうる。
    pub fn perpetual_check(&self) -> Option<Color> {
        let first_ply = self
            .line
            .count(&self.position)
            .filter(|occurrence| occurrence.count >= 4)?
            .first_ply;
        let mut black = true;
        let mut white = true;
        let mut color = self.position.color();
        for node in self.line.nodes.iter().skip(first_ply).rev() {
            color = reverse_color(color);
            if node.is_check {
                continue;
            }
            match color {
                Color::Black => black = false,
                Color::White => white = false,
            }
        }
        if black {
            Some(Color::Black)
        } else if white {
            Some(Color::White)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::moves::MoveFrom;
    use crate::position::DoMoveOption;
    use crate::square::Square;

    // 盤・手番・先手の持ち駒・後手の持ち駒のどれか1つだけが違う局面は、別に数える。
    #[test]
    fn positions_differing_in_one_field_count_separately() {
        let start = "4k4/9/9/9/9/9/9/9/4K4 b P2p 1";
        let record = crate::record::Record::new(Position::from_sfen(start).unwrap());
        let cursor = RecordCursor::new(&record);
        assert_eq!(
            cursor.repetition_count(&Position::from_sfen(start).unwrap()),
            1
        );
        for other in [
            "4k4/9/9/9/9/9/9/9/3K5 b P2p 1",
            "4k4/9/9/9/9/9/9/9/4K4 w P2p 1",
            "4k4/9/9/9/9/9/9/9/4K4 b 2P2p 1",
            "4k4/9/9/9/9/9/9/9/4K4 b Pp 1",
        ] {
            let position = Position::from_sfen(other).unwrap();
            assert_eq!(cursor.repetition_count(&position), 0, "{other}");
        }
    }

    // 持っていない歩を確認せずに打つと、歩の枚数が -1 になる。SFEN には書かないので、SFEN から読み直した局面と同じに数える。
    #[test]
    fn a_negative_hand_count_counts_as_the_same_position_as_its_sfen() {
        let mut dropped = Position::new();
        let pawn = dropped
            .create_move(MoveFrom::Drop(PieceType::Pawn), Square::new(5, 5))
            .unwrap();
        assert!(dropped.do_move(
            pawn,
            DoMoveOption {
                ignore_validation: true
            }
        ));
        let read_back = Position::from_sfen(&dropped.sfen()).unwrap();
        assert_ne!(dropped, read_back);
        assert_eq!(PositionKey::of(&dropped), PositionKey::of(&read_back));
    }
}
