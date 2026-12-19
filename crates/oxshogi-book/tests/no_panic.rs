//! 壊れた入力で panic しないこと（要件 17）。書いた定跡（テキスト定跡と `.ybb`）と、Apery の配布物の定跡と ShogiGUI が書いた
//! `.sbk` のバイト列を乱数で崩し（バイトの置き換え・差し込み・削除・切り詰め）、読む入口の全部と、定跡を辿る `walk` に流す。種は固定する（`oxshogi` の `tests/support/config.rs`）。

use std::io::Cursor;

use oxshogi_book::{
    read_shogigui_sbk, read_yaneuraou_db, walk, write_shogigui_sbk, write_yaneuraou_db,
    write_yaneuraou_ybb, AperyBin, BookKey, DbLimits, SortedYaneuraouDb, YaneuraouYbb,
    YbbMoveDepth, DEFAULT_MAX_EXPANDED_BYTES,
};
use proptest::prelude::*;

#[path = "../../oxshogi/tests/support/config.rs"]
mod config;
mod support;
use config::config;
use support::books::{book_of, entry_seeds};

const APERY_BOOK: &[u8] = include_bytes!("data/apery-wcsc28-book.bin");
const SHOGIGUI_BOOK: &[u8] = include_bytes!("data/shogigui01.sbk");

/// 平手から辿る手。乱数の定跡は平手から指した局面を持つので、崩した定跡の上でも先へ進む。
const OPENING_MOVES: [&str; 4] = ["7g7f", "2g2f", "5g5f", "P*5e"];

/// 崩し方。位置は長さで割った余りで使う。
#[derive(Debug, Clone)]
enum Damage {
    Replace(usize, u8),
    Insert(usize, Vec<u8>),
    Remove(usize, usize),
    Truncate(usize),
}

fn damage() -> impl Strategy<Value = Damage> {
    // 定跡の語と、改行・空白・NUL・UTF-8 の途中のバイト。
    let words = prop::sample::select(vec![
        b"\n".to_vec(),
        b"\r\n".to_vec(),
        b" ".to_vec(),
        b"\0".to_vec(),
        vec![0xE3, 0x81],
        b"sfen ".to_vec(),
        b"# NOE:9999999999\n".to_vec(),
        b"#YANEURAOU-DB2016 1.00\n".to_vec(),
        b"none".to_vec(),
        b"moves 7g7f".to_vec(),
        b"//".to_vec(),
    ]);
    prop_oneof![
        (any::<usize>(), any::<u8>()).prop_map(|(at, byte)| Damage::Replace(at, byte)),
        (any::<usize>(), words).prop_map(|(at, word)| Damage::Insert(at, word)),
        (any::<usize>(), 1usize..64).prop_map(|(at, len)| Damage::Remove(at, len)),
        any::<usize>().prop_map(Damage::Truncate),
    ]
}

fn apply(bytes: &mut Vec<u8>, damage: &Damage) {
    let at = |n: usize, len: usize| if len == 0 { 0 } else { n % (len + 1) };
    match damage {
        Damage::Replace(n, byte) => {
            if !bytes.is_empty() {
                let i = n % bytes.len();
                bytes[i] = *byte;
            }
        }
        Damage::Insert(n, word) => {
            let i = at(*n, bytes.len());
            bytes.splice(i..i, word.iter().copied());
        }
        Damage::Remove(n, len) => {
            let i = at(*n, bytes.len());
            let end = (i + len).min(bytes.len());
            bytes.drain(i..end);
        }
        Damage::Truncate(n) => {
            let i = at(*n, bytes.len());
            bytes.truncate(i);
        }
    }
}

proptest! {
    #![proptest_config(config(512))]

    /// 崩したテキスト定跡を、展開する読み手と丸読みしない読み手に流す。
    #[test]
    fn a_broken_text_book_does_not_panic(
        seeds in entry_seeds(8),
        damages in prop::collection::vec(damage(), 1..8),
    ) {
        let book = book_of(&seeds);
        let mut bytes = Vec::new();
        write_yaneuraou_db(&mut bytes, &book).expect("書ける");
        for damage in &damages {
            apply(&mut bytes, damage);
        }
        let limits = DbLimits { max_line_bytes: 256, ..DbLimits::default() };
        let hirate = BookKey::from_position(&oxshogi::Position::new()).expect("平手");
        if let Ok(mut expanded) = read_yaneuraou_db(Cursor::new(&bytes), &limits) {
            let _ = walk(&mut expanded.book, &hirate, &OPENING_MOVES);
        }
        if let Ok(mut sorted) = SortedYaneuraouDb::new(Cursor::new(&bytes), limits) {
            for key in book.iter().map(|(key, _)| key) {
                let _ = sorted.find(key);
            }
            let _ = walk(&mut sorted, &hirate, &OPENING_MOVES);
        }
    }

    /// 任意の文字列を局面の鍵にしても panic しない。
    #[test]
    fn any_text_as_a_key_does_not_panic(text in ".{0,300}") {
        let _ = text.parse::<BookKey>();
    }

    /// 崩した `.ybb` を開いて引く。
    #[test]
    fn a_broken_ybb_does_not_panic(
        seeds in entry_seeds(8),
        with_depth: bool,
        damages in prop::collection::vec(damage(), 1..8),
    ) {
        let book = book_of(&seeds);
        let depth = if with_depth { YbbMoveDepth::Included } else { YbbMoveDepth::Omitted };
        let mut bytes = Vec::new();
        write_yaneuraou_ybb(&mut bytes, &book, depth).expect("書ける");
        for damage in &damages {
            apply(&mut bytes, damage);
        }
        if let Ok(mut reader) = YaneuraouYbb::new(Cursor::new(&bytes)) {
            for key in book.iter().map(|(key, _)| key) {
                let _ = reader.find(key);
            }
            let hirate = BookKey::from_position(&oxshogi::Position::new()).expect("平手");
            let _ = walk(&mut reader, &hirate, &OPENING_MOVES);
        }
    }

    /// 崩した Apery の定跡を開いて引き、辿る。崩す元は配布物（`tests/data/README.md`）。
    #[test]
    fn a_broken_apery_book_does_not_panic(
        damages in prop::collection::vec(damage(), 1..8),
    ) {
        let mut bytes = APERY_BOOK.to_vec();
        for damage in &damages {
            apply(&mut bytes, damage);
        }
        if let Ok(mut reader) = AperyBin::new(Cursor::new(&bytes)) {
            let hirate = BookKey::from_position(&oxshogi::Position::new()).expect("平手");
            let _ = reader.find(&hirate);
            let _ = walk(&mut reader, &hirate, &OPENING_MOVES);
        }
    }

    /// 崩した `.sbk` を読み、読めたら辿って書く。崩す元は ShogiGUI が書いたファイル（`tests/data/README.md`）。
    #[test]
    fn a_broken_sbk_does_not_panic(
        damages in prop::collection::vec(damage(), 1..8),
    ) {
        let mut bytes = SHOGIGUI_BOOK.to_vec();
        for damage in &damages {
            apply(&mut bytes, damage);
        }
        if let Ok(mut expanded) = read_shogigui_sbk(Cursor::new(&bytes), DEFAULT_MAX_EXPANDED_BYTES) {
            let hirate = BookKey::from_position(&oxshogi::Position::new()).expect("平手");
            let _ = walk(&mut expanded.book, &hirate, &OPENING_MOVES);
            let _ = write_shogigui_sbk(Vec::new(), &expanded.book);
        }
    }
}
