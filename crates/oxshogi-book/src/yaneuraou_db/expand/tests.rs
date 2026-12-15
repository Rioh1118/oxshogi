//! obs-shogi の `src-tauri/src/book/yaneuraou_db/expand.rs` のテストを移したもの（版 `8645ca30`）。
//! 失敗の文と次にすることの案内を見るテストは、理由の値と位置を見る形に替えた（文は obs-shogi が組む）。

use super::*;
use crate::yaneuraou_db::limits::{BYTES_PER_MOVE, BYTES_PER_POSITION};
use crate::yaneuraou_db::lines::is_note;
use crate::yaneuraou_db::DEFAULT_MAX_LINE_BYTES;
use std::io::Cursor;

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";

fn sample() -> String {
    format!(
        "#YANEURAOU-DB2016 1.00\n\
         # NOE:2\n\
         sfen {HIRATE}\n\
         7g7f 3c3d 50 32 1234\n\
         2g2f 8c8d -10 32 567\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2\n\
         3c3d none 20 24 99\n"
    )
}

fn key(sfen: &str) -> BookKey {
    sfen.parse().expect("鍵にできる")
}

fn read_bytes(bytes: &[u8]) -> Result<ExpandedBook, BookError> {
    read_yaneuraou_db(Cursor::new(bytes), &DbLimits::default())
}

fn parsed(text: &str) -> Result<ExpandedBook, BookError> {
    read_bytes(text.as_bytes())
}

fn loaded(text: &str) -> Book {
    parsed(text).expect("読めるはず").book
}

fn limited(text: &str, max_expanded_bytes: u64) -> Result<ExpandedBook, BookError> {
    let limits = DbLimits {
        max_expanded_bytes,
        ..DbLimits::default()
    };
    read_yaneuraou_db(Cursor::new(text.as_bytes()), &limits)
}

fn moves_of<'a>(book: &'a Book, sfen: &str) -> &'a [BookMove] {
    &book.get(&key(sfen)).expect("局面がある").moves
}

fn usi_of(moves: &[BookMove]) -> Vec<&str> {
    moves.iter().map(|m| m.usi_move.as_str()).collect()
}

/// 失敗の行番号と理由。
fn line_error(err: BookError) -> (u64, InvalidDbLineError) {
    match err {
        BookError::InvalidDbLine { line, reason } => (line, reason),
        other => panic!("行の失敗でない: {other:?}"),
    }
}

/// 注記と空行は「改行で終わっていない」に数えない。改行の無い注記が末尾にあるだけの正しい定跡で、毎回記録が出ないように。
#[test]
fn a_note_or_a_blank_line_at_the_end_does_not_count_as_unterminated() {
    let head = format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none 50 32 1");
    for (tail, want) in [
        ("", false),
        ("\n", true),
        ("\n# 生成: floodgate", true),
        ("\n// 出典: x", true),
        ("\n   ", true),
    ] {
        let read = parsed(&format!("{head}{tail}")).expect("読める");
        assert_eq!(read.last_line_terminated, want, "tail={tail:?}");
    }
}

#[test]
fn reads_the_moves_of_the_opening_position() {
    let book = loaded(&sample());
    let moves = moves_of(&book, HIRATE);
    assert_eq!(moves.len(), 2);
    assert_eq!(moves[0].usi_move, "7g7f");
    assert_eq!(moves[0].ponder.as_deref(), Some("3c3d"));
    assert_eq!(moves[0].value, Some(50));
    assert_eq!(moves[0].depth, Some(32));
    assert_eq!(moves[0].count, Some(1234));
    assert_eq!(moves[1].usi_move, "2g2f");
    assert_eq!(moves[1].value, Some(-10));
}

/// 並びはファイルのまま。先頭がその局面の最善手なので、並べ替えると意味が変わる。
#[test]
fn keeps_the_order_written_in_the_file() {
    assert_eq!(
        usi_of(moves_of(&loaded(&sample()), HIRATE)),
        ["7g7f", "2g2f"]
    );
}

#[test]
fn none_becomes_an_absent_ponder() {
    let book = loaded(&sample());
    let moves = moves_of(
        &book,
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2",
    );
    assert_eq!(moves[0].ponder, None);
}

/// 後ろの欄は行ごとに欠ける。欠けた行を捨てると、その局面の候補手が黙って減る。
#[test]
fn a_move_without_score_or_depth_is_kept() {
    let book = loaded(&format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f\n"));
    let moves = moves_of(&book, HIRATE);
    assert_eq!(moves, [BookMove::new("7g7f")]);
}

/// 数として読めない文字列のために、その局面の定跡を丸ごと失わない。
#[test]
fn an_unreadable_number_becomes_an_absent_field_not_an_error() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f 3c3d x 32 1234\n"
    ));
    let moves = moves_of(&book, HIRATE);
    assert_eq!(moves[0].value, None);
    assert_eq!(moves[0].depth, Some(32));
}

