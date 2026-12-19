//! Apery の `.bin` を丸読みせずに引く。

use std::io::{self, Read, Seek, SeekFrom};

use super::zobrist::zobrist_key;
use super::ENTRY_BYTES;
use crate::book::{BookEntry, BookMove};
use crate::error::{BookError, InvalidAperyBinError};
use crate::key::BookKey;
use crate::numbering::{usi_square, DROP_PIECES};

/// 成る手の印（Apery の `Move::PromoteFlag`）。
const PROMOTE: u16 = 1 << 14;
/// 定跡の指し手が使う 15 ビット（Apery の `Move::proFromAndTo`）。
const MOVE_BITS: u16 = 0x7fff;
/// 打つ手の元の値の始まり。打つ駒の番号に 80 を足した値が元の欄に入る（Apery の `Move::pieceTypeDropped`）。
const DROP_FROM_BASE: u16 = 80;

/// 開いた Apery の定跡（`.bin`）。開くときは何も読まず、引くたびに項目を二分探索して1局面の項目だけを読む。
///
/// 引いた候補手は、指し手・評価値・回数を持ち、応手と深さは持たない（形式に欄が無い）。手数も形式に無いので、項目の
/// 手数は `None`。
pub struct AperyBin<R> {
    reader: R,
    entry_count: u64,
}

/// 項目1件。
struct Entry {
    key: u64,
    raw_move: u16,
    count: u16,
    score: i32,
}

impl<R: Read + Seek> AperyBin<R> {
    /// 大きさを求めて開く。項目は読まない。大きさは終わりへ動かして求める。
    ///
    /// 引くたびに位置を動かして読むので、`reader` には `File` をそのまま渡す（[`crate::YaneuraouYbb::new`] と同じ理由）。
    /// 開いている間に読み手の中身（ファイル）を変えない。変えたら開き直す。
    ///
    /// # Errors
    ///
    /// 大きさが項目（16 バイト）の倍数でなければ [`BookError::InvalidAperyBin`]。途中で切れたファイルか、別の形式の
    /// ファイル。読み手の失敗は [`BookError::Io`]。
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

    /// 項目の数。候補手の数で、局面の数ではない。
    pub fn entry_count(&self) -> u64 {
        self.entry_count
    }

    /// 渡された読み手への参照。
    pub fn get_ref(&self) -> &R {
        &self.reader
    }

    /// 渡された読み手を返す。
    pub fn into_inner(self) -> R {
        self.reader
    }

    /// 局面の項目を引く。載っていなければ `None`。候補手はファイルに並んだ順（回数の多い順）で返す。
    ///
    /// 局面の鍵は 64 ビットのハッシュなので、別の局面が同じ鍵になれば、その局面の候補手を返す（Apery と同じ）。
    ///
    /// # Errors
    ///
    /// 二分探索の途中か、同じ鍵の項目を読む途中で、鍵の並びの崩れを見たときは [`BookError::NotSorted`]。指し手として
    /// 読めない値があるか、開いた後にファイルが短くなっていたときは [`BookError::InvalidAperyBin`]。読み手の失敗は
    /// [`BookError::Io`]。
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

    /// 鍵が `target` 以上の最初の項目の番号。全部が小さければ項目の数。
    fn first_at_or_after(&mut self, target: u64) -> Result<u64, BookError> {
        // 不変条件: `left` より前の項目の鍵は全部 target より小さく、`right` 以後は全部 target 以上。`lower` と `upper` は、
        // それぞれの境で読んだ鍵。間で読んだ鍵がその外にあれば、項目が並んでいない。
        let (mut left, mut right) = (0u64, self.entry_count);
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

    /// 今の位置から項目を1件読む。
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

/// Apery の定跡の指し手の 16 ビットを、USI の指し手の文字列にする。
///
/// 下位 7 ビットが行き先、次の 7 ビットが元の升（打つ手は 80 + 打つ駒の番号）、1<<14 が成り。升と打つ駒の番号は
/// [`crate::numbering`]。指し手でない値（最上位のビットが立つ、成って打つ、元と行き先が同じ、盤の外、知らない打つ駒）は
/// `None`。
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
    // 元の升と行き先が同じ値は指し手ではない（Apery の `Move::moveNone` は 0）。
    if from == to_number {
        return None;
    }
    let from = usi_square(from)?;
    Some(format!("{from}{to}{}", if promote { "+" } else { "" }))
}

/// 読み手が途中で終わったら、ファイルが開いた後に短くなっている。
fn truncated(err: io::Error) -> BookError {
    if err.kind() == io::ErrorKind::UnexpectedEof {
        InvalidAperyBinError::Truncated.into()
    } else {
        BookError::Io(err)
    }
}
