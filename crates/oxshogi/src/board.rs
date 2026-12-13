//! 盤面。

use crate::color::{reverse_color, Color};
use crate::direction::{resolve_move_type, reverse_direction, MoveType, DIRECTIONS};
use crate::piece::{Piece, PieceType};
use crate::square::Square;

/// 平手の開始局面の盤の SFEN。
const STANDARD_SFEN: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL";

/// [`Board::has_power`] と [`Board::is_checked`] で、盤の駒を仮に変えて利きを調べるための升。
///
/// tsshogi の `PowerDetectionOption`（`index` から公開していない型）に当たる。どちらも `None` なら、盤のままで調べる。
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
/// 駒を置いても何もしない。tsshogi はその升に置いた駒を、同じ升で読み戻せる。
/// 段か筋がおよそ ±2.4 億を越える升は、番号の計算が `i32` の端で回り、盤の中の升に当たることがある
/// （tsshogi では盤の外のまま）。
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
        Square::ALL
            .into_iter()
            .filter(|&square| self.at(square).is_some_and(&matches))
            .collect()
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
        let rows: Vec<String> = self
            .squares
            .chunks(9)
            .map(|row| {
                let mut written = String::new();
                let mut empty = 0;
                for piece in row {
                    match piece {
                        Some(piece) => {
                            if empty > 0 {
                                written.push_str(&empty.to_string());
                                empty = 0;
                            }
                            written.push_str(piece.sfen());
                        }
                        None => empty += 1,
                    }
                }
                if empty > 0 {
                    written.push_str(&empty.to_string());
                }
                written
            })
            .collect();
        rows.join("/")
    }

    /// 盤の SFEN `sfen` の盤にする。読めたら真を返す。読めなければ偽を返し、盤を変えない。
    pub fn reset_by_sfen(&mut self, sfen: &str) -> bool {
        match parse_sfen_squares(sfen) {
            Some(squares) => {
                self.squares = squares;
                true
            }
            None => false,
        }
    }

    /// `color` の玉の升を返す。[`Square::ALL`] の順で最初の升で、無ければ `None`。
    pub fn find_king(&self, color: Color) -> Option<Square> {
        let king = Piece::new(color, PieceType::King);
        Square::ALL
            .into_iter()
            .find(|&square| self.at(square) == Some(king))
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
        parse_sfen_squares(sfen).is_some()
    }
}

/// 盤の SFEN を、[`Square::index`] の順の 81 升に読む。読めなければ `None`。
fn parse_sfen_squares(sfen: &str) -> Option<[Option<Piece>; 81]> {
    let mut squares = [None; 81];
    let rows: Vec<&str> = sfen.split('/').collect();
    if rows.len() != 9 {
        return None;
    }
    for (y, row) in rows.into_iter().enumerate() {
        let mut x = 0;
        let mut chars = row.chars();
        while let Some(c) = chars.next() {
            let mut token = String::from(c);
            if c == '+' {
                token.push(chars.next()?);
            }
            if let Some(empty) = c.to_digit(10).filter(|&n| n >= 1 && token.len() == 1) {
                x += empty as usize;
                continue;
            }
            let piece = Piece::from_sfen(&token)?;
            if x >= 9 {
                return None;
            }
            *squares.get_mut(y * 9 + x)? = Some(piece);
            x += 1;
        }
        if x != 9 {
            return None;
        }
    }
    Some(squares)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standard_sfen_is_valid() {
        assert!(Board::is_valid_sfen(STANDARD_SFEN));
        assert_eq!(Board::new().sfen(), STANDARD_SFEN);
    }

    // DIFF-007: tsshogi は番号が 0〜80 の外の升に置いた駒を、配列の外に持ち、同じ升で読み戻せる。`clear` と
    // `resetBySFEN` はその駒を消さない。Rust は置かずに捨てる。
    #[test]
    fn a_piece_set_on_a_square_numbered_outside_the_board_is_not_kept() {
        let outside = Square::new(10, 1);
        assert_eq!(outside.index(), -1);
        let mut board = Board::new();
        board.set(outside, Piece::new(Color::Black, PieceType::Pawn));
        assert_eq!(board.at(outside), None);
        assert_eq!(board, Board::new());
    }

    // DIFF-006: tsshogi はこの升の番号を 8589934593 と数え、盤の外として `undefined` を返す。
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
