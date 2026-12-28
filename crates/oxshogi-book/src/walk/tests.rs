//! `an_illegal_move_in_the_book_stops_the_line` より前は、obs-shogi の `src-tauri/src/book/walk.rs` のテストを移したもの
//! （版 `8645ca30`）。以降は oxshogi-book で加えた。

use std::io::Cursor;

use oxshogi::{DoMoveOption, Position};

use super::*;
use crate::book::{Book, BookEntry, BookMove};
use crate::yaneuraou_db::{write_yaneuraou_db, DbLimits, SortedYaneuraouDb};
use crate::yaneuraou_ybb::{write_yaneuraou_ybb, YaneuraouYbb, YbbMoveDepth};

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

fn key(sfen: &str) -> BookKey {
    sfen.parse().expect("鍵")
}

fn entry(moves: Vec<BookMove>) -> BookEntry {
    BookEntry { ply: None, moves }
}

/// 平手から `moves` を順に指した局面の鍵。
fn key_after(moves: &[&str]) -> BookKey {
    let mut position = Position::new();
    for usi in moves {
        let played = position.create_move_by_usi(usi).expect("文字列は正しい");
        assert!(
            position.do_move(played, DoMoveOption::default()),
            "指せる手"
        );
    }
    BookKey::from_position(&position).expect("鍵")
}

/// 平手から `moves` を順に指す途中の各局面に、次の手だけを載せた定跡。最後の手を指した後の局面は載せない。
fn book_along(moves: &[&str]) -> Book {
    let mut book = Book::new();
    for i in 0..moves.len() {
        book.insert(key_after(&moves[..i]), entry(vec![BookMove::new(moves[i])]));
    }
    book
}

fn walk_one<B: BookReader + ?Sized>(book: &mut B, first: &str) -> BookLine {
    let lines = walk(book, &key(HIRATE), &[first]).expect("辿れる");
    lines.into_iter().next().expect("1本返る")
}

#[test]
fn counts_the_plies_until_the_book_runs_out() {
    let walked = walk_one(&mut book_along(&["7g7f", "3c3d", "2g2f"]), "7g7f");
    assert_eq!(walked.plies, 3);
    assert_eq!(walked.stopped, BookWalkStop::OutOfBook);
}

#[test]
fn a_move_the_book_does_not_continue_is_one_ply() {
    let walked = walk_one(&mut book_along(&["7g7f", "3c3d"]), "2g2f");
    assert_eq!(walked.plies, 1);
    assert_eq!(walked.stopped, BookWalkStop::OutOfBook);
}

#[test]
fn a_move_that_does_not_apply_is_reported_as_broken() {
    // ５五に駒はない。
    let walked = walk_one(&mut book_along(&["7g7f"]), "5e5f");
    assert_eq!(walked.plies, 0);
    assert_eq!(walked.stopped, BookWalkStop::BrokenMove);
}

#[test]
fn a_book_that_loops_stops_at_the_cap() {
    let walked = walk_one(&mut book_along(&["7i6h", "3a4b", "6h7i", "4b3a"]), "7i6h");
    assert_eq!(walked.plies, MAX_WALK_PLIES);
    assert_eq!(walked.stopped, BookWalkStop::DepthCap);
}

/// 先頭の 3c3d の後は定跡になく、2番目の 8c8d だけに続きがある。
#[test]
fn the_order_the_book_wrote_decides_the_line() {
    let mut book = Book::new();
    book.insert(key_after(&[]), entry(vec![BookMove::new("7g7f")]));
    book.insert(
        key_after(&["7g7f"]),
        entry(vec![
            BookMove {
                value: Some(10),
                ..BookMove::new("3c3d")
            },
            BookMove {
                value: Some(999),
                ..BookMove::new("8c8d")
            },
        ]),
    );
    book.insert(
        key_after(&["7g7f", "8c8d"]),
        entry(vec![BookMove::new("2g2f")]),
    );
    assert_eq!(walk_one(&mut book, "7g7f").plies, 2);
}

#[test]
fn every_candidate_comes_back_in_the_order_it_was_given() {
    let mut book = book_along(&["7g7f", "3c3d"]);
    let lines = walk(&mut book, &key(HIRATE), &["5e5f", "7g7f", "2g2f"]).expect("辿れる");
    assert_eq!(
        lines
            .iter()
            .map(|l| l.usi_move.as_str())
            .collect::<Vec<_>>(),
        ["5e5f", "7g7f", "2g2f"]
    );
    assert_eq!(
        lines.iter().map(|l| l.stopped).collect::<Vec<_>>(),
        [
            BookWalkStop::BrokenMove,
            BookWalkStop::OutOfBook,
            BookWalkStop::OutOfBook
        ]
    );
}

