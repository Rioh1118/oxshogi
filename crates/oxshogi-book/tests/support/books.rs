//! 性質のテストと panic しないことのテストが使う、乱数で作る定跡。

use oxshogi::{DoMoveOption, Position};
use oxshogi_book::{Book, BookEntry, BookKey, BookMove};
use proptest::prelude::*;

/// 1局面ぶんの種。開始局面から指す手の番号の並びと、候補手の種と、手数。
pub type EntrySeed = (Vec<u16>, Vec<MoveSeed>, Option<u32>);
/// 候補手の種。合法手の番号・応手の番号・評価値・深さ・回数。
pub type MoveSeed = (u16, Option<u16>, Option<i16>, Option<u16>, Option<u64>);

pub fn entry_seeds(max_positions: usize) -> impl Strategy<Value = Vec<EntrySeed>> {
    let one_move = (
        any::<u16>(),
        proptest::option::of(any::<u16>()),
        proptest::option::of(any::<i16>()),
        proptest::option::of(any::<u16>()),
        proptest::option::of(any::<u64>()),
    );
    prop::collection::vec(
        (
            prop::collection::vec(any::<u16>(), 0..16),
            prop::collection::vec(one_move, 0..6),
            proptest::option::of(0u32..u32::from(u16::MAX)),
        ),
        0..max_positions,
    )
}

/// 平手から、番号で選んだ合法手を指していった局面。
fn walked(path: &[u16]) -> Position {
    let mut position = Position::new();
    for index in path {
        let moves = position.list_legal_moves();
        let Some(played) = moves.get(usize::from(*index) % moves.len().max(1)) else {
            break;
        };
        position.do_move(*played, DoMoveOption::default());
    }
    position
}

/// 種から定跡を作る。同じ局面の同じ指し手は先の1つにする（書いて読み戻すと、まとまるので）。
pub fn book_of(seeds: &[EntrySeed]) -> Book {
    let mut book = Book::new();
    for (path, move_seeds, ply) in seeds {
        let position = walked(path);
        let legal = position.list_legal_moves();
        let mut moves: Vec<BookMove> = Vec::new();
        for (index, ponder, value, depth, count) in move_seeds {
            let Some(played) = legal.get(usize::from(*index) % legal.len().max(1)) else {
                continue;
            };
            let usi_move = played.usi();
            if moves.iter().any(|m| m.usi_move == usi_move) {
                continue;
            }
            moves.push(BookMove {
                usi_move,
                ponder: ponder
                    .and_then(|i| legal.get(usize::from(i) % legal.len()).map(|m| m.usi())),
                value: value.map(i32::from),
                depth: depth.map(i32::from),
                count: *count,
            });
        }
        let key = BookKey::from_position(&position).expect("合法手で進めた局面は鍵にできる");
        book.insert(key, BookEntry { ply: *ply, moves });
    }
    book
}