#[test]
fn tolerates_crlf() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\r\nsfen {HIRATE}\r\n7g7f 3c3d 50 32 1234\r\n"
    ));
    let moves = moves_of(&book, HIRATE);
    assert_eq!(moves[0].usi_move, "7g7f");
    assert_eq!(moves[0].count, Some(1234));
}

/// `//` は注記。読み飛ばさないと、最善手の位置に `//` が入る。
#[test]
fn skips_slash_comments_between_moves() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n// この定跡は floodgate 由来\n7g7f 3c3d 50 32 1\n"
    ));
    assert_eq!(usi_of(moves_of(&book, HIRATE)), ["7g7f"]);
}

/// 最初の局面の行より前の `//` を読み飛ばさないと、やねうら王が読める定跡が開けない。
#[test]
fn a_slash_comment_before_the_first_position_does_not_break_the_file() {
    let text =
        format!("#YANEURAOU-DB2016 1.00\n// 生成: 2026-08-30\nsfen {HIRATE}\n7g7f 3c3d 50 32 1\n");
    assert!(parsed(&text).is_ok());
}

/// ShogiHome の v1.20.0 までは、評価値と深さを省くとき空の欄を書いた。連なった空白をまとめると、深さが評価値になる。
#[test]
fn an_empty_field_does_not_shift_the_columns() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none  32 5\n2g2f none   1234\n"
    ));
    let moves = moves_of(&book, HIRATE);
    assert_eq!(moves[0].value, None);
    assert_eq!(moves[0].depth, Some(32));
    assert_eq!(moves[0].count, Some(5));
    assert_eq!(moves[1].value, None);
    assert_eq!(moves[1].depth, None);
    assert_eq!(moves[1].count, Some(1234));
}

#[test]
fn every_spelling_of_an_absent_ponder_is_dropped() {
    for spelling in ["none", "None", "resign"] {
        let book = loaded(&format!(
            "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f {spelling} 50 32 1\n"
        ));
        let moves = moves_of(&book, HIRATE);
        assert_eq!(moves[0].ponder, None, "{spelling}");
        assert_eq!(moves[0].value, Some(50), "{spelling}");
    }
}

/// 捨てた欄の数が、定跡と一緒に返る。`None` の欄が、もともと無いのか読み損ねたのかを見分ける材料。
#[test]
fn the_number_of_dropped_fields_comes_back_with_the_book() {
    let read = parsed(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none xx yy 1\n"
    ))
    .expect("読める");
    assert_eq!(read.book.len(), 1);
    let moves = moves_of(&read.book, HIRATE);
    assert_eq!(moves[0].value, None);
    assert_eq!(moves[0].depth, None);
    assert_eq!(read.dropped_fields, 2);
}

#[test]
fn a_book_with_no_broken_fields_reports_zero_dropped() {
    assert_eq!(parsed(&sample()).expect("読める").dropped_fields, 0);
}

/// 指し手が1つも続かない局面も1局面として数える。
#[test]
fn a_position_without_moves_is_still_counted() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\nsfen 4k4/9/9/9/9/9/9/9/4K4 b - 1\n7g7f 3c3d 50 32 1\n"
    ));
    assert_eq!(book.len(), 2);
    assert!(moves_of(&book, HIRATE).is_empty());
}

/// 壊れた行の位置を返す。100 万行の定跡で、どこが壊れているか分かるように。
#[test]
fn a_broken_line_carries_its_line_number() {
    let err = parsed(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f 3c3d 50 32 1\nsfen これは局面ではない\n"
    ))
    .unwrap_err();
    assert_eq!(line_error(err).0, 4);
}

/// 空行も行番号に数える。
#[test]
fn blank_lines_are_counted_in_the_reported_line_number() {
    assert_eq!(
        line_error(parsed("\n\n これは定跡ではない\n").unwrap_err()).0,
        3
    );
}

/// 理由に載せる行は短く切る。
#[test]
fn a_long_line_is_cut_to_the_excerpt_budget() {
    let err = parsed(&"x".repeat(3000)).unwrap_err();
    let shown = err.to_string();
    assert!(shown.contains('…'), "{shown}");
    assert!(shown.chars().count() < 300, "{}", shown.chars().count());
}

