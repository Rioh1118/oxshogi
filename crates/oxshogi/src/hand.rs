//! 持ち駒。

use std::fmt::Write as _;

use crate::color::Color;
use crate::errors::InvalidSfenError;
use crate::piece::{Piece, PieceType, HAND_PIECE_TYPES};

/// SFEN の持ち駒の欄で駒を書く順。飛・角・金・銀・桂・香・歩。
const SFEN_ORDER: [PieceType; 7] = [
    PieceType::Rook,
    PieceType::Bishop,
    PieceType::Gold,
    PieceType::Silver,
    PieceType::Knight,
    PieceType::Lance,
    PieceType::Pawn,
];

/// 片方の対局者の持ち駒。駒の種類ごとの枚数を持つ。
///
/// 枚数は減らしすぎると負になる。[`Hand::count`] は負の枚数を 0 として返し、[`Hand::iter`] はそのまま返す。
/// 玉と成った駒の枚数も書ける。
/// 枚数の計算は `i32` の端を越えると反対の端へ回る。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Hand {
    // 添字は `PieceType` の値の順（`PIECE_TYPES` の順）。
    counts: [i32; 14],
}

impl Hand {
    /// 駒を持たない持ち駒を作る。
    pub const fn new() -> Self {
        Self { counts: [0; 14] }
    }

    /// 書いた枚数を丸めずに返す。
    // 添字は `PieceType` の値で、14 種が 14 要素の配列に収まる。
    #[allow(clippy::indexing_slicing)]
    const fn raw_count(&self, kind: PieceType) -> i32 {
        self.counts[kind as usize]
    }

    /// 持ち駒になる駒の種類と枚数を、飛・角・金・銀・桂・香・歩の順に返す。負の枚数は 0 にする。
    pub fn counts(&self) -> [(PieceType, i32); 7] {
        SFEN_ORDER.map(|kind| (kind, self.count(kind)))
    }

    /// `kind` の枚数。負の枚数は 0 を返す。
    pub const fn count(&self, kind: PieceType) -> i32 {
        let count = self.raw_count(kind);
        if count < 0 {
            0
        } else {
            count
        }
    }

    /// `kind` の枚数を `count` に書き換える。
    // 添字は `PieceType` の値で、14 種が 14 要素の配列に収まる。
    #[allow(clippy::indexing_slicing)]
    pub fn set(&mut self, kind: PieceType, count: i32) {
        self.counts[kind as usize] = count;
    }

    /// `kind` を `n` 枚足し、足した後の枚数を丸めずに返す。
    pub fn add(&mut self, kind: PieceType, n: i32) -> i32 {
        let count = self.raw_count(kind).wrapping_add(n);
        self.set(kind, count);
        count
    }

    /// `kind` を `n` 枚減らし、減らした後の枚数を丸めずに返す。負になっても止めない。
    pub fn reduce(&mut self, kind: PieceType, n: i32) -> i32 {
        let count = self.raw_count(kind).wrapping_sub(n);
        self.set(kind, count);
        count
    }

    /// 持ち駒になる駒の種類と枚数を、歩・香・桂・銀・金・角・飛の順に返す。0 枚の駒も返し、負の枚数は丸めない。
    pub fn iter(&self) -> impl Iterator<Item = (PieceType, i32)> {
        HAND_PIECE_TYPES
            .map(|kind| (kind, self.raw_count(kind)))
            .into_iter()
    }

    /// 先手の持ち駒として書いた SFEN の持ち駒の文字列。[`Hand::format_sfen_for`] の先手。
    pub fn sfen_black(&self) -> String {
        self.format_sfen_for(Color::Black)
    }

    /// 後手の持ち駒として書いた SFEN の持ち駒の文字列。[`Hand::format_sfen_for`] の後手。
    pub fn sfen_white(&self) -> String {
        self.format_sfen_for(Color::White)
    }

    /// `color` の持ち駒として SFEN の持ち駒の文字列を書く（`R2Pb` の片方）。駒が無ければ `-`。
    ///
    /// 飛・角・金・銀・桂・香・歩の順に、2枚以上なら枚数を前に付ける。負の枚数の駒は書かない。
    pub fn format_sfen_for(&self, color: Color) -> String {
        let mut written = String::new();
        if !self.push_sfen_for(color, &mut written) {
            written.push('-');
        }
        written
    }

