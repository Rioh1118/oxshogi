//! 局面の順に並んだテキスト定跡の二分探索。
//!
//! やねうら王の `BookOnTheFly` と同じ引き方。出典: やねうら王 wiki「定跡の作成」の節「sort と BookOnTheFly」
//! （「`BookOnTheFly` を有効にして `.db` を使う場合、定跡DBは SFEN 文字列順に sort されている必要があります。」）と、
//! 節「やねうら王 バイナリ定跡DB .ybb」の「目的」（「`.db` の on-the-fly probe は SFEN 文字列順に並んだテキストファイルを
//! 二分探索します。」）。並びの鍵は文書に書かれていないので、局面の行の `盤 手番 持ち駒` の3つの欄をバイトで比べる。
//! 手数は最後の欄で、区切りの空白は SFEN のどの字よりも小さいので、手数を含めた行の順と同じ並びになる。

use std::io::{BufRead, Seek, SeekFrom};

use super::dedup::keep_first_of_each_move;
use super::limits::DbLimits;
use super::lines::{
    declared_count, is_skippable, read_line, ReadLine, HEADER_PREFIX, POSITION_PREFIX,
};
use super::moves::{first_token, looks_like_a_move, parse_move, DroppedFields, ABSENT_MOVE};
use crate::book::{BookEntry, BookMove};
use crate::error::{excerpt, BookError, InvalidBookKeyError, InvalidDbLineError};
use crate::key::{parse_position, BookKey};

/// 局面の順に並んだ、やねうら王のテキスト定跡。全体を読み込まず、引くたびに1局面の候補手だけを読む。
///
/// 並びは、引くときに読んだ範囲だけを検査する。並んでいないファイルは [`crate::read_yaneuraou_db`] で展開する。
/// ファイルの局面の文字列は正規化しないため、[`BookKey`] と書き方の異なる行（持ち駒の順序が違うなど）は引けない。
#[derive(Debug)]
pub struct SortedYaneuraouDb<R> {
    reader: R,
    limits: DbLimits,
    /// 最初の局面の行のバイト位置。
    body_start: u64,
    /// ファイルの終わりのバイト位置。
    end: u64,
    raw: Vec<u8>,
    buffer: String,
    dropped: DroppedFields,
    /// `reader` の現在のバイト位置。読むのに失敗した後など、分からなければ `None`。
    position: Option<u64>,
}

/// 局面の行。
struct PositionLine {
    start: u64,
    /// `盤面 手番 持ち駒` の文字列。区切りは空白1つ。
    key_text: String,
    /// 次の行のバイト位置。
    end: u64,
}

impl<R: BufRead + Seek> SortedYaneuraouDb<R> {
    /// 定跡を開く。最初の局面の行まで読む。並びは検査しない。
    ///
    /// `reader` の位置 0 が、ファイルの先頭になっている必要がある。
    /// `reader` には、小さい容量（8 KB 以下）の `BufReader` を渡す。バッファの外へ位置を動かすたびに、容量の分だけ読み直すため、
    /// 容量が大きいほど遅くなる。100 万局面の定跡で1回引く時間は、8 KB で 26 µs、1 MB で 370 µs だった。
    ///
    /// # Errors
    ///
    /// - 最初の局面の行より前に、読めない行か、注記でも空行でもない行がある: [`BookError::InvalidDbLine`]
    /// - 局面の行がない: [`BookError::NoPositions`]
    /// - `reader` が失敗した: [`BookError::Io`]
    pub fn new(mut reader: R, limits: DbLimits) -> Result<Self, BookError> {
        let end = reader.seek(SeekFrom::End(0))?;
        reader.seek(SeekFrom::Start(0))?;
        let mut book = Self {
            reader,
            limits,
            body_start: 0,
            end,
            raw: Vec::new(),
            buffer: String::new(),
            dropped: DroppedFields::default(),
            position: None,
        };
        let mut at = 0u64;
        let mut line_number = 0u64;
        loop {
            let read = read_line(
                &mut book.reader,
                &mut book.raw,
                &mut book.buffer,
                line_number == 0,
                limits.max_line_bytes,
                line_number + 1,
            )?;
            let Some(read) = read else {
                return Err(BookError::NoPositions);
            };
            line_number += 1;
            let line = book.buffer.trim();
            if line.starts_with(POSITION_PREFIX) {
                book.body_start = at;
                return Ok(book);
            }
            at += read.bytes;
            if declared_count(line).is_some()
                || is_skippable(line)
                || line.starts_with(HEADER_PREFIX)
            {
                continue;
            }
            let reason = if looks_like_a_move(first_token(line)) {
                InvalidDbLineError::MoveBeforePosition(excerpt(line))
            } else {
                InvalidDbLineError::NotABookLine(excerpt(line))
            };
            return Err(BookError::InvalidDbLine {
                line: line_number,
                reason,
            });
        }
    }

