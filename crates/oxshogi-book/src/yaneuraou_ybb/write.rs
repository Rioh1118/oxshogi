//! バイナリ定跡の書き出し。

use std::io::Write;

use super::move16::move16_of_usi;
use super::pack::pack;
use super::{move_record_bytes, FLAG_MOVE_DEPTH, MAGIC};
use crate::book::Book;
use crate::error::{excerpt, BookError, UnwritableError};

/// 指し手に深さを付けるかどうか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YbbMoveDepth {
    /// 付けない。指し手1件は 4 バイトになる。
    Omitted,
    /// 付ける。指し手1件は 6 バイトになる。深さのない候補手は 0 と書く。
    Included,
}

/// 1局面分の索引と指し手。
struct Record {
    packed: [u8; 32],
    ply: u16,
    move_count: u16,
    moves: Vec<u8>,
}

/// 定跡をやねうら王のバイナリ定跡（`.ybb`）の形式で書く。
///
/// 応手と回数は、形式に欄がないため失われる。評価値がなければ 0、手数がなければ 1 と書く。
///
/// # Errors
///
/// `writer` の失敗以外は、書き始める前に返す。
///
/// - 指し手を書けないか、書いても同じ指し手に読み戻せない: [`UnwritableError::Move`]
/// - 評価値が `i16` に収まらないか、深さ、手数、1局面の候補手の数のどれかが `u16` に収まらない:
///   [`UnwritableError::OutOfRange`]
/// - `writer` が失敗した: [`BookError::Io`]
pub fn write_yaneuraou_ybb<W: Write>(
    mut writer: W,
    book: &Book,
    depth: YbbMoveDepth,
) -> Result<(), BookError> {
    let with_depth = depth == YbbMoveDepth::Included;
    let width = move_record_bytes(with_depth) as usize;
    let mut records = Vec::with_capacity(book.len());
    for (key, entry) in book.iter() {
        let packed = key
            .to_position()
            .ok()
            .as_ref()
            .and_then(pack)
            .ok_or(UnwritableError::OutOfRange("position"))?;
        let ply = u16::try_from(entry.ply.unwrap_or(1))
            .map_err(|_| UnwritableError::OutOfRange("ply"))?;
        let move_count = u16::try_from(entry.moves.len())
            .map_err(|_| UnwritableError::OutOfRange("move count"))?;
        let mut moves = Vec::with_capacity(entry.moves.len() * width);
        for book_move in &entry.moves {
            let raw = move16_of_usi(&book_move.usi_move)
                .ok_or_else(|| UnwritableError::Move(excerpt(&book_move.usi_move)))?;
            let value = i16::try_from(book_move.value.unwrap_or(0))
                .map_err(|_| UnwritableError::OutOfRange("value"))?;
            moves.extend_from_slice(&raw.to_le_bytes());
            moves.extend_from_slice(&value.to_le_bytes());
            if with_depth {
                let depth = u16::try_from(book_move.depth.unwrap_or(0))
                    .map_err(|_| UnwritableError::OutOfRange("depth"))?;
                moves.extend_from_slice(&depth.to_le_bytes());
            }
        }
        records.push(Record {
            packed,
            ply,
            move_count,
            moves,
        });
    }
    records.sort_unstable_by_key(|record| record.packed);

    writer.write_all(MAGIC)?;
    writer.write_all(&(records.len() as u64).to_le_bytes())?;
    let flags = if with_depth { FLAG_MOVE_DEPTH } else { 0 };
    writer.write_all(&flags.to_le_bytes())?;
    let mut moves_offset = 0u64;
    for record in &records {
        writer.write_all(&record.packed)?;
        writer.write_all(&moves_offset.to_le_bytes())?;
        writer.write_all(&record.ply.to_le_bytes())?;
        writer.write_all(&record.move_count.to_le_bytes())?;
        moves_offset += record.moves.len() as u64;
    }
    for record in &records {
        writer.write_all(&record.moves)?;
    }
    writer.flush()?;
    Ok(())
}
