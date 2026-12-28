//! Apery の配布物の定跡（`tests/data/apery-wcsc28-book.bin`、出所は `tests/data/README.md`）を引くテスト。
//!
//! 鍵の作り方の誤りは、このリポジトリで作った定跡を読むだけでは見つからない。

use std::collections::HashSet;
use std::io::Cursor;

use oxshogi::{DoMoveOption, Position};
use oxshogi_book::{AperyBin, BookKey, BookMove};

const BOOK: &[u8] = include_bytes!("data/apery-wcsc28-book.bin");

/// 配布物の項目の数。
const ENTRIES: u64 = 1034;
/// 配布物の局面の数。
const POSITIONS: usize = 1029;

fn open() -> AperyBin<Cursor<&'static [u8]>> {
    AperyBin::new(Cursor::new(BOOK)).expect("開ける")
}

fn key(position: &Position) -> BookKey {
    BookKey::from_position(position).expect("鍵")
}

fn after(position: &Position, usi_move: &str) -> Position {
    let mut next = position.clone();
    let played = next.create_move_by_usi(usi_move).expect("指せる");
    assert!(next.do_move(played, DoMoveOption::default()), "{usi_move}");
    next
}

/// 配布物にある鍵の数。
fn distinct_keys() -> usize {
    BOOK.as_chunks::<16>()
        .0
        .iter()
        .map(|entry| entry.get(..8).expect("鍵の 8 バイト"))
        .collect::<HashSet<_>>()
        .len()
}

#[test]
fn the_distributed_book_holds_the_hirate_moves_apery_wrote() {
    let mut book = open();
    assert_eq!(book.entry_count(), ENTRIES);
    let entry = book
        .find(&key(&Position::new()))
        .expect("引ける")
        .expect("載っている");
    assert_eq!(entry.ply, None);
    assert_eq!(
        entry.moves,
        vec![
            BookMove {
                value: Some(0),
                count: Some(6),
                ..BookMove::new("7g7f")
            },
            BookMove {
                value: Some(0),
                count: Some(3),
                ..BookMove::new("2g2f")
            },
        ]
    );
}

/// 平手から、定跡の手と、それに対する相手の全部の合法手を指して進む。
///
/// Apery は、勝った側の手番の局面だけを定跡に書く（`makeBook`）。そのため、定跡の手と相手の合法手を1手ずつ指すと、勝った側の
/// 次の局面か、定跡にない局面になる。後手が勝った対局の局面へは、平手で先手の全部の合法手を指して進む。
#[test]
fn every_position_of_the_distributed_book_is_reached_from_hirate() {
    assert_eq!(distinct_keys(), POSITIONS);
    let mut book = open();
    let mut reached = HashSet::new();
    let mut frontier = Vec::new();
    let hirate = Position::new();
    if book.find(&key(&hirate)).expect("引ける").is_some() {
        reached.insert(key(&hirate));
        frontier.push(hirate.clone());
    }
    for reply in hirate.list_legal_moves() {
        let mut next = hirate.clone();
        next.do_move(reply, DoMoveOption::default());
        if book.find(&key(&next)).expect("引ける").is_some() && reached.insert(key(&next)) {
            frontier.push(next);
        }
    }
    while let Some(position) = frontier.pop() {
        let entry = book
            .find(&key(&position))
            .expect("引ける")
            .expect("載っている");
        for book_move in &entry.moves {
            let played = after(&position, &book_move.usi_move);
            for reply in played.list_legal_moves() {
                let mut next = played.clone();
                next.do_move(reply, DoMoveOption::default());
                if book.find(&key(&next)).expect("引ける").is_some() && reached.insert(key(&next))
                {
                    frontier.push(next);
                }
            }
        }
    }
    assert_eq!(reached.len(), POSITIONS);
}
