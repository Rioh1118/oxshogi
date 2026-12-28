//! テキスト定跡の書き出し。
//!
//! 形はやねうら王 wiki「定跡の作成」の「基本構造」と、obs-shogi の読み手が受ける形（`docs/state-transitions/yaneuraou-db-parse.md`）
//! から書いた。やねうら王の書く側のソースは読んでいない。

use std::io::Write;

use super::lines::{DECLARED_COUNT_PREFIX, HEADER};
use super::moves::{looks_like_a_move, ABSENT_MOVE};
use crate::book::{Book, BookMove};
use crate::error::{excerpt, BookError, UnwritableError};

const ABSENT: &str = "none";

/// 定跡をやねうら王のテキスト定跡（`#YANEURAOU-DB2016 1.00`）の形式で書く。
///
/// 局面は、鍵のバイト列の昇順に並べる。やねうら王の `BookOnTheFly` と [`crate::SortedYaneuraouDb`] で引ける。
/// 手数がなければ 1、応手、評価値、深さ、回数がなければ `none` と書く。改行は `\n`。
///
/// 読み戻すと、手数のない局面は手数 1 になり、同じ局面にある同じ指し手は先の1つだけになる。空の定跡も書けるが、
/// 読み戻すと [`BookError::NoPositions`] になる。
///
/// # Errors
///
/// 途中まで書いた後に返すことがある。
///
/// - 指し手か応手が、短い ASCII の英数字と `*`、`+` の形でないか、指し手がないことを表す `none`、`None`、`resign` のどれかである:
///   [`UnwritableError::Move`]
/// - `writer` が失敗した: [`BookError::Io`]
pub fn write_yaneuraou_db<W: Write>(mut writer: W, book: &Book) -> Result<(), BookError> {
    writeln!(writer, "{HEADER}")?;
    writeln!(writer, "{DECLARED_COUNT_PREFIX}{}", book.len())?;
    for (key, entry) in book.iter_sorted() {
        writeln!(writer, "sfen {key} {}", entry.ply.unwrap_or(1))?;
        for book_move in &entry.moves {
            write_move(&mut writer, book_move)?;
        }
    }
    writer.flush()?;
    Ok(())
}

fn write_move<W: Write>(writer: &mut W, book_move: &BookMove) -> Result<(), BookError> {
    check_move(&book_move.usi_move)?;
    if let Some(ponder) = &book_move.ponder {
        check_move(ponder)?;
    }
    writeln!(
        writer,
        "{} {} {} {} {}",
        book_move.usi_move,
        book_move.ponder.as_deref().unwrap_or(ABSENT),
        field(book_move.value),
        field(book_move.depth),
        field(book_move.count),
    )?;
    Ok(())
}

fn check_move(usi_move: &str) -> Result<(), UnwritableError> {
    if looks_like_a_move(usi_move) && !ABSENT_MOVE.contains(&usi_move) {
        Ok(())
    } else {
        Err(UnwritableError::Move(excerpt(usi_move)))
    }
}

fn field<T: ToString>(value: Option<T>) -> String {
    value.map_or_else(|| ABSENT.to_string(), |value| value.to_string())
}

#[cfg(test)]
mod tests;
