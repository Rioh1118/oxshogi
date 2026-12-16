//! 前半は obs-shogi の `src-tauri/src/book/yaneuraou_ybb.rs` のテストを移したもの（版 `8645ca30`）。ファイルを作らず、
//! バイト列の `Cursor` から読む。

use std::io::{Cursor, Read, Seek, SeekFrom};

use super::move16::{move16_of_usi, usi_of_move16};
use super::pack::pack;
use super::*;
use crate::book::{Book, BookEntry, BookMove};
use crate::error::{BookError, InvalidYbbError, UnwritableError};
use crate::key::BookKey;

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
/// 平手の初期局面を詰めたもの。obs-shogi の作者が、手元の配布物の `.ybb`（1.5 GB）の索引から、この局面を二分探索で
/// 引き当てた 32 バイト（2026-11-21）。自前の詰め方だけで期待値を作ると、詰め方の誤りがそのまま期待値になる。
const HIRATE_PACKED: &str = "58a451220ceb67227e9653221caf447824c22b119e53221ceb6f223e9651220c";
/// 7g7f 3c3d 8h2b+ の後（盤に成った角、先手の持ち駒に角）。同じ配布物で引き当てたもの。
const EXCHANGED: &str = "lnsgkgsnl/1r5+B1/pppppp1pp/6p2/9/2P6/PP1PPPPPP/7R1/LNSGKGSNL w B 4";
const EXCHANGED_PACKED: &str = "59a451220ceb57227e9693241caf447824c22b119e53121ceb6f222ca344181e";
/// 先後とも金・銀・複数枚の歩を持ち、盤に成った角がある局面。同じ配布物の定跡を初期局面から辿り、引き当てたもの
/// （持ち駒の順・先後のビット・金の成りビットの有無を縛る）。
const BOTH_HANDS: &str =
    "l4k1nl/4s1g2/2n1p2p1/p1p3P1p/1p3S1P1/P1P2S2P/1P+b1PP3/2R6/LNK4NL b RG2Pb2gs2p 1";
const BOTH_HANDS_PACKED: &str = "7c9b91140cab1458bc02e03802672200c09ae2fb07525846523000e743ce7b9f";
const AFTER_7G7F: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2";

fn key(sfen: &str) -> BookKey {
    sfen.parse().expect("鍵")
}

fn packed(sfen: &str) -> [u8; 32] {
    pack(&key(sfen).to_position().expect("局面")).expect("詰められる")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn the_initial_position_packs_like_the_engine() {
    assert_eq!(hex(&packed(HIRATE)), HIRATE_PACKED);
}

#[test]
fn promoted_pieces_and_pieces_in_hand_pack_like_the_engine() {
    assert_eq!(hex(&packed(EXCHANGED)), EXCHANGED_PACKED);
    assert_eq!(hex(&packed(BOTH_HANDS)), BOTH_HANDS_PACKED);
}

/// 打つ駒の番号（`types.h` の PieceType: 歩1 香2 桂3 銀4 角5 飛6 金7）と、指し手でない値。
#[test]
fn move16_spells_drops_by_piece_number_and_rejects_non_moves() {
    let drop = |kind: u16| usi_of_move16(40 | (kind << 7) | (1 << 14));
    let spelled: Vec<_> = (1..=7).map(|k| drop(k).expect("打つ手")).collect();
    assert_eq!(
        spelled,
        ["P*5e", "L*5e", "N*5e", "S*5e", "B*5e", "R*5e", "G*5e"]
    );
    assert_eq!(drop(0), None);
    assert_eq!(drop(8), None);
    // 打つ手と成りが両方立った値、元と行き先が同じ値（none = 0、resign など）
    assert_eq!(usi_of_move16(40 | (1 << 7) | (1 << 14) | (1 << 15)), None);
    for n in 0..4 {
        assert_eq!(usi_of_move16((n << 7) | n), None, "{n}");
    }
}

/// 指し手、評価値、深さ。
type Moves<'a> = &'a [(u16, i16, u16)];

/// 頭・索引（詰めた局面の昇順）・指し手を手で並べた `.ybb`。書き手を通さずに作る。`depth` でフラグを決める。
fn ybb(entries: &[(&str, Moves)], depth: bool) -> Vec<u8> {
    let mut entries: Vec<([u8; 32], Moves)> = entries
        .iter()
        .map(|(sfen, moves)| (packed(sfen), *moves))
        .collect();
    entries.sort_by_key(|e| e.0);
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&(entries.len() as u64).to_le_bytes());
    out.extend_from_slice(&u64::from(depth).to_le_bytes());
    let mut body = Vec::new();
    for (packed, moves) in &entries {
        out.extend_from_slice(packed);
        out.extend_from_slice(&(body.len() as u64).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&(moves.len() as u16).to_le_bytes());
        for (m, v, d) in moves.iter() {
            body.extend_from_slice(&m.to_le_bytes());
            body.extend_from_slice(&v.to_le_bytes());
            if depth {
                body.extend_from_slice(&d.to_le_bytes());
            }
        }
    }
    out.extend_from_slice(&body);
    out
}

