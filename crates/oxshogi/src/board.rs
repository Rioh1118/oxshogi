//! 盤面。

use crate::color::{reverse_color, Color};
use crate::direction::{resolve_move_type, reverse_direction, MoveType, DIRECTIONS};
use crate::errors::InvalidSfenError;
use crate::piece::{Piece, PieceType};
use crate::square::Square;

const STANDARD_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL";

/// 盤面の SFEN の文字列に確保する容量。やねうら王の定跡 225 万局面で最も長い盤面は 79 文字だった。
const SFEN_CAPACITY: usize = 80;

/// 利きを調べるときに、盤面を変更せずに置く仮定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PowerDetectionOption {
    /// 駒があると仮定するマス目。ここで利きが止まる。このマス目にある駒の利きは数えない。
    pub filled: Option<Square>,
    /// 駒がないと仮定するマス目。
    pub ignore: Option<Square>,
}

/// 81 マスと、そこにある駒。
///
/// マス目は [`Square::index`] の番号で区別する。盤の外のマス目でも、番号が 0〜80 なら盤の中のマス目として扱う
/// （`Square::new(0, 1)` は 9二 になる）。番号が範囲の外なら、駒がないものとして読み、書き込みは無視する。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Board {
    squares: [Option<Piece>; 81],
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    /// 平手の開始局面の盤面を作る。
    pub fn new() -> Self {
        Self {
            squares: parse_sfen_squares(STANDARD_SFEN).unwrap_or([None; 81]),
        }
    }

    fn slot(square: Square) -> Option<usize> {
        usize::try_from(square.index())
            .ok()
            .filter(|&index| index < 81)
    }

    fn put(&mut self, square: Square, piece: Option<Piece>) {
        if let Some(slot) = Self::slot(square).and_then(|index| self.squares.get_mut(index)) {
            *slot = piece;
        }
    }

    /// `square` の駒を返す。
    pub fn at(&self, square: Square) -> Option<Piece> {
        Self::slot(square).and_then(|index| self.squares.get(index).copied().flatten())
    }

    /// `square` に駒を置く。既にある駒は置き換える。
    pub fn set(&mut self, square: Square, piece: Piece) {
        self.put(square, Some(piece));
    }

    /// 2つのマス目の駒を入れ替える。
    pub fn swap(&mut self, square1: Square, square2: Square) {
        let piece1 = self.at(square1);
        let piece2 = self.at(square2);
        self.put(square1, piece2);
        self.put(square2, piece1);
    }

    /// `square` の駒を取り除いて返す。
    pub fn remove(&mut self, square: Square) -> Option<Piece> {
        let removed = self.at(square);
        self.put(square, None);
        removed
    }

    fn list_squares(&self, matches: impl Fn(Piece) -> bool) -> Vec<Square> {
        self.squares_with_pieces()
            .filter(|&(_, piece)| matches(piece))
            .map(|(square, _)| square)
            .collect()
    }

    fn squares_with_pieces(&self) -> impl Iterator<Item = (Square, Piece)> + '_ {
        Square::ALL
            .iter()
            .zip(&self.squares)
            .filter_map(|(&square, &piece)| piece.map(|piece| (square, piece)))
    }

    /// 駒の枚数を種類ごとに数える。添字は `PieceType` の値。
    pub(crate) fn count_pieces_by_kind(&self) -> [i32; 14] {
        // 最後の要素は空のマス目の数。駒があるかどうかの条件分岐をなくして速くする。
        let mut counts = [0_i32; 15];
        for square in &self.squares {
            let slot = square.map_or(14, |piece| piece.kind() as usize);
            if let Some(count) = counts.get_mut(slot) {
                *count += 1;
            }
        }
        let mut kinds = [0; 14];
        for (kind, count) in kinds.iter_mut().zip(counts) {
            *kind = count;
        }
        kinds
    }

    /// マス目ごとに、駒があれば駒を区別する 1〜28 の番号、なければ 0 を返す。
    pub(crate) fn piece_numbers(&self) -> [u8; 81] {
        const KINDS: u8 = crate::piece::PIECE_TYPES.len() as u8;
        self.squares.map(|square| {
            square.map_or(0, |piece| {
                1 + piece.color() as u8 * KINDS + piece.kind() as u8
            })
        })
    }

    /// 駒があるマス目を、[`Square::index`] の順に返す。
    pub fn list_non_empty_squares(&self) -> Vec<Square> {
        self.list_squares(|_| true)
    }

    /// `color` の側の駒があるマス目を、[`Square::index`] の順に返す。
    pub fn list_squares_by_color(&self, color: Color) -> Vec<Square> {
        self.list_squares(|piece| piece.color() == color)
    }

    /// `target` と同じ駒があるマス目を、[`Square::index`] の順に返す。
    pub fn list_squares_by_piece(&self, target: Piece) -> Vec<Square> {
        self.list_squares(|piece| piece == target)
    }

    /// 全部の駒を取り除く。
    pub fn clear(&mut self) {
        self.squares = [None; 81];
    }

    /// 盤面の SFEN の表記を返す。
    pub fn sfen(&self) -> String {
        let mut written = String::with_capacity(SFEN_CAPACITY);
        self.push_sfen(&mut written);
        written
    }

    /// [`Board::sfen`] の文字列を `out` の末尾に加える。
    pub(crate) fn push_sfen(&self, out: &mut String) {
        for (y, row) in self.squares.chunks(9).enumerate() {
            if y > 0 {
                out.push('/');
            }
            let mut empty = 0u8;
            for piece in row {
                match piece {
                    Some(piece) => {
                        if empty > 0 {
                            out.push(char::from(b'0' + empty));
                            empty = 0;
                        }
                        for &letter in piece.sfen().as_bytes() {
                            out.push(char::from(letter));
                        }
                    }
                    None => empty += 1,
                }
            }
            if empty > 0 {
                out.push(char::from(b'0' + empty));
            }
        }
    }

    pub(crate) fn parse_sfen(sfen: &str) -> Result<Self, InvalidSfenError> {
        parse_sfen_squares(sfen).map(|squares| Self { squares })
    }

    /// 盤面を SFEN の表記で置き換える。読めなければ、盤面を変えずに偽を返す。
    pub fn reset_by_sfen(&mut self, sfen: &str) -> bool {
        match parse_sfen_squares(sfen) {
            Ok(squares) => {
                self.squares = squares;
                true
            }
            Err(_) => false,
        }
    }

    /// `color` の側の玉があるマス目を返す。2枚以上あれば、[`Square::index`] が最も小さいものを返す。
    pub fn find_king(&self, color: Color) -> Option<Square> {
        let king = Piece::new(color, PieceType::King);
        self.squares_with_pieces()
            .find(|&(_, piece)| piece == king)
            .map(|(square, _)| square)
    }

    /// `target` に `color` の側の駒の利きがあるなら真を返す。
    pub fn has_power(&self, target: Square, color: Color, option: PowerDetectionOption) -> bool {
        DIRECTIONS.into_iter().any(|direction| {
            let mut step = 0;
            let mut square = target.neighbor(direction);
            while square.is_valid() {
                step += 1;
                if option.filled == Some(square) {
                    return false;
                }
                if option.ignore != Some(square) {
                    if let Some(piece) = self.at(square) {
                        if piece.color() != color {
                            return false;
                        }
                        return match resolve_move_type(piece, reverse_direction(direction)) {
                            Some(MoveType::Long) => true,
                            Some(MoveType::Short) => step == 1,
                            None => false,
                        };
                    }
                }
                square = square.neighbor(direction);
            }
            false
        })
    }

    /// `king_color` の側の玉に、相手の駒の利きがあるなら真を返す。玉がなければ偽を返す。
    pub fn is_checked(&self, king_color: Color, option: PowerDetectionOption) -> bool {
        self.find_king(king_color)
            .is_some_and(|king| self.has_power(king, reverse_color(king_color), option))
    }

    /// 盤面の SFEN の表記なら真を返す。
    pub fn is_valid_sfen(sfen: &str) -> bool {
        parse_sfen_squares(sfen).is_ok()
    }
}

