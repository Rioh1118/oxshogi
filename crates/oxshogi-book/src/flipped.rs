//! 局面が定跡になければ、先後を反転した局面で引く。やねうら王のエンジンのオプション `FlippedBook` と同じ引き方をする。
//!
//! 出典はやねうら王の公開ソース（`yaneurao/YaneuraOu`、GPL-3.0）。読んで書いたもので、コードは写していない。
//! 読んだのは `v9.01git`・`v9.40`・master（`2e2bb2c8`）で、テキスト定跡の引き方はどれも同じ。
//!
//! - いつ反転して引くか: `source/book/book.cpp` の `MemoryBook::find`。元の局面で見つからないときだけ、`FlippedBook` が
//!   真なら反転した局面で引き直す。全体を読み込んだ定跡（`book_body`）、引くたびに読む定跡（`find_bookmoves_on_the_fly`）、
//!   `.ybb`（master の `find_ybb_bookmoves_on_the_fly`・`find_ybb_bookmoves_in_memory`）で同じ。Apery の定跡では反転しない
//! - 反転した局面: `source/position.cpp` の `Position::flipped_sfen`、`source/extra/sfen_packer.cpp` の
//!   `PackedSfen::flipped`。盤を 180 度回し（`types.h` の `Flip`）、駒の先後・両者の持ち駒・手番を入れ替える
//! - 返す候補手: `book.cpp` の `make_flipped_bookmoves`。指し手と応手のマス目を反転し（`types.h` の `flip_move`）、評価値・
//!   深さ・回数はそのまま使う
//! - 既定: `book.cpp` の `BookMoveSelector::add_options` が `FlippedBook` を真で足す
//!
//! 手数は見ない。やねうら王は反転した局面も元の手数で引くので、`IgnoreBookPly`（既定は偽）が真のときと同じになる。

use oxshogi::{parse_usi_move, Board, Color, MoveFrom, Piece, Position, Square};

use crate::book::{BookEntry, BookMove};
use crate::error::BookError;
use crate::key::BookKey;
use crate::reader::BookReader;

/// 局面が定跡になければ、先後を反転した局面で引くラッパー。
///
/// 候補手は、引いた局面の向きに直して返す。やねうら王は、テキスト定跡と `.ybb` をこの方法で引く（オプション
/// `FlippedBook`、既定は真）。Apery の定跡は、やねうら王も反転して引かないため、包まずに使う。
/// ShogiGUI が反転して引くかどうかは調べていない。
///
/// ```
/// use oxshogi_book::{Book, BookEntry, BookKey, BookMove, BookReader, FlippedBook};
///
/// // 先手番の局面だけを持つ定跡。後手が初手３四歩を指した形の、先後を入れ替えたもの。
/// let mut book = Book::new();
/// let black_to_move: BookKey = "lnsgkgsnl/1r5b1/pppppp1pp/6p2/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b -".parse().unwrap();
/// book.insert(black_to_move, BookEntry { ply: None, moves: vec![BookMove::new("2g2f")] });
///
/// // 初手７六歩の局面は後手番で、反転すると上の局面になる。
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

/// 引けた項目と、反転して引いたかどうか。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BookHit {
    /// 引けた項目。候補手は、引いた局面でそのまま指せる向きになっている。手数は定跡に書かれた値のまま。
    pub entry: BookEntry,
    /// 反転した局面で引いたなら真。
    pub flipped: bool,
}

impl<B> FlippedBook<B> {
    /// `book` を包む。最初は反転して引く設定になっている。
    pub fn new(book: B) -> Self {
        Self {
            book,
            enabled: true,
        }
    }

    /// 反転した局面でも引くかどうかを設定する。
    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// 反転した局面でも引くなら真を返す。
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// 元の定跡。
    pub fn get_ref(&self) -> &B {
        &self.book
    }

    /// 元の定跡を、変更できる参照で返す。
    pub fn get_mut(&mut self) -> &mut B {
        &mut self.book
    }

    /// 元の定跡を取り出す。
    pub fn into_inner(self) -> B {
        self.book
    }
}

impl<B: BookReader> FlippedBook<B> {
    /// 局面の項目を、反転して引いたかどうかと合わせて返す。どちらの局面も定跡になければ `None` を返す。
    ///
    /// 元の局面の項目があれば、候補手が空でも、反転した局面では引かない。
    ///
    /// # Errors
    ///
    /// 元の定跡の [`BookReader::find`] が失敗した場合に返す。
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
    fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        Ok(self.find_hit(key)?.map(|hit| hit.entry))
    }
}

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

/// 評価値は手番の側から見た値なので、反転しても符号を変えない。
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

/// 指し手のマス目を反転する。USI の指し手として読めない文字列（`resign`、`win` など）は、そのまま返す。
fn flipped_usi_move(usi_move: &str) -> String {
    let Some((from, to, _)) = parse_usi_move(usi_move) else {
        return usi_move.to_string();
    };
    let mut flipped = String::with_capacity(usi_move.len());
    match from {
        MoveFrom::Square(square) => flipped.push_str(&square.opposite().usi()),
        // 打つ手の先頭の2文字は `P*` の形で、マス目を含まない。
        MoveFrom::Drop(_) => flipped.push_str(usi_move.get(..2).unwrap_or_default()),
    }
    flipped.push_str(&to.opposite().usi());
    flipped.push_str(usi_move.get(4..).unwrap_or_default());
    flipped
}

#[cfg(test)]
mod tests;