fn opened(bytes: &[u8]) -> Result<YaneuraouYbb<Cursor<Vec<u8>>>, BookError> {
    YaneuraouYbb::new(Cursor::new(bytes.to_vec()))
}

fn lookup<R: Read + Seek>(
    reader: &mut YaneuraouYbb<R>,
    sfen: &str,
) -> Vec<(String, Option<i32>, Option<i32>)> {
    reader
        .find(&key(sfen))
        .expect("引ける")
        .map(|entry| entry.moves)
        .unwrap_or_default()
        .into_iter()
        .map(|m| (m.usi_move, m.value, m.depth))
        .collect()
}

/// 7g7f（盤上）、8h2b+（成り）、B*5e（打つ）を `Move16` で書く。
const M_7G7F: u16 = 59 | (60 << 7);
const M_8H2B_PROMOTE: u16 = 10 | (70 << 7) | (1 << 15);
const M_DROP_B_5E: u16 = 40 | (5 << 7) | (1 << 14);

#[test]
fn the_moves_of_a_position_are_found_by_binary_search() {
    let bytes = ybb(
        &[
            (HIRATE, &[(M_7G7F, 53, 40)]),
            (EXCHANGED, &[(M_DROP_B_5E, -20, 12)]),
            (AFTER_7G7F, &[(M_8H2B_PROMOTE, -5, 3)]),
        ],
        true,
    );
    let mut reader = opened(&bytes).expect("開ける");

    assert_eq!(reader.position_count(), 3);
    // 手数は見ない（鍵が手数を持たない）
    assert_eq!(
        lookup(
            &mut reader,
            "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 99"
        ),
        [("7g7f".to_string(), Some(53), Some(40))]
    );
    assert_eq!(
        lookup(&mut reader, AFTER_7G7F),
        [("8h2b+".to_string(), Some(-5), Some(3))]
    );
    assert_eq!(
        lookup(&mut reader, EXCHANGED),
        [("B*5e".to_string(), Some(-20), Some(12))]
    );
    // 載っていない局面は `None`（エラーではない）
    assert_eq!(
        reader
            .find(&key("4k4/9/9/9/9/9/9/9/4K4 b - 1"))
            .expect("引ける"),
        None
    );
}

/// フラグが無ければ指し手は 4 バイトで、深さは無い。
#[test]
fn without_the_depth_flag_moves_have_no_depth() {
    let bytes = ybb(&[(HIRATE, &[(M_7G7F, 7, 0), (M_DROP_B_5E, -7, 0)])], false);
    let mut reader = opened(&bytes).expect("開ける");
    assert!(!reader.has_depth());
    assert_eq!(
        lookup(&mut reader, HIRATE),
        [
            ("7g7f".to_string(), Some(7), None),
            ("B*5e".to_string(), Some(-7), None)
        ]
    );
}

