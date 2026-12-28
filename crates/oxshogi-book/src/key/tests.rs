//! obs-shogi の `src-tauri/src/book/sfen/key.rs` のテストを移したもの（版 `8645ca30`）。
//! エラーの文言を見るテストは、文言によらない形に変えた。文言は obs-shogi が作る。

use super::*;

fn key(input: &str) -> String {
    input.parse::<BookKey>().expect("鍵にできるはず").0
}

fn reason(input: &str) -> InvalidBookKeyError {
    input.parse::<BookKey>().expect_err("鍵にできないはず")
}

const HIRATE_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
const HIRATE_BOOK_KEY: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b -";

/// 玉だけの盤。平手の盤に持ち駒を加えると、駒が1組を超えるため使う。
const BARE_BOARD: &str = "4k4/9/9/9/9/9/9/9/4K4";

fn bare_with_hands(hands: &str) -> String {
    format!("{BARE_BOARD} b {hands} 1")
}

#[test]
fn a_long_input_is_rejected_with_a_short_excerpt() {
    let huge = "x".repeat(100_000);
    for input in [huge.clone(), format!("{HIRATE_SFEN} {huge}")] {
        let shown = reason(&input).to_string();
        assert!(shown.chars().count() < 200, "len={}", shown.chars().count());
    }
}

#[test]
fn a_long_token_is_cut_in_the_reason() {
    let long_token = "x".repeat(150);
    for (input, expected) in [
        (format!("{BARE_BOARD} b - 1 {long_token}"), "ExtraToken"),
        (format!("{BARE_BOARD} b - {long_token}"), "InvalidSfen"),
        (format!("{BARE_BOARD} b {long_token} 1"), "InvalidSfen"),
    ] {
        let err = reason(&input);
        assert!(format!("{err:?}").starts_with(expected), "{err:?}");
        let shown = match err {
            InvalidBookKeyError::ExtraToken(shown)
            | InvalidBookKeyError::InvalidSfen { excerpt: shown, .. } => shown,
            other => panic!("{other:?}"),
        };
        assert!(shown.ends_with('…'), "{shown}");
        assert!(shown.chars().count() <= crate::error::MAX_EXCERPT_CHARS + 1);
    }
}

/// 別の USI の実装（shogi_core）が書く SFEN と比べる。
#[test]
fn the_key_matches_what_a_usi_implementation_writes() {
    use shogi_core::{Color, PartialPosition, Piece, PieceKind, Square};

    /// 盤から持ち駒に移す駒の、側、種類、マス目（筋、段）。
    type Moved = (Color, PieceKind, (u8, u8));
    let moved: [&[Moved]; 4] = [
        &[],
        &[
            (Color::Black, PieceKind::Pawn, (1, 7)),
            (Color::Black, PieceKind::Rook, (2, 8)),
        ],
        &[
            (Color::Black, PieceKind::Pawn, (1, 7)),
            (Color::Black, PieceKind::Pawn, (2, 7)),
            (Color::White, PieceKind::Lance, (1, 1)),
            (Color::White, PieceKind::Gold, (4, 1)),
        ],
        &[
            (Color::Black, PieceKind::Bishop, (8, 8)),
            (Color::Black, PieceKind::Silver, (3, 9)),
            (Color::Black, PieceKind::Knight, (2, 9)),
            (Color::White, PieceKind::Bishop, (2, 2)),
        ],
    ];
    for pieces in moved {
        let mut position = PartialPosition::startpos();
        for (color, kind, (file, rank)) in pieces {
            let square = Square::new(*file, *rank).expect("盤の中");
            assert_eq!(position.piece_at(square), Some(Piece::new(*kind, *color)));
            position.piece_set(square, None);
            let hand = position.hand_of_a_player_mut(*color);
            *hand = hand.added(*kind).expect("1組を超えない");
        }
        let sfen = position.to_sfen_owned();
        let expected = sfen.rsplit_once(' ').expect("手数の欄がある").0;
        assert_eq!(key(&sfen), expected, "sfen={sfen}");
    }
}