/// 局面の後ろの、指し手の形でない行は断る。断らないと、連結された HTML が候補手になる。
#[test]
fn text_that_is_not_a_move_is_rejected() {
    for garbage in [
        "ここに別のテキストが連結された",
        "<html><body>404 Not Found</body></html>",
        &"x".repeat(3000),
    ] {
        let err = parsed(&format!(
            "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f 3c3d 50 32 1\n{garbage}\n"
        ))
        .unwrap_err();
        let (line, reason) = line_error(err);
        assert_eq!(line, 4);
        let InvalidDbLineError::NotAMove(shown) = reason else {
            panic!("{reason:?}");
        };
        assert!(shown.chars().count() <= crate::error::MAX_EXCERPT_CHARS + 1);
    }
}

/// 実在する文字列は全部候補手になる。
#[test]
fn every_real_move_spelling_becomes_a_candidate() {
    for spelling in ["7g7f", "7g7f+", "P*5e", "1a9i"] {
        let book = loaded(&format!(
            "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n{spelling} none 0 0 1\n"
        ));
        assert_eq!(usi_of(moves_of(&book, HIRATE)), [spelling]);
    }
}

/// 途中で切れたファイルは、切れた先頭が正しい定跡と同じ形をしている。申告した局面の数と突き合わせて止める。
#[test]
fn a_truncated_file_is_caught_by_its_own_declared_count() {
    let err = parsed(&format!(
        "#YANEURAOU-DB2016 1.00\n# NOE:1250000\nsfen {HIRATE}\n7g7f 3c3d 50 32 1\n"
    ))
    .unwrap_err();
    assert!(matches!(
        err,
        BookError::Truncated {
            declared: 1_250_000,
            read: 1
        }
    ));
}

/// 手数違いで2度書かれた局面は1つにまとまる。申告と比べるのは局面の行の数で、まとめた後の数ではない。
#[test]
fn a_book_with_duplicate_positions_is_not_mistaken_for_a_truncated_one() {
    let book = loaded(
        "#YANEURAOU-DB2016 1.00\n\
         # NOE:2\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1\n\
         7g7f none 50 32 1\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 31\n\
         2g2f none 40 32 1\n",
    );
    assert_eq!(book.len(), 1);
    assert_eq!(moves_of(&book, HIRATE).len(), 2);
}

#[test]
fn a_matching_declared_count_is_accepted() {
    assert!(parsed(&format!(
        "#YANEURAOU-DB2016 1.00\n# NOE:1\nsfen {HIRATE}\n7g7f 3c3d 50 32 1\n"
    ))
    .is_ok());
}

/// 1局面だけ足りないファイルも断る。境界が1つずれると、最後の1局面だけ落ちたファイルが開く。
#[test]
fn a_book_one_position_short_of_its_declared_count_is_rejected() {
    let err = parsed(&format!(
        "#YANEURAOU-DB2016 1.00\n# NOE:2\nsfen {HIRATE}\n7g7f 3c3d 50 32 1\n"
    ))
    .unwrap_err();
    assert!(matches!(
        err,
        BookError::Truncated {
            declared: 2,
            read: 1
        }
    ));
}

/// 見出しだけのファイルは、局面が無いと返す。ShogiHome は空の定跡をこの形で書くので、途中で切れたと断定しない。
#[test]
fn a_book_with_only_a_header_has_no_positions() {
    assert!(matches!(
        parsed("#YANEURAOU-DB2016 1.00\n").unwrap_err(),
        BookError::NoPositions
    ));
}

/// 見出しより前の注記と空行は読み飛ばす。
#[test]
fn notes_before_the_header_are_skipped() {
    for lead in ["// generated 2026-08-30", "# yaneuraou", "# NOE:1", ""] {
        let text = format!("{lead}\n#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none 50 32 1\n");
        assert!(parsed(&text).is_ok(), "{lead:?}");
    }
}

/// 指し手の欄の `none`・`None`・`resign` は候補手にしない。局面は数える。
#[test]
fn an_absent_move_spelling_is_not_a_candidate() {
    for spelling in ["none", "None", "resign"] {
        let book = loaded(&format!(
            "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n{spelling} none 0 0 1\n7g7f none 50 32 1\n"
        ));
        assert_eq!(usi_of(moves_of(&book, HIRATE)), ["7g7f"], "{spelling}");
        assert_eq!(book.len(), 1);
    }
}