    /// 局面の項目を返す。定跡になければ `None` を返す。
    ///
    /// 手数だけが違う同じ局面が続いていれば、候補手を1つの項目にまとめる。手数と、重複した指し手は、先に書かれた方を残す。
    ///
    /// # Errors
    ///
    /// - 読んだ範囲で、局面が順に並んでいない: [`BookError::NotSorted`]
    /// - 読んだ範囲に、読めない行がある: [`BookError::InvalidDbLineAt`]
    /// - 候補手の大きさの見積もりが [`DbLimits::max_expanded_bytes`] を超えた: [`BookError::TooLarge`]
    /// - `reader` が失敗した: [`BookError::Io`]
    pub fn find(&mut self, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        let target = key.as_str().as_bytes();
        // `low` より前の局面は `key` より小さく、`high` 以降の最初の局面は `key` 以上になる。
        let (mut low, mut high) = (self.body_start, self.end);
        let mut low_key: Option<String> = None;
        let mut high_key: Option<String> = None;
        while low < high {
            let middle = low + (high - low) / 2;
            match self.position_line_at_or_after(middle)? {
                Some(found) if found.start < high => {
                    let out_of_order = low_key.as_ref().is_some_and(|k| found.key_text < *k)
                        || high_key.as_ref().is_some_and(|k| found.key_text > *k);
                    if out_of_order {
                        return Err(BookError::NotSorted {
                            offset: found.start,
                        });
                    }
                    if found.key_text.as_bytes() < target {
                        low = found.end;
                        low_key = Some(found.key_text);
                    } else {
                        high = middle;
                        high_key = Some(found.key_text);
                    }
                }
                _ => high = middle,
            }
        }
        self.collect_from(low, key)
    }

    /// これまでに引いた局面で、読めずに捨てた欄（応手、評価値、深さ、回数）の数を返す。
    pub fn dropped_fields(&self) -> u64 {
        self.dropped.total()
    }

    /// `offset` 以降の最初の局面の行から、`key` と同じ局面が続く間の候補手を集める。
    fn collect_from(&mut self, offset: u64, key: &BookKey) -> Result<Option<BookEntry>, BookError> {
        let mut found = self.position_line_at_or_after(offset)?;
        let mut entry: Option<BookEntry> = None;
        let mut previous: Option<String> = None;
        while let Some(line) = found {
            if previous.as_ref().is_some_and(|p| line.key_text < *p) {
                return Err(BookError::NotSorted { offset: line.start });
            }
            match line.key_text.as_str().cmp(key.as_str()) {
                std::cmp::Ordering::Greater => break,
                std::cmp::Ordering::Less => {
                    return Err(BookError::NotSorted { offset: line.start })
                }
                std::cmp::Ordering::Equal => {}
            }
            let ply = self.ply_of(&line)?;
            let collected = entry.get_or_insert(BookEntry {
                ply,
                moves: Vec::new(),
            });
            let (moves, next) = self.read_moves(line.end, collected.moves.len())?;
            collected.moves.extend(moves);
            previous = Some(line.key_text);
            found = next;
        }
        if let Some(entry) = &mut entry {
            keep_first_of_each_move(&mut entry.moves);
        }
        Ok(entry)
    }

    fn ply_of(&mut self, line: &PositionLine) -> Result<Option<u32>, BookError> {
        self.seek_to(line.start)?;
        self.read_one(line.start)?;
        let text = self.buffer.trim();
        let rest = text.strip_prefix(POSITION_PREFIX).unwrap_or(text);
        parse_position(rest)
            .map(|(_, ply)| ply)
            .map_err(|reason| BookError::InvalidDbLineAt {
                offset: line.start,
                reason: InvalidDbLineError::InvalidPosition(reason),
            })
    }

