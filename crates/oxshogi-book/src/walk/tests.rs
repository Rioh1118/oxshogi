//! 前半は obs-shogi の `src-tauri/src/book/walk.rs` のテストを移したもの（版 `8645ca30`）。定跡は展開した `Book` で作る。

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

/// 平手から `moves` を順に指した各局面へ、その次の手だけを載せた定跡。最後の手を指した先には何も載らないので、そこが
/// 定跡の切れ目になる。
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

/// 定跡が切れた所までの手数を、最初の手を含めて数える。
#[test]
fn counts_the_plies_until_the_book_runs_out() {
    let walked = walk_one(&mut book_along(&["7g7f", "3c3d", "2g2f"]), "7g7f");
    assert_eq!(walked.plies, 3);
    assert_eq!(walked.stopped, BookWalkStop::OutOfBook);
}

/// 定跡に続きの無い手は1手で終わる（行き止まり）。
#[test]
fn a_move_the_book_does_not_continue_is_one_ply() {
    let walked = walk_one(&mut book_along(&["7g7f", "3c3d"]), "2g2f");
    assert_eq!(walked.plies, 1);
    assert_eq!(walked.stopped, BookWalkStop::OutOfBook);
}

/// その局面で指せない手は、手数 0 の壊れた線として返る。失敗にすると、1行壊れているだけの定跡で表が丸ごと消える。
#[test]
fn a_move_that_does_not_apply_is_reported_as_broken() {
    // 5五に駒は無い
    let walked = walk_one(&mut book_along(&["7g7f"]), "5e5f");
    assert_eq!(walked.plies, 0);
    assert_eq!(walked.stopped, BookWalkStop::BrokenMove);
}

/// 循環する定跡でも止まり、止まった理由が切れ目と区別できる。
#[test]
fn a_book_that_loops_stops_at_the_cap() {
    let walked = walk_one(&mut book_along(&["7i6h", "3a4b", "6h7i", "4b3a"]), "7i6h");
    assert_eq!(walked.plies, MAX_WALK_PLIES);
    assert_eq!(walked.stopped, BookWalkStop::DepthCap);
}

/// 辿る先は、定跡が並べた順の先頭。分かれ目は1手目を指した後に置く（辿り始めの手は呼び出し側が渡すので）。先頭
/// （3c3d）はそこで切れ、2番目（8c8d）だけが続きを持つので、評価値で選び直す実装は長い方を返して落ちる。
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

/// 渡した並びのまま、手の文字列を添えて返る。1本が壊れていても他は返る。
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

/// 後手番の局面で、後手が打つ手を辿れる。打つ手の文字列には手番が現れないので、手番を取り違えるとここで落ちる。
/// obs-shogi のテストは `P*5e`（後手の歩が5筋にある二歩）を打っていたので、歩の無い9筋に替えた。
#[test]
fn a_drop_by_white_is_walked_with_whites_hand() {
    // 後手番。後手の持ち駒に歩が1枚（9筋の歩を1枚減らして18枚に収めてある）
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

// ここから下は oxshogi-book で足したテスト。

/// 反則の手（二歩、自分の玉に王手が残る手）は、指せない手として止まる。obs-shogi が局面を進める `shogi_core` の
/// `make_move` は合法かを見ないので、obs-shogi ではここで進む。
#[test]
fn an_illegal_move_in_the_book_stops_the_line() {
    let nifu = key("lnsgkgsnl/1r5b1/1pppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w p 1");
    let lines = walk(&mut Book::new(), &nifu, &["P*5e"]).expect("辿れる");
    assert_eq!(
        (lines[0].plies, lines[0].stopped),
        (0, BookWalkStop::BrokenMove)
    );

    // 5九の玉の前の金を動かすと、5二の飛車の利きが玉に通る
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

/// 形式によらず同じ線を辿る。並んだテキスト定跡と `.ybb` に書いた定跡でも、展開した定跡と同じ結果になる。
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

/// 引いて返った失敗は、そのまま返す。`None` に丸めない。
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

/// 玉を打つ手は、持ち駒に玉が無くても `Position` が通す。辿ると3枚目の玉ができて鍵にできないので、その線だけを指せない手
/// として止め、ほかの候補手は辿る。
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

/// 定跡に書かれた手が玉を打つ手なら、そこで線が止まる。
#[test]
fn a_king_drop_written_in_the_book_stops_the_line() {
    let mut book = book_along(&["7g7f", "k*5e"]);
    let walked = walk_one(&mut book, "7g7f");
    assert_eq!(
        (walked.plies, walked.stopped),
        (1, BookWalkStop::BrokenMove)
    );
}

/// 片方の玉が無い局面では、玉を打っても駒は1組に収まり鍵にできる。それでも指せない手として止める。
#[test]
fn a_king_drop_is_broken_even_where_that_side_has_no_king() {
    let no_white_king = key("9/9/9/9/9/9/9/9/4K4 w - 1");
    let lines = walk(&mut Book::new(), &no_white_king, &["k*5e"]).expect("辿れる");
    assert_eq!(
        (lines[0].plies, lines[0].stopped),
        (0, BookWalkStop::BrokenMove)
    );
}