/// 局面より前の行の理由は、見出しの有無で変えない。違うのは行番号だけ。
#[test]
fn a_line_before_any_position_reads_the_same_with_or_without_a_header() {
    for line in [
        "resign none 0 0 1",
        "7g7f 3c3d 50 32 1",
        "<!DOCTYPE html>",
        "これは定跡ではない",
    ] {
        let without = line_error(parsed(&format!("{line}\n")).unwrap_err());
        let with = line_error(parsed(&format!("#YANEURAOU-DB2016 1.00\n{line}\n")).unwrap_err());
        assert_eq!((without.0, with.0), (1, 2), "{line}");
        assert_eq!(without.1, with.1, "{line}");
    }
}

/// 見出しの無い定跡も読む。見出しを探す間に読んだ局面の行は、捨てずに本体へ渡す。
#[test]
fn a_book_without_a_header_is_read() {
    for lead in ["", "\u{feff}"] {
        let book = loaded(&format!(
            "{lead}sfen {HIRATE}\n\
             2b8h+ none none none 103\n\
             sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2\n\
             3c3d none none none 3\n"
        ));
        assert_eq!(book.len(), 2, "{lead:?}");
        assert_eq!(usi_of(moves_of(&book, HIRATE)), ["2b8h+"], "{lead:?}");
    }
}

/// 見出しを探す間に読んだ行を、二重に数えない。
#[test]
fn the_line_carried_over_from_the_header_search_keeps_its_number() {
    assert_eq!(
        line_error(parsed("sfen これは局面ではない\n").unwrap_err()).0,
        1
    );
}

/// 上限に当たったときに返す読んだ量は、見出しの有無で変わらない。
#[test]
fn a_header_does_not_change_how_much_was_read() {
    let body = format!("sfen {HIRATE}\n7g7f\n2g2f\n3g3f\n");
    let over = BYTES_PER_POSITION + 3 * BYTES_PER_MOVE - 1;
    let read_bytes = |text: &str| match limited(text, over).unwrap_err() {
        BookError::TooLarge { read_bytes } => read_bytes,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        read_bytes(&body),
        read_bytes(&format!("#YANEURAOU-DB2016 1.00\n{body}"))
    );
}

/// 見出しが無くても、定跡でないファイルは断る。別の形式のファイルを「局面の無い定跡」として開かない。
#[test]
fn a_file_that_is_not_a_book_still_fails_without_a_header() {
    for text in [
        "<!DOCTYPE html>\n<html><body>404</body></html>\n",
        "not a book\n",
        "# ここには何も無い\n// 何も無い\n",
    ] {
        assert!(parsed(text).is_err(), "{text:.20}");
    }
}

/// 見出しより前の `# NOE:` も申告として覚える。
#[test]
fn a_declared_count_before_the_header_still_catches_a_truncated_file() {
    let err = parsed(&format!(
        "# NOE:1250000\n#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f\n"
    ))
    .unwrap_err();
    assert!(matches!(
        err,
        BookError::Truncated {
            declared: 1_250_000,
            ..
        }
    ));
}

/// 局面より前の行は、形で理由を分け、行を抜き書きして返す。
#[test]
fn a_line_before_the_first_position_is_explained_by_its_shape() {
    for (line, is_move) in [
        ("7g7f none 50 32 1", true),
        ("resign none 0 0 1", true),
        ("ここに別のテキスト", false),
        ("<!DOCTYPE html>", false),
    ] {
        let (_, reason) =
            line_error(parsed(&format!("#YANEURAOU-DB2016 1.00\n{line}\n")).unwrap_err());
        let expected = if is_move {
            InvalidDbLineError::MoveBeforePosition(line.to_string())
        } else {
            InvalidDbLineError::NotABookLine(line.to_string())
        };
        assert_eq!(reason, expected);
    }
}

/// 2度目の見出しと、途中の `# NOE:` は注記と同じ。
#[test]
fn a_second_header_and_a_late_note_are_treated_as_notes() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n#YANEURAOU-DB2016 1.00\n7g7f none 50 32 1\n# NOE:1\n2g2f none 40 32 1\n"
    ));
    assert_eq!(usi_of(moves_of(&book, HIRATE)), ["7g7f", "2g2f"]);
}

/// 局面より後ろの `# NOE:` も申告として覚える。実数と食い違わせて見る。
#[test]
fn a_declared_count_after_the_first_position_is_remembered() {
    let err = parsed(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f\n# NOE:1250000\n"
    ))
    .unwrap_err();
    assert!(matches!(
        err,
        BookError::Truncated {
            declared: 1_250_000,
            ..
        }
    ));
}