fn parse_sfen_squares(sfen: &str) -> Result<[Option<Piece>; 81], InvalidSfenError> {
    let rank_count = || InvalidSfenError::RankCount(sfen.split('/').count());
    let mut squares = [None; 81];
    let bytes = sfen.as_bytes();
    let (mut y, mut x) = (0usize, 0usize);
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let start = at;
        at += 1;
        match byte {
            b'/' => {
                if x != 9 {
                    return Err(InvalidSfenError::RankLength(y + 1));
                }
                if y == 8 {
                    return Err(rank_count());
                }
                y += 1;
                x = 0;
            }
            b'1'..=b'9' => {
                x += usize::from(byte - b'0');
                if x > 9 {
                    return Err(InvalidSfenError::RankLength(y + 1));
                }
            }
            _ => {
                let piece = if byte == b'+' {
                    at += 1;
                    bytes
                        .get(start + 1)
                        .and_then(|&letter| Piece::from_sfen_letter(true, letter))
                } else {
                    Piece::from_sfen_letter(false, byte)
                };
                let Some(piece) = piece else {
                    return Err(InvalidSfenError::InvalidPiece(unreadable_piece(
                        sfen, start,
                    )));
                };
                if x >= 9 {
                    return Err(InvalidSfenError::RankLength(y + 1));
                }
                if let Some(square) = squares.get_mut(y * 9 + x) {
                    *square = Some(piece);
                }
                x += 1;
            }
        }
    }
    if y != 8 {
        return Err(rank_count());
    }
    if x != 9 {
        return Err(InvalidSfenError::RankLength(9));
    }
    Ok(squares)
}

