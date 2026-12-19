//! 盤面。

use crate::color::{reverse_color, Color};
use crate::direction::{resolve_move_type, reverse_direction, MoveType, DIRECTIONS};
use crate::errors::InvalidSfenError;
use crate::piece::{Piece, PieceType};
use crate::square::Square;

/// 平手の開始局面の盤の SFEN。
const STANDARD_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL";

/// [`Board::sfen`] が初めに取る容量。実物の定跡（225 万局面）の盤は、長いもので 79 字。
const SFEN_CAPACITY: usize = 80;

/// [`Board::has_power`] と [`Board::is_checked`] で、盤の駒を仮に変えて利きを調べるための升。
///
/// どちらも `None` なら、盤のままで調べる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PowerDetectionOption {
    /// 駒があるものとして扱う升。利きはこの升で止まり、この升の駒の利きは数えない。
    pub filled: Option<Square>,
    /// 駒が無いものとして扱う升。利きはこの升を通り抜ける。
    pub ignore: Option<Square>,
}

/// 盤面。81 升と、そこにある駒。
///
/// 升は [`Square::index`] の番号で引く。盤の外の升でも、番号が 0〜80 なら盤の中の升に当たる
/// （`Square::new(0, 1)` の番号は 9 で、9二 と同じ）。番号が 0〜80 の外の升には駒が無いものとして読み、
/// 駒を置いても何もしない。
/// 段か筋がおよそ ±2.4 億を越える升は、番号の計算が `i32` の端で回り、盤の中の升に当たることがある。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Board {
    // 添字は `Square::index` の番号。
    squares: [Option<Piece>; 81],
}

impl Default for Board {
    /// [`Board::new`] と同じく、平手の開始局面の盤を返す。
    fn default() -> Self {
        Self::new()
    }
}

impl Board {
    /// 平手の開始局面の盤を作る。
    pub fn new() -> Self {
        Self {
            squares: parse_sfen_squares(STANDARD_SFEN).unwrap_or([None; 81]),
        }
    }

    /// `square` の駒の添字。番号が 0〜80 の外なら `None`。
    fn slot(square: Square) -> Option<usize> {
        usize::try_from(square.index())
            .ok()
            .filter(|&index| index < 81)
    }

    /// `square` に `piece` を置く。駒が無いなら空にする。
    fn put(&mut self, square: Square, piece: Option<Piece>) {
        if let Some(slot) = Self::slot(square).and_then(|index| self.squares.get_mut(index)) {
            *slot = piece;
        }
    }

    /// `square` の駒。駒が無ければ `None`。
    pub fn at(&self, square: Square) -> Option<Piece> {
        Self::slot(square).and_then(|index| self.squares.get(index).copied().flatten())
    }

    /// `square` に `piece` を置く。あった駒は消える。
    pub fn set(&mut self, square: Square, piece: Piece) {
        self.put(square, Some(piece));
    }

    /// `square1` と `square2` の駒を入れ替える。
    pub fn swap(&mut self, square1: Square, square2: Square) {
        let piece1 = self.at(square1);
        let piece2 = self.at(square2);
        self.put(square1, piece2);
        self.put(square2, piece1);
    }

    /// `square` の駒を取り除き、取り除いた駒を返す。駒が無ければ `None`。
    pub fn remove(&mut self, square: Square) -> Option<Piece> {
        let removed = self.at(square);
        self.put(square, None);
        removed
    }

    /// 条件に合う駒のある升を、[`Square::ALL`] の順に並べる。
    fn list_squares(&self, matches: impl Fn(Piece) -> bool) -> Vec<Square> {
        self.squares_with_pieces()
            .filter(|&(_, piece)| matches(piece))
            .map(|(square, _)| square)
            .collect()
    }