/// obs-shogi のテストの `P*5e` は二歩になるため、歩のない9筋に変えた。
#[test]
fn a_drop_by_white_is_walked_with_whites_hand() {
    // 後手番で、後手が持ち駒に歩を1枚持つ。
    let start = key("lnsgkgsnl/1r5b1/1pppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w p 1");
    let mut book = Book::new();
    book.insert(start.clone(), entry(vec![BookMove::new("P*9e")]));
    let lines = walk(&mut book, &start, &["P*9e"]).expect("辿れる");
    assert_eq!(
        lines,
        [BookLine {
            usi_move: "P*9e".to_string(),
            plies: 1,
            stopped: BookWalkStop::OutOfBook,
        }]
    );
}

/// 二歩と、自分の玉に王手がかかる手。obs-shogi の使う `shogi_core` の `make_move` は合法手かどうかを検査しないため、
/// obs-shogi ではこの手でも先に進む。
#[test]
fn an_illegal_move_in_the_book_stops_the_line() {
    let nifu = key("lnsgkgsnl/1r5b1/1pppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w p 1");
    let lines = walk(&mut Book::new(), &nifu, &["P*5e"]).expect("辿れる");
    assert_eq!(
        (lines[0].plies, lines[0].stopped),
        (0, BookWalkStop::BrokenMove)
    );

    // ５九の玉の前の金を動かすと、５二の飛車の利きが玉に届く。
    let pinned = key("4k4/4r4/9/9/9/9/9/4G4/4K4 b - 1");
    let lines = walk(&mut Book::new(), &pinned, &["5h4h", "5h4g", "5h5g"]).expect("辿れる");
    let stopped: Vec<_> = lines
        .iter()
        .map(|line| (line.plies, line.stopped))
        .collect();
    assert_eq!(
        stopped,
        [
            (0, BookWalkStop::BrokenMove),
            (0, BookWalkStop::BrokenMove),
            (1, BookWalkStop::OutOfBook)
        ]
    );
}

#[test]
fn every_format_walks_the_same_lines() {
    let mut book = book_along(&["7g7f", "3c3d", "2g2f", "8c8d", "2f2e"]);
    let asked = ["7g7f", "2g2f", "5e5f"];
    let expected = walk(&mut book, &key(HIRATE), &asked).expect("辿れる");
    assert_eq!(expected[0].plies, 5);

    let mut text = Vec::new();
    write_yaneuraou_db(&mut text, &book).expect("書ける");
    let mut sorted =
        SortedYaneuraouDb::new(Cursor::new(text), DbLimits::default()).expect("開ける");
    assert_eq!(
        walk(&mut sorted, &key(HIRATE), &asked).expect("辿れる"),
        expected
    );

    let mut ybb = Vec::new();
    write_yaneuraou_ybb(&mut ybb, &book, YbbMoveDepth::Omitted).expect("書ける");
    let mut binary: Box<dyn BookReader> =
        Box::new(YaneuraouYbb::new(Cursor::new(ybb)).expect("開ける"));
    assert_eq!(
        walk(&mut binary, &key(HIRATE), &asked).expect("辿れる"),
        expected
    );
}

#[test]
fn a_failure_of_the_book_is_returned() {
    struct Failing;
    impl BookReader for Failing {
        fn find(&mut self, _: &BookKey) -> Result<Option<BookEntry>, BookError> {
            Err(BookError::NoPositions)
        }
    }
    assert!(matches!(
        walk(&mut Failing, &key(HIRATE), &["7g7f"]),
        Err(BookError::NoPositions)
    ));
}

/// `Position` は、持ち駒に玉がなくても、玉を打つ手を受け入れる。
#[test]
fn a_king_drop_breaks_only_its_own_line() {
    let mut book = book_along(&["7g7f"]);
    let lines = walk(&mut book, &key(HIRATE), &["K*5e", "k*5e", "7g7f"]).expect("辿れる");
    let stopped: Vec<_> = lines
        .iter()
        .map(|line| (line.plies, line.stopped))
        .collect();
    assert_eq!(
        stopped,
        [
            (0, BookWalkStop::BrokenMove),
            (0, BookWalkStop::BrokenMove),
            (1, BookWalkStop::OutOfBook)
        ]
    );
}

#[test]
fn a_king_drop_written_in_the_book_stops_the_line() {
    let mut book = book_along(&["7g7f", "k*5e"]);
    let walked = walk_one(&mut book, "7g7f");
    assert_eq!(
        (walked.plies, walked.stopped),
        (1, BookWalkStop::BrokenMove)
    );
}

/// この局面では、玉を打っても駒が1組に収まり、鍵を作れる。
#[test]
fn a_king_drop_is_broken_even_where_that_side_has_no_king() {
    let no_white_king = key("9/9/9/9/9/9/9/9/4K4 w - 1");
    let lines = walk(&mut Book::new(), &no_white_king, &["k*5e"]).expect("辿れる");
    assert_eq!(
        (lines[0].plies, lines[0].stopped),
        (0, BookWalkStop::BrokenMove)
    );
}