#[test]
fn a_book_key_does_not_carry_slack_capacity() {
    for sfen in [
        HIRATE_SFEN,
        "lnsgkgsnl/1r5b1/pppppppp1/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w p 5",
    ] {
        let key: BookKey = sfen.parse().expect("鍵にできる");
        assert_eq!(key.0.capacity(), key.0.len(), "{sfen}");
    }
}

/// 玉以外の 38 枚を、`1X` の形で1枚ずつ持ち駒に書く。
#[test]
fn a_maximally_spelled_board_is_accepted() {
    let board = concat!(
        "111111111/",
        "111111111/",
        "111111111/",
        "111111111/",
        "1K1k11111/",
        "111111111/",
        "111111111/",
        "111111111/",
        "111111111",
    );
    let hands = concat!(
        "1R1R1B1B",
        "1G1G1G1G",
        "1S1S1S1S",
        "1N1N1N1N",
        "1L1L1L1L",
        "1P1P1P1P1P1P1P1P1P1P1P1P1P1P1P1P1P1P",
    );
    let input = format!("position sfen {board} b {hands} 4294967295");
    assert_eq!(key(&input), "9/9/9/9/1K1k5/9/9/9/9 b 2R2B4G4S4N4L18P");
}

#[test]
fn extra_whitespace_does_not_change_the_key() {
    let gap = " ".repeat(100);
    let padded = format!("{gap}position{gap}sfen{gap}{BARE_BOARD}{gap}b{gap}-{gap}1{gap}");
    assert_eq!(key(&padded), key(&format!("{BARE_BOARD} b - 1")));
}

#[test]
fn drops_the_move_number() {
    assert_eq!(key(HIRATE_SFEN), HIRATE_BOOK_KEY);
}

#[test]
fn same_position_with_different_move_number_maps_to_one_key() {
    let early = "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 2";
    let late = "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w - 40";
    assert_eq!(key(early), key(late));
}

#[test]
fn accepts_a_missing_move_number() {
    assert_eq!(key(HIRATE_BOOK_KEY), HIRATE_BOOK_KEY);
}

#[test]
fn strips_the_usi_prefixes() {
    for prefix in ["sfen ", "position sfen "] {
        assert_eq!(
            key(&format!("{prefix}{HIRATE_SFEN}")),
            HIRATE_BOOK_KEY,
            "{prefix}"
        );
    }
}

#[test]
fn expands_startpos() {
    for input in ["startpos", "position startpos", "  startpos  "] {
        assert_eq!(key(input), HIRATE_BOOK_KEY, "{input}");
    }
}

#[test]
fn rejects_a_position_with_moves() {
    for input in [
        "position startpos moves 7g7f",
        "startpos moves 7g7f 3c3d",
        &format!("position sfen {HIRATE_SFEN} moves 7g7f"),
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - moves 7g7f",
    ] {
        assert_eq!(reason(input), InvalidBookKeyError::MovesAttached, "{input}");
    }
}

#[test]
fn rejects_trailing_tokens_after_the_position() {
    for input in ["startpos extra", &format!("{HIRATE_SFEN} extra")] {
        assert_eq!(
            reason(input),
            InvalidBookKeyError::ExtraToken("extra".to_string()),
            "{input}"
        );
    }
}

