//! バイト列を組み立てて読み書きする。ShogiGUI が書いた `.sbk` は `tests/data/`（出所は `tests/data/README.md`）。

use std::io::Cursor;

use oxshogi::Position;

use super::move32::{sbk_move_of, usi_of_sbk_move};
use super::read::{place_states, read_states};
use super::wire::{Fields, Message, Value};
use super::*;
use crate::book::{Book, BookEntry, BookMove};
use crate::error::{BookError, InvalidSbkError, UnwritableError};
use crate::key::BookKey;
use crate::DEFAULT_MAX_EXPANDED_BYTES;

const SHOGIGUI_01: &[u8] = include_bytes!("../../tests/data/shogigui01.sbk");
const SHOGIGUI_02: &[u8] = include_bytes!("../../tests/data/shogigui02.sbk");

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
const AFTER_7G7F: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2";

/// 7g7f の 32 ビット（ShogiGUI が `shogigui01.sbk` に書いた値）。
const MOVE_7G7F: u32 = 0x0100_7677;
/// 3c3d（後手の歩）。同じファイルの値。
const MOVE_3C3D: u32 = 0x9100_3433;

fn key(sfen: &str) -> BookKey {
    sfen.parse().expect("鍵")
}

struct MoveSpec {
    raw: u32,
    weight: i32,
    next: i32,
}

fn state_bytes(id: i32, position: Option<&str>, moves: &[MoveSpec]) -> Vec<u8> {
    let mut state = Message::default();
    state.int32(STATE_ID, id);
    if let Some(position) = position {
        state.bytes(STATE_POSITION, position.as_bytes());
    }
    for spec in moves {
        let mut sbk_move = Message::default();
        sbk_move.int32(MOVE_MOVE, spec.raw as i32);
        sbk_move.int32(MOVE_WEIGHT, spec.weight);
        sbk_move.int32(MOVE_NEXT_STATE_ID, spec.next);
        state.bytes(STATE_MOVES, &sbk_move.into_bytes());
    }
    state.into_bytes()
}

fn sbk_of(states: &[Vec<u8>]) -> Vec<u8> {
    let mut sbook = Message::default();
    for state in states {
        sbook.bytes(BOOK_STATES, state);
    }
    sbook.into_bytes()
}

fn read(bytes: &[u8]) -> Result<ExpandedSbk, BookError> {
    read_shogigui_sbk(Cursor::new(bytes), DEFAULT_MAX_EXPANDED_BYTES)
}

fn write(book: &Book) -> Result<Vec<u8>, BookError> {
    let mut bytes = Vec::new();
    write_shogigui_sbk(&mut bytes, book)?;
    Ok(bytes)
}

// 指し手の 32 ビット。

#[test]
fn board_moves_promotions_and_drops_are_read() {
    assert_eq!(usi_of_sbk_move(MOVE_7G7F).as_deref(), Some("7g7f"));
    assert_eq!(usi_of_sbk_move(MOVE_3C3D).as_deref(), Some("3c3d"));
    // 2二の後手の角が 8八の角を取って成る（ShogiGUI の値）。
    assert_eq!(usi_of_sbk_move(0x9668_8822).as_deref(), Some("2b8h+"));
    // 打つ手は、元の升が 0 で、駒の番号が打つ駒。
    let drops: Vec<_> = (1..=7)
        .map(|piece| usi_of_sbk_move((piece << 24) | 0x5500).expect("打つ手"))
        .collect();
    assert_eq!(
        drops,
        ["P*5e", "L*5e", "N*5e", "S*5e", "G*5e", "B*5e", "R*5e"]
    );
}

#[test]
fn values_that_are_not_moves_are_refused() {
    let not_moves = [
        0,           // 行き先が盤の外
        0x0100_7a77, // 行き先の段が 10
        0x0100_7777, // 元と行き先が同じ
        0x0100_7607, // 元の段だけが 0
        0x0800_5500, // 玉を打つ
        0x0108_5500, // 成って打つ
        0x0000_5500, // 打つ駒の番号が 0
    ];
    for raw in not_moves {
        assert_eq!(usi_of_sbk_move(raw), None, "{raw:#010x}");
    }
}

