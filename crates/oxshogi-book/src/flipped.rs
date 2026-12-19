//! 局面が定跡に無ければ、先後を反転した局面でも引く。やねうら王のエンジンのオプション `FlippedBook` と同じ引き方。
//!
//! 出典はやねうら王の公開ソース（`yaneurao/YaneuraOu`、GPL-3.0）。読んで書いたもので、コードは写していない。
//! 読んだのは `v9.01git`・`v9.40`・master（`2e2bb2c8`）で、テキスト定跡の引き方はどれも同じ。
//!
//! - いつ反転して引くか: `source/book/book.cpp` の `MemoryBook::find`。元の局面で見つからないときだけ、`FlippedBook` が
//!   真なら反転した局面で引き直す。丸読みした定跡（`book_body`）、引くたびに読む定跡（`find_bookmoves_on_the_fly`）、
//!   `.ybb`（master の `find_ybb_bookmoves_on_the_fly`・`find_ybb_bookmoves_in_memory`）で同じ。Apery の定跡では反転しない
//! - 反転した局面: `source/position.cpp` の `Position::flipped_sfen`、`source/extra/sfen_packer.cpp` の
//!   `PackedSfen::flipped`。盤を 180 度回し（`types.h` の `Flip`）、駒の先後・両者の持ち駒・手番を入れ替える
//! - 返す候補手: `book.cpp` の `make_flipped_bookmoves`。指し手と応手の升を反転し（`types.h` の `flip_move`）、評価値・
//!   深さ・回数はそのまま使う
//! - 既定: `book.cpp` の `BookMoveSelector::add_options` が `FlippedBook` を真で足す
//!
//! 手数は見ない。やねうら王は反転した局面も元の手数で引くので、`IgnoreBookPly`（既定は偽）が真のときと同じになる。
//! [`BookKey`] が手数を持たないのと同じ判断。

use oxshogi::{parse_usi_move, Board, Color, MoveFrom, Piece, Position, Square};

use crate::book::{BookEntry, BookMove};
use crate::error::BookError;
use crate::key::BookKey;
use crate::reader::BookReader;

/// 局面が定跡に無ければ、先後を反転した局面でも引く、読み手のラッパー。中の読み手 `B` を引き、見つからなければ反転した局面の鍵で
/// 引き直し、候補手を引いた局面の向きに直して返す。
///
/// やねうら王のエンジンは、自分の形式（テキスト定跡と `.ybb`）を、オプション `FlippedBook`（既定は真）に従ってこう引く。
/// 中に置くのはやねうら王の形式の読み手にする。Apery の定跡は、やねうら王も反転して引かない。ShogiGUI が反転して引くかは
/// 調べていない。
///
/// [`BookReader`] を実装するので、[`crate::walk()`] に渡せば、反転して引いた局面を通って辿る。
///
/// ```
/// use oxshogi_book::{Book, BookEntry, BookKey, BookMove, BookReader, FlippedBook};
///
/// // 先手番の局面（後手が初手 3四歩 と指した形を、先後を入れ替えて書いたもの）だけを持つ定跡。
/// let mut book = Book::new();
/// let black_to_move: BookKey = "lnsgkgsnl/1r5b1/pppppp1pp/6p2/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b -".parse().unwrap();
/// book.insert(black_to_move, BookEntry { ply: None, moves: vec![BookMove::new("2g2f")] });
///
/// // 初手 7六歩 の後の後手番の局面は、反転すると上の局面になる。
/// let white_to_move: BookKey = "lnsgkgsnl/1r5b1/ppppppppp/9/9/2P6/PP1PPPPPP/1B5R1/LNSGKGSNL w -".parse().unwrap();
/// let mut flipped = FlippedBook::new(book);
/// let found = flipped.find_hit(&white_to_move).unwrap().unwrap();
/// assert!(found.flipped);
/// assert_eq!(found.entry.moves[0].usi_move, "8c8d");
/// ```
#[derive(Debug, Clone)]
pub struct FlippedBook<B> {
    book: B,
    enabled: bool,
}

/// [`FlippedBook::find_hit`] で引けた項目と、反転して引いたか。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BookHit {
    /// 引いた局面の項目。反転して引いたときも、候補手は引いた局面で指せる向きに直してある。手数は直さず、反転した局面に
    /// 書かれた値のまま。
    pub entry: BookEntry,
    /// 元の局面では見つからず、先後を反転した局面で見つけたなら真。
    pub flipped: bool,
}

