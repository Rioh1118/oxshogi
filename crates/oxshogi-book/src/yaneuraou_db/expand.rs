//! テキスト定跡の展開。
//!
//! 読み取りの状態と行の種類ごとの動作は、`docs/state-transitions/yaneuraou-db-parse.md` の表にある。

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::io::BufRead;

use super::dedup::{keep_first_of_each_move_everywhere, push_without_doubling, LONG_MOVE_LIST};
use super::limits::DbLimits;
use super::lines::{
    declared_count, invalid, is_skippable, read_line, ReadLine, HEADER_PREFIX, POSITION_PREFIX,
};
use super::moves::{first_token, looks_like_a_move, parse_move, DroppedFields, ABSENT_MOVE};
use crate::book::{Book, BookEntry, BookMove};
use crate::error::{excerpt, BookError, InvalidDbLineError};
use crate::key::{parse_position, BookKey};

/// 展開したテキスト定跡。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExpandedBook {
    /// 定跡。
    pub book: Book,
    /// 読めずに捨てた欄（応手、評価値、深さ、回数）の数。省略された欄は数えない。
    pub dropped_fields: u64,
    /// 最後の局面か指し手の行が、改行で終わっていれば真。
    ///
    /// ファイルが途中で切れたかどうかの判定には使えない。やねうら王は末尾の改行を求めないので、正しい定跡でも偽になる。
    /// 行の境目で切れたファイルでは真になる。
    pub last_line_terminated: bool,
}

/// やねうら王のテキスト定跡（`#YANEURAOU-DB2016`）をメモリに展開する。
///
/// 先頭の `#YANEURAOU-DB2016` の行はなくてもよい。やねうら王もこの行を検査せず、この行のないファイルが配布されている。
/// 注記（`#` か `//` で始まる行）と空行は読み飛ばす。
///
/// 手数や、持ち駒を書く順が違っても、同じ局面は1つにまとめる。同じ局面に同じ指し手があれば、先に書かれた方を残す。
///
/// # Errors
///
/// - 読めない行がある: [`BookError::InvalidDbLine`]。詳しい条件は [`InvalidDbLineError`] にある
/// - 局面が1つもない: [`BookError::NoPositions`]
/// - 局面の行が、`# NOE:` に書かれた数より少ない: [`BookError::Truncated`]。`#YANEURAOU-DB` の行も局面の行もなければ、
///   `NoPositions` を返す
/// - 展開した後の大きさの見積もりが上限を超えた: [`BookError::TooLarge`]
/// - `reader` が失敗した: [`BookError::Io`]
pub fn read_yaneuraou_db<R: BufRead>(
    reader: R,
    limits: &DbLimits,
) -> Result<ExpandedBook, BookError> {
    let mut scan = Scan::new(reader, limits);
    scan.run()?;
    scan.finish()
}

struct Scan<'a, R> {
    reader: R,
    limits: &'a DbLimits,
    raw: Vec<u8>,
    buffer: String,
    line_number: u64,
    declared: Option<u64>,
    /// `#YANEURAOU-DB` の行か局面の行を読んだら真。
    body_started: bool,
    last_line_terminated: bool,
    dropped: DroppedFields,
    entries: HashMap<BookKey, BookEntry>,
    /// 読んでいる局面の鍵と手数。
    current: Option<(BookKey, Option<u32>)>,
    /// 読んでいる局面の候補手。1行ごとに定跡を引かずに済むように、局面が変わるまで溜める。
    buffered: Vec<BookMove>,
    /// 読んだ局面の行の数。まとめた後の局面の数とは異なる。
    position_lines: u64,
    moves: u64,
    /// 最初の局面の行から読んだバイト数。
    consumed: u64,
}

impl<'a, R: BufRead> Scan<'a, R> {
    fn new(reader: R, limits: &'a DbLimits) -> Self {
        Self {
            reader,
            limits,
            raw: Vec::new(),
            buffer: String::new(),
            line_number: 0,
            declared: None,
            body_started: false,
            last_line_terminated: true,
            dropped: DroppedFields::default(),
            entries: HashMap::new(),
            current: None,
            buffered: Vec::new(),
            position_lines: 0,
            moves: 0,
            consumed: 0,
        }
    }

