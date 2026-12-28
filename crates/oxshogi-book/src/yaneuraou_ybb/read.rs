//! バイナリ定跡の二分探索。

use std::cmp::Ordering;
use std::io::{self, Read, Seek, SeekFrom};

use super::move16::usi_of_move16;
use super::pack::pack;
use super::{
    move_record_bytes, take, FLAG_MOVE_DEPTH, HEADER_BYTES, INDEX_RECORD_BYTES, KNOWN_FLAGS, MAGIC,
};
use crate::book::{BookEntry, BookMove};
use crate::error::{BookError, InvalidYbbError};
use crate::key::BookKey;

/// やねうら王のバイナリ定跡（`.ybb`）。全体を読み込まず、引くたびに1局面の指し手だけを読む。
///
/// 候補手は、指し手と評価値を持ち、定跡にあれば深さも持つ。形式に欄がないため、応手と回数は `None` になる。
/// 手数を区別せずに引く。やねうら王の `IgnoreBookPly` を有効にした場合と同じ動作になる。
pub struct YaneuraouYbb<R> {
    reader: R,
    record_count: u64,
    has_depth: bool,
    /// ファイルのバイト数。
    size: u64,
    /// 二分探索の上の段で読んだ索引。添字は、ルートを 1、`k` の子を `2k` と `2k + 1` とする木の番号。
    cached: Vec<Option<IndexEntry>>,
}

/// 索引を保持する段の数。
///
/// 保持するのは最大 2^12 - 1 = 4,095 件（1件 56 バイトで約 224 KB）。100 万局面の `.ybb` を `File` で引くと、
/// 1回に索引を読む回数が約 19 回から約 7 回に減る。
const CACHED_LEVELS: u32 = 12;

const CACHED_NODES: usize = 1 << CACHED_LEVELS;

/// 索引の1件。
#[derive(Clone, Copy)]
struct IndexEntry {
    packed: [u8; 32],
    moves_offset: u64,
    ply: u16,
    move_count: u16,
}

impl<R: Read + Seek> YaneuraouYbb<R> {
    /// 定跡を開く。先頭の 32 バイトだけを読む。並びは検査しない。
    ///
    /// `File` は `BufReader` で包まずに渡す。引くたびに位置を動かすため、`BufReader` では毎回バッファを読み直すことになる。
    /// 100 万局面の定跡で1回引く時間は、`File` で 11 µs、`BufReader` の 8 KB で 15 µs、1 MB で 470 µs だった。
    ///
    /// 開いている間にファイルの内容を変えた場合は、開き直す。読んだ索引を最大で約 224 KB 保持するため、開き直さずに引くと、
    /// エラーになるか、変更の前後のどちらとも違う候補手を返すことがある。panic はしない。
    ///
    /// # Errors
    ///
    /// - 先頭の 32 バイトがない、`.ybb` を示す先頭の値が違う、未知のフラグがある、局面の数だけの索引がファイルに収まらない、の
    ///   どれかである: [`BookError::InvalidYbb`]
    /// - `reader` が失敗した: [`BookError::Io`]
    pub fn new(mut reader: R) -> Result<Self, BookError> {
        let size = reader.seek(SeekFrom::End(0))?;
        if size < HEADER_BYTES {
            return Err(InvalidYbbError::ShortHeader.into());
        }
        reader.seek(SeekFrom::Start(0))?;
        let mut head = [0u8; HEADER_BYTES as usize];
        reader.read_exact(&mut head).map_err(truncated)?;
        let mut rest = head.as_slice();
        if take::<16>(&mut rest) != *MAGIC {
            return Err(InvalidYbbError::Magic.into());
        }
        let record_count = u64::from_le_bytes(take(&mut rest));
        let flags = u64::from_le_bytes(take(&mut rest));
        if flags & !KNOWN_FLAGS != 0 {
            return Err(InvalidYbbError::UnknownFlags(flags).into());
        }
        let index_end = record_count
            .checked_mul(INDEX_RECORD_BYTES)
            .and_then(|n| n.checked_add(HEADER_BYTES));
        if index_end.is_none_or(|end| end > size) {
            return Err(InvalidYbbError::IndexOutOfFile.into());
        }
        Ok(Self {
            reader,
            record_count,
            has_depth: flags & FLAG_MOVE_DEPTH != 0,
            size,
            cached: Vec::new(),
        })
    }

    /// 局面の数を返す。
    pub fn position_count(&self) -> u64 {
        self.record_count
    }

    /// 指し手に深さが付いていれば真を返す。
    pub fn has_depth(&self) -> bool {
        self.has_depth
    }

    /// [`YaneuraouYbb::new`] に渡した `reader`。
    pub fn get_ref(&self) -> &R {
        &self.reader
    }

    /// [`YaneuraouYbb::new`] に渡した `reader` を取り出す。
    pub fn into_inner(self) -> R {
        self.reader
    }

