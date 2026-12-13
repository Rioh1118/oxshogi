//! 定跡を、やねうら王のテキスト定跡に書く。
//!
//! 形はやねうら王 wiki「定跡の作成」の「基本構造」と、obs-shogi の読み手が受ける形（`docs/state-transitions/yaneuraou-db-parse.md`）
//! から書いた。やねうら王の書く側のソースは読んでいない。

use std::io::Write;

use super::lines::{DECLARED_COUNT_PREFIX, HEADER};
use super::moves::{looks_like_a_move, ABSENT_MOVE};
use crate::book::{Book, BookMove};
use crate::error::{excerpt, BookError, UnwritableError};

/// 欄が無いときに書く文字列。
const ABSENT: &str = "none";

/// 定跡 `book` を、やねうら王のテキスト定跡として `writer` に書く。
///
/// 見出し `#YANEURAOU-DB2016 1.00` と、局面の数の申告 `# NOE:N` を書き、局面を鍵の文字列のバイトの昇順に並べる
/// （やねうら王の `BookOnTheFly` と [`crate::SortedYaneuraouDb`] が引ける並び）。局面の行は `sfen 盤 手番 持ち駒 手数` で、手数の無い
/// 局面は 1 と書く。指し手の行は `指し手 応手 評価値 深さ 回数` で、無い欄は `none` と書く。改行は `\n`。
///
/// 局面が1つ以上あれば、読み戻すと同じ定跡になる（手数の無い局面は手数 1 になる）。同じ局面に同じ指し手が2つあれば、読み戻すと
/// 先の1つになる。空の定跡は見出しと `# NOE:0` だけを書き、読み手はそれを [`BookError::NoPositions`] で断る。
///
/// 指し手と応手が、読み手が指し手と見なす形（短い ASCII の英数字と `*`・`+`）でないか、`none`・`None`・`resign` なら
/// [`UnwritableError::Move`]。書いても読み戻せないため。`writer` が返した失敗は [`BookError::Io`]。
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
