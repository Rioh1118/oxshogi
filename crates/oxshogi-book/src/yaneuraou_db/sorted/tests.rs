use super::*;
use crate::book::Book;
use crate::yaneuraou_db::{read_yaneuraou_db, write_yaneuraou_db};
use std::io::Cursor;

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

fn key(sfen: &str) -> BookKey {
    sfen.parse().expect("鍵にできる")
}

fn opened(text: &str) -> SortedYaneuraouDb<Cursor<Vec<u8>>> {
    SortedYaneuraouDb::new(Cursor::new(text.as_bytes().to_vec()), DbLimits::default())
        .expect("開ける")
}

/// 玉2枚だけの盤で、先手の玉のマス目だけが違う `count` 個の局面。鍵の順とは異なる順に並ぶ。
fn kings(count: usize) -> Vec<String> {
    (0..count)
        .map(|i| {
            let (rank, file) = (i / 9, i % 9);
            let mut rows: Vec<String> = (0..9).map(|_| "9".to_string()).collect();
            rows[0] = "4k4".to_string();
            if rank + 1 < 9 {
                let row = &mut rows[rank + 1];
                *row = match (file, 8 - file) {
                    (0, right) => format!("K{right}"),
                    (left, 0) => format!("{left}K"),
                    (left, right) => format!("{left}K{right}"),
                };
            }
            format!("{} b - 1", rows.join("/"))
        })
        .collect()
}

/// 局面ごとに異なる候補手を持つ定跡。
fn sample_book(count: usize) -> Book {
    let mut book = Book::new();
    for (i, sfen) in kings(count).iter().enumerate() {
        let moves = (0..(i % 4))
            .map(|n| BookMove {
                value: Some(i as i32 * 10 + n as i32),
                ..BookMove::new(format!("{}a{}b", n + 1, n + 1))
            })
            .collect();
        book.insert(
            key(sfen),
            BookEntry {
                ply: Some(i as u32 + 1),
                moves,
            },
        );
    }
    book
}

fn written(book: &Book) -> String {
    let mut out = Vec::new();
    write_yaneuraou_db(&mut out, book).expect("書ける");
    String::from_utf8(out).expect("UTF-8")
}

#[test]
fn every_position_of_a_written_book_is_found() {
    for count in [1, 2, 3, 10, 70] {
        let book = sample_book(count);
        let mut sorted = opened(&written(&book));
        for (key, entry) in book.iter() {
            assert_eq!(
                sorted.find(key).expect("引ける").as_ref(),
                Some(entry),
                "{count} {key}"
            );
        }
    }
}

#[test]
fn a_position_not_in_the_book_is_none() {
    let book = sample_book(30);
    let mut sorted = opened(&written(&book));
    let mut keys: Vec<&BookKey> = book.iter().map(|(key, _)| key).collect();
    keys.sort();
    for missing in [
        // 先頭の局面より前
        "1k7/9/9/9/9/9/9/9/K8 b - 1",
        // 途中。盤が同じで手番が違う
        &format!("{} 1", keys[10].as_str().replacen(" b ", " w ", 1)),
        // 末尾の局面より後
        "k8/9/9/9/9/9/9/9/8K b - 1",
        HIRATE,
    ] {
        assert_eq!(
            sorted.find(&key(missing)).expect("引ける"),
            None,
            "{missing}"
        );
    }
}

#[test]
fn adjacent_lines_of_the_same_position_are_merged() {
    let mut sorted = opened(&format!(
        "#YANEURAOU-DB2016 1.00\n\
         sfen 4k4/9/9/9/9/9/9/9/4K4 b - 1\n\
         5i5h\n\
         sfen {HIRATE}\n\
         7g7f none 50 0 1\n\
         2g2f none 40 0 1\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 31\n\
         2g2f none 99 0 1\n\
         5g5f none 10 0 1\n"
    ));
    let entry = sorted
        .find(&key(HIRATE))
        .expect("引ける")
        .expect("載っている");
    assert_eq!(entry.ply, Some(1));
    let usi: Vec<&str> = entry.moves.iter().map(|m| m.usi_move.as_str()).collect();
    assert_eq!(usi, ["7g7f", "2g2f", "5g5f"]);
    assert_eq!(entry.moves[1].value, Some(40));
}