/// 書き手の指し手の値が、ShogiGUI が書いた値と同じ。動かす駒・取った駒・成り・後手の印を、局面から正しく求めている。
#[test]
fn the_writer_encodes_moves_as_shogigui_does() {
    for file in [SHOGIGUI_01, SHOGIGUI_02] {
        let states = read_states(file, DEFAULT_MAX_EXPANDED_BYTES).expect("読める");
        let positions = place_states(&states).expect("決まる");
        let mut compared = 0;
        let mut index = 0;
        for field in Fields::new(file, 0) {
            let field = field.expect("読める");
            let (BOOK_STATES, Value::Bytes(state)) = (field.number, field.value) else {
                continue;
            };
            let position = positions[index].as_ref().expect("局面が決まる");
            for state_field in Fields::new(state, 0) {
                let state_field = state_field.expect("読める");
                let (STATE_MOVES, Value::Bytes(sbk_move)) = (state_field.number, state_field.value)
                else {
                    continue;
                };
                let raw = Fields::new(sbk_move, 0)
                    .map(|f| f.expect("読める"))
                    .find(|f| f.number == MOVE_MOVE)
                    .and_then(|f| f.int32())
                    .expect("指し手") as u32;
                let usi = usi_of_sbk_move(raw).expect("読める");
                assert_eq!(sbk_move_of(position, &usi), Some(raw), "{usi}");
                compared += 1;
            }
            index += 1;
        }
        assert!(compared > 60, "{compared}");
    }
}

// 符号化。

#[test]
fn a_negative_int32_is_written_in_ten_bytes_and_read_back() {
    let mut message = Message::default();
    message.int32(MOVE_NEXT_STATE_ID, -1);
    let bytes = message.into_bytes();
    assert_eq!(bytes.len(), 1 + 10);
    let field = Fields::new(&bytes, 0).next().expect("欄").expect("読める");
    assert_eq!(field.int32(), Some(-1));
}

// 読む。

#[test]
fn the_first_state_without_a_position_is_hirate_and_children_are_placed_by_moves() {
    let bytes = sbk_of(&[
        state_bytes(
            0,
            None,
            &[MoveSpec {
                raw: MOVE_7G7F,
                weight: 3,
                next: 1,
            }],
        ),
        state_bytes(
            1,
            None,
            &[MoveSpec {
                raw: MOVE_3C3D,
                weight: 0,
                next: NO_NEXT_STATE,
            }],
        ),
    ]);
    let expanded = read(&bytes).expect("読める");
    assert_eq!(expanded.unplaced_states, 0);
    assert_eq!(
        expanded.book.get(&key(HIRATE)),
        Some(&BookEntry {
            ply: None,
            moves: vec![BookMove {
                count: Some(3),
                ..BookMove::new("7g7f")
            }],
        })
    );
    // 0 以下の Weight は回数無し。
    assert_eq!(
        expanded.book.get(&key(AFTER_7G7F)).map(|e| &e.moves),
        Some(&vec![BookMove::new("3c3d")])
    );
}

/// SFEN が無く、どこからも着けない局面と、指せない手の先にしか無い局面は捨て、数える。
#[test]
fn states_that_cannot_be_placed_are_counted() {
    // 7g7f の後の局面で、もう一度 7g7f は指せない。
    let bytes = sbk_of(&[
        state_bytes(
            0,
            Some(AFTER_7G7F),
            &[MoveSpec {
                raw: MOVE_7G7F,
                weight: 1,
                next: 1,
            }],
        ),
        state_bytes(1, None, &[]),
        state_bytes(2, None, &[]),
    ]);
    let expanded = read(&bytes).expect("読める");
    assert_eq!(expanded.unplaced_states, 2);
    assert_eq!(expanded.book.len(), 1);
}