/// 壊れたファイルは、開くときか引くときに理由を返す。panic しない。
#[test]
fn a_broken_file_is_reported_as_broken_content() {
    let good = ybb(&[(HIRATE, &[(M_7G7F, 1, 1)])], true);
    let mut bad_magic = good.clone();
    bad_magic[0] = b'X';
    let mut unknown_flag = good.clone();
    unknown_flag[24] = 2;
    let mut too_many = good.clone();
    too_many[16..24].copy_from_slice(&1000u64.to_le_bytes());
    // 指し手の位置が外を指す（2^63 以上は seek が負の位置と読む）
    let offset_at = 32 + 32;
    let mut far = good.clone();
    far[offset_at..offset_at + 8].copy_from_slice(&(1u64 << 63).to_le_bytes());
    let mut farthest = good.clone();
    farthest[offset_at..offset_at + 8].copy_from_slice(&(u64::MAX - 100).to_le_bytes());
    for (bytes, expected) in [
        (good[..10].to_vec(), InvalidYbbError::ShortHeader),
        (bad_magic, InvalidYbbError::Magic),
        (unknown_flag, InvalidYbbError::UnknownFlags(2)),
        (too_many, InvalidYbbError::IndexOutOfFile),
    ] {
        let Err(BookError::InvalidYbb(reason)) = opened(&bytes) else {
            panic!("{expected:?}: 開けてしまった");
        };
        assert_eq!(reason, expected);
    }

    // 指し手が途中で切れている・読めない升を指している（行き先 127 は盤の外）
    let bad_square = ybb(&[(HIRATE, &[(127, 1, 1)])], true);
    for (bytes, expected) in [
        (
            good[..good.len() - 2].to_vec(),
            InvalidYbbError::MovesOutOfFile,
        ),
        (bad_square, InvalidYbbError::InvalidMove(127)),
        (far, InvalidYbbError::MovesOutOfFile),
        (farthest, InvalidYbbError::MovesOutOfFile),
    ] {
        let err = opened(&bytes)
            .expect("頭は読める")
            .find(&key(HIRATE))
            .expect_err("壊れている");
        let BookError::InvalidYbb(reason) = err else {
            panic!("{err:?}");
        };
        assert_eq!(reason, expected);
    }
}

// ここから下は oxshogi-book で足したテスト。

/// 読んだバイト数を数える読み手。
struct Counting<R> {
    inner: R,
    read: u64,
}

impl<R: Read> Read for Counting<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buffer)?;
        self.read += n as u64;
        Ok(n)
    }
}

impl<R: Seek> Seek for Counting<R> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(to)
    }
}

/// 局面を `count` 個持つ定跡。局面は玉2枚の盤で、先手の玉の升だけが違う。
fn kings_book(count: usize) -> Book {
    let mut book = Book::new();
    for i in 0..count {
        let (rank, file) = (i / 8, i % 8);
        let mut rows: Vec<String> = (0..9).map(|_| "9".to_string()).collect();
        rows[0] = "k8".to_string();
        rows[rank + 1] = match (file, 8 - file) {
            (0, right) => format!("K{right}"),
            (left, right) => format!("{left}K{right}"),
        };
        let sfen = format!("{} b - 1", rows.join("/"));
        let moves = vec![BookMove {
            value: Some(i as i32),
            depth: Some(3),
            ..BookMove::new("9a9b")
        }];
        book.insert(
            key(&sfen),
            BookEntry {
                ply: Some(i as u32 + 1),
                moves,
            },
        );
    }
    book
}

fn written(book: &Book, depth: YbbMoveDepth) -> Vec<u8> {
    let mut out = Vec::new();
    write_yaneuraou_ybb(&mut out, book, depth).expect("書ける");
    out
}

/// 開くときに読むのは頭の 32 バイトだけ。引くときは、索引を二分探索した件数ぶんと1局面の指し手だけ。
#[test]
fn opening_reads_only_the_header() {
    let book = kings_book(60);
    let bytes = written(&book, YbbMoveDepth::Included);
    let mut reader = YaneuraouYbb::new(Counting {
        inner: Cursor::new(bytes.clone()),
        read: 0,
    })
    .expect("開ける");
    assert_eq!(reader.get_ref().read, HEADER_BYTES);

    let (first, _) = book.iter_sorted().next().expect("局面がある");
    let before = reader.get_ref().read;
    assert!(reader.find(first).expect("引ける").is_some());
    let probes = (reader.get_ref().read - before - 6) / INDEX_RECORD_BYTES;
    // 60 件の二分探索は 6 回まで
    assert!((1..=6).contains(&probes), "{probes}");
    assert!(bytes.len() as u64 > reader.into_inner().read * 10);
}

/// 索引が並んでいない `.ybb` は、二分探索で崩れを通ったら `NotSorted` を返す。別の局面の指し手を返さない。
#[test]
fn an_index_that_is_not_sorted_is_reported() {
    let book = kings_book(30);
    let mut bytes = written(&book, YbbMoveDepth::Omitted);
    let header = HEADER_BYTES as usize;
    let record = INDEX_RECORD_BYTES as usize;
    let mut records: Vec<Vec<u8>> = bytes[header..header + 30 * record]
        .chunks(record)
        .map(<[u8]>::to_vec)
        .collect();
    records.reverse();
    bytes[header..header + 30 * record].copy_from_slice(&records.concat());

    let mut reader = opened(&bytes).expect("開ける");
    let mut not_sorted = 0;
    for (key, entry) in book.iter() {
        match reader.find(key) {
            Err(BookError::NotSorted { offset }) => {
                assert!(
                    offset >= HEADER_BYTES
                        && (offset - HEADER_BYTES).is_multiple_of(INDEX_RECORD_BYTES)
                );
                not_sorted += 1;
            }
            Ok(Some(found)) => assert_eq!(found.moves[0].value, entry.moves[0].value),
            Ok(None) => {}
            Err(other) => panic!("{other:?}"),
        }
    }
    assert!(not_sorted > 0);
}

