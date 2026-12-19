//! バイト列を組み立てて読む。配布物の定跡を引くテストは `tests/apery_bin.rs`。

use std::io::Cursor;

use oxshogi::Position;

use super::mt19937_64::{Mt19937_64, DEFAULT_SEED};
use super::read::usi_of_apery_move;
use super::zobrist::zobrist_key;
use super::*;
use crate::book::BookMove;
use crate::error::{BookError, InvalidAperyBinError};
use crate::key::BookKey;
use crate::reader::BookReader;

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
const AFTER_7G7F: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2";

fn position(sfen: &str) -> Position {
    Position::parse_sfen(sfen).expect("局面")
}

fn key(sfen: &str) -> BookKey {
    sfen.parse().expect("鍵")
}

fn entry_bytes(key: u64, raw_move: u16, count: u16, score: i32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(16);
    bytes.extend_from_slice(&key.to_le_bytes());
    bytes.extend_from_slice(&raw_move.to_le_bytes());
    bytes.extend_from_slice(&count.to_le_bytes());
    bytes.extend_from_slice(&score.to_le_bytes());
    bytes
}

fn book_of(entries: &[(u64, u16, u16, i32)]) -> Vec<u8> {
    entries
        .iter()
        .flat_map(|&(key, raw_move, count, score)| entry_bytes(key, raw_move, count, score))
        .collect()
}

fn hirate_key() -> u64 {
    zobrist_key(&position(HIRATE)).expect("鍵")
}

/// 7g7f の Apery の指し手（元 7七 = 60、行き先 7六 = 59）。
const MOVE_7G7F: u16 = (60 << 7) | 59;
/// 2g2f（元 2七 = 15、行き先 2六 = 14）。
const MOVE_2G2F: u16 = (15 << 7) | 14;

// 乱数の算法。

/// C++ の規格（[rand.predef]）が `mt19937_64` に求める値: 既定の種で作り、10000 番目の出力が 9981545732273789042。
#[test]
fn the_generator_gives_the_value_the_cpp_standard_requires() {
    let mut random = Mt19937_64::new(DEFAULT_SEED);
    for _ in 0..9999 {
        random.next_u64();
    }
    assert_eq!(random.next_u64(), 9_981_545_732_273_789_042);
}

// 局面の鍵。

/// ShogiHome（MIT、`sunfish-shogi/shogihome` の版 `0265a81b`）の `src/tests/background/book/apery_zobrist.spec.ts` が
/// 持つ、局面と鍵の組。鍵はリトルエンディアンのバイト列を 16 進で書いたもの（ファイルに書かれた並び）。平手の鍵は、
/// Apery の配布物の定跡（`tests/apery_bin.rs`）にも載っている。
const SHOGIHOME_KEYS: [(&str, &str); 6] = [
    (HIRATE, "157eade1e78ebeee"),
    (AFTER_7G7F, "d5207256821f7b3e"),
    (
        "lnsgk1snl/1r4g2/pppppp1pp/6p2/7P1/2P6/PP1PPPP1P/1+b5R1/LNSGKGSNL b b 7",
        "dabcbe6950ce089a",
    ),
    (
        "lnsgk1snl/1r4g2/p1pppp1pp/6p2/1p5P1/2P6/PPSPPPP1P/7R1/LN1GKGSNL w Bb 12",
        "ac59e8ffb6da83e7",
    ),
    (
        "ln1gk1snl/6gb1/2sppppp1/p7p/2R6/Pr4P2/2PPPPN1P/1BGK2S2/LNS2G2L w 3Pp 26",
        "ffa73ad01aa22070",
    ),
    (
        "ln1gk1snl/1r4gb1/2sppppp1/p7p/2R6/P5P2/2PPPPN1P/1BGK2S2/LNS2G2L b 3Pp 27",
        "b7fac43349829798",
    ),
];

fn key_of_le_hex(hex: &str) -> u64 {
    let bytes: Vec<u8> = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("16 進"))
        .collect();
    u64::from_le_bytes(bytes.try_into().expect("8 バイト"))
}

#[test]
fn the_key_matches_the_keys_shogihome_gives() {
    for (sfen, hex) in SHOGIHOME_KEYS {
        assert_eq!(
            zobrist_key(&position(sfen)),
            Some(key_of_le_hex(hex)),
            "{sfen}"
        );
    }
}