    /// 先手の持ち駒 `black` と後手の持ち駒 `white` を、SFEN の持ち駒の欄に書く。どちらも駒が無ければ `-`。
    pub fn format_sfen(black: &Self, white: &Self) -> String {
        let mut written = String::new();
        Self::push_sfen(black, white, &mut written);
        written
    }

    /// [`Hand::format_sfen`] の欄を `out` の後ろに足す。
    pub(crate) fn push_sfen(black: &Self, white: &Self, out: &mut String) {
        let wrote_black = black.push_sfen_for(Color::Black, out);
        let wrote_white = white.push_sfen_for(Color::White, out);
        if !wrote_black && !wrote_white {
            out.push('-');
        }
    }

    /// `color` の持ち駒の駒を、[`Hand::format_sfen_for`] の形で `out` の後ろに足す。駒が無ければ何も足さない。
    /// 1枚でも足したら真を返す。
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
                // `String` へ書くのは失敗しない。
                _ => {
                    let _ = write!(out, "{count}");
                }
            }
            out.push_str(Piece::new(color, kind).sfen());
            wrote = true;
        }
        wrote
    }

    /// `sfen` が SFEN の持ち駒の欄なら真を返す。`-` か、0〜2桁の枚数と駒の文字の並び。
    ///
    /// 駒の並びの順と、同じ駒が2度出るかは見ない。
    pub fn is_valid_sfen(sfen: &str) -> bool {
        Self::parse_valid_sfen(sfen).is_ok()
    }

    /// SFEN の持ち駒の欄を読み、先手と後手の持ち駒を返す。`-` なら両方とも空。
    ///
    /// 読めない文字は飛ばし、0〜2桁の枚数と駒の文字の並びを拾って足す（`x2P` は歩2枚、`123P` は歩 23 枚）。
    /// 拾えるものが1つも無ければ `None`。読めない欄を弾くなら、先に [`Hand::is_valid_sfen`] で見る。
    pub fn parse_sfen(sfen: &str) -> Option<(Self, Self)> {
        Self::add_sections(sfen, |_| true)
    }

    /// [`Hand::is_valid_sfen`] を満たす欄だけを読む。拾った並びが欄の全部を隙間なく覆うこと。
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
        // 範囲の端は、欄の始まりか駒の字（ASCII）の次なので、文字の境目にある。
        let unread = match read {
            Some(hands) if end == sfen.len() || sfen == "-" => return Ok(hands),
            Some(_) => end..sfen.len(),
            None => gap.unwrap_or(0..sfen.len()),
        };
        Err(InvalidSfenError::InvalidHand(
            sfen.get(unread).unwrap_or(sfen).to_owned(),
        ))
    }

    /// `sfen` から拾った枚数と駒の組を、先手と後手の持ち駒に足す。`-` なら両方とも空。
    /// 拾えるものが1つも無いか、`accept` が偽を返した組があれば `None`。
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

/// SFEN の持ち駒の欄から拾った、枚数と駒の1組。
struct Section {
    start: usize,
    end: usize,
    count: i32,
    piece: Piece,
}

/// `sfen` の前から、0〜2桁の数字と持ち駒の文字（`PLNSGBRplnsgbr`）の並びを重ならないように拾う。
///
/// 正規表現 `/([0-9]{0,2}[PLNSGBRplnsgbr])/g` と同じ所を拾う。数字が3桁以上続くと、
/// 先頭の数字を飛ばし、駒の文字の前の2桁を枚数にする。数字が無ければ1枚。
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
                // 数字の並びの途中から始めても、同じ所で駒の文字が無いと分かる。駒の文字でない所の次から探す。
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

    /// 欄の拾い方は正規表現 `/([0-9]{0,2}[PLNSGBRplnsgbr])/g` と同じ。3桁以上の数字は駒の文字の前の2桁を枚数にする。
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

    /// 数字が長く続く欄でも、拾う手間が長さの2乗にならない。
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