#[test]
fn a_book_that_is_not_sorted_is_reported() {
    let book = sample_book(20);
    let mut lines: Vec<String> = Vec::new();
    for (key, entry) in book.iter_sorted() {
        lines.push(format!("sfen {key} 1"));
        for book_move in &entry.moves {
            lines.push(book_move.usi_move.clone());
        }
    }
    // 局面を逆の順に並べる。
    let mut blocks: Vec<Vec<String>> = Vec::new();
    for line in lines {
        if line.starts_with("sfen ") {
            blocks.push(vec![line]);
        } else if let Some(block) = blocks.last_mut() {
            block.push(line);
        }
    }
    blocks.reverse();
    let text = blocks.concat().join("\n") + "\n";
    let mut sorted = opened(&text);
    let mut not_sorted = 0;
    for (key, entry) in book.iter() {
        match sorted.find(key) {
            Err(BookError::NotSorted { .. }) => not_sorted += 1,
            Ok(Some(found)) => assert_eq!(&found, entry, "別の局面の候補手を返した"),
            Ok(None) => {}
            Err(other) => panic!("{other:?}"),
        }
    }
    assert!(not_sorted > 0);
}

#[test]
fn a_probe_in_the_middle_of_a_character_is_not_an_error() {
    let book = sample_book(40);
    let mut text = String::new();
    for line in written(&book).lines() {
        text.push_str(line);
        text.push('\n');
        if line.starts_with("sfen ") {
            text.push_str("// 日本語の注記。二分探索がこの行の文字の途中に着く\n");
        }
    }
    let mut sorted = opened(&text);
    for (key, entry) in book.iter() {
        assert_eq!(
            sorted.find(key).expect("引ける").as_ref(),
            Some(entry),
            "{key}"
        );
    }
}

#[test]
fn a_file_that_is_not_a_book_is_refused_when_opened() {
    let open = |text: &str| {
        SortedYaneuraouDb::new(Cursor::new(text.as_bytes().to_vec()), DbLimits::default())
    };
    assert!(matches!(
        open("<!DOCTYPE html>\n").unwrap_err(),
        BookError::InvalidDbLine {
            line: 1,
            reason: InvalidDbLineError::NotABookLine(_)
        }
    ));
    assert!(matches!(
        open("#YANEURAOU-DB2016 1.00\n7g7f\n").unwrap_err(),
        BookError::InvalidDbLine {
            line: 2,
            reason: InvalidDbLineError::MoveBeforePosition(_)
        }
    ));
    assert!(matches!(
        open("#YANEURAOU-DB2016 1.00\n# NOE:0\n").unwrap_err(),
        BookError::NoPositions
    ));
    assert!(matches!(open("").unwrap_err(), BookError::NoPositions));
}

#[test]
fn a_broken_line_of_the_found_position_is_reported_with_its_offset() {
    let head = format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f\n");
    let mut sorted = opened(&format!("{head}<html>\n"));
    let err = sorted.find(&key(HIRATE)).unwrap_err();
    let BookError::InvalidDbLineAt { offset, reason } = err else {
        panic!("{err:?}");
    };
    assert_eq!(offset, head.len() as u64);
    assert!(matches!(reason, InvalidDbLineError::NotAMove(_)));
}

#[test]
fn the_moves_of_one_position_are_bounded() {
    let mut text = format!("sfen {HIRATE}\n");
    for _ in 0..10 {
        text.push_str("7g7f\n");
    }
    let limits = DbLimits {
        max_expanded_bytes: crate::yaneuraou_db::limits::BYTES_PER_POSITION
            + 5 * crate::yaneuraou_db::limits::BYTES_PER_MOVE,
        ..DbLimits::default()
    };
    let mut sorted =
        SortedYaneuraouDb::new(Cursor::new(text.into_bytes()), limits).expect("開ける");
    assert!(matches!(
        sorted.find(&key(HIRATE)).unwrap_err(),
        BookError::TooLarge { .. }
    ));
}

#[test]
fn dropped_fields_are_counted_while_finding() {
    let mut sorted = opened(&format!("sfen {HIRATE}\n7g7f none x y 1\n"));
    sorted.find(&key(HIRATE)).expect("引ける");
    assert_eq!(sorted.dropped_fields(), 2);
}

