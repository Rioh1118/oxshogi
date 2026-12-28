//! 持ち駒。

use std::fmt::Write as _;

use crate::color::Color;
use crate::errors::InvalidSfenError;
use crate::piece::{Piece, PieceType, HAND_PIECE_TYPES};

/// SFEN の持ち駒の欄に駒を書く順序。
const SFEN_ORDER: [PieceType; 7] = [
    PieceType::Rook,
    PieceType::Bishop,
    PieceType::Gold,
    PieceType::Silver,
    PieceType::Knight,
    PieceType::Lance,
    PieceType::Pawn,
];

/// 片方の対局者の持ち駒。
///
/// 枚数は負にもなる。計算が `i32` の範囲を超えた場合は、panic せずに桁あふれした値になる。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Hand {
    counts: [i32; 14],
}

impl Hand {
    /// 空の持ち駒を作る。
    pub const fn new() -> Self {
        Self { counts: [0; 14] }
    }

    /// 負の枚数もそのまま返す。
    // `PieceType` は 14 種類で、配列の長さと等しい。
    #[allow(clippy::indexing_slicing)]
    const fn raw_count(&self, kind: PieceType) -> i32 {
        self.counts[kind as usize]
    }

    /// 持ち駒にできる駒の種類と枚数を、飛、角、金、銀、桂、香、歩の順に返す。負の枚数は 0 にする。
    pub fn counts(&self) -> [(PieceType, i32); 7] {
        SFEN_ORDER.map(|kind| (kind, self.count(kind)))
    }

    /// `kind` の枚数を返す。負の枚数は 0 にする。
    pub const fn count(&self, kind: PieceType) -> i32 {
        let count = self.raw_count(kind);
        if count < 0 {
            0
        } else {
            count
        }
    }

    /// `kind` の枚数を変更する。
    // `PieceType` は 14 種類で、配列の長さと等しい。
    #[allow(clippy::indexing_slicing)]
    pub fn set(&mut self, kind: PieceType, count: i32) {
        self.counts[kind as usize] = count;
    }

    /// `kind` を `n` 枚増やし、増やした後の枚数を返す。
    pub fn add(&mut self, kind: PieceType, n: i32) -> i32 {
        let count = self.raw_count(kind).wrapping_add(n);
        self.set(kind, count);
        count
    }

    /// `kind` を `n` 枚減らし、減らした後の枚数を返す。持っている枚数より多く減らすと、負になる。
    pub fn reduce(&mut self, kind: PieceType, n: i32) -> i32 {
        let count = self.raw_count(kind).wrapping_sub(n);
        self.set(kind, count);
        count
    }

    /// 持ち駒にできる駒の種類と枚数を、歩、香、桂、銀、金、角、飛の順に返す。負の枚数もそのまま返す。
    pub fn iter(&self) -> impl Iterator<Item = (PieceType, i32)> {
        HAND_PIECE_TYPES
            .map(|kind| (kind, self.raw_count(kind)))
            .into_iter()
    }

    /// 先手の持ち駒としての SFEN の表記を返す。
    pub fn sfen_black(&self) -> String {
        self.format_sfen_for(Color::Black)
    }

    /// 後手の持ち駒としての SFEN の表記を返す。
    pub fn sfen_white(&self) -> String {
        self.format_sfen_for(Color::White)
    }

    /// `color` の側の持ち駒としての SFEN の表記（`R2P`）を返す。駒がなければ `-` を返す。
    pub fn format_sfen_for(&self, color: Color) -> String {
        let mut written = String::new();
        if !self.push_sfen_for(color, &mut written) {
            written.push('-');
        }
        written
    }

    /// 両者の持ち駒を、SFEN の持ち駒の欄にする。どちらにも駒がなければ `-` を返す。
    pub fn format_sfen(black: &Self, white: &Self) -> String {
        let mut written = String::new();
        Self::push_sfen(black, white, &mut written);
        written
    }

    /// [`Hand::format_sfen`] の文字列を `out` の末尾に加える。
    pub(crate) fn push_sfen(black: &Self, white: &Self, out: &mut String) {
        let wrote_black = black.push_sfen_for(Color::Black, out);
        let wrote_white = white.push_sfen_for(Color::White, out);
        if !wrote_black && !wrote_white {
            out.push('-');
        }
    }

    /// 1枚でも書いたら真を返す。
    fn push_sfen_for(&self, color: Color, out: &mut String) -> bool {
        let mut wrote = false;
        for kind in SFEN_ORDER {
            let count = self.count(kind);
            if count == 0 {
                continue;
            }
            match u8::try_from(count) {
                Ok(1) => {}
                Ok(digit @ 2..=9) => out.push(char::from(b'0' + digit)),
                _ => {
                    let _ = write!(out, "{count}");
                }
            }
            out.push_str(Piece::new(color, kind).sfen());
            wrote = true;
        }
        wrote
    }

    /// SFEN の持ち駒の欄なら真を返す。駒の順序と、同じ駒の重複は検査しない。
    pub fn is_valid_sfen(sfen: &str) -> bool {
        Self::parse_valid_sfen(sfen).is_ok()
    }