/// 注記の中身は見ない。Shift_JIS の注記が1行あるだけで、定跡全体を断らない。
#[test]
fn a_note_in_another_encoding_does_not_reject_the_book() {
    let mut bytes = b"#YANEURAOU-DB2016 1.00\n// ".to_vec();
    bytes.extend_from_slice(&[0x90, 0xB6, 0x90, 0xAC]);
    bytes.extend_from_slice(b"\n");
    bytes.extend_from_slice(format!("sfen {HIRATE}\n7g7f none 50 32 1\n").as_bytes());
    assert_eq!(read_bytes(&bytes).expect("読める").book.len(), 1);
}

/// 注記でない行が UTF-8 で読めなければ、行番号を付けて断る。
#[test]
fn an_unreadable_byte_outside_a_note_is_reported_with_its_line_number() {
    let mut bytes =
        format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none 50 32 1\n").into_bytes();
    bytes.extend_from_slice(&[0x80, b'\n']);
    assert_eq!(
        line_error(read_bytes(&bytes).unwrap_err()),
        (4, InvalidDbLineError::NotUtf8)
    );
}

/// 抜き書きの中の見えない文字は、見える形にする。タブで区切った行がタブのまま出ると、どこも壊れて見えない。
#[test]
fn an_invisible_character_in_the_excerpt_is_shown() {
    let err = parsed(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n8c8d\tnone\t1\t1\t1\n"
    ))
    .unwrap_err();
    let (_, reason) = line_error(err);
    let InvalidDbLineError::NotAMove(shown) = reason else {
        panic!("{reason:?}");
    };
    assert!(!shown.contains('\t'), "{shown}");
    assert!(shown.contains("\\u{9}"), "{shown}");
}

/// `# NOE:0` と書いたファイルが、局面が無いことの検査をすり抜けない。
#[test]
fn a_declared_count_of_zero_does_not_bypass_the_empty_check() {
    assert!(matches!(
        parsed("#YANEURAOU-DB2016 1.00\n# NOE:0\n").unwrap_err(),
        BookError::NoPositions
    ));
}

/// 同じ局面が多くの塊に分かれた定跡で、まとめる手間が2乗にならない。
#[test]
fn a_position_split_across_many_blocks_is_not_quadratic() {
    const BLOCKS: usize = 5_000;
    let mut text = String::from("#YANEURAOU-DB2016 1.00\n");
    for i in 0..BLOCKS {
        text.push_str(&format!("sfen {HIRATE}\n"));
        let file = (i % 9) + 1;
        let rank = (b'a' + (i / 9 % 9) as u8) as char;
        let to_file = (i / 81 % 9) + 1;
        let to_rank = (b'a' + (i / 729 % 9) as u8) as char;
        text.push_str(&format!("{file}{rank}{to_file}{to_rank} none 0 0 1\n"));
    }
    let started = std::time::Instant::now();
    let book = loaded(&text);
    let elapsed = started.elapsed();
    assert_eq!(book.len(), 1);
    // obs-shogi の実測: 足すたびにまとめる形で 4.70 秒、読み切った後に1回で 0.10 秒。
    assert!(elapsed.as_secs() < 2, "{elapsed:?}");
}

#[test]
fn an_indented_note_in_another_encoding_does_not_reject_the_book() {
    for lead in ["", "  ", "\t"] {
        let mut bytes = b"#YANEURAOU-DB2016 1.00\n".to_vec();
        bytes.extend_from_slice(lead.as_bytes());
        bytes.extend_from_slice(b"// ");
        bytes.extend_from_slice(&[0x90, 0xB6, 0x90, 0xAC]);
        bytes.extend_from_slice(b"\n");
        bytes.extend_from_slice(format!("sfen {HIRATE}\n7g7f none 50 32 1\n").as_bytes());
        assert!(read_bytes(&bytes).is_ok(), "{lead:?}");
    }
}

/// 末尾の改行は求めない。
#[test]
fn a_complete_book_without_a_final_newline_is_accepted() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none 50 32 1"
    ));
    assert_eq!(book.len(), 1);
}

#[test]
fn a_book_ending_with_a_note_and_no_newline_is_accepted() {
    for tail in ["# 生成: 2026-08-30", "// 出典: floodgate", "   "] {
        let text = format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none 50 32 1\n{tail}");
        assert!(parsed(&text).is_ok(), "{tail:?}");
    }
}

/// 途中で切れたことは、申告との突き合わせで見る。改行の有無で変えない。
#[test]
fn a_declared_count_still_catches_a_truncated_file() {
    for tail in ["", "\n"] {
        let err = parsed(&format!(
            "#YANEURAOU-DB2016 1.00\n# NOE:1250000\nsfen {HIRATE}\n7g7f none 50 32 1{tail}"
        ))
        .unwrap_err();
        assert!(
            matches!(
                err,
                BookError::Truncated {
                    declared: 1_250_000,
                    ..
                }
            ),
            "{tail:?}"
        );
    }
}

