use std::io::Cursor;

use oxshogi::{DoMoveOption, Position};

use super::*;
use crate::book::Book;
use crate::walk::{walk, BookWalkStop};
use crate::yaneuraou_db::{read_yaneuraou_db, write_yaneuraou_db, DbLimits, SortedYaneuraouDb};
use crate::yaneuraou_ybb::{write_yaneuraou_ybb, YaneuraouYbb, YbbMoveDepth};

/// 平手から `moves` を順に指した局面。
fn position_after(moves: &[&str]) -> Position {
    let mut position = Position::new();
    for usi in moves {
        let played = position.create_move_by_usi(usi).expect("文字列は正しい");
        assert!(
            position.do_move(played, DoMoveOption::default()),
            "指せる手"
        );
    }
    position
}

fn key_after(moves: &[&str]) -> BookKey {
    BookKey::from_position(&position_after(moves)).expect("鍵")
}

/// 平手から `moves` を指した局面を、先後を反転した鍵。
fn flipped_key_after(moves: &[&str]) -> BookKey {
    BookKey::from_position(&flipped_position(&position_after(moves))).expect("鍵")
}

fn entry(moves: Vec<BookMove>) -> BookEntry {
    BookEntry { ply: None, moves }
}

fn scored(usi_move: &str, ponder: &str, value: i32) -> BookMove {
    BookMove {
        usi_move: usi_move.to_string(),
        ponder: Some(ponder.to_string()),
        value: Some(value),
        depth: Some(20),
        count: Some(7),
    }
}

fn can_play(position: &Position, usi_move: &str) -> bool {
    let mut position = position.clone();
    position
        .create_move_by_usi(usi_move)
        .is_some_and(|played| position.do_move(played, DoMoveOption::default()))
}

/// 初手 7六歩 の後の後手番の局面を反転すると、後手が初手 3四歩 と指した先手番の局面になる。その局面にだけ候補手を持つ定跡。
fn book_with_black_to_move_only() -> Book {
    let mut book = Book::new();
    book.insert(
        flipped_key_after(&["7g7f"]),
        BookEntry {
            ply: Some(2),
            moves: vec![
                scored("2g2f", "8c8d", 30),
                BookMove {
                    ponder: None,
                    ..scored("3g3f", "", -12)
                },
            ],
        },
    );
    book
}

/// 3つの形式の読み手で同じ定跡を引く。展開した `Book`、並んだテキスト定跡、`.ybb`。
fn readers_of(book: &Book) -> Vec<(&'static str, Box<dyn BookReader>)> {
    let mut text = Vec::new();
    write_yaneuraou_db(&mut text, book).expect("書ける");
    let expanded = read_yaneuraou_db(Cursor::new(text.clone()), &DbLimits::default())
        .expect("読める")
        .book;
    let sorted = SortedYaneuraouDb::new(Cursor::new(text), DbLimits::default()).expect("開ける");
    let mut ybb = Vec::new();
    write_yaneuraou_ybb(&mut ybb, book, YbbMoveDepth::Included).expect("書ける");
    let ybb = YaneuraouYbb::new(Cursor::new(ybb)).expect("開ける");
    vec![
        ("db", Box::new(expanded)),
        ("sorted db", Box::new(sorted)),
        ("ybb", Box::new(ybb)),
    ]
}

#[test]
fn a_white_to_move_position_is_found_through_the_flipped_black_to_move_entry() {
    let white_to_move = position_after(&["7g7f"]);
    let key = BookKey::from_position(&white_to_move).expect("鍵");
    for (format, reader) in readers_of(&book_with_black_to_move_only()) {
        let hit = FlippedBook::new(reader)
            .find_hit(&key)
            .expect("引ける")
            .expect("反転して見つかる");
        assert!(hit.flipped, "{format}");
        let moves = &hit.entry.moves;
        assert_eq!(moves.len(), 2, "{format}");
        assert_eq!(moves[0].usi_move, "8c8d", "{format}");
        if format != "ybb" {
            // `.ybb` は応手を持たない。
            assert_eq!(moves[0].ponder.as_deref(), Some("2g2f"), "{format}");
        }
        assert_eq!(moves[0].value, Some(30), "{format}: 評価値はそのまま");
        assert_eq!(moves[0].depth, Some(20), "{format}");
        assert_eq!(moves[1].usi_move, "7c7d", "{format}");
        assert_eq!(moves[1].ponder, None, "{format}");
        assert_eq!(moves[1].value, Some(-12), "{format}");
        assert_eq!(hit.entry.ply, Some(2), "{format}");
        for book_move in moves {
            assert!(
                can_play(&white_to_move, &book_move.usi_move),
                "{format}: {} は後手番の局面で指せる",
                book_move.usi_move
            );
        }
    }
}