    /// 局面の項目を返す。定跡になければ `None` を返す。
    ///
    /// # Errors
    ///
    /// - 読んだ範囲で、索引が順に並んでいない: [`BookError::NotSorted`]
    /// - 指し手の位置がファイルの外を指す、指し手を読めない、開いた後にファイルが短くなった、のいずれか:
    ///   [`BookError::InvalidYbb`]
    /// - `reader` が失敗した: [`BookError::Io`]
    pub fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        let Some(target) = key.to_position().ok().as_ref().and_then(pack) else {
            return Ok(None);
        };
        let (mut left, mut right) = (0u64, self.record_count);
        // 範囲の両端で読んだ局面。間の局面がこの外にあれば、索引が並んでいない。
        let (mut lower, mut upper) = (None::<[u8; 32]>, None::<[u8; 32]>);
        let mut node = 1usize;
        while left < right {
            let middle = left + (right - left) / 2;
            let at = HEADER_BYTES + middle * INDEX_RECORD_BYTES;
            let entry = self.index_entry_of_node(node, at)?;
            if lower.is_some_and(|lower| entry.packed <= lower)
                || upper.is_some_and(|upper| entry.packed >= upper)
            {
                return Err(BookError::NotSorted { offset: at });
            }
            match target.cmp(&entry.packed) {
                Ordering::Less => {
                    right = middle;
                    upper = Some(entry.packed);
                    node = node.saturating_mul(2);
                }
                Ordering::Greater => {
                    left = middle + 1;
                    lower = Some(entry.packed);
                    node = node.saturating_mul(2).saturating_add(1);
                }
                Ordering::Equal => return self.entry_of(&entry).map(Some),
            }
        }
        Ok(None)
    }

    fn read_exact_at(&mut self, at: u64, buffer: &mut [u8]) -> Result<(), BookError> {
        self.reader.seek(SeekFrom::Start(at))?;
        self.reader.read_exact(buffer).map_err(truncated)
    }

    /// 位置 `at` の索引を返す。`node` は木の番号で、上の段なら保持した値を使う。
    fn index_entry_of_node(&mut self, node: usize, at: u64) -> Result<IndexEntry, BookError> {
        if node >= CACHED_NODES {
            return self.index_entry(at);
        }
        if let Some(Some(entry)) = self.cached.get(node) {
            return Ok(*entry);
        }
        let entry = self.index_entry(at)?;
        if self.cached.len() <= node {
            self.cached.resize(node + 1, None);
        }
        if let Some(slot) = self.cached.get_mut(node) {
            *slot = Some(entry);
        }
        Ok(entry)
    }

    fn index_entry(&mut self, at: u64) -> Result<IndexEntry, BookError> {
        let mut record = [0u8; INDEX_RECORD_BYTES as usize];
        self.read_exact_at(at, &mut record)?;
        let mut rest = record.as_slice();
        Ok(IndexEntry {
            packed: take(&mut rest),
            moves_offset: u64::from_le_bytes(take(&mut rest)),
            ply: u16::from_le_bytes(take(&mut rest)),
            move_count: u16::from_le_bytes(take(&mut rest)),
        })
    }

    fn entry_of(&mut self, entry: &IndexEntry) -> Result<BookEntry, BookError> {
        let width = move_record_bytes(self.has_depth);
        let len = u64::from(entry.move_count) * width;
        // 2^63 以上の位置を `seek` に渡すと、壊れた定跡なのに `Io` のエラーになるため、先に調べる。
        let start = (HEADER_BYTES + self.record_count * INDEX_RECORD_BYTES)
            .checked_add(entry.moves_offset)
            .filter(|start| start.checked_add(len).is_some_and(|end| end <= self.size))
            .ok_or(InvalidYbbError::MovesOutOfFile)?;
        let mut bytes = vec![0u8; len as usize];
        self.read_exact_at(start, &mut bytes)?;
        let moves = bytes
            .chunks_exact(width as usize)
            .map(|mut record| {
                let raw = u16::from_le_bytes(take(&mut record));
                let usi_move = usi_of_move16(raw).ok_or(InvalidYbbError::InvalidMove(raw))?;
                let value = i16::from_le_bytes(take(&mut record));
                let depth = self
                    .has_depth
                    .then(|| i32::from(u16::from_le_bytes(take(&mut record))));
                Ok(BookMove {
                    usi_move,
                    ponder: None,
                    value: Some(i32::from(value)),
                    depth,
                    count: None,
                })
            })
            .collect::<Result<Vec<_>, BookError>>()?;
        Ok(BookEntry {
            ply: Some(u32::from(entry.ply)),
            moves,
        })
    }
}

fn truncated(err: io::Error) -> BookError {
    if err.kind() == io::ErrorKind::UnexpectedEof {
        InvalidYbbError::Truncated.into()
    } else {
        BookError::Io(err)
    }
}