/// 上限ちょうどは通す。
#[test]
fn a_book_at_the_expansion_limit_is_accepted() {
    let text = format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f\n2g2f\n3g3f\n");
    assert!(limited(&text, BYTES_PER_POSITION + 3 * BYTES_PER_MOVE).is_ok());
}

/// 局面だけのファイルも上限に当たる。指し手を1つも増やさないので、指し手だけを数えると当たらない。
#[test]
fn a_book_of_positions_only_still_hits_the_limit() {
    let mut text = String::from("#YANEURAOU-DB2016 1.00\n");
    for ply in 1..=10 {
        text.push_str(&format!(
            "sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - {ply}\n"
        ));
    }
    assert!(matches!(
        limited(&text, BYTES_PER_POSITION - 1).unwrap_err(),
        BookError::TooLarge { .. }
    ));
}

/// 1行の長さの上限。改行を1つも含まないファイルは、行がファイルの全体になる。
#[test]
fn a_line_longer_than_the_limit_is_rejected() {
    let text = format!(
        "#YANEURAOU-DB2016 1.00\n{}",
        "x".repeat(DEFAULT_MAX_LINE_BYTES + 1)
    );
    assert_eq!(
        line_error(parsed(&text).unwrap_err()),
        (2, InvalidDbLineError::TooLong)
    );
}

/// 上限ちょうどの長さの行は通す。末尾に改行が無く、注記でない行で見る（そうでないと境界がずれても通る）。
#[test]
fn a_line_at_the_length_limit_is_accepted() {
    let last = format!(
        "{:<width$}",
        "7g7f none 0 0 1",
        width = DEFAULT_MAX_LINE_BYTES
    );
    assert_eq!(last.len(), DEFAULT_MAX_LINE_BYTES);
    assert!(!is_note(last.as_bytes()));
    let book = loaded(&format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n{last}"));
    assert_eq!(moves_of(&book, HIRATE).len(), 1);
}

/// 長い注記は読み捨てて読み進む。
#[test]
fn a_note_longer_than_the_line_limit_is_skipped_not_rejected() {
    for marker in ["#", "//"] {
        let book = loaded(&format!(
            "#YANEURAOU-DB2016 1.00\n{marker}{}\nsfen {HIRATE}\n7g7f none 50 32 1\n",
            "x".repeat(DEFAULT_MAX_LINE_BYTES * 3)
        ));
        assert_eq!(moves_of(&book, HIRATE).len(), 1, "{marker}");
    }
}

/// 1行目の長い注記も、BOM が付いていても読み捨てる。
#[test]
fn a_long_note_on_the_first_line_is_skipped_even_with_a_bom() {
    for lead in ["", "\u{feff}"] {
        let book = loaded(&format!(
            "{lead}# {}\n#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none 50 32 1\n",
            "x".repeat(DEFAULT_MAX_LINE_BYTES * 3)
        ));
        assert_eq!(book.len(), 1, "{lead:?}");
    }
}

fn scan_with_buffered(count: usize) -> HashMap<BookKey, BookEntry> {
    let limits = DbLimits::default();
    let mut scan = Scan::new(Cursor::new(Vec::new()), &limits);
    scan.current = Some((key(HIRATE), Some(1)));
    for _ in 0..count {
        push_without_doubling(&mut scan.buffered, BookMove::new("7g7f"));
    }
    scan.flush();
    scan.entries
}

/// 溜める側の容量ごと渡さない。倍々の成長の空きが、読み切るまでピークに乗る。
#[test]
fn a_flushed_position_does_not_carry_slack_capacity() {
    let entries = scan_with_buffered(5);
    let moves = &entries[&key(HIRATE)].moves;
    assert_eq!(moves.capacity(), moves.len());
}

/// 長い列は移し替えないが、溜める側を刻みで伸ばすので、空きは刻みより小さい。
#[test]
fn a_long_move_list_keeps_its_slack_bounded() {
    let entries = scan_with_buffered(LONG_MOVE_LIST + 1);
    let moves = &entries[&key(HIRATE)].moves;
    assert!(moves.capacity() - moves.len() < super::super::dedup::MOVE_CHUNK);
}

/// 1つの局面に候補手の行がとても多くても、溜める列を伸ばす回数は行の数の対数で済み、空きは長さの 1/8 までに収まる。
#[test]
fn a_very_long_move_list_grows_a_logarithmic_number_of_times_with_bounded_slack() {
    let mut buffered = Vec::new();
    let mut grows = 0;
    for _ in 0..100_000 {
        let capacity = buffered.capacity();
        push_without_doubling(&mut buffered, BookMove::new("7g7f"));
        if buffered.capacity() != capacity {
            grows += 1;
        }
    }
    assert!(grows < 100, "{grows} 回伸ばした");
    assert!(buffered.capacity() - buffered.len() <= buffered.len() / 8);
}

#[test]
fn a_book_that_expands_past_the_limit_is_refused() {
    let text = format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f\n2g2f\n3g3f\n");
    assert!(matches!(
        limited(&text, BYTES_PER_POSITION + 3 * BYTES_PER_MOVE - 1).unwrap_err(),
        BookError::TooLarge { .. }
    ));
}

/// 上限に当たったとき、上限ではなく、どこまで読めたかを返す。
#[test]
fn the_limit_error_names_how_far_it_got_not_the_limit() {
    let mut text = String::from("#YANEURAOU-DB2016 1.00\n");
    for rank in 0..9 {
        let run = |n: usize| if n == 0 { String::new() } else { n.to_string() };
        text.push_str(&format!(
            "sfen 4k4/9/9/9/9/9/9/9/{}K{} b - 1\n",
            run(rank),
            run(8 - rank)
        ));
    }
    let max = BYTES_PER_POSITION * 3 - 1;
    let BookError::TooLarge { read_bytes } = limited(&text, max).unwrap_err() else {
        panic!("上限に当たるはず");
    };
    // 3つ目の局面の行で当たる。見出しは数えない。
    let three_lines: usize = text
        .lines()
        .skip(1)
        .take(3)
        .map(|line| line.len() + 1)
        .sum();
    assert_eq!(read_bytes, three_lines as u64);
    assert_ne!(read_bytes, max);
}

/// 見出しと最初の局面の間の空行・2度目の見出し・注記を読み飛ばす。
#[test]
fn notes_between_the_header_and_the_first_position_are_skipped() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\n\n# 生成: 2026-08-30\n#YANEURAOU-DB2016 1.00\n// 出典: floodgate\nsfen {HIRATE}\n7g7f none 50 32 1\n"
    ));
    assert_eq!(moves_of(&book, HIRATE).len(), 1);
}