    /// 駒のある升と駒を、[`Square::ALL`] の順に返す。
    fn squares_with_pieces(&self) -> impl Iterator<Item = (Square, Piece)> + '_ {
        // `squares` の添字は `Square::index` で、`Square::ALL` は番号の順に並ぶ。
        Square::ALL
            .iter()
            .zip(&self.squares)
            .filter_map(|(&square, &piece)| piece.map(|piece| (square, piece)))
    }

    /// 盤の駒を、駒の種類ごとに数える。添字は `PieceType` の値。
    pub(crate) fn count_pieces_by_kind(&self) -> [i32; 14] {
        // 空きの升を 14 番目に数え、升ごとの分岐をなくす。半分ほどが空きの盤で、分岐の予測が外れ続けるのを避ける。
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

    /// 升ごとの駒の番号を、[`Square::ALL`] の順に返す。空きは 0、駒は手番と種類ごとに 1〜28 の別の番号。
    pub(crate) fn piece_numbers(&self) -> [u8; 81] {
        const KINDS: u8 = crate::piece::PIECE_TYPES.len() as u8;
        self.squares.map(|square| {
            square.map_or(0, |piece| {
                1 + piece.color() as u8 * KINDS + piece.kind() as u8
            })
        })
    }

    /// 駒のある升を、[`Square::ALL`] の順に返す。
    pub fn list_non_empty_squares(&self) -> Vec<Square> {
        self.list_squares(|_| true)
    }

    /// `color` の駒のある升を、[`Square::ALL`] の順に返す。
    pub fn list_squares_by_color(&self, color: Color) -> Vec<Square> {
        self.list_squares(|piece| piece.color() == color)
    }

    /// `target` と同じ駒のある升を、[`Square::ALL`] の順に返す。
    pub fn list_squares_by_piece(&self, target: Piece) -> Vec<Square> {
        self.list_squares(|piece| piece == target)
    }

    /// 全部の升を空にする。
    pub fn clear(&mut self) {
        self.squares = [None; 81];
    }

    /// 盤の SFEN（`lnsgkgsnl/1r5b1/…`）。1段目から、段ごとに9筋から1筋へ書く。
    pub fn sfen(&self) -> String {
        let mut written = String::with_capacity(SFEN_CAPACITY);
        self.push_sfen(&mut written);
        written
    }

    /// 盤の SFEN を `out` の後ろに足す。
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
                        // 1〜2字なので、`push_str` の写しより1字ずつ足す方が速い。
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

    /// 盤の SFEN `sfen` の盤を作る。受け付ける形は [`Board::is_valid_sfen`] と同じ。
    pub(crate) fn parse_sfen(sfen: &str) -> Result<Self, InvalidSfenError> {
        parse_sfen_squares(sfen).map(|squares| Self { squares })
    }

    /// 盤の SFEN `sfen` の盤にする。読めたら真を返す。読めなければ偽を返し、盤を変えない。
    pub fn reset_by_sfen(&mut self, sfen: &str) -> bool {
        match parse_sfen_squares(sfen) {
            Ok(squares) => {
                self.squares = squares;
                true
            }
            Err(_) => false,
        }
    }

    /// `color` の玉の升を返す。[`Square::ALL`] の順で最初の升で、無ければ `None`。
    pub fn find_king(&self, color: Color) -> Option<Square> {
        let king = Piece::new(color, PieceType::King);
        self.squares_with_pieces()
            .find(|&(_, piece)| piece == king)
            .map(|(square, _)| square)
    }

    /// `color` の駒のどれかが `target` に利いていれば真を返す。
    ///
    /// `target` から 12 の向き（桂馬の向きを含む）へ盤の端まで辿り、最初に当たった駒が `color` の駒で、
    /// その向きから `target` へ動けるなら利いているとする。`option` で、駒があるものとして扱う升と、
    /// 無いものとして扱う升を足せる。`target` の駒と、`target` が盤の中かは見ない。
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

    /// `king_color` の玉に王手がかかっていれば真を返す。玉が無ければ偽。
    ///
    /// 玉は [`Board::find_king`] で探し、相手の駒の利きを [`Board::has_power`] で調べる。
    pub fn is_checked(&self, king_color: Color, option: PowerDetectionOption) -> bool {
        self.find_king(king_color)
            .is_some_and(|king| self.has_power(king, reverse_color(king_color), option))
    }

    /// `sfen` が盤の SFEN なら真を返す。`/` で区切った9段が、どれも9升ちょうどを書いていること。
    pub fn is_valid_sfen(sfen: &str) -> bool {
        parse_sfen_squares(sfen).is_ok()
    }
}

/// 盤の SFEN を、[`Square::index`] の順の 81 升に読む。
///
/// `/` で区切った9段が、どれも9升ちょうどを書いていること。空きの升の数字は `1`〜`9` で、続けて書いてもよい（`54`）。
/// 読めなければ、前から読んで最初に分かった理由を返す。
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

/// 盤の SFEN `sfen` の `start` から始まる、駒として読めない文字列。`+` ならその次の1字も含む。
///
/// `start` の前は ASCII だけなので、`start` は文字の境目にある。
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

    /// 9段がどれも9升ちょうどの盤だけを読む。空きの数字は続けて書いてよい。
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

    /// 書いた盤の SFEN は、空きの数字をまとめた形で読み戻せる。
    #[test]
    fn a_written_board_reads_back_with_empty_squares_merged() {
        let mut board = Board::new();
        assert!(board.reset_by_sfen("54/1+P+p6/9/9/9/9/9/9/4K4"));
        assert_eq!(board.sfen(), "9/1+P+p6/9/9/9/9/9/9/4K4");
    }

    // 盤は 81 升の駒だけを持つ。番号が 0〜80 の外の升の駒を別に持つと、`clear` や SFEN からの組み直しで
    // 消えずに残る駒ができる。
    #[test]
    fn a_piece_set_on_a_square_numbered_outside_the_board_is_not_kept() {
        let outside = Square::new(10, 1);
        assert_eq!(outside.index(), -1);
        let mut board = Board::new();
        board.set(outside, Piece::new(Color::Black, PieceType::Pawn));
        assert_eq!(board.at(outside), None);
        assert_eq!(board, Board::new());
    }

    // `i32` では番号が回って 1 になり、8一 の駒に当たる。
    #[test]
    fn a_square_whose_number_wraps_around_i32_hits_a_square_on_the_board() {
        let far = Square::new(9, 954_437_178);
        assert_eq!(far.index(), 1);
        assert_eq!(
            Board::new().at(far),
            Some(Piece::new(Color::White, PieceType::Knight))
        );
    }
}
