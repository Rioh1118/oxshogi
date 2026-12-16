//! `.ybb` を丸読みせずに引く。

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

/// 開いた `.ybb`。開くときは頭の 32 バイトだけを読み、引くたびに索引を二分探索して1局面の指し手だけを読む。
///
/// 二分探索の上の 12 段で読んだ索引の項目（最大 4,095 件）は、初めて読んだときに覚え、次からは読み直さない。どの局面を
/// 引いても、二分探索の最初の数歩は同じ項目を読むため。
///
/// 引いた候補手は、指し手・評価値・（フラグがあれば）深さを持ち、応手と回数は持たない（形式に欄が無い）。手数は索引の手数。
/// 鍵が手数を持たないので、手数の違う同じ局面も引ける（エンジンの `IgnoreBookPly` を有効にしたときと同じ）。
pub struct YaneuraouYbb<R> {
    reader: R,
    record_count: u64,
    has_depth: bool,
    /// 読み手の大きさ。指し手の位置が外を指していないかを、読む前に見る。
    size: u64,
    /// 二分探索の上の段で読んだ索引の項目。添字は二分探索の木の番号で、ルートが 1、`k` の左が `2k`、右が `2k + 1`。
    cached: Vec<Option<IndexEntry>>,
}

/// 覚える二分探索の段の数。覚える項目は最大 2^12 - 1 = 4,095 件（1件 56 バイトで約 224 KB）。
/// 100 万局面の `.ybb` を `File` の上で引くと、1回に索引を読む回数が約 19 回から約 7 回に減る。
const CACHED_LEVELS: u32 = 12;

/// 覚える項目の木の番号の上限（含まない）。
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
    /// 頭を読んで開く。索引と指し手は読まない。読み手の大きさは、終わりへ動かして求める（読まない）。
    ///
    /// 引くたびに位置を動かして読むので、`reader` には `File` をそのまま渡す。`BufReader` を挟むと、位置を動かすたびに
    /// バッファを捨てて容量いっぱいまで読み直すので、容量が大きいほど遅い（100 万局面で、`File` の 11 µs に対し、
    /// 8 KB で 15 µs、1 MB で 470 µs）。
    ///
    /// 引いた索引の項目を最大約 224 KB 覚える（[`YaneuraouYbb`]）。開いている間に読み手の中身（ファイル）を変えない。
    /// 変えたら開き直す。覚えた項目は変える前の値のままなので、変えた後に引いた結果は定まらない（[`BookError`] を
    /// 返すか、変える前と後のどちらとも違う候補手を返しうる。panic はしない）。
    ///
    /// # Errors
    ///
    /// 頭が 32 バイトに足りない・先頭の印が違う・知らないフラグがある・局面の数ぶんの索引が読み手に収まらないときは
    /// [`BookError::InvalidYbb`]。読み手の失敗は [`BookError::Io`]。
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
        // 索引が読み手に収まらなければ、二分探索が範囲の外を読みに行く。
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

    /// 頭が申告する局面の数。
    pub fn position_count(&self) -> u64 {
        self.record_count
    }

    /// 指し手が深さを持つか（頭のフラグ）。
    pub fn has_depth(&self) -> bool {
        self.has_depth
    }

    /// 渡された読み手への参照。
    pub fn get_ref(&self) -> &R {
        &self.reader
    }

    /// 渡された読み手を返す。
    pub fn into_inner(self) -> R {
        self.reader
    }

    /// 局面の項目を引く。載っていなければ `None`。
    ///
    /// # Errors
    ///
    /// 二分探索の途中で索引の並びの崩れを見たときは [`BookError::NotSorted`]。指し手の位置が外を指す・途中で切れている・
    /// 指し手として読めない値があるときは [`BookError::InvalidYbb`]。読み手の失敗は [`BookError::Io`]。
    pub fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        let Some(target) = key.to_position().ok().as_ref().and_then(pack) else {
            return Ok(None);
        };
        // 不変条件: `left` より前の索引は全部 target より小さく、`right` 以後は全部大きい。`lower` と `upper` は、
        // それぞれの境で読んだ詰めた局面。間で読んだ値がその外にあれば、索引が並んでいない。
        let (mut left, mut right) = (0u64, self.record_count);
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

    /// 二分探索の木の番号 `node` の、位置 `at` の索引の項目。上の段なら覚えた値を使い、無ければ読んで覚える。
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
        // 外を指す位置は seek に渡さない（2^63 以上は負の位置として `Io` で返り、壊れていると言えない）。
        let start = (HEADER_BYTES + self.record_count * INDEX_RECORD_BYTES)
            .checked_add(entry.moves_offset)
            .filter(|start| start.checked_add(len).is_some_and(|end| end <= self.size))
            .ok_or(InvalidYbbError::MovesOutOfFile)?;
        // 指し手の数は u16 なので、`len` は 6 × 65535 バイトまで。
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

/// 読み手が途中で終わったら、ファイルが切れている。
fn truncated(err: io::Error) -> BookError {
    if err.kind() == io::ErrorKind::UnexpectedEof {
        InvalidYbbError::Truncated.into()
    } else {
        BookError::Io(err)
    }
}