impl<B> FlippedBook<B> {
    /// `book` のラッパーを作る。反転して引く（やねうら王の `FlippedBook` の既定と同じ）。
    pub fn new(book: B) -> Self {
        Self {
            book,
            enabled: true,
        }
    }

    /// 反転して引くかを決める。偽なら中の読み手をそのまま引く。
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 反転して引くなら真。
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// 中の読み手。
    pub fn get_ref(&self) -> &B {
        &self.book
    }

    /// 中の読み手。
    pub fn get_mut(&mut self) -> &mut B {
        &mut self.book
    }

    /// ラッパーを外して、中の読み手を返す。
    pub fn into_inner(self) -> B {
        self.book
    }
}

impl<B: BookReader> FlippedBook<B> {
    /// 局面 `key` の項目を引き、反転して引いたかを添えて返す。元の局面にも反転した局面にも無ければ `None`。
    ///
    /// 元の局面に項目があれば、候補手が1つも無くても、反転した局面は引かない。
    ///
    /// # Errors
    ///
    /// 中の読み手の [`BookReader::find`] が返す失敗。
    pub fn find_hit(&mut self, key: &BookKey) -> Result<Option<BookHit>, BookError> {
        if let Some(entry) = self.book.find(key)? {
            return Ok(Some(BookHit {
                entry,
                flipped: false,
            }));
        }
        if !self.enabled {
            return Ok(None);
        }
        let flipped_key = BookKey::from_position(&flipped_position(&key.to_position()?))?;
        Ok(self.book.find(&flipped_key)?.map(|entry| BookHit {
            entry: flipped_entry(entry),
            flipped: true,
        }))
    }
}

impl<B: BookReader> BookReader for FlippedBook<B> {
    /// [`FlippedBook::find_hit`] の項目。反転して引いたかは捨てる。
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        Ok(self.find_hit(key)?.map(|hit| hit.entry))
    }
}

/// 盤を 180 度回し、駒の先後・両者の持ち駒・手番を入れ替えた局面。
fn flipped_position(position: &Position) -> Position {
    let mut board = Board::new();
    board.clear();
    for square in Square::ALL {
        if let Some(piece) = position.board().at(square) {
            board.set(
                square.opposite(),
                Piece::new(opposite_color(piece.color()), piece.kind()),
            );
        }
    }
    Position::from_parts(
        board,
        opposite_color(position.color()),
        position.white_hand().clone(),
        position.black_hand().clone(),
    )
}

fn opposite_color(color: Color) -> Color {
    match color {
        Color::Black => Color::White,
        Color::White => Color::Black,
    }
}

/// 反転した局面の項目を、元の局面の向きに直す。評価値は手番の側から見た値で、反転しても手番の側の駒の並びは同じなので、
/// 符号を変えない。
fn flipped_entry(entry: BookEntry) -> BookEntry {
    BookEntry {
        ply: entry.ply,
        moves: entry
            .moves
            .into_iter()
            .map(|book_move| BookMove {
                usi_move: flipped_usi_move(&book_move.usi_move),
                ponder: book_move.ponder.as_deref().map(flipped_usi_move),
                ..book_move
            })
            .collect(),
    }
}

/// USI の指し手の升を 180 度回す（`7g7f` → `3c3d`、`P*5e` → `P*5e`、`8h2b+` → `2b8h+`）。打つ駒の字と `+` はそのまま。
/// 指し手として読めない文字列（`resign`・`win` など）は変えずに返す。
fn flipped_usi_move(usi_move: &str) -> String {
    let Some((from, to, _)) = parse_usi_move(usi_move) else {
        return usi_move.to_string();
    };
    let mut flipped = String::with_capacity(usi_move.len());
    match from {
        MoveFrom::Square(square) => flipped.push_str(&square.opposite().usi()),
        // 読めた打つ手の先頭2文字は `駒*` の2バイト。
        MoveFrom::Drop(_) => flipped.push_str(usi_move.get(..2).unwrap_or_default()),
    }
    flipped.push_str(&to.opposite().usi());
    flipped.push_str(usi_move.get(4..).unwrap_or_default());
    flipped
}

#[cfg(test)]
mod tests;