    fn next_line(&mut self) -> Result<Option<ReadLine>, BookError> {
        let read = read_line(
            &mut self.reader,
            &mut self.raw,
            &mut self.buffer,
            self.line_number == 0,
            self.limits.max_line_bytes,
            self.line_number + 1,
        )?;
        if read.is_some() {
            self.line_number += 1;
        }
        Ok(read)
    }

    fn run(&mut self) -> Result<(), BookError> {
        while let Some(read) = self.next_line()? {
            let buffer = std::mem::take(&mut self.buffer);
            let handled = self.handle_line(buffer.trim(), read);
            self.buffer = buffer;
            handled?;
        }
        self.flush();
        Ok(())
    }

    fn handle_line(&mut self, line: &str, read: ReadLine) -> Result<(), BookError> {
        let is_position = line.starts_with(POSITION_PREFIX);
        if is_position || self.current.is_some() || !self.entries.is_empty() {
            self.consumed += read.bytes;
        }
        // `# NOE:` の行と `#YANEURAOU-DB` の行は、注記の形でもあるため、注記より先に調べる。
        if let Some(count) = declared_count(line) {
            self.declared = Some(count);
            return Ok(());
        }
        let is_header = line.starts_with(HEADER_PREFIX);
        if is_header || is_position {
            self.body_started = true;
        }
        if is_skippable(line) || is_header {
            return Ok(());
        }
        self.last_line_terminated = read.terminated;

        if let Some(rest) = line.strip_prefix(POSITION_PREFIX) {
            self.position_lines += 1;
            let parsed = parse_position(rest).map_err(|reason| {
                invalid(
                    self.line_number,
                    InvalidDbLineError::InvalidPosition(reason),
                )
            })?;
            self.flush();
            self.current = Some(parsed);
            // 候補手のない局面だけが続くファイルも、上限で止める。
            return self.check_size();
        }

        if self.current.is_none() {
            let reason = if looks_like_a_move(first_token(line)) {
                InvalidDbLineError::MoveBeforePosition(excerpt(line))
            } else {
                InvalidDbLineError::NotABookLine(excerpt(line))
            };
            return Err(invalid(self.line_number, reason));
        }
        let parsed = parse_move(line, &mut self.dropped);
        if ABSENT_MOVE.contains(&parsed.usi_move.as_str()) {
            return Ok(());
        }
        if !looks_like_a_move(&parsed.usi_move) {
            return Err(invalid(
                self.line_number,
                InvalidDbLineError::NotAMove(excerpt(&parsed.usi_move)),
            ));
        }
        self.moves += 1;
        self.check_size()?;
        push_without_doubling(&mut self.buffered, parsed);
        Ok(())
    }

    fn check_size(&self) -> Result<(), BookError> {
        let positions = self.entries.len() as u64 + u64::from(self.current.is_some());
        if self.limits.fits(positions, self.moves) {
            Ok(())
        } else {
            Err(BookError::TooLarge {
                read_bytes: self.consumed,
            })
        }
    }

    /// 溜めた候補手を、読んでいる局面の項目にする。候補手がなくても項目を作る。
    fn flush(&mut self) {
        let Some((key, ply)) = self.current.take() else {
            return;
        };
        match self.entries.entry(key) {
            Entry::Vacant(slot) => {
                // 余分な容量を定跡に残さないため、ちょうどの大きさに移す。長い並びは、移す間に2つ分のメモリを使うので移さない。
                let moves = if self.buffered.len() <= LONG_MOVE_LIST {
                    let mut exact = Vec::with_capacity(self.buffered.len());
                    exact.append(&mut self.buffered);
                    exact
                } else {
                    std::mem::take(&mut self.buffered)
                };
                slot.insert(BookEntry { ply, moves });
            }
            Entry::Occupied(mut slot) => slot.get_mut().moves.append(&mut self.buffered),
        }
    }

    fn finish(mut self) -> Result<ExpandedBook, BookError> {
        if !self.body_started {
            return Err(BookError::NoPositions);
        }
        if let Some(declared) = self.declared {
            if self.position_lines < declared {
                return Err(BookError::Truncated {
                    declared,
                    read: self.position_lines,
                });
            }
        }
        keep_first_of_each_move_everywhere(&mut self.entries);
        if self.entries.is_empty() {
            return Err(BookError::NoPositions);
        }
        Ok(ExpandedBook {
            book: Book {
                entries: self.entries,
            },
            dropped_fields: self.dropped.total(),
            last_line_terminated: self.last_line_terminated,
        })
    }
}

#[cfg(test)]
mod tests;