/// 手番でない側の持ち駒は鍵に入らない（Apery の `Book::bookKey` は手番の側の持ち駒だけを混ぜる）。
#[test]
fn the_key_ignores_the_hand_of_the_side_not_to_move() {
    let with = position("4k4/9/9/9/9/9/9/9/4K4 b Pg 1");
    let without = position("4k4/9/9/9/9/9/9/9/4K4 b P 1");
    assert_eq!(zobrist_key(&with), zobrist_key(&without));
    let moving_side_differs = position("4k4/9/9/9/9/9/9/9/4K4 b 2Pg 1");
    assert_ne!(zobrist_key(&with), zobrist_key(&moving_side_differs));
}

// 指し手の 16 ビット。

#[test]
fn a_board_move_and_a_promotion_are_read() {
    assert_eq!(usi_of_apery_move(MOVE_7G7F).as_deref(), Some("7g7f"));
    // 8h2b+: 元 8八 = 70、行き先 2二 = 10、成り。
    assert_eq!(
        usi_of_apery_move((1 << 14) | (70 << 7) | 10).as_deref(),
        Some("8h2b+")
    );
}

/// 打つ駒は 81（歩）から 87（金）。並びは歩・香・桂・銀・角・飛・金。
#[test]
fn drops_are_read_with_the_piece_from_the_from_field() {
    // 行き先 5五 = 40。
    let drops: Vec<_> = (81..=87)
        .map(|from| usi_of_apery_move((from << 7) | 40).expect("打つ手"))
        .collect();
    assert_eq!(
        drops,
        ["P*5e", "L*5e", "N*5e", "S*5e", "B*5e", "R*5e", "G*5e"]
    );
}

#[test]
fn values_that_are_not_moves_are_refused() {
    let not_moves = [
        0,                          // Apery の moveNone
        (60 << 7) | 60,             // 元と行き先が同じ
        (60 << 7) | 81,             // 行き先が盤の外
        (88 << 7) | 40,             // 打つ駒の番号が 8（玉）
        (1 << 14) | (81 << 7) | 40, // 成って打つ
        (1 << 15) | MOVE_7G7F,      // 定跡の指し手が使わないビット
    ];
    for raw in not_moves {
        assert_eq!(usi_of_apery_move(raw), None, "{raw:#06x}");
    }
}

// 引く。

#[test]
fn moves_are_returned_in_file_order_with_count_and_score() {
    let hirate = hirate_key();
    let bytes = book_of(&[
        (hirate - 1, MOVE_2G2F, 1, 0),
        (hirate, MOVE_7G7F, 6, 12),
        (hirate, MOVE_2G2F, 3, -40),
        (hirate + 1, MOVE_7G7F, 1, 0),
    ]);
    let mut book = AperyBin::new(Cursor::new(bytes)).expect("開ける");
    assert_eq!(book.entry_count(), 4);
    let entry = book
        .find(&key(HIRATE))
        .expect("引ける")
        .expect("載っている");
    assert_eq!(entry.ply, None);
    assert_eq!(
        entry.moves,
        vec![
            BookMove {
                value: Some(12),
                count: Some(6),
                ..BookMove::new("7g7f")
            },
            BookMove {
                value: Some(-40),
                count: Some(3),
                ..BookMove::new("2g2f")
            },
        ]
    );
}

/// 鍵が最初の項目・最後の項目・全部より小さい・全部より大きいときも、境を越えずに引く。
#[test]
fn positions_at_both_ends_and_outside_are_found_or_missing() {
    let hirate = hirate_key();
    let after = zobrist_key(&position(AFTER_7G7F)).expect("鍵");
    let (low, high) = (hirate.min(after), hirate.max(after));
    let bytes = book_of(&[(low, MOVE_7G7F, 1, 0), (high, MOVE_2G2F, 1, 0)]);
    let mut book = AperyBin::new(Cursor::new(bytes)).expect("開ける");
    assert!(book.find(&key(HIRATE)).expect("引ける").is_some());
    assert!(book.find(&key(AFTER_7G7F)).expect("引ける").is_some());

    // 1件だけの定跡で、もう一方の局面は全部より小さいか、全部より大きい。
    for (held, other) in [(HIRATE, AFTER_7G7F), (AFTER_7G7F, HIRATE)] {
        let held_key = zobrist_key(&position(held)).expect("鍵");
        let mut book =
            AperyBin::new(Cursor::new(book_of(&[(held_key, MOVE_7G7F, 1, 0)]))).expect("開ける");
        assert!(book.find(&key(held)).expect("引ける").is_some(), "{held}");
        assert_eq!(book.find(&key(other)).expect("引ける"), None, "{other}");
    }
}

#[test]
fn an_empty_file_has_no_positions() {
    let mut book = AperyBin::new(Cursor::new(Vec::new())).expect("開ける");
    assert_eq!(book.entry_count(), 0);
    assert_eq!(book.find(&key(HIRATE)).expect("引ける"), None);
}

