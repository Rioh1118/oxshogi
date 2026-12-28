//! 乱数で作った定跡を、書いて読み戻すテスト。乱数の種は固定する（`oxshogi` の `tests/support/config.rs`）。

use std::io::Cursor;

use oxshogi_book::{
    read_yaneuraou_db, write_yaneuraou_db, write_yaneuraou_ybb, Book, BookEntry, BookMove,
    DbLimits, SortedYaneuraouDb, YaneuraouYbb, YbbMoveDepth,
};
use proptest::prelude::*;

#[path = "../../oxshogi/tests/support/config.rs"]
mod config;
mod support;
use config::config;
use support::books::{book_of, entry_seeds};

fn written_db(book: &Book) -> Vec<u8> {
    let mut out = Vec::new();
    write_yaneuraou_db(&mut out, book).expect("書ける");
    out
}

/// 手数のない局面を、手数 1 にした定跡。テキスト定跡は、手数がなければ 1 と書く。
fn with_ply_written(book: &Book) -> Book {
    let mut expected = Book::new();
    for (key, entry) in book.iter() {
        expected.insert(
            key.clone(),
            BookEntry {
                ply: Some(entry.ply.unwrap_or(1)),
                moves: entry.moves.clone(),
            },
        );
    }
    expected
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_text_book_reads_back_the_same(seeds in entry_seeds(24)) {
        let book = book_of(&seeds);
        let bytes = written_db(&book);
        let read = read_yaneuraou_db(Cursor::new(&bytes), &DbLimits::default());
        if book.is_empty() {
            prop_assert!(read.is_err());
            return Ok(());
        }
        let read = read.expect("書いた定跡は読める");
        prop_assert_eq!(&read.book, &with_ply_written(&book));
        prop_assert_eq!(read.dropped_fields, 0);
        prop_assert_eq!(written_db(&read.book), bytes);
    }

    #[test]
    fn the_sorted_reader_agrees_with_the_expanded_book(
        seeds in entry_seeds(24),
        others in entry_seeds(24),
    ) {
        let book = book_of(&seeds);
        prop_assume!(!book.is_empty());
        let mut sorted = SortedYaneuraouDb::new(Cursor::new(written_db(&book)), DbLimits::default())
            .expect("開ける");
        for (key, entry) in with_ply_written(&book).iter() {
            let found = sorted.find(key).expect("引ける");
            prop_assert_eq!(found.as_ref(), Some(entry));
        }
        // 別の種で作った局面のうち、この定跡にないものを引く。
        for (key, _) in book_of(&others).iter() {
            let found = sorted.find(key).expect("引ける");
            prop_assert_eq!(found.is_some(), book.get(key).is_some());
        }
    }

    /// `.ybb` は応手と回数を持たない。
    #[test]
    fn a_ybb_book_reads_back_the_same(seeds in entry_seeds(24), with_depth: bool) {
        let book = book_of(&seeds);
        let depth = if with_depth { YbbMoveDepth::Included } else { YbbMoveDepth::Omitted };
        let mut bytes = Vec::new();
        write_yaneuraou_ybb(&mut bytes, &book, depth).expect("書ける");
        let mut reader = YaneuraouYbb::new(Cursor::new(bytes)).expect("開ける");
        prop_assert_eq!(reader.position_count(), book.len() as u64);
        for (key, entry) in book.iter() {
            let expected = BookEntry {
                ply: Some(entry.ply.unwrap_or(1)),
                moves: entry
                    .moves
                    .iter()
                    .map(|m| BookMove {
                        usi_move: m.usi_move.clone(),
                        ponder: None,
                        value: Some(m.value.unwrap_or(0)),
                        depth: with_depth.then_some(m.depth.unwrap_or(0)),
                        count: None,
                    })
                    .collect(),
            };
            let found = reader.find(key).expect("引ける");
            prop_assert_eq!(found, Some(expected));
        }
    }
}