/// 並んでいない索引を、2回目に覚えた項目で見ても、1回目と同じく `NotSorted` を返す。
#[test]
fn an_index_that_is_not_sorted_is_reported_from_the_remembered_entries_too() {
    let book = kings_book(30);
    let mut bytes = written(&book, YbbMoveDepth::Omitted);
    let header = HEADER_BYTES as usize;
    let record = INDEX_RECORD_BYTES as usize;
    let mut records: Vec<Vec<u8>> = bytes[header..header + 30 * record]
        .chunks(record)
        .map(<[u8]>::to_vec)
        .collect();
    records.reverse();
    bytes[header..header + 30 * record].copy_from_slice(&records.concat());

    let outcome = |found: Result<Option<BookEntry>, BookError>| match found {
        Err(BookError::NotSorted { offset }) => Err(offset),
        Ok(found) => Ok(found),
        Err(other) => panic!("{other:?}"),
    };
    let mut reader = YaneuraouYbb::new(Counting {
        inner: Cursor::new(bytes),
        read: 0,
    })
    .expect("開ける");
    let first: Vec<_> = book
        .iter()
        .map(|(key, _)| outcome(reader.find(key)))
        .collect();
    // 30 件の二分探索は 5 段までなので、2回目は全部の索引の項目を覚えた値で見る。読むのは見つけた局面の指し手だけ。
    let read_before = reader.get_ref().read;
    let second: Vec<_> = book
        .iter()
        .map(|(key, _)| outcome(reader.find(key)))
        .collect();
    assert_eq!(second, first);
    assert!(first.iter().any(Result::is_err));
    let moves_read = second
        .iter()
        .filter(|found| matches!(found, Ok(Some(_))))
        .count() as u64
        * move_record_bytes(false);
    assert_eq!(reader.get_ref().read - read_before, moves_read);
}

/// 平手から乱数で指し進めた局面を、次に指した手を候補手にして並べた定跡。`games` 局 × `plies` 手。
fn played_book(games: u32, plies: u32) -> Book {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut book = Book::new();
    for _ in 0..games {
        let mut position = oxshogi::Position::new();
        for ply in 0..plies {
            let moves = position.list_legal_moves();
            let Some(&played) = moves.get(random() as usize % moves.len().max(1)) else {
                break;
            };
            let key = BookKey::from_position(&position).expect("鍵");
            book.insert(
                key,
                BookEntry {
                    ply: Some(ply + 1),
                    moves: vec![BookMove {
                        value: Some((random() % 2000) as i32 - 1000),
                        ..BookMove::new(played.usi())
                    }],
                },
            );
            assert!(position.do_move(played, oxshogi::DoMoveOption::default()));
        }
    }
    book
}

/// 覚える段（12 段、4,095 件）より大きい定跡でも、`find` と `walk` は展開した定跡と同じ値を返す。2回目に引いても同じ。
#[test]
fn a_book_larger_than_the_remembered_levels_finds_the_same_entries() {
    let book = played_book(160, 48);
    assert!(book.len() > 4_095, "{}", book.len());
    let mut reader = opened(&written(&book, YbbMoveDepth::Omitted)).expect("開ける");
    for _ in 0..2 {
        for (key, entry) in book.iter() {
            let found = reader.find(key).expect("引ける").expect("載っている");
            assert_eq!(found.ply, entry.ply);
            assert_eq!(found.moves, entry.moves);
        }
    }
    let absent = key("4k4/9/9/9/9/9/9/9/4K4 b G 1");
    assert_eq!(reader.find(&absent).expect("引ける"), None);

    let start = key(HIRATE);
    let first: Vec<String> = oxshogi::Position::new()
        .list_legal_moves()
        .iter()
        .map(|m| m.usi())
        .collect();
    let mut expanded = book.clone();
    assert_eq!(
        crate::walk(&mut reader, &start, &first).expect("辿れる"),
        crate::walk(&mut expanded, &start, &first).expect("辿れる")
    );
}

