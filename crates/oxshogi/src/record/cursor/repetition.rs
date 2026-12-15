//! 千日手（同一局面の回数と連続王手の千日手）。
//!
//! カーソルが進む・戻る・分岐を選ぶたびに、前の回数から次の回数を求める。形の理由は `docs/decisions.md` の
//! 「千日手と終局の判定を置いたこと」にある。

use super::RecordCursor;
use crate::color::{reverse_color, Color};
use crate::moves::{Move, MoveOrSpecialMove};
use crate::position::Position;
use crate::record::Node;
use std::collections::hash_map::Entry;
use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};

/// 千日手で同じと数える局面。局面の SFEN（手数の欄は 1）が同じ局面を同じと数えるので、SFEN に書く欄だけを持つ。
/// 持ち駒の負の枚数は SFEN に書かないので 0 にする（[`crate::hand::Hand::counts`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
struct PositionKey {
    // 下の欄の全部を、[`PlayedLine`] の乱数の鍵の SipHash に通した値。
    hash: u64,
    // 升ごとの駒の番号（[`crate::board::Board::piece_numbers`]）。[`crate::board::Board`] のままだと、升ごとに数回ずつ
    // ハッシュに渡すことになり、バイト列の1回より数倍遅い。
    squares: [u8; 81],
    color: Color,
    // 飛・角・金・銀・桂・香・歩の順の枚数。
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

// 表は伸びるたびに全部の鍵のハッシュを求め直す。そのたびに欄の全部を SipHash に通すと、カーソルを1手動かす費用の
// 大半になるので、通した値だけを渡す。
impl Hash for PositionKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

#[derive(Debug, Clone, Copy)]
struct Occurrence {
    count: usize,
    // 回数が 0 から 1 になったときのノードの手数。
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
/// 開始局面と、指し手（特殊な指し手でない）で着いた局面を数える。カーソルの局面で数えるので、
/// 確認せずに指した手のある棋譜では [`Node::position`] で数えた回数と違うことがある。
#[derive(Debug, Clone)]
pub(super) struct PlayedLine {
    occurrences: HashMap<PositionKey, Occurrence>,
    // 鍵の欄を通す SipHash の鍵。表の鍵と同じく乱数で、入力から衝突する局面を作れない。
    key_hasher: RandomState,
    // 添字はノードの手数。開始局面のノードから今のノードまで。
    nodes: Vec<PlayedNode>,
}

impl PlayedLine {
    /// 開始局面のノード `first` にいる手順。局面 `start` を1回数える。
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

    // 数えていない局面は何もしない。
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
    /// 今の局面が、開始局面から今のノードまでの手順で4回目以上に現れた局面なら真（千日手）。
    pub fn is_repetition(&self) -> bool {
        self.repetition_count(&self.position) >= 4
    }

    /// 局面 `position` が、開始局面から今のノードまでの手順（今の手を指した後の局面を含む）に現れた回数。
    ///
    /// 手番・盤・持ち駒が同じ局面（局面の SFEN が同じ局面）を同じと数える。
    pub fn repetition_count(&self, position: &Position) -> usize {
        self.line
            .count(position)
            .map_or(0, |occurrence| occurrence.count)
    }

    /// 連続王手の千日手なら、王手を続けた側（反則負けになる側）を返す。
    ///
    /// 千日手（[`RecordCursor::is_repetition`]）で、今の局面が最初に現れたノードから今のノードまでの手が、どれも同じ側の
    /// 王手なら、その側。両方の側がそうなら先手。どちらでもなければ `None`。
    ///
    /// 最初に現れたノードの手（その局面へ着いた手）も数え、特殊な指し手も、王手でない手として
    /// 手番を入れ替えながら数える。今の手が特殊な指し手なら、王手を続けた側がいても `None` になりうる。
    ///
    /// 千日手のときの費用は、最初に現れたノードから今のノードまでの手数に比例する（10 万手を挟む千日手で約 22 µs）。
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

    // 写したカーソルは、写す前に数えた局面の回数を引き継ぎ、戻ると減らす。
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

    // 同じ升に置く駒の手番か種類だけが違う盤は、別の鍵になる。空きの升とも違う。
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
        let hasher = RandomState::new();
        assert_ne!(dropped, read_back);
        assert_eq!(
            PositionKey::of(&dropped, &hasher),
            PositionKey::of(&read_back, &hasher)
        );
    }
}
