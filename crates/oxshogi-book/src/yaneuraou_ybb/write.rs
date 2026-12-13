//! `.ybb` を書く。

use std::io::Write;

use super::move16::move16_of_usi;
use super::pack::pack;
use super::{move_record_bytes, FLAG_MOVE_DEPTH, MAGIC};
use crate::book::Book;
use crate::error::{excerpt, BookError, UnwritableError};

/// 指し手に深さを書くか。書けば指し手は 6 バイト、書かなければ 4 バイト。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YbbMoveDepth {
    /// 深さを書かない。
    Omitted,
    /// 深さを書き、頭のフラグを立てる。深さの無い候補手は 0 と書く。
    Included,
}

/// 書く前に詰めた、1局面ぶんの索引と指し手。
struct Record {
    packed: [u8; 32],
    ply: u16,
    move_count: u16,
    moves: Vec<u8>,
}

/// 定跡を `.ybb` に書く。索引は詰めた局面のバイト列の昇順に並べる。
///
/// 形式に欄の無い応手と回数は書かない。評価値の無い候補手は 0 と書き、手数の無い局面は 1 と書く。
///
/// # Errors
///
/// 指し手が `Move16` に書けないか、書いても読み戻して同じ文字列にならないときは [`UnwritableError::Move`]。
/// 評価値が i16、深さと手数が u16、1局面の指し手の数が u16 に収まらないときは [`UnwritableError::OutOfRange`]。
/// どちらも書き始める前に返す。書き手の失敗は [`BookError::Io`]。
pub fn write_yaneuraou_ybb<W: Write>(
    mut writer: W,
    book: &Book,
    depth: YbbMoveDepth,
) -> Result<(), BookError> {
    let with_depth = depth == YbbMoveDepth::Included;
    let width = move_record_bytes(with_depth) as usize;
    let mut records = Vec::with_capacity(book.len());
    for (key, entry) in book.iter() {
        // 鍵にできた局面は詰められる（駒が1組を超えず、玉は各側1枚まで）。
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