/// 書き手が書いたバイト列は、手で並べた `.ybb` と同じ。
#[test]
fn the_writer_writes_the_same_bytes_as_the_layout() {
    let mut book = Book::new();
    for (sfen, moves) in [
        (HIRATE, vec![("7g7f", 53, 40)]),
        (EXCHANGED, vec![("B*5e", -20, 12)]),
        (AFTER_7G7F, vec![("8h2b+", -5, 3)]),
    ] {
        let moves = moves
            .into_iter()
            .map(|(usi_move, value, depth)| BookMove {
                value: Some(value),
                depth: Some(depth),
                ..BookMove::new(usi_move)
            })
            .collect();
        book.insert(
            key(sfen),
            BookEntry {
                ply: Some(1),
                moves,
            },
        );
    }
    let layout = ybb(
        &[
            (HIRATE, &[(M_7G7F, 53, 40)]),
            (EXCHANGED, &[(M_DROP_B_5E, -20, 12)]),
            (AFTER_7G7F, &[(M_8H2B_PROMOTE, -5, 3)]),
        ],
        true,
    );
    assert_eq!(written(&book, YbbMoveDepth::Included), layout);
}

/// 書いて読み戻すと、形式が持つ欄（指し手・評価値・深さ・手数）は同じ。応手と回数は書かない。
#[test]
fn a_written_book_reads_back_the_same() {
    let book = kings_book(40);
    for depth in [YbbMoveDepth::Included, YbbMoveDepth::Omitted] {
        let mut reader = opened(&written(&book, depth)).expect("開ける");
        assert_eq!(reader.position_count(), 40);
        for (key, entry) in book.iter() {
            let found = reader.find(key).expect("引ける").expect("載っている");
            assert_eq!(found.ply, entry.ply);
            let expected_depth = (depth == YbbMoveDepth::Included).then_some(3);
            assert_eq!(
                found.moves,
                [BookMove {
                    depth: expected_depth,
                    ..entry.moves[0].clone()
                }]
            );
        }
    }
}

/// 欄の幅に収まらない値と、`Move16` に書けない指し手は、書き始める前に断る。
#[test]
fn values_that_do_not_fit_are_not_written() {
    let one = |book_move: BookMove, ply: Option<u32>| {
        let mut book = Book::new();
        book.insert(
            key(HIRATE),
            BookEntry {
                ply,
                moves: vec![book_move],
            },
        );
        let mut out = Vec::new();
        let err =
            write_yaneuraou_ybb(&mut out, &book, YbbMoveDepth::Included).expect_err("書けない");
        assert!(out.is_empty());
        err
    };
    let out_of_range = |err: BookError| match err {
        BookError::Unwritable(UnwritableError::OutOfRange(field)) => field,
        other => panic!("{other:?}"),
    };
    let value = BookMove {
        value: Some(40_000),
        ..BookMove::new("7g7f")
    };
    assert_eq!(out_of_range(one(value, Some(1))), "value");
    let depth = BookMove {
        depth: Some(-1),
        ..BookMove::new("7g7f")
    };
    assert_eq!(out_of_range(one(depth, Some(1))), "depth");
    assert_eq!(
        out_of_range(one(BookMove::new("7g7f"), Some(70_000))),
        "ply"
    );
    for usi_move in ["none", "resign", "p*5e", "K*5e", "P*5e+", "7g7fx", "7g7g"] {
        assert!(
            matches!(
                one(BookMove::new(usi_move), Some(1)),
                BookError::Unwritable(UnwritableError::Move(_))
            ),
            "{usi_move}"
        );
    }
}

/// 局面の全部の合法手は、`Move16` に書いて読み戻すと同じ文字列になる。
#[test]
fn every_legal_move_round_trips_through_move16() {
    for sfen in [HIRATE, EXCHANGED, BOTH_HANDS, AFTER_7G7F] {
        let position = key(sfen).to_position().expect("局面");
        for legal in position.list_legal_moves() {
            let usi = legal.usi();
            let raw = move16_of_usi(&usi).expect("書ける");
            assert_eq!(usi_of_move16(raw).as_deref(), Some(usi.as_str()));
        }
    }
}

/// 頭だけの空の定跡も書けて、開ける。
#[test]
fn an_empty_book_is_a_header_only() {
    let bytes = written(&Book::new(), YbbMoveDepth::Omitted);
    assert_eq!(bytes.len() as u64, HEADER_BYTES);
    let mut reader = opened(&bytes).expect("開ける");
    assert_eq!(reader.find(&key(HIRATE)).expect("引ける"), None);
}