#[test]
fn rejects_a_file_that_is_not_a_yaneuraou_book() {
    let (line, reason) = line_error(parsed("これは定跡ではない\n7g7f\n").unwrap_err());
    assert_eq!(line, 1);
    assert!(matches!(reason, InvalidDbLineError::NotABookLine(_)));
}

/// 局面が1つも無いファイルは、中身の有無によらず同じ理由で断る。
#[test]
fn a_file_without_positions_says_so_whether_or_not_it_is_empty() {
    for text in ["", "# a\n// b\n", "#YANEURAOU-DB2016 1.00\n# a\n"] {
        assert!(
            matches!(parsed(text).unwrap_err(), BookError::NoPositions),
            "{text:?}"
        );
    }
}

#[test]
fn rejects_moves_before_any_position() {
    let (line, reason) =
        line_error(parsed("#YANEURAOU-DB2016 1.00\n7g7f 3c3d 50 32 1\n").unwrap_err());
    assert_eq!(line, 2);
    assert!(matches!(reason, InvalidDbLineError::MoveBeforePosition(_)));
}

/// 壊れた局面の行は、ファイルの行の失敗として返す（呼び出し側が渡した局面の誤りと分ける）。
#[test]
fn a_broken_position_line_is_reported_as_broken_content() {
    let (line, reason) =
        line_error(parsed("#YANEURAOU-DB2016 1.00\nsfen これは局面ではない\n7g7f\n").unwrap_err());
    assert_eq!(line, 2);
    assert!(matches!(reason, InvalidDbLineError::InvalidPosition(_)));
}

/// ファイルの局面も鍵にするので、手数が違っても引ける。
#[test]
fn a_position_written_with_a_different_move_number_is_still_found() {
    let book = loaded(
        "#YANEURAOU-DB2016 1.00\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 99\n\
         7g7f 3c3d 50 32 1\n",
    );
    assert!(book.get(&key(HIRATE)).is_some());
}

/// 2度書かれた局面の、2度目にしか無い指し手を捨てない。
#[test]
fn merges_a_position_that_appears_twice() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f\nsfen {HIRATE}\n2g2f\n"
    ));
    assert_eq!(moves_of(&book, HIRATE).len(), 2);
}