#[test]
fn it_agrees_with_the_expanding_reader() {
    let text = written(&sample_book(50));
    let expanded =
        read_yaneuraou_db(Cursor::new(text.as_bytes()), &DbLimits::default()).expect("読める");
    let mut sorted = opened(&text);
    for (key, entry) in expanded.book.iter() {
        assert_eq!(sorted.find(key).expect("引ける").as_ref(), Some(entry));
    }
}

/// 開くときに読んだ先頭の行を、引くときにも読み直す。
#[test]
fn the_first_position_after_a_bom_is_found() {
    let text =
        format!("\u{feff}sfen 4k4/9/9/9/9/9/9/9/4K4 b - 3\n5i5h\n5i4h\nsfen {HIRATE}\n7g7f\n");
    let mut sorted = opened(&text);
    let first = sorted
        .find(&key("4k4/9/9/9/9/9/9/9/4K4 b -"))
        .expect("引ける")
        .expect("載っている");
    assert_eq!((first.ply, first.moves.len()), (Some(3), 2));
    assert!(sorted.find(&key(HIRATE)).expect("引ける").is_some());
}

/// 読んだバイト数を数える reader。
struct Counting {
    inner: Cursor<Vec<u8>>,
    read: u64,
}

impl std::io::Read for Counting {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buffer)?;
        self.read += n as u64;
        Ok(n)
    }
}

impl Seek for Counting {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(to)
    }
}

/// 位置を相対的に動かすため、現在の位置を誤ると別の行を読む。
#[test]
fn every_buffer_capacity_finds_the_same_entries() {
    let book = sample_book(70);
    let mut sorted_text = String::from("\u{feff}#YANEURAOU-DB2016 1.00\n");
    for line in written(&book).lines().skip(1) {
        sorted_text.push_str(line);
        sorted_text.push('\n');
        if line.starts_with("sfen ") {
            sorted_text.push_str("// 日本語の注記。二分探索がこの行の文字の途中に着く\n");
        }
    }
    // 局面の行を2つ入れ替えて、並びを崩す。
    let lines: Vec<&str> = sorted_text.lines().collect();
    let positions: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].starts_with("sfen "))
        .collect();
    let mut swapped: Vec<&str> = lines.clone();
    swapped.swap(positions[10], positions[40]);
    let unsorted_text = swapped.join("\n") + "\n";

    let outcome = |found: Result<Option<BookEntry>, BookError>| format!("{found:?}");
    let keys: Vec<BookKey> = kings(81).iter().map(|sfen| key(sfen)).collect();
    for text in [&sorted_text, &unsorted_text] {
        let mut expected_reader = opened(text);
        let expected: Vec<String> = keys
            .iter()
            .map(|key| outcome(expected_reader.find(key)))
            .collect();
        for capacity in [1, 3, 64, 4096, 1 << 20] {
            let reader = std::io::BufReader::with_capacity(capacity, Cursor::new(text.as_bytes()));
            let mut sorted = SortedYaneuraouDb::new(reader, DbLimits::default()).expect("開ける");
            // 前に引いた位置から前後の両方に動くように、2通りの順に引く。
            let forward: Vec<usize> = (0..keys.len()).collect();
            for order in [forward.clone(), forward.into_iter().rev().collect()] {
                for i in order {
                    assert_eq!(
                        outcome(sorted.find(&keys[i])),
                        expected[i],
                        "{capacity} {}",
                        keys[i]
                    );
                }
            }
        }
    }
}

/// ファイル全体が収まる容量にすると、読み直すのは、バッファにある範囲より前に動くときだけになる。
#[test]
fn moving_within_the_buffer_does_not_refill_it() {
    let book = sample_book(70);
    let text = written(&book);
    let counting = Counting {
        inner: Cursor::new(text.clone().into_bytes()),
        read: 0,
    };
    let reader = std::io::BufReader::with_capacity(1 << 20, counting);
    let mut sorted = SortedYaneuraouDb::new(reader, DbLimits::default()).expect("開ける");
    for (key, entry) in book.iter() {
        assert_eq!(sorted.find(key).expect("引ける").as_ref(), Some(entry));
    }
    let read = sorted.reader.get_ref().read;
    let once_per_find = book.len() as u64 * text.len() as u64;
    assert!(read < once_per_find, "{read} >= {once_per_find}");
}
