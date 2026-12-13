//! 持ち駒。

use crate::color::Color;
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
/// 玉と成った駒の枚数も書ける。tsshogi は駒の種類を問わず枚数を持つので、同じにする。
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
        let written: String = SFEN_ORDER
            .iter()
            .map(|&kind| match self.count(kind) {
                0 => String::new(),
                1 => Piece::new(color, kind).sfen().to_owned(),
                n => format!("{n}{}", Piece::new(color, kind).sfen()),
            })
            .collect();
        if written.is_empty() {
            "-".to_owned()
        } else {
            written
        }
    }

    /// 先手の持ち駒 `black` と後手の持ち駒 `white` を、SFEN の持ち駒の欄に書く。どちらも駒が無ければ `-`。
    pub fn format_sfen(black: &Self, white: &Self) -> String {
        let black = black.sfen_black();
        let white = white.sfen_white();
        if white == "-" {
            black
        } else if black == "-" {
            white
        } else {
            black + &white
        }
    }

    /// `sfen` が SFEN の持ち駒の欄なら真を返す。`-` か、0〜2桁の枚数と駒の文字の並び。
    ///
    /// 駒の並びの順と、同じ駒が2度出るかは見ない。
    pub fn is_valid_sfen(sfen: &str) -> bool {
        if sfen == "-" {
            return true;
        }
        let sections = find_sections(sfen);
        let mut end = 0;
        for section in &sections {
            if section.start != end {
                return false;
            }
            end = section.end;
        }
        !sections.is_empty() && end == sfen.len()
    }

    /// SFEN の持ち駒の欄を読み、先手と後手の持ち駒を返す。`-` なら両方とも空。
    ///
    /// 読めない文字は飛ばし、0〜2桁の枚数と駒の文字の並びを拾って足す（`x2P` は歩2枚、`123P` は歩 23 枚）。
    /// 拾えるものが1つも無ければ `None`。読めない欄を弾くなら、先に [`Hand::is_valid_sfen`] で見る。
    pub fn parse_sfen(sfen: &str) -> Option<(Self, Self)> {
        let mut black = Self::new();
        let mut white = Self::new();
        if sfen == "-" {
            return Some((black, white));
        }
        let sections = find_sections(sfen);
        if sections.is_empty() {
            return None;
        }
        for section in sections {
            let hand = match section.piece.color() {
                Color::Black => &mut black,
                Color::White => &mut white,
            };
            hand.add(section.piece.kind(), section.count);
        }
        Some((black, white))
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
/// tsshogi の正規表現 `/([0-9]{0,2}[PLNSGBRplnsgbr])/g` と同じ所を拾う。数字が3桁以上続くと、
/// 先頭の数字を飛ばし、駒の文字の前の2桁を枚数にする。数字が無ければ1枚。
fn find_sections(sfen: &str) -> Vec<Section> {
    let bytes = sfen.as_bytes();
    let mut sections = Vec::new();
    let mut start = 0;
    while start < bytes.len() {
        let digits = bytes
            .iter()
            .skip(start)
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let letter = start + digits;
        let piece = bytes
            .get(letter)
            .filter(|byte| b"PLNSGBRplnsgbr".contains(byte))
            .and_then(|_| sfen.get(letter..=letter))
            .and_then(Piece::from_sfen);
        match piece {
            Some(piece) if digits <= 2 => {
                let count = sfen
                    .get(start..letter)
                    .and_then(|digits| digits.parse().ok())
                    .unwrap_or(1);
                sections.push(Section {
                    start,
                    end: letter + 1,
                    count,
                    piece,
                });
                start = letter + 1;
            }
            _ => start += 1,
        }
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    // DIFF-001: tsshogi は一度も書いていない玉と成った駒の枚数を NaN と返す（`Math.max(undefined, 0)`）。Rust の整数では
    // 表せないので 0 を返す。`set` で書いた後は tsshogi と同じ。`add`・`reduce` は、
    // tsshogi では NaN に足すので NaN のまま、Rust は 0 に足した数を返す。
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
}