    /// `offset` から次の局面の行までの候補手と、その局面の行を返す。
    fn read_moves(
        &mut self,
        offset: u64,
        already: usize,
    ) -> Result<(Vec<BookMove>, Option<PositionLine>), BookError> {
        self.seek_to(offset)?;
        let mut at = offset;
        let mut moves = Vec::new();
        loop {
            let Some(read) = self.read_one(at)? else {
                return Ok((moves, None));
            };
            let line = self.buffer.trim();
            if let Some(rest) = line.strip_prefix(POSITION_PREFIX) {
                let key_text = key_text(rest).ok_or(BookError::InvalidDbLineAt {
                    offset: at,
                    reason: InvalidDbLineError::InvalidPosition(InvalidBookKeyError::Incomplete),
                })?;
                return Ok((
                    moves,
                    Some(PositionLine {
                        start: at,
                        key_text,
                        end: at + read.bytes,
                    }),
                ));
            }
            let line_start = at;
            at += read.bytes;
            if is_skippable(line) || line.starts_with(HEADER_PREFIX) {
                continue;
            }
            let parsed = parse_move(line, &mut self.dropped);
            if ABSENT_MOVE.contains(&parsed.usi_move.as_str()) {
                continue;
            }
            if !looks_like_a_move(&parsed.usi_move) {
                return Err(BookError::InvalidDbLineAt {
                    offset: line_start,
                    reason: InvalidDbLineError::NotAMove(excerpt(&parsed.usi_move)),
                });
            }
            if !self.limits.fits(1, (already + moves.len() + 1) as u64) {
                return Err(BookError::TooLarge {
                    read_bytes: at - offset,
                });
            }
            moves.push(parsed);
        }
    }

    /// `offset` 以降で始まる、最初の局面の行を返す。
    fn position_line_at_or_after(
        &mut self,
        offset: u64,
    ) -> Result<Option<PositionLine>, BookError> {
        let mut at = if offset > self.body_start {
            // 1バイト前から改行まで読み捨てると、`offset` が行の先頭なら、その行から読める。
            self.seek_to(offset - 1)?;
            offset - 1 + self.skip_rest_of_line()?
        } else {
            self.seek_to(self.body_start)?;
            self.body_start
        };
        while at < self.end {
            let Some(read) = self.read_one(at)? else {
                return Ok(None);
            };
            let line = self.buffer.trim();
            if let Some(rest) = line.strip_prefix(POSITION_PREFIX) {
                let key_text = key_text(rest).ok_or(BookError::InvalidDbLineAt {
                    offset: at,
                    reason: InvalidDbLineError::InvalidPosition(InvalidBookKeyError::Incomplete),
                })?;
                return Ok(Some(PositionLine {
                    start: at,
                    key_text,
                    end: at + read.bytes,
                }));
            }
            at += read.bytes;
        }
        Ok(None)
    }

    /// `reader` を `offset` に動かす。
    ///
    /// `BufReader` は、`seek` では必ずバッファを捨てる。`seek_relative` では、バッファの中で動く限り捨てない。
    fn seek_to(&mut self, offset: u64) -> Result<(), BookError> {
        let relative = self
            .position
            .and_then(|current| i64::try_from(i128::from(offset) - i128::from(current)).ok());
        self.position = None;
        match relative {
            Some(relative) => self.reader.seek_relative(relative)?,
            None => {
                self.reader.seek(SeekFrom::Start(offset))?;
            }
        }
        self.position = Some(offset);
        Ok(())
    }

    fn advance<T>(&mut self, read: &Result<T, BookError>, bytes: impl Fn(&T) -> u64) {
        self.position = match read {
            Ok(read) => self.position.map(|position| position + bytes(read)),
            Err(_) => None,
        };
    }

    /// `at` から1行読む。行番号が分からないため、エラーにはバイト位置を入れる。
    fn read_one(&mut self, at: u64) -> Result<Option<ReadLine>, BookError> {
        let read = read_line(
            &mut self.reader,
            &mut self.raw,
            &mut self.buffer,
            at == 0,
            self.limits.max_line_bytes,
            0,
        );
        self.advance(&read, |read| read.as_ref().map_or(0, |read| read.bytes));
        read.map_err(|err| match err {
            BookError::InvalidDbLine { reason, .. } => {
                BookError::InvalidDbLineAt { offset: at, reason }
            }
            other => other,
        })
    }

    /// 改行まで読み捨て、読んだバイト数を返す。文字の途中から始まることがあるため、UTF-8 として読まない。
    fn skip_rest_of_line(&mut self) -> Result<u64, BookError> {
        let mut total = 0u64;
        let chunk = u64::try_from(self.limits.max_line_bytes)
            .unwrap_or(u64::MAX)
            .max(1);
        loop {
            self.raw.clear();
            let read = std::io::Read::take(self.reader.by_ref(), chunk)
                .read_until(b'\n', &mut self.raw)
                .map_err(BookError::from);
            self.advance(&read, |read| *read as u64);
            let read = read?;
            total += read as u64;
            if read == 0 || self.raw.ends_with(b"\n") {
                return Ok(total);
            }
        }
    }
}

/// 局面の行の `盤面 手番 持ち駒` を、空白1つで区切って返す。欄が足りなければ `None` を返す。
fn key_text(rest: &str) -> Option<String> {
    let mut words = rest.split_whitespace();
    let (board, color, hand) = (words.next()?, words.next()?, words.next()?);
    Some(format!("{board} {color} {hand}"))
}

#[cfg(test)]
mod tests;