#[test]
fn an_unreadable_sfen_carries_the_reason_from_the_sfen_reader() {
    let error = reason(&format!("{BARE_BOARD} b x2P 1"));
    assert!(
        matches!(
            &error,
            InvalidBookKeyError::InvalidSfen { reason, .. }
                if *reason == oxshogi::InvalidSfenError::InvalidHand("x2P".to_owned())
        ),
        "{error:?}"
    );
    assert!(
        error
            .to_string()
            .contains(r#"invalid pieces in hand "x2P""#),
        "{error}"
    );
    assert!(std::error::Error::source(&error).is_none());
}

#[test]
fn rejects_a_non_numeric_move_number() {
    assert!(matches!(
        reason("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - x"),
        InvalidBookKeyError::InvalidSfen { .. }
    ));
}

#[test]
fn keeps_the_hand_field() {
    assert!(key(&bare_with_hands("P2p")).ends_with(" b P2p"));
}

#[test]
fn hand_spelling_does_not_change_the_key() {
    let canonical = key(&bare_with_hands("2P2p"));
    for spelling in ["2p2P", "PP2p", "2Ppp", "pp2P"] {
        assert_eq!(key(&bare_with_hands(spelling)), canonical, "{spelling}");
    }
}

#[test]
fn hands_are_written_in_a_fixed_order() {
    let folded = key(&bare_with_hands("pLbR"));
    assert!(folded.ends_with(" b RLbp"), "{folded}");
}

/// obs-shogi はこの書き方を受け付けなかった。
#[test]
fn leading_zeros_are_read_as_the_sfen_reader_reads_them() {
    assert_eq!(key(&bare_with_hands("01P")), key(&bare_with_hands("P")));
    assert_eq!(key(&bare_with_hands("0P")), key(&bare_with_hands("-")));
    for ply in ["01", "0001", "+1"] {
        assert_eq!(
            key(&format!("{BARE_BOARD} b - {ply}")),
            key(&format!("{BARE_BOARD} b - 1")),
            "{ply}"
        );
    }
    // SFEN の持ち駒の枚数は2桁までしか読めない。
    for hands in ["018P", "001P"] {
        assert!(matches!(
            reason(&bare_with_hands(hands)),
            InvalidBookKeyError::InvalidSfen { .. }
        ));
    }
}

#[test]
fn an_explicit_count_of_one_is_accepted() {
    assert_eq!(key(&bare_with_hands("1P")), key(&bare_with_hands("P")));
    assert_eq!(key(&bare_with_hands("1P1p")), key(&bare_with_hands("Pp")));
}

#[test]
fn rejects_a_broken_hand_field() {
    for hands in ["2", "-P", "P-", "+P", "x"] {
        assert!(
            matches!(
                reason(&bare_with_hands(hands)),
                InvalidBookKeyError::InvalidSfen { .. }
            ),
            "{hands}"
        );
    }
    assert_eq!(
        reason(&bare_with_hands("19P")),
        InvalidBookKeyError::TooManyPieces
    );
}

/// 玉の枚数の検査で先に失敗しないように、玉のない盤を使う。
#[test]
fn a_king_cannot_be_in_hand() {
    for hands in ["K", "k"] {
        assert!(matches!(
            reason(&format!("9/9/9/9/9/9/9/9/9 b {hands} 1")),
            InvalidBookKeyError::InvalidSfen { .. }
        ));
    }
}

#[test]
fn rejects_a_broken_board() {
    for board in [
        // 段が8つしかない
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1",
        // マス目が9つでない段がある
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNLL",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/8",
        // 駒でない文字がある
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNX",
        // + の後に駒がない
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSN+",
    ] {
        assert!(
            matches!(
                reason(&format!("{board} b - 1")),
                InvalidBookKeyError::InvalidSfen { .. }
            ),
            "{board}"
        );
    }
}

/// 駒の枚数の検査で先に失敗しない盤を使う。
#[test]
fn gold_and_king_cannot_be_promoted() {
    for board in ["4k4/9/9/9/9/9/9/9/3+GK4", "4k4/9/9/9/9/9/9/9/3+KG4"] {
        assert!(
            matches!(
                reason(&format!("{board} b - 1")),
                InvalidBookKeyError::InvalidSfen { .. }
            ),
            "{board}"
        );
    }
}

/// 盤と持ち駒の合計で数える。平手の盤には歩が 18 枚ある。
#[test]
fn rejects_more_pieces_than_the_set_holds() {
    for hands in ["18P1P", "9P9P1P", "3R", "3r", "2R1r", "5G"] {
        assert_eq!(
            reason(&bare_with_hands(hands)),
            InvalidBookKeyError::TooManyPieces,
            "{hands}"
        );
    }
    assert_eq!(
        reason("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b P 1"),
        InvalidBookKeyError::TooManyPieces
    );
    for board in [
        "KKKKKKKKK/9/9/9/9/9/9/9/9",
        // 玉の合計は2枚だが、片方の側に2枚ある
        "3kk4/9/9/9/9/9/9/9/9",
        "PPPPPPPPP/PPPPPPPPP/PPPPPPPPP/PPPPPPPPP/PPPPPPPPP/PPPPPPPPP/PPPPPPPPP/PPPPPPPPP/PPPPPPPPP",
    ] {
        assert_eq!(
            reason(&format!("{board} b - 1")),
            InvalidBookKeyError::TooManyPieces,
            "{board}"
        );
    }
}

#[test]
fn a_huge_hand_count_is_rejected() {
    assert_eq!(
        reason(&bare_with_hands("19P")),
        InvalidBookKeyError::TooManyPieces
    );
    for hands in ["4294967295P", "99999999999P"] {
        assert!(matches!(
            reason(&bare_with_hands(hands)),
            InvalidBookKeyError::InvalidSfen { .. }
        ));
    }
}

#[test]
fn an_empty_square_run_has_one_spelling() {
    let split = key("4k22/9/9/9/9/9/9/9/4K4 b - 1");
    let folded = key("4k4/9/9/9/9/9/9/9/4K4 b - 1");
    assert_eq!(split, folded);
    assert!(folded.starts_with("4k4/"), "{folded}");
    assert_eq!(key("4k4/45/9/9/9/9/9/9/4K4 b - 1"), folded);
}

#[test]
fn a_key_is_stable_when_normalized_again() {
    for input in [
        HIRATE_SFEN,
        "startpos",
        "4k22/9/9/9/9/9/9/9/4K4 b - 1",
        &bare_with_hands("pLbR"),
        &bare_with_hands("18P"),
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5+R1/LNSGKGSNL w - 40",
    ] {
        let once: BookKey = input.parse().expect("鍵にできる");
        let twice: BookKey = once.as_str().parse().expect("鍵にできる");
        assert_eq!(once, twice, "{input}");
    }
}

#[test]
fn accepts_promoted_pieces_on_the_board() {
    let board = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5+R1/LNSGKGSNL";
    assert!(format!("{board} b - 1").parse::<BookKey>().is_ok());
}

#[test]
fn rejects_input_that_is_not_a_position() {
    for (input, expected) in [
        ("", InvalidBookKeyError::Empty),
        ("   ", InvalidBookKeyError::Empty),
        ("sfen", InvalidBookKeyError::Empty),
        ("lnsgkgsnl", InvalidBookKeyError::Incomplete),
        ("sfen lnsgkgsnl", InvalidBookKeyError::Incomplete),
        ("lnsgkgsnl b", InvalidBookKeyError::Incomplete),
    ] {
        assert_eq!(reason(input), expected, "{input:?}");
    }
    assert!(matches!(
        reason("lnsgkgsnl x - 1"),
        InvalidBookKeyError::InvalidSfen { .. }
    ));
}

#[test]
fn a_key_comes_back_from_its_position() {
    let key: BookKey = "4k22/9/9/9/9/9/9/9/4K4 w 2Pr 7"
        .parse()
        .expect("鍵にできる");
    let position = key.to_position().expect("局面に戻せる");
    assert_eq!(BookKey::from_position(&position), Ok(key));
}

#[test]
fn the_move_number_is_returned_when_it_is_a_number() {
    assert_eq!(parse_position(HIRATE_SFEN).map(|(_, ply)| ply), Ok(Some(1)));
    assert_eq!(
        parse_position(HIRATE_BOOK_KEY).map(|(_, ply)| ply),
        Ok(None)
    );
    assert_eq!(
        parse_position(&format!("{BARE_BOARD} b - +1")).map(|(_, ply)| ply),
        Ok(None)
    );
}