    /// SFEN の持ち駒の欄から、先手と後手の持ち駒を読む。
    ///
    /// 読めない部分は飛ばす（`x2P` は歩2枚、`123P` は歩 23 枚）。`-` なら両方とも空になる。それ以外で駒を1つも読めなければ、`None` を返す。
    /// 読めない部分を許さない場合は、先に [`Hand::is_valid_sfen`] を呼ぶ。
    pub fn parse_sfen(sfen: &str) -> Option<(Self, Self)> {
        Self::add_sections(sfen, |_| true)
    }

    /// SFEN の持ち駒の欄を読む。読めない部分が1つでもあれば失敗する。
    pub(crate) fn parse_valid_sfen(sfen: &str) -> Result<(Self, Self), InvalidSfenError> {
        let mut end = 0;
        let mut gap = None;
        let read = Self::add_sections(sfen, |section| {
            if section.start != end {
                gap = Some(end..section.end);
                return false;
            }
            end = section.end;
            true
        });
        let unread = match read {
            Some(hands) if end == sfen.len() || sfen == "-" => return Ok(hands),
            Some(_) => end..sfen.len(),
            None => gap.unwrap_or(0..sfen.len()),
        };
        Err(InvalidSfenError::InvalidHand(
            sfen.get(unread).unwrap_or(sfen).to_owned(),
        ))
    }

    /// `accept` が偽を返した時点で `None` を返す。
    fn add_sections(sfen: &str, mut accept: impl FnMut(&Section) -> bool) -> Option<(Self, Self)> {
        let mut black = Self::new();
        let mut white = Self::new();
        if sfen == "-" {
            return Some((black, white));
        }
        let mut found = false;
        for section in Sections::new(sfen) {
            if !accept(&section) {
                return None;
            }
            let hand = match section.piece.color() {
                Color::Black => &mut black,
                Color::White => &mut white,
            };
            hand.add(section.piece.kind(), section.count);
            found = true;
        }
        found.then_some((black, white))
    }
}

/// 持ち駒の欄の、枚数と駒の文字の1組。
struct Section {
    start: usize,
    end: usize,
    count: i32,
    piece: Piece,
}

/// 持ち駒の欄から、正規表現 `[0-9]{0,2}[PLNSGBRplnsgbr]` に一致する組を順に取り出す。
struct Sections<'a> {
    bytes: &'a [u8],
    start: usize,
}

impl<'a> Sections<'a> {
    fn new(sfen: &'a str) -> Self {
        Self {
            bytes: sfen.as_bytes(),
            start: 0,
        }
    }
}

impl Iterator for Sections<'_> {
    type Item = Section;

    fn next(&mut self) -> Option<Section> {
        while self.start < self.bytes.len() {
            let rest = self.bytes.get(self.start..)?;
            let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
            let letter = self.start + digits;
            let piece = self
                .bytes
                .get(letter)
                .filter(|byte| b"PLNSGBRplnsgbr".contains(byte))
                .and_then(|&byte| Piece::from_sfen_letter(false, byte));
            let Some(piece) = piece else {
                self.start = letter + 1;
                continue;
            };
            let start = letter - digits.min(2);
            let count = self
                .bytes
                .get(start..letter)
                .filter(|digits| !digits.is_empty())
                .map_or(1, |digits| {
                    digits
                        .iter()
                        .fold(0, |count, digit| count * 10 + i32::from(digit - b'0'))
                });
            self.start = letter + 1;
            return Some(Section {
                start,
                end: letter + 1,
                count,
                piece,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwritten_counts_of_pieces_not_in_hand_are_zero() {
        let mut hand = Hand::new();
        assert_eq!(hand.count(PieceType::King), 0);
        assert_eq!(hand.add(PieceType::Dragon, 1), 1);
        hand.set(PieceType::King, 2);
        assert_eq!(hand.count(PieceType::King), 2);
        assert_eq!(hand.reduce(PieceType::King, 3), -1);
        assert_eq!(hand.count(PieceType::King), 0);
    }

    #[test]
    fn counts_wrap_around_at_the_ends_of_i32_without_panicking() {
        let mut hand = Hand::new();
        hand.set(PieceType::Pawn, i32::MAX);
        assert_eq!(hand.add(PieceType::Pawn, 1), i32::MIN);
        assert_eq!(hand.reduce(PieceType::Pawn, 1), i32::MAX);
        assert_eq!(hand.sfen_black(), format!("{}P", i32::MAX));
    }

    #[test]
    fn sections_are_picked_like_the_regular_expression() {
        for (sfen, valid, written) in [
            ("-", true, Some("-")),
            ("2P", true, Some("2P")),
            ("00P", true, Some("-")),
            ("R2Pb", true, Some("R2Pb")),
            ("x2P", false, Some("2P")),
            ("123P", false, Some("23P")),
            ("1234p", false, Some("34p")),
            ("12x", false, None),
            ("K", false, None),
            ("", false, None),
        ] {
            assert_eq!(Hand::is_valid_sfen(sfen), valid, "{sfen}");
            let parsed =
                Hand::parse_sfen(sfen).map(|(black, white)| Hand::format_sfen(&black, &white));
            assert_eq!(parsed.as_deref(), written, "{sfen}");
        }
    }

    #[test]
    fn a_long_run_of_digits_is_scanned_once() {
        let digits = "1".repeat(1_000_000);
        let started = std::time::Instant::now();
        assert!(!Hand::is_valid_sfen(&digits));
        assert_eq!(
            Hand::parse_sfen(&format!("{digits}P")).map(|(black, _)| black.count(PieceType::Pawn)),
            Some(11)
        );
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
    }
}
