//! 千日手の判定。

use super::RecordCursor;
use crate::color::{reverse_color, Color};
use crate::moves::{Move, MoveOrSpecialMove};
use crate::position::Position;
use crate::record::Node;
use std::collections::hash_map::Entry;
use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};

/// 千日手で同じ局面とみなす局面どうしが等しくなる値。
///
/// 負の枚数の持ち駒は 0 とみなし、SFEN が同じ局面を同じとする。
#[derive(Debug, Clone, PartialEq, Eq)]
struct PositionKey {
    /// 他のフィールドのハッシュ値。`HashMap` が表を拡張するたびに全部のフィールドを読み直すと遅いため、計算した値を持つ。
    hash: u64,
    squares: [u8; 81],
    color: Color,
    black_hand: [i32; 7],
    white_hand: [i32; 7],
}

impl PositionKey {
    fn of(position: &Position, hasher: &RandomState) -> Self {
        let counts = |hand: &crate::hand::Hand| hand.counts().map(|(_, count)| count);
        let squares = position.board().piece_numbers();
        let color = position.color();
        let black_hand = counts(position.black_hand());
        let white_hand = counts(position.white_hand());
        let mut state = hasher.build_hasher();
        state.write(&squares);
        state.write_u8(color as u8);
        i32::hash_slice(&black_hand, &mut state);
        i32::hash_slice(&white_hand, &mut state);
        Self {
            hash: state.finish(),
            squares,
            color,
            black_hand,
            white_hand,
        }
    }
}

impl Hash for PositionKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// 手順の中で、同じ局面が現れた回数と、最初に現れた手数。
#[derive(Debug, Clone, Copy)]
struct Occurrence {
    count: usize,
    first_ply: usize,
}

#[derive(Debug, Clone, Copy)]
struct PlayedNode {
    played: Option<Move>,
    is_check: bool,
}

/// 開始局面から今の手までの手順と、その中で局面が現れた回数。
///
/// 開始局面と、指し手の後の局面を数える。特殊な指し手の後は数えない。
#[derive(Debug, Clone)]
pub(super) struct PlayedLine {
    occurrences: HashMap<PositionKey, Occurrence>,
    /// 鍵は乱数にする。衝突する局面を入力で作れると、検索が遅くなる。
    key_hasher: RandomState,
    /// 添字は手数。
    nodes: Vec<PlayedNode>,
}

impl PlayedLine {
    pub(super) fn new(first: Node<'_>, start: &Position) -> Self {
        let mut line = Self {
            occurrences: HashMap::new(),
            key_hasher: RandomState::new(),
            nodes: Vec::new(),
        };
        line.nodes.push(PlayedNode {
            played: None,
            is_check: first.is_check(),
        });
        line.count_up(start);
        line
    }

    /// `after` は `child` の手を指した後の局面。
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

    /// 最後の手を取り除く。`current` はその手を指した後の局面。
    pub(super) fn leave(&mut self, current: &Position) {
        let Some(left) = self.nodes.pop() else {
            return;
        };
        if left.played.is_some() {
            self.count_down(current);
        }
    }

    pub(super) fn last_move(&self) -> Option<Move> {
        self.nodes.last().and_then(|node| node.played)
    }

    fn key_of(&self, position: &Position) -> PositionKey {
        PositionKey::of(position, &self.key_hasher)
    }

    fn count(&self, position: &Position) -> Option<Occurrence> {
        self.occurrences.get(&self.key_of(position)).copied()
    }

    fn count_up(&mut self, position: &Position) {
        let ply = self.nodes.len().saturating_sub(1);
        self.occurrences
            .entry(self.key_of(position))
            .and_modify(|occurrence| occurrence.count += 1)
            .or_insert(Occurrence {
                count: 1,
                first_ply: ply,
            });
    }

    fn count_down(&mut self, position: &Position) {
        if let Entry::Occupied(mut occurrence) = self.occurrences.entry(self.key_of(position)) {
            occurrence.get_mut().count -= 1;
            if occurrence.get().count == 0 {
                occurrence.remove();
            }
        }
    }
}

impl RecordCursor {
    /// 今の局面が、手順の中で4回以上現れていれば真を返す。盤面、手番、持ち駒が同じ局面を、同じとする。
    pub fn is_repetition(&self) -> bool {
        self.repetition_count(&self.position) >= 4
    }

    /// 開始局面から今の手までの手順に、`position` と同じ局面が現れた回数を返す。
    pub fn repetition_count(&self, position: &Position) -> usize {
        self.line
            .count(position)
            .map_or(0, |occurrence| occurrence.count)
    }

    /// 連続王手の千日手なら、王手を続けた側を返す。
    ///
    /// 今の局面が最初に現れたときの手から、今の手までの、同じ側の手が全部王手かどうかで判定する。
    /// 特殊な指し手は、王手でない1手として数える。そのため、今の手が特殊な指し手なら、王手を続けた側がいても
    /// `None` になることがある。両者とも該当する場合は先手を返す。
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
    use crate::piece::{PieceType, PIECE_TYPES};
    use crate::position::DoMoveOption;
    use crate::square::Square;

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

    #[test]
    fn a_cloned_cursor_keeps_the_counts_of_the_line_it_was_cloned_on() {
        let mut record = crate::record::Record::new(Position::new());
        let mut cursor = RecordCursor::new(&record);
        for usi in ["5i5h", "5a5b", "5h5i", "5b5a"] {
            let played = cursor.position().create_move_by_usi(usi).unwrap();
            record
                .append(&mut cursor, played, DoMoveOption::default())
                .unwrap();
        }
        let mut cloned = cursor.clone();
        assert_eq!(cloned.repetition_count(&Position::new()), 2);
        assert!(cloned.go_back(&record));
        assert!(cloned.go_back(&record));
        assert!(cloned.go_back(&record));
        assert!(cloned.go_back(&record));
        assert_eq!(cloned.repetition_count(&Position::new()), 1);
        assert_eq!(cursor.repetition_count(&Position::new()), 2);
    }

    #[test]
    fn each_piece_on_a_square_makes_a_different_key() {
        let square = Square::new(5, 5);
        let empty = Position::from_sfen("4k4/9/9/9/9/9/9/9/4K4 b - 1").unwrap();
        let hasher = RandomState::new();
        let mut keys = std::collections::HashSet::new();
        keys.insert(PositionKey::of(&empty, &hasher));
        for color in [Color::Black, Color::White] {
            for kind in PIECE_TYPES {
                let mut board = empty.board().clone();
                board.set(square, crate::piece::Piece::new(color, kind));
                let position = Position::from_parts(
                    board,
                    empty.color(),
                    empty.black_hand().clone(),
                    empty.white_hand().clone(),
                );
                assert!(
                    keys.insert(PositionKey::of(&position, &hasher)),
                    "{color:?} {kind:?}"
                );
            }
        }
        assert_eq!(keys.len(), 1 + 2 * PIECE_TYPES.len());
    }

    /// 持っていない歩を検査せずに打つと、歩の枚数が -1 になる。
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
        let hasher = RandomState::new();
        assert_ne!(dropped, read_back);
        assert_eq!(
            PositionKey::of(&dropped, &hasher),
            PositionKey::of(&read_back, &hasher)
        );
    }
}