/// 駒として読めない位置 `start` から、エラーに含める文字を取り出す。`+` で始まる場合は次の文字も含める。
fn unreadable_piece(sfen: &str, start: usize) -> String {
    let rest = sfen.get(start..).unwrap_or_default();
    let length = if rest.starts_with('+') { 2 } else { 1 };
    rest.chars().take(length).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_sfen_is_valid() {
        assert!(Board::is_valid_sfen(STANDARD_SFEN));
        assert_eq!(Board::new().sfen(), STANDARD_SFEN);
    }

    #[test]
    fn only_nine_rows_of_exactly_nine_squares_are_read() {
        let empty_rows = "9/9/9/9/9/9/9/9";
        for (row, read) in [
            ("9", true),
            ("54", true),
            ("1+P+p6", true),
            ("4K4", true),
            ("0P8", false),
            ("8", false),
            ("10", false),
            ("4K5", false),
            ("8+", false),
            ("+K8", false),
            ("+G8", false),
            ("８", false),
            ("", false),
        ] {
            let sfen = format!("{row}/{empty_rows}");
            assert_eq!(Board::is_valid_sfen(&sfen), read, "{sfen}");
        }
        for sfen in [
            "9/9/9/9/9/9/9/9",
            "9/9/9/9/9/9/9/9/9/",
            "9/9/9/9/9/9/9/9/9/9",
            "",
        ] {
            assert!(!Board::is_valid_sfen(sfen), "{sfen}");
        }
    }

    #[test]
    fn a_written_board_reads_back_with_empty_squares_merged() {
        let mut board = Board::new();
        assert!(board.reset_by_sfen("54/1+P+p6/9/9/9/9/9/9/4K4"));
        assert_eq!(board.sfen(), "9/1+P+p6/9/9/9/9/9/9/4K4");
    }

    #[test]
    fn a_piece_set_on_a_square_numbered_outside_the_board_is_not_kept() {
        let outside = Square::new(10, 1);
        assert_eq!(outside.index(), -1);
        let mut board = Board::new();
        board.set(outside, Piece::new(Color::Black, PieceType::Pawn));
        assert_eq!(board.at(outside), None);
        assert_eq!(board, Board::new());
    }

    #[test]
    fn a_square_whose_number_wraps_around_i32_hits_a_square_on_the_board() {
        // 番号の計算が `i32` の範囲を超え、8一の番号の 1 になる段。
        let far = Square::new(9, 954_437_178);
        assert_eq!(far.index(), 1);
        assert_eq!(
            Board::new().at(far),
            Some(Piece::new(Color::White, PieceType::Knight))
        );
    }
}
