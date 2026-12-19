//! ShogiGUI が書いた `.sbk`（`tests/data/shogigui01.sbk`・`shogigui02.sbk`、出所は `tests/data/README.md`）を読み、書いて読み戻す。
//!
//! 局面の SFEN は先頭の局面にしか無く、ほかの局面は指し手で辿って決める。指し手の 32 ビットを読み誤ると、指せない手で
//! 辿れなくなり、局面を決められない局面が出る。

use std::io::Cursor;

use oxshogi::Position;
use oxshogi_book::{
    read_shogigui_sbk, walk, write_shogigui_sbk, BookKey, BookMove, BookWalkStop,
    DEFAULT_MAX_EXPANDED_BYTES,
};

const SHOGIGUI_01: &[u8] = include_bytes!("data/shogigui01.sbk");
const SHOGIGUI_02: &[u8] = include_bytes!("data/shogigui02.sbk");

fn hirate() -> BookKey {
    BookKey::from_position(&Position::new()).expect("平手")
}

#[test]
fn every_state_shogigui_wrote_is_placed_from_hirate() {
    for (file, states, moves) in [(SHOGIGUI_01, 69, 69), (SHOGIGUI_02, 132, 142)] {
        let expanded =
            read_shogigui_sbk(Cursor::new(file), DEFAULT_MAX_EXPANDED_BYTES).expect("読める");
        assert_eq!(expanded.unplaced_states, 0);
        assert_eq!(expanded.book.len(), states);
        let move_count: usize = expanded
            .book
            .iter()
            .map(|(_, entry)| entry.moves.len())
            .sum();
        assert_eq!(move_count, moves);
    }
}

#[test]
fn the_hirate_moves_and_weights_are_read_in_file_order() {
    let mut book = read_shogigui_sbk(Cursor::new(SHOGIGUI_01), DEFAULT_MAX_EXPANDED_BYTES)
        .expect("読める")
        .book;
    let entry = book.get(&hirate()).expect("載っている");
    assert_eq!(entry.ply, None);
    assert_eq!(
        entry.moves,
        vec![
            BookMove {
                count: Some(1),
                ..BookMove::new("2g2f")
            },
            BookMove {
                count: Some(1),
                ..BookMove::new("7g7f")
            },
        ]
    );
    // 先頭の手を辿ると、定跡の末端の局面（ShogiGUI が指し手の無い局面として書く）で止まる。
    let lines = walk(&mut book, &hirate(), &["2g2f", "7g7f"]).expect("辿れる");
    assert!(lines
        .iter()
        .all(|line| line.stopped == BookWalkStop::OutOfBook && line.plies > 1));
}

#[test]
fn a_book_shogigui_wrote_is_written_and_read_back_the_same() {
    for file in [SHOGIGUI_01, SHOGIGUI_02] {
        let book = read_shogigui_sbk(Cursor::new(file), DEFAULT_MAX_EXPANDED_BYTES)
            .expect("読める")
            .book;
        let mut written = Vec::new();
        write_shogigui_sbk(&mut written, &book).expect("書ける");
        let read_back = read_shogigui_sbk(Cursor::new(&written), DEFAULT_MAX_EXPANDED_BYTES)
            .expect("読み戻せる");
        assert_eq!(read_back.unplaced_states, 0);
        assert_eq!(read_back.book, book);
    }
}
