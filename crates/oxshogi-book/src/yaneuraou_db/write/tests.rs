use super::*;
use crate::yaneuraou_db::{read_yaneuraou_db, DbLimits};
use crate::{BookEntry, BookKey};
use std::io::Cursor;

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
const AFTER_7G7F: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2";

fn key(sfen: &str) -> BookKey {
    sfen.parse().expect("鍵にできる")
}

fn sample() -> Book {
    let mut book = Book::new();
    book.insert(
        key(HIRATE),
        BookEntry {
            ply: Some(1),
            moves: vec![
                BookMove {
                    usi_move: "7g7f".to_string(),
                    ponder: Some("3c3d".to_string()),
                    value: Some(50),
                    depth: Some(32),
                    count: Some(1234),
                },
                BookMove::new("2g2f"),
            ],
        },
    );
    book.insert(
        key(AFTER_7G7F),
        BookEntry {
            ply: None,
            moves: vec![],
        },
    );
    book
}

fn written(book: &Book) -> String {
    let mut out = Vec::new();
    write_yaneuraou_db(&mut out, book).expect("書ける");
    String::from_utf8(out).expect("UTF-8")
}

/// 見出し・申告・鍵の順の局面・無い欄の `none` を書く。手数の無い局面は 1 と書く。
#[test]
fn writes_the_header_the_count_and_the_positions_in_key_order() {
    assert_eq!(
        written(&sample()),
        "#YANEURAOU-DB2016 1.00\n\
         # NOE:2\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 1\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1\n\
         7g7f 3c3d 50 32 1234\n\
         2g2f none none none none\n"
    );
}

/// 書いて読み戻すと同じ定跡になる（手数の無い局面は手数 1 になる）。
#[test]
fn a_written_book_reads_back_the_same() {
    let book = sample();
    let read =
        read_yaneuraou_db(Cursor::new(written(&book)), &DbLimits::default()).expect("読める");
    let mut expected = book;
    if let Some(entry) = expected.get(&key(AFTER_7G7F)).cloned() {
        expected.insert(
            key(AFTER_7G7F),
            BookEntry {
                ply: Some(1),
                ..entry
            },
        );
    }
    assert_eq!(read.book, expected);
    assert_eq!(read.dropped_fields, 0);
}

/// 読み戻せない指し手と応手は書かない。
#[test]
fn a_move_that_cannot_be_read_back_is_not_written() {
    for (usi_move, ponder) in [
        ("none", None),
        ("resign", None),
        ("7g 7f", None),
        ("7g7f\n", None),
        ("", None),
        ("7g7f", Some("これは指し手ではない")),
        ("7g7f", Some("None")),
    ] {
        let mut book = Book::new();
        book.insert(
            key(HIRATE),
            BookEntry {
                ply: Some(1),
                moves: vec![BookMove {
                    ponder: ponder.map(str::to_string),
                    ..BookMove::new(usi_move)
                }],
            },
        );
        let err = write_yaneuraou_db(Vec::new(), &book).expect_err("書けないはず");
        assert!(
            matches!(err, BookError::Unwritable(UnwritableError::Move(_))),
            "{usi_move:?} {ponder:?}"
        );
    }
}