/// 形式によらず引く trait からも引ける。
#[test]
fn the_book_reader_trait_finds_the_same_entry() {
    let bytes = book_of(&[(hirate_key(), MOVE_7G7F, 2, 5)]);
    let mut book = AperyBin::new(Cursor::new(bytes)).expect("開ける");
    let reader: &mut dyn BookReader = &mut book;
    let entry = reader
        .find(&key(HIRATE))
        .expect("引ける")
        .expect("載っている");
    assert_eq!(entry.moves.len(), 1);
}

// 壊れたファイル。

#[test]
fn a_size_that_is_not_a_multiple_of_an_entry_is_refused() {
    let mut bytes = book_of(&[(hirate_key(), MOVE_7G7F, 1, 0)]);
    bytes.pop();
    let err = AperyBin::new(Cursor::new(bytes)).err().expect("断る");
    assert!(
        matches!(
            err,
            BookError::InvalidAperyBin(InvalidAperyBinError::UnalignedSize(15))
        ),
        "{err:?}"
    );
}

#[test]
fn an_unreadable_move_is_an_error_not_a_missing_position() {
    let bytes = book_of(&[(hirate_key(), 0, 1, 0)]);
    let mut book = AperyBin::new(Cursor::new(bytes)).expect("開ける");
    let err = book.find(&key(HIRATE)).expect_err("壊れている");
    assert!(
        matches!(
            err,
            BookError::InvalidAperyBin(InvalidAperyBinError::InvalidMove(0))
        ),
        "{err:?}"
    );
}

/// 鍵の並びが崩れた定跡で、別の局面の候補手を返さず、崩れを返す。
#[test]
fn an_unsorted_book_is_reported() {
    let hirate = hirate_key();
    // 二分探索の途中で、前に読んだ境の外の鍵を読む（2番目の h + 2 で右の境を決めた後、1番目に h + 5 を読む）。
    let bytes = book_of(&[
        (hirate - 9, MOVE_2G2F, 1, 0),
        (hirate + 5, MOVE_2G2F, 1, 0),
        (hirate + 2, MOVE_2G2F, 1, 0),
        (hirate + 9, MOVE_2G2F, 1, 0),
    ]);
    let mut book = AperyBin::new(Cursor::new(bytes)).expect("開ける");
    let err = book.find(&key(HIRATE)).expect_err("崩れている");
    assert!(matches!(err, BookError::NotSorted { .. }), "{err:?}");

    // 同じ鍵の項目の後ろに、小さい鍵が続く。
    let bytes = book_of(&[
        (hirate - 2, MOVE_2G2F, 1, 0),
        (hirate, MOVE_7G7F, 1, 0),
        (hirate - 1, MOVE_2G2F, 1, 0),
    ]);
    let mut book = AperyBin::new(Cursor::new(bytes)).expect("開ける");
    let err = book.find(&key(HIRATE)).expect_err("崩れている");
    assert!(
        matches!(err, BookError::NotSorted { offset: 32 }),
        "{err:?}"
    );
}

/// 大きさを実際より大きく答える読み手。開いた後にファイルが短くなったときの形。
struct Shrunk {
    bytes: Cursor<Vec<u8>>,
    size_at_open: u64,
}

impl std::io::Read for Shrunk {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        self.bytes.read(buffer)
    }
}

impl std::io::Seek for Shrunk {
    fn seek(&mut self, from: std::io::SeekFrom) -> std::io::Result<u64> {
        match from {
            std::io::SeekFrom::End(offset) => {
                let at = self.size_at_open.saturating_add_signed(offset);
                self.bytes.set_position(at);
                Ok(at)
            }
            other => self.bytes.seek(other),
        }
    }
}

/// 開いた後にファイルが短くなったら、`Io` ではなく切れていることを返す。
#[test]
fn a_file_that_shrinks_after_opening_is_reported_as_truncated() {
    let mut bytes = book_of(&[
        (hirate_key(), MOVE_7G7F, 1, 0),
        (hirate_key(), MOVE_2G2F, 1, 0),
    ]);
    bytes.truncate(20);
    let reader = Shrunk {
        bytes: Cursor::new(bytes),
        size_at_open: 32,
    };
    let mut book = AperyBin::new(reader).expect("開ける");
    let err = book.find(&key(HIRATE)).expect_err("切れている");
    assert!(
        matches!(
            err,
            BookError::InvalidAperyBin(InvalidAperyBinError::Truncated)
        ),
        "{err:?}"
    );
}