#[test]
fn the_count_survives_flipping_where_the_format_keeps_it() {
    let key = key_after(&["7g7f"]);
    let hit = FlippedBook::new(book_with_black_to_move_only())
        .find_hit(&key)
        .expect("引ける")
        .expect("反転して見つかる");
    assert_eq!(hit.entry.moves[0].count, Some(7));
}

#[test]
fn an_entry_found_as_is_is_returned_without_flipping() {
    let mut book = book_with_black_to_move_only();
    book.insert(key_after(&["7g7f"]), entry(vec![BookMove::new("3c3d")]));
    for (format, reader) in readers_of(&book) {
        let hit = FlippedBook::new(reader)
            .find_hit(&key_after(&["7g7f"]))
            .expect("引ける")
            .expect("見つかる");
        assert!(!hit.flipped, "{format}");
        assert_eq!(hit.entry.moves[0].usi_move, "3c3d", "{format}");
    }
}

#[test]
fn an_entry_without_moves_is_found_as_is_and_not_flipped() {
    let mut book = book_with_black_to_move_only();
    book.insert(key_after(&["7g7f"]), entry(Vec::new()));
    let hit = FlippedBook::new(book)
        .find_hit(&key_after(&["7g7f"]))
        .expect("引ける")
        .expect("見つかる");
    assert!(!hit.flipped);
    assert!(hit.entry.moves.is_empty());
}

#[test]
fn turned_off_it_finds_only_what_the_wrapped_reader_finds() {
    for (format, reader) in readers_of(&book_with_black_to_move_only()) {
        let mut flipped = FlippedBook::new(reader);
        flipped.set_enabled(false);
        assert!(!flipped.is_enabled());
        assert_eq!(
            flipped.find_hit(&key_after(&["7g7f"])).expect("引ける"),
            None,
            "{format}"
        );
        assert_eq!(
            flipped.find(&key_after(&["7g7f"])).expect("引ける"),
            None,
            "{format}"
        );
        assert_eq!(
            flipped
                .get_mut()
                .find(&key_after(&["7g7f"]))
                .expect("引ける"),
            None,
            "{format}: 中の読み手も見つけない"
        );
    }
}

#[test]
fn a_position_in_neither_orientation_is_not_found() {
    let found = FlippedBook::new(book_with_black_to_move_only())
        .find_hit(&key_after(&["2g2f"]))
        .expect("引ける");
    assert_eq!(found, None);
}

/// 先手番の局面だけを持つ定跡で、7六歩 3四歩 2六歩 8四歩 の線を辿る。後手番の2局面は、反転した局面の候補手で進む。
#[test]
fn walk_continues_through_positions_found_by_flipping() {
    let line = ["7g7f", "3c3d", "2g2f", "8c8d"];
    let mut book = Book::new();
    book.insert(key_after(&[]), entry(vec![BookMove::new("7g7f")]));
    book.insert(
        flipped_key_after(&line[..1]),
        entry(vec![BookMove::new(flipped_usi_move("3c3d"))]),
    );
    book.insert(key_after(&line[..2]), entry(vec![BookMove::new("2g2f")]));
    book.insert(
        flipped_key_after(&line[..3]),
        entry(vec![BookMove::new(flipped_usi_move("8c8d"))]),
    );
    let start = key_after(&[]);
    for (format, reader) in readers_of(&book) {
        let mut flipped = FlippedBook::new(reader);
        let walked = walk(&mut flipped, &start, &["7g7f"]).expect("辿れる");
        assert_eq!(walked[0].plies, 4, "{format}");
        assert_eq!(walked[0].stopped, BookWalkStop::OutOfBook, "{format}");

        flipped.set_enabled(false);
        let walked = walk(&mut flipped, &start, &["7g7f"]).expect("辿れる");
        assert_eq!(walked[0].plies, 1, "{format}: 切ると1手で行き止まり");
    }
}

#[test]
fn flipping_turns_the_board_and_swaps_the_sides_and_hands() {
    let key: BookKey = "k8/9/9/9/9/9/9/7+B1/8K b 2Pg 1".parse().expect("鍵");
    let position = key.to_position().expect("局面");
    let flipped = BookKey::from_position(&flipped_position(&position)).expect("鍵");
    assert_eq!(flipped.as_str(), "k8/1+b7/9/9/9/9/9/9/8K w G2p");
    let twice =
        BookKey::from_position(&flipped_position(&flipped_position(&position))).expect("鍵");
    assert_eq!(twice, key);
}

#[test]
fn a_usi_move_is_turned_square_by_square() {
    let cases = [
        ("7g7f", "3c3d"),
        ("8h2b+", "2b8h+"),
        ("P*5e", "P*5e"),
        ("R*1a", "R*9i"),
        ("9a1i", "1i9a"),
        ("resign", "resign"),
        ("win", "win"),
        ("", ""),
    ];
    for (usi_move, expected) in cases {
        assert_eq!(flipped_usi_move(usi_move), expected, "{usi_move}");
    }
}
