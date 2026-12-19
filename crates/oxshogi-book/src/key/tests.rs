//! obs-shogi の `src-tauri/src/book/sfen/key.rs` のテストを移したもの（版 `8645ca30`）。
//! 理由の文と復帰の案内を見るテストは、文言を持たない形に替えた（obs-shogi が組む）。

use super::*;

fn key(input: &str) -> String {
    input.parse::<BookKey>().expect("鍵にできるはず").0
}

fn reason(input: &str) -> InvalidBookKeyError {
    input.parse::<BookKey>().expect_err("鍵にできないはず")
}

const HIRATE_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
const HIRATE_BOOK_KEY: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b -";

/// 玉だけの盤。持ち駒の書き方を試すのに使う。平手のままだと盤の駒と合わせて1組を超える。
const BARE_BOARD: &str = "4k4/9/9/9/9/9/9/9/4K4";

fn bare_with_hands(hands: &str) -> String {
    format!("{BARE_BOARD} b {hands} 1")
}

/// 長い入力は断り、理由に載る抜き書きは短い。抜き書きが長いと、失敗1回でログが押し流される。
#[test]
fn a_long_input_is_rejected_with_a_short_excerpt() {
    let huge = "x".repeat(100_000);
    for input in [huge.clone(), format!("{HIRATE_SFEN} {huge}")] {
        let shown = reason(&input).to_string();
        assert!(shown.chars().count() < 200, "len={}", shown.chars().count());
    }
}

/// 理由に入力を載せる条件分岐ごとに、抜き書きが切られていること。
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

/// 鍵を、別の USI の実装（shogi_core）が書く SFEN と突き合わせる。期待値を手書きにすると、持ち駒の並びの決まりが
/// 変わっても気づけない。
#[test]
fn the_key_matches_what_a_usi_implementation_writes() {
    use shogi_core::{Color, PartialPosition, Piece, PieceKind, Square};

    /// 盤から持ち駒へ移す駒（手番・駒の種類・いまの升の筋と段）。持ち駒へ足すだけだと1組を超える。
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

/// 鍵は余分な容量を持たない。定跡を展開している間ずっと持つので、余りがそのまま残る。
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

/// 盤に玉2枚だけを置き、残りの 38 枚を1枚ずつ（`1X`）持ち駒に書いた、いちばん長い書き方の局面も鍵にできる。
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

/// 語の間の空白はいくつでもよい。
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

/// 同じ局面は手数が違っても同じ鍵。定跡が引けるかを決める性質。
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

/// 指し手の並びは当てないので受けない。黙って捨てると、進めたはずの局面に別の局面の候補手を返す。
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
    let source = std::error::Error::source(&error).map(ToString::to_string);
    assert_eq!(
        source.as_deref(),
        Some(r#"Invalid SFEN: invalid pieces in hand "x2P""#)
    );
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

/// 同じ持ち駒は、別の書き方でも同じ鍵。
#[test]
fn hand_spelling_does_not_change_the_key() {
    let canonical = key(&bare_with_hands("2P2p"));
    for spelling in ["2p2P", "PP2p", "2Ppp", "pp2P"] {
        assert_eq!(key(&bare_with_hands(spelling)), canonical, "{spelling}");
    }
}

/// 先手（大文字）が先、その中は飛・角・金・銀・桂・香・歩の順。
#[test]
fn hands_are_written_in_a_fixed_order() {
    let folded = key(&bare_with_hands("pLbR"));
    assert!(folded.ends_with(" b RLbp"), "{folded}");
}

/// 枚数の先頭の 0 と、数字を含む手数の欄は、`oxshogi` の SFEN の読み手が読むとおりに読む（obs-shogi は断っていた）。
/// 読めた局面の鍵は、0 を付けない書き方の鍵と同じ。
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
    // 3桁の枚数は SFEN の持ち駒の欄として読めない。
    for hands in ["018P", "001P"] {
        assert!(matches!(
            reason(&bare_with_hands(hands)),
            InvalidBookKeyError::InvalidSfen { .. }
        ));
    }
}

/// 枚数 `1` を明示した書き方は SFEN として正しく、省いた書き方と同じ鍵になる。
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

/// 玉は持ち駒にできない。玉の居ない盤で当てる（玉が先後1枚ずつ在る盤だと、玉の枚数の検査で落ちて、ここを見ない）。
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
        // 8段しかない
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1",
        // 段の升が9にならない
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNLL",
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/8",
        // 駒でない文字
        "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNX",
        // + の後ろに駒が無い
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

/// 金と玉は成れない。駒の数に当たらない盤で当てる。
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

/// 1組を超える駒の局面は将棋に無いので、どの定跡にも載っていない。通すと「定跡に無い」と見分けられない。
#[test]
fn rejects_more_pieces_than_the_set_holds() {
    for hands in ["18P1P", "9P9P1P", "3R", "3r", "2R1r", "5G"] {
        assert_eq!(
            reason(&bare_with_hands(hands)),
            InvalidBookKeyError::TooManyPieces,
            "{hands}"
        );
    }
    // 盤と持ち駒を通して数える。平手には歩が 18 枚ある。
    assert_eq!(
        reason("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b P 1"),
        InvalidBookKeyError::TooManyPieces
    );
    for board in [
        "KKKKKKKKK/9/9/9/9/9/9/9/9",
        // 同じ側に玉が2枚。合計は2枚なので、片側ずつ見る検査でしか落ちない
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

/// 空きの升の数字の分け方によらず、同じ鍵になる。
#[test]
fn an_empty_square_run_has_one_spelling() {
    let split = key("4k22/9/9/9/9/9/9/9/4K4 b - 1");
    let folded = key("4k4/9/9/9/9/9/9/9/4K4 b - 1");
    assert_eq!(split, folded);
    assert!(folded.starts_with("4k4/"), "{folded}");
    assert_eq!(key("4k4/45/9/9/9/9/9/9/4K4 b - 1"), folded);
}

/// 鍵をもう一度鍵にしても同じ。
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

/// 欄が欠けたものと、手番が読めないもの。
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

/// 鍵から局面へ戻し、また鍵にすると同じ鍵。
#[test]
fn a_key_comes_back_from_its_position() {
    let key: BookKey = "4k22/9/9/9/9/9/9/9/4K4 w 2Pr 7"
        .parse()
        .expect("鍵にできる");
    let position = key.to_position().expect("局面に戻せる");
    assert_eq!(BookKey::from_position(&position), Ok(key));
}

/// 手数は欄が 10 進の数のときだけ返す。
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
