//! テキスト定跡を1行ずつ読み、局面ごとの候補手としてメモリに展開する。
//!
//! 溜めるのは読んでいる局面の1つぶんだけ。局面が変わったら定跡へ渡し、同じ局面が後でまた現れたら後ろに足す。
//! 状態と行の種類ごとの振る舞いは `docs/state-transitions/yaneuraou-db-parse.md` の表。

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

/// メモリに展開したテキスト定跡と、読んだときに分かったこと。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExpandedBook {
    /// 展開した定跡。
    pub book: Book,
    /// 読めずに捨てた欄（応手と、評価値・深さ・回数）の数。0 でなければ、候補手の `None` の欄は、もともと無いのでなく
    /// 読み損ねたものかもしれない。
    pub dropped_fields: u64,
    /// 最後のデータの行（注記と空行を除く）が改行で終わっていたか。
    ///
    /// 偽でも断らない。やねうら王は末尾の改行を求めないので、改行が無いだけの正しい定跡がある。行の境目で切れたファイルは
    /// 真になるので、途中で切れたかの判定にも使えない。呼び出し側が記録に残すためにある。
    pub last_line_terminated: bool,
}

/// やねうら王のテキスト定跡（`#YANEURAOU-DB2016`）を、渡された読み手から読んでメモリに展開する。
///
/// 見出しは求めない（やねうら王も見出しを検査せず、見出しの無いファイルが配られている）。注記（`#`・`//`）と空行は、
/// どの位置でも読み飛ばす。局面の行の鍵は [`BookKey`] にするので、持ち駒の並びや手数が違っても同じ局面にまとまる。
/// 同じ局面の同じ指し手は、先に書かれた方を残す。
///
/// 次のときは断る。
///
/// - 局面の行より前に、注記でも空行でもない行がある（[`InvalidDbLineError::MoveBeforePosition`]、
///   [`InvalidDbLineError::NotABookLine`]）。別の形式のファイルを「局面の無い定跡」として開かないため
/// - 局面の行を鍵にできない（[`InvalidDbLineError::InvalidPosition`]）、局面の後ろの行が指し手の形でない
///   （[`InvalidDbLineError::NotAMove`]）。壊れた行を持つファイルは、ほかの行も信用できない
/// - 局面が1つも無い（[`BookError::NoPositions`]）、`# NOE:` の申告より局面の行が少ない（[`BookError::Truncated`]）。
///   見出しも局面の行も無いファイルは、`# NOE:` があっても前者
/// - 上限（[`DbLimits`]）を超えた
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
    /// 見出しか局面の行を読んだか。どちらも無いファイルは、`# NOE:` があっても定跡の本体を持たない。
    body_started: bool,
    last_line_terminated: bool,
    dropped: DroppedFields,
    entries: HashMap<BookKey, BookEntry>,
    /// 読んでいる局面と、その手数。
    current: Option<(BookKey, Option<u32>)>,
    /// 読んでいる局面の候補手。局面が変わるまで溜める（行ごとに定跡を引くと、指し手1行ごとに鍵の確保とハッシュが要る）。
    buffered: Vec<BookMove>,
    /// 読んだ `sfen` の行の数。`# NOE:` と突き合わせる。まとめた後の局面の数ではない（手数違いの同じ局面は1つになる）。
    position_lines: u64,
    moves: u64,
    /// 局面の行を読み始めてから読んだバイト数。上限に当たったときに返す。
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
            // 行は `self.buffer` を借りるので、行を扱う間は外へ出しておく。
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
        // 上限に当たったときに返す量は、最初の局面の行から数える（見出しや前の注記の有無で変わらないように）。
        if is_position || self.current.is_some() || !self.entries.is_empty() {
            self.consumed += read.bytes;
        }
        // 注記の形をしているので、注記として読み飛ばす前に見る。
        if let Some(count) = declared_count(line) {
            self.declared = Some(count);
            return Ok(());
        }
        let is_header = line.starts_with(HEADER_PREFIX);
        // 見出しは `#` で始まるので、注記として読み飛ばす前に見る。
        if is_header || is_position {
            self.body_started = true;
        }
        if is_skippable(line) || is_header {
            return Ok(());
        }
        // 注記と空行は数えない。改行の無い注記が末尾にあるだけの正しい定跡で、偽にしないため。
        self.last_line_terminated = read.terminated;

        if let Some(rest) = line.strip_prefix(POSITION_PREFIX) {
            self.position_lines += 1;
            let parsed = parse_position(rest).map_err(|reason| {
                invalid(
                    self.line_number,
                    InvalidDbLineError::InvalidPosition(reason),
                )
            })?;
            // 局面だけのファイルは指し手を1つも増やさないので、ここでも上限を見る。
            self.flush();
            self.current = Some(parsed);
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
        // 「指し手が無い」の文字列は候補手にしない。局面は数える。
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

    /// 抱えている局面（読んでいる局面を含む）と指し手の見積もりが、上限に収まるか。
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

    /// 溜めた候補手を、読んでいる局面のものにする。指し手が1つも続かなかった局面も、空の候補手で入れる（局面の数に入る）。
    fn flush(&mut self) {
        let Some((key, ply)) = self.current.take() else {
            return;
        };
        match self.entries.entry(key) {
            Entry::Vacant(slot) => {
                // 溜める側の容量ごと渡すと、倍々の成長が残した空きがピークに乗る。ちょうどの大きさへ移し替え、溜める側の
                // 容量は次の局面へ回す。長い列は移し替えない。
                let moves = if self.buffered.len() <= LONG_MOVE_LIST {
                    let mut exact = Vec::with_capacity(self.buffered.len());
                    exact.append(&mut self.buffered);
                    exact
                } else {
                    std::mem::take(&mut self.buffered)
                };
                slot.insert(BookEntry { ply, moves });
            }
            // 手数違いで同じ局面が2度書かれている。手数は先に読んだ方を残す。重複はまとめて後で落とす。
            Entry::Occupied(mut slot) => slot.get_mut().moves.append(&mut self.buffered),
        }
    }

    fn finish(mut self) -> Result<ExpandedBook, BookError> {
        // 本体が始まらなかったファイルは、`# NOE:` があっても途中で切れたとは言えない。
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
