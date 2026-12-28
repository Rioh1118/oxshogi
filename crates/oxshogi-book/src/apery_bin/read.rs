//! Apery の定跡の二分探索。

use std::io::{self, Read, Seek, SeekFrom};

use super::zobrist::zobrist_key;
use super::ENTRY_BYTES;
use crate::book::{BookEntry, BookMove};
use crate::error::{BookError, InvalidAperyBinError};
use crate::key::BookKey;
use crate::numbering::{usi_square, DROP_PIECES};

/// 成る手のビット（Apery の `Move::PromoteFlag`）。
const PROMOTE: u16 = 1 << 14;
/// 指し手に使う 15 ビット（Apery の `Move::proFromAndTo`）。
const MOVE_BITS: u16 = 0x7fff;
/// 打つ手では、駒の番号に 80 を足した値が移動元の欄に入る（Apery の `Move::pieceTypeDropped`）。
const DROP_FROM_BASE: u16 = 80;

/// Apery の定跡（`.bin`）。全体を読み込まず、引くたびに1局面の項目だけを読む。
///
/// 候補手は、指し手、評価値、回数を持つ。形式に欄がないため、応手、深さ、手数は `None` になる。
pub struct AperyBin<R> {
    reader: R,
    entry_count: u64,
}

struct Entry {
    key: u64,
    raw_move: u16,
    count: u16,
    score: i32,
}

impl<R: Read + Seek> AperyBin<R> {
    /// 定跡を開く。大きさだけを調べ、項目は読まない。
    ///
    /// 引くたびに位置を動かすため、`File` は `BufReader` で包まずに渡す（[`crate::YaneuraouYbb::new`] と同じ理由）。
    /// 開いている間にファイルの内容を変えた場合は、開き直す。
    ///
    /// # Errors
    ///
    /// 大きさが 16 バイトの倍数でなければ [`BookError::InvalidAperyBin`]、`reader` が失敗すれば [`BookError::Io`] を返す。
    pub fn new(mut reader: R) -> Result<Self, BookError> {
        let size = reader.seek(SeekFrom::End(0))?;
        if size % ENTRY_BYTES != 0 {
            return Err(InvalidAperyBinError::UnalignedSize(size).into());
        }
        Ok(Self {
            reader,
            entry_count: size / ENTRY_BYTES,
        })
    }

    /// 項目の数を返す。局面の数ではなく、候補手の数に当たる。
    pub fn entry_count(&self) -> u64 {
        self.entry_count
    }

    /// [`AperyBin::new`] に渡した `reader`。
    pub fn get_ref(&self) -> &R {
        &self.reader
    }

    /// [`AperyBin::new`] に渡した `reader` を取り出す。
    pub fn into_inner(self) -> R {
        self.reader
    }

    /// 局面の項目を返す。定跡になければ `None` を返す。候補手は、ファイルに書かれた順（回数の多い順）に並ぶ。
    ///
    /// 局面の鍵は 64 ビットのハッシュなので、別の局面と鍵が一致すれば、その局面の候補手を返す。Apery も同じ動作をする。
    ///
    /// # Errors
    ///
    /// - 読んだ範囲で、鍵が順に並んでいない: [`BookError::NotSorted`]
    /// - 指し手を読めないか、開いた後にファイルが短くなった: [`BookError::InvalidAperyBin`]
    /// - `reader` が失敗した: [`BookError::Io`]
    pub fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        let Some(target) = key.to_position().ok().as_ref().and_then(zobrist_key) else {
            return Ok(None);
        };
        let first = self.first_at_or_after(target)?;
        if first >= self.entry_count {
            return Ok(None);
        }
        self.reader.seek(SeekFrom::Start(first * ENTRY_BYTES))?;
        let mut moves = Vec::new();
        for index in first..self.entry_count {
            let entry = self.read_entry()?;
            if entry.key != target {
                if entry.key < target {
                    return Err(BookError::NotSorted {
                        offset: index * ENTRY_BYTES,
                    });
                }
                break;
            }
            moves.push(book_move(&entry)?);
        }
        Ok((!moves.is_empty()).then_some(BookEntry { ply: None, moves }))
    }

    /// 鍵が `target` 以上の、最初の項目の番号を返す。なければ項目の数を返す。
    fn first_at_or_after(&mut self, target: u64) -> Result<u64, BookError> {
        let (mut left, mut right) = (0u64, self.entry_count);
        // 範囲の両端で読んだ鍵。間の鍵がこの外にあれば、項目が並んでいない。
        let (mut lower, mut upper) = (None::<u64>, None::<u64>);
        while left < right {
            let middle = left + (right - left) / 2;
            let at = middle * ENTRY_BYTES;
            self.reader.seek(SeekFrom::Start(at))?;
            let key = self.read_entry()?.key;
            if lower.is_some_and(|lower| key < lower) || upper.is_some_and(|upper| key > upper) {
                return Err(BookError::NotSorted { offset: at });
            }
            if key < target {
                left = middle + 1;
                lower = Some(key);
            } else {
                right = middle;
                upper = Some(key);
            }
        }
        Ok(left)
    }

    fn read_entry(&mut self) -> Result<Entry, BookError> {
        let mut bytes = [0u8; ENTRY_BYTES as usize];
        self.reader.read_exact(&mut bytes).map_err(truncated)?;
        let [k0, k1, k2, k3, k4, k5, k6, k7, m0, m1, c0, c1, s0, s1, s2, s3] = bytes;
        Ok(Entry {
            key: u64::from_le_bytes([k0, k1, k2, k3, k4, k5, k6, k7]),
            raw_move: u16::from_le_bytes([m0, m1]),
            count: u16::from_le_bytes([c0, c1]),
            score: i32::from_le_bytes([s0, s1, s2, s3]),
        })
    }
}

fn book_move(entry: &Entry) -> Result<BookMove, BookError> {
    let usi_move = usi_of_apery_move(entry.raw_move)
        .ok_or(InvalidAperyBinError::InvalidMove(entry.raw_move))?;
    Ok(BookMove {
        usi_move,
        ponder: None,
        value: Some(entry.score),
        depth: None,
        count: Some(u64::from(entry.count)),
    })
}

/// 16 ビットの指し手を USI の表記にする。指し手でない値なら `None` を返す。
///
/// 下位から、移動先 7 ビット、移動元 7 ビット（打つ手では 80 + 駒の番号）、成り 1 ビット。番号は [`crate::numbering`]。
pub(super) fn usi_of_apery_move(raw: u16) -> Option<String> {
    if raw & !MOVE_BITS != 0 {
        return None;
    }
    let to_number = raw & 0x7f;
    let to = usi_square(to_number)?;
    let from = (raw >> 7) & 0x7f;
    let promote = raw & PROMOTE != 0;
    if from > DROP_FROM_BASE {
        if promote {
            return None;
        }
        let drop = from - DROP_FROM_BASE;
        let (_, _, letter) = DROP_PIECES.iter().find(|(number, _, _)| *number == drop)?;
        return Some(format!("{letter}*{to}"));
    }
    // Apery の `Move::moveNone`（0）もここに当たる。
    if from == to_number {
        return None;
    }
    let from = usi_square(from)?;
    Some(format!("{from}{to}{}", if promote { "+" } else { "" }))
}

fn truncated(err: io::Error) -> BookError {
    if err.kind() == io::ErrorKind::UnexpectedEof {
        InvalidAperyBinError::Truncated.into()
    } else {
        BookError::Io(err)
    }
}
