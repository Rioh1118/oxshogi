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

/// 玉2枚だけの盤で、先手の玉の升だけを変えた局面を `count` 個。鍵の順は升の順と違う。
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

/// 局面ごとに、その局面の番号で決まる候補手を持つ定跡。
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

/// 書いた定跡のどの局面も、展開した読み手と同じ項目を引く。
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

/// 載っていない局面は `None`。先頭より前、間、末尾より後ろのどれでも。
#[test]
fn a_position_not_in_the_book_is_none() {
    let book = sample_book(30);
    let mut sorted = opened(&written(&book));
    let mut keys: Vec<&BookKey> = book.iter().map(|(key, _)| key).collect();
    keys.sort();
    for missing in [
        // 鍵の順で先頭より前（`1` は `4` より小さい）
        "1k7/9/9/9/9/9/9/9/K8 b - 1",
        // 間（同じ盤で手番が違う）
        &format!("{} 1", keys[10].as_str().replacen(" b ", " w ", 1)),
        // 末尾より後ろ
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

/// 手数違いで同じ局面の行が続けて並んでいれば、候補手をつなぎ、同じ指し手は先の1つを残す。手数は先の行。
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

/// 並んでいないファイルは、引いて崩れを通ったら `NotSorted` を返す。黙って別の局面の候補手を返さない。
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
    // 局面の塊を逆の順に並べる。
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

/// 二分探索が文字の途中に着いても、UTF-8 として読めないと断らない（注記に日本語がある定跡）。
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

/// 開くときは最初の局面の行より前の行を検査する。定跡でないファイルと、局面の無いファイルは断る。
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

/// 引いた局面の後ろの壊れた行は、バイトの位置を付けて返す。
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

/// 1局面の候補手の見積もりも上限に当てる。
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

/// 引いて捨てた欄を数える。
#[test]
fn dropped_fields_are_counted_while_finding() {
    let mut sorted = opened(&format!("sfen {HIRATE}\n7g7f none x y 1\n"));
    sorted.find(&key(HIRATE)).expect("引ける");
    assert_eq!(sorted.dropped_fields(), 2);
}

/// 展開する読み手と同じ定跡なら、同じ答え。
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

/// BOM の直後に局面の行が来る（見出しの無い）定跡でも、最初の局面を引ける。開くときと引くときで同じ行を読み直すので、
/// 引くときにも BOM を落とさないと、最初の局面だけが見つからない。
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

/// 読んだバイト数を数える読み手。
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

/// どの容量の `BufReader` を渡しても、`Cursor` と同じ答え（並んでいない所の `NotSorted` を含む）を返す。位置を今の位置からの
/// 差で動かすので、バッファの中に残った位置を取り違えると、ここで違う行を読む。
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
    // 局面の行を2つ入れ替え、並びを崩した定跡。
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
            // 引く順を2通りにして、前に引いた所からの差で動かす場合を増やす。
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

/// 動く先がバッファの中なら、バッファを捨てない。ファイルより大きい `BufReader` では、バッファを満たし直すのは、
/// 満たした所より前へ動くときだけになる。捨てていたときは、1回引くごとに平均 6 回、ファイルの全部を読み直していた。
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