/// 同じ塊の中の同じ指し手もまとめ、先に読んだ方を残す。
#[test]
fn a_move_written_twice_in_the_same_block_is_kept_once() {
    let book = loaded(&format!(
        "#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n7g7f none 50 32 100\n7g7f none 40 32 80\n2g2f none 30 32 10\n"
    ));
    let moves = moves_of(&book, HIRATE);
    assert_eq!(usi_of(moves), ["7g7f", "2g2f"]);
    assert_eq!(moves[0].value, Some(50));
}

/// 長い列（`HashSet` でまとめる側）でもまとめ、先に読んだ方を残す。2周で評価値を変えて、後勝ちとの違いを見る。
#[test]
fn a_position_with_very_many_moves_is_still_deduped() {
    let mut text = format!("#YANEURAOU-DB2016 1.00\nsfen {HIRATE}\n");
    for value in [50, 900] {
        for file in 1..=9 {
            for rank in b'a'..=b'i' {
                text.push_str(&format!("{file}{}1a none {value} 0 1\n", rank as char));
            }
        }
    }
    let book = loaded(&text);
    let moves = moves_of(&book, HIRATE);
    assert_eq!(moves.len(), 81);
    assert!(moves.iter().all(|m| m.value == Some(50)));
}

/// 手数違いで同じ局面が2度書かれたら、同じ指し手は先に読んだ方を残す。
#[test]
fn a_move_written_twice_for_the_same_position_is_kept_once() {
    let book = loaded(
        "#YANEURAOU-DB2016 1.00\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1\n\
         7g7f none 50 32 100\n\
         2g2f none 40 32 80\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 31\n\
         2g2f none 60 32 9\n\
         3g3f none 10 32 5\n",
    );
    let moves = moves_of(&book, HIRATE);
    assert_eq!(usi_of(moves), ["7g7f", "2g2f", "3g3f"]);
    assert_eq!(moves[1].value, Some(40));
}

#[test]
fn an_unknown_position_is_empty_not_an_error() {
    assert_eq!(
        loaded(&sample()).get(&key("4k4/9/9/9/9/9/9/9/4K4 b - 1")),
        None
    );
}

#[test]
fn counts_the_positions_it_holds() {
    assert_eq!(loaded(&sample()).len(), 2);
}

/// BOM 付きの定跡も読む。
#[test]
fn tolerates_a_utf8_bom() {
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(sample().as_bytes());
    assert_eq!(read_bytes(&bytes).expect("読める").book.len(), 2);
}

// ここから下は oxshogi-book で足したテスト。

/// 局面の手数を持つ。手数違いで2度書かれたら、先に読んだ方。
#[test]
fn the_move_number_of_the_first_line_is_kept() {
    let book = loaded(
        "sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 31\n\
         7g7f\n\
         sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1\n\
         2g2f\n\
         sfen 4k4/9/9/9/9/9/9/9/4K4 b -\n",
    );
    assert_eq!(
        book.get(&key(HIRATE)).map(|entry| entry.ply),
        Some(Some(31))
    );
    assert_eq!(
        book.get(&key("4k4/9/9/9/9/9/9/9/4K4 b -"))
            .map(|entry| entry.ply),
        Some(None)
    );
}

/// 読み手が返した失敗は、そのまま返す。
#[test]
fn a_failure_of_the_reader_is_returned_as_is() {
    struct Failing;
    impl std::io::Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("外付けのドライブが外れた"))
        }
    }
    let err =
        read_yaneuraou_db(std::io::BufReader::new(Failing), &DbLimits::default()).unwrap_err();
    assert!(matches!(err, BookError::Io(_)));
}

/// 見出しも局面の行も無いファイルは、`# NOE:` があっても局面が無いと返す。途中で切れたと言うのは、本体が始まった後だけ。
#[test]
fn a_declared_count_without_a_body_means_no_positions() {
    for text in ["# NOE:3\n", "# a\n# NOE:3\n// b\n"] {
        assert!(
            matches!(parsed(text).unwrap_err(), BookError::NoPositions),
            "{text:?}"
        );
    }
}

/// 見出しがあれば本体は始まっている。申告より局面が少なければ、`# NOE:` が見出しの前でも後でも、途中で切れたと返す。
#[test]
fn a_declared_count_after_a_bare_header_means_truncated() {
    for text in [
        "#YANEURAOU-DB2016 1.00\n# NOE:3\n",
        "# NOE:3\n#YANEURAOU-DB2016 1.00\n",
        "\u{feff}#YANEURAOU-DB2016 1.00\r\n# NOE:3\r\n",
    ] {
        assert!(
            matches!(
                parsed(text).unwrap_err(),
                BookError::Truncated {
                    declared: 3,
                    read: 0
                }
            ),
            "{text:?}"
        );
    }
}