/// 作れても指せない手（手番でない側の駒を動かす）の先の局面は、決めずに捨てる。
#[test]
fn a_state_behind_an_illegal_move_is_not_placed() {
    let bytes = sbk_of(&[
        state_bytes(
            0,
            Some(HIRATE),
            &[MoveSpec {
                raw: MOVE_3C3D,
                weight: 1,
                next: 1,
            }],
        ),
        state_bytes(1, None, &[]),
    ]);
    let expanded = read(&bytes).expect("読める");
    assert_eq!(expanded.unplaced_states, 1);
    assert_eq!(expanded.book.len(), 1);
}

/// 同じ局面を表す局面が2つあれば、並びの先の方を残す。
#[test]
fn the_earlier_of_two_states_of_the_same_position_is_kept() {
    let bytes = sbk_of(&[
        state_bytes(
            0,
            Some(HIRATE),
            &[MoveSpec {
                raw: MOVE_7G7F,
                weight: 1,
                next: NO_NEXT_STATE,
            }],
        ),
        state_bytes(1, Some(HIRATE), &[]),
    ]);
    let expanded = read(&bytes).expect("読める");
    assert_eq!(expanded.book.len(), 1);
    assert_eq!(
        expanded.book.get(&key(HIRATE)).map(|e| e.moves.len()),
        Some(1)
    );
}

/// 上限は局面と指し手の両方で数え、超えた局面が始まる位置を返す。
#[test]
fn a_book_beyond_the_expanded_limit_is_too_large() {
    let one_move = [MoveSpec {
        raw: MOVE_7G7F,
        weight: 1,
        next: NO_NEXT_STATE,
    }];
    let first = state_bytes(0, Some(HIRATE), &one_move);
    let bytes = sbk_of(&[first.clone(), state_bytes(1, Some(AFTER_7G7F), &[])]);
    // 1 局面と 1 手（350 + 160 バイト）までは読める。
    let second_state_offset = 2 + first.len() as u64;
    for (max, expected) in [
        (349, Some(0)),
        (509, Some(0)),
        (859, Some(second_state_offset)),
        (860, None),
    ] {
        let result = read_shogigui_sbk(Cursor::new(&bytes), max);
        match expected {
            Some(read_bytes) => assert!(
                matches!(result, Err(BookError::TooLarge { read_bytes: at }) if at == read_bytes),
                "{max}: {result:?}"
            ),
            None => assert!(result.is_ok(), "{max}: {result:?}"),
        }
    }
}

#[test]
fn an_empty_file_is_an_empty_book() {
    let expanded = read(&[]).expect("読める");
    assert!(expanded.book.is_empty());
    assert_eq!(expanded.unplaced_states, 0);
}

fn assert_invalid(bytes: &[u8], expected: InvalidSbkError) {
    match read(bytes) {
        Err(BookError::InvalidSbk(reason)) => assert_eq!(reason, expected),
        other => panic!("{expected:?} を期待した: {other:?}"),
    }
}

#[test]
fn a_truncated_file_is_malformed() {
    let mut bytes = sbk_of(&[state_bytes(0, Some(HIRATE), &[])]);
    bytes.pop();
    assert_invalid(&bytes, InvalidSbkError::Malformed { offset: 0 });
}

#[test]
fn an_id_that_differs_from_the_index_is_refused() {
    let bytes = sbk_of(&[
        state_bytes(0, Some(HIRATE), &[]),
        state_bytes(5, Some(HIRATE), &[]),
    ]);
    assert_invalid(&bytes, InvalidSbkError::IdMismatch { state: 1 });
}

#[test]
fn a_next_state_outside_the_states_is_refused() {
    for next in [1, -2] {
        let bytes = sbk_of(&[state_bytes(
            0,
            Some(HIRATE),
            &[MoveSpec {
                raw: MOVE_7G7F,
                weight: 1,
                next,
            }],
        )]);
        assert_invalid(&bytes, InvalidSbkError::NextStateOutOfRange { state: 0 });
    }
}

#[test]
fn an_unreadable_move_is_refused() {
    let bytes = sbk_of(&[state_bytes(
        0,
        Some(HIRATE),
        &[MoveSpec {
            raw: 0x0100_7777,
            weight: 1,
            next: NO_NEXT_STATE,
        }],
    )]);
    assert_invalid(
        &bytes,
        InvalidSbkError::InvalidMove {
            state: 0,
            raw: 0x0100_7777,
        },
    );
}

#[test]
fn an_unreadable_position_is_refused() {
    let bytes = sbk_of(&[state_bytes(0, Some("not a position"), &[])]);
    assert!(
        matches!(
            read(&bytes),
            Err(BookError::InvalidSbk(InvalidSbkError::InvalidPosition {
                state: 0,
                ..
            }))
        ),
        "{:?}",
        read(&bytes)
    );
}

// 書く。

/// 局面の SFEN と、候補手（指し手と回数）の並び。
type EntrySpec<'a> = (&'a str, &'a [(&'a str, Option<u64>)]);

fn book_of(entries: &[EntrySpec<'_>]) -> Book {
    let mut book = Book::new();
    for (sfen, moves) in entries {
        let moves = moves
            .iter()
            .map(|(usi, count)| BookMove {
                count: *count,
                ..BookMove::new(*usi)
            })
            .collect();
        book.insert(key(sfen), BookEntry { ply: None, moves });
    }
    book
}

#[test]
fn a_written_book_is_read_back_the_same_with_links_between_positions() {
    let book = book_of(&[
        (HIRATE, &[("7g7f", Some(5)), ("2g2f", None)]),
        (AFTER_7G7F, &[("3c3d", Some(1))]),
    ]);
    let bytes = write(&book).expect("書ける");
    let expanded = read(&bytes).expect("読める");
    assert_eq!(expanded.book, book);
    assert_eq!(expanded.unplaced_states, 0);

    // 7g7f の先は定跡にある局面の Id、2g2f の先は -1。
    let states = read_states(&bytes, DEFAULT_MAX_EXPANDED_BYTES).expect("読める");
    let state_of = |sfen: &str| {
        states
            .iter()
            .position(|state| state.position.as_deref().map(key) == Some(key(sfen)))
            .expect("局面がある")
    };
    let (hirate_state, after_state) = (state_of(HIRATE), state_of(AFTER_7G7F));
    let nexts: Vec<_> = states[hirate_state].moves.iter().map(|m| m.next).collect();
    assert_eq!(nexts, [Some(after_state), None]);
}

#[test]
fn a_move_that_cannot_be_made_is_refused_before_writing() {
    let book = book_of(&[(HIRATE, &[("7g7f", None), ("5e5d", None)])]);
    let mut bytes = Vec::new();
    let err = write_shogigui_sbk(&mut bytes, &book).expect_err("書けない");
    assert!(
        matches!(err, BookError::Unwritable(UnwritableError::Move(ref word)) if word == "5e5d"),
        "{err:?}"
    );
    assert!(bytes.is_empty());
}

#[test]
fn a_count_beyond_int32_is_refused() {
    let book = book_of(&[(HIRATE, &[("7g7f", Some(u64::from(u32::MAX)))])]);
    let err = write(&book).expect_err("書けない");
    assert!(
        matches!(
            err,
            BookError::Unwritable(UnwritableError::OutOfRange("count"))
        ),
        "{err:?}"
    );
}

/// 平手から局面を作って比べる（鍵の文字列でなく、局面から作った鍵で引けること）。
#[test]
fn a_written_position_is_found_by_its_position() {
    let book = book_of(&[(HIRATE, &[("7g7f", None)])]);
    let expanded = read(&write(&book).expect("書ける")).expect("読める");
    let hirate = BookKey::from_position(&Position::new()).expect("鍵");
    assert!(expanded.book.get(&hirate).is_some());
}
