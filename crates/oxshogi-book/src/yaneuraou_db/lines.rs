//! 1行を読み、それが何の行か（見出し・局面・指し手・注記・空行）を先頭の文字列で決める。
//!
//! 注記は中身を読まない。配布元の注記は Shift_JIS のことがあり、UTF-8 として読めないバイト列が混ざる。

use std::io::{BufRead, Read};

use crate::error::{BookError, InvalidDbLineError};

/// 見出しの先頭。版の数字は見ない。
pub(crate) const HEADER_PREFIX: &str = "#YANEURAOU-DB";
/// 書くときの見出し（やねうら王 wiki「定跡の作成」の「基本構造」）。
pub(crate) const HEADER: &str = "#YANEURAOU-DB2016 1.00";
/// 局面の行の先頭。
pub(crate) const POSITION_PREFIX: &str = "sfen ";
/// ファイルが自分の局面の数を申告する注記の先頭（やねうら王 wiki「定跡の作成」の「基本構造」）。
pub(crate) const DECLARED_COUNT_PREFIX: &str = "# NOE:";

const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// 読めた1行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadLine {
    /// 行が改行で終わっていたか。
    pub(crate) terminated: bool,
    /// 読み手から読んだバイト数（改行と、読み捨てた長い注記の残りを含む）。
    pub(crate) bytes: u64,
}

/// 1行読み、行末の改行と、最初の行だけ BOM を落とした文字列を `buffer` に入れる。読み手が終わっていれば `None`。
///
/// 1行が `max_line_bytes` を超えても改行が来ないときは [`InvalidDbLineError::TooLong`]、注記でない行が UTF-8 として
/// 読めなければ [`InvalidDbLineError::NotUtf8`]。どちらも注記なら断らず、`buffer` を注記の `#` にして読み進む（やねうら王は
/// 注記の中身を見ないので、長い注記や Shift_JIS の注記を持つだけの正しい定跡がある）。
///
/// 長さの上限が無いと、改行を1つも含まないファイルでは行がファイル全体になり、展開の見積もりより先に1行ぶんを確保する。
pub(crate) fn read_line<R: BufRead>(
    reader: &mut R,
    raw: &mut Vec<u8>,
    buffer: &mut String,
    first: bool,
    max_line_bytes: usize,
    line_number: u64,
) -> Result<Option<ReadLine>, BookError> {
    raw.clear();
    buffer.clear();
    let limit = u64::try_from(max_line_bytes)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    let read = reader.by_ref().take(limit).read_until(b'\n', raw)?;
    if read == 0 {
        return Ok(None);
    }
    let mut bytes = read as u64;

    // 長さを見る前に BOM を落とす。BOM を残すと、1行目の長い注記が注記と見えずに断られる。
    if first && raw.starts_with(&BOM) {
        raw.drain(..BOM.len());
    }

    // 見るのは読んだバイト数。BOM を落とした後の長さで見ると、3バイトぶん上限をすり抜ける。
    if read > max_line_bytes && !raw.ends_with(b"\n") {
        if is_note(raw) {
            bytes += discard_rest_of_line(reader, max_line_bytes)?;
            buffer.push('#');
            return Ok(Some(ReadLine {
                terminated: true,
                bytes,
            }));
        }
        return Err(invalid(line_number, InvalidDbLineError::TooLong));
    }

    let terminated = raw.ends_with(b"\n");
    while raw.ends_with(b"\n") || raw.ends_with(b"\r") {
        raw.pop();
    }
    match std::str::from_utf8(raw) {
        Ok(line) => buffer.push_str(line),
        Err(_) if is_note(raw) => buffer.push('#'),
        Err(_) => return Err(invalid(line_number, InvalidDbLineError::NotUtf8)),
    }
    Ok(Some(ReadLine { terminated, bytes }))
}

/// 行の残りを読み捨て、読んだバイト数を返す。確保は `max_line_bytes` ずつで頭打ち。
fn discard_rest_of_line<R: BufRead>(
    reader: &mut R,
    max_line_bytes: usize,
) -> Result<u64, BookError> {
    let mut sink = Vec::new();
    let mut total = 0u64;
    let chunk = u64::try_from(max_line_bytes).unwrap_or(u64::MAX).max(1);
    loop {
        sink.clear();
        let read = reader.by_ref().take(chunk).read_until(b'\n', &mut sink)?;
        total += read as u64;
        if read == 0 || sink.ends_with(b"\n") {
            return Ok(total);
        }
    }
}

pub(crate) fn invalid(line: u64, reason: InvalidDbLineError) -> BookError {
    BookError::InvalidDbLine { line, reason }
}

/// 読み飛ばす行（空行と注記）。
pub(crate) fn is_skippable(line: &str) -> bool {
    line.is_empty() || is_note(line.as_bytes())
}

/// 注記の行か。`#` か `//` で始まる行で、前の空白は許す。文字コードの分からない行に使うので、バイト列で見る。
///
/// `//` も注記にする。`sfen` の行の後ろの `//` を指し手にすると、その局面の最善手の位置に `//` が来る。
pub(crate) fn is_note(raw: &[u8]) -> bool {
    let body = raw
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .and_then(|at| raw.get(at..))
        .unwrap_or_default();
    body.starts_with(b"#") || body.starts_with(b"//")
}

/// `# NOE:N` の N。使い道は、読んだ局面の行の数との突き合わせだけ。確保の大きさに使うと、
/// `# NOE:99999999999` と書いた小さなファイルで確保が失敗して止まる。
pub(crate) fn declared_count(line: &str) -> Option<u64> {
    line.strip_prefix(DECLARED_COUNT_PREFIX)?
        .trim()
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaneuraou_db::DEFAULT_MAX_LINE_BYTES;

    /// 上限ちょうどの長さの行に改行が付いているだけの行は読む。
    #[test]
    fn a_line_of_exactly_the_limit_with_a_newline_is_accepted() {
        let mut line = format!(
            "{:<width$}",
            "7g7f none 0 0 1",
            width = DEFAULT_MAX_LINE_BYTES
        );
        line.push('\n');
        let mut reader = std::io::Cursor::new(line.clone().into_bytes());
        let (mut raw, mut buffer) = (Vec::new(), String::new());
        let read = read_line(
            &mut reader,
            &mut raw,
            &mut buffer,
            true,
            DEFAULT_MAX_LINE_BYTES,
            1,
        )
        .expect("上限ちょうどと改行は読める");
        assert_eq!(read.map(|read| read.terminated), Some(true));
        assert_eq!(buffer.trim_end(), line.trim_end());
    }

    /// 注記は字下げを許す。ほかの判定は前後の空白を落とした行を見るので、ここだけ生の先頭で見ると、字下げした注記だけが
    /// 文字コードで断られる。
    #[test]
    fn an_indented_note_is_still_a_note() {
        assert!(is_note(b"# a"));
        assert!(is_note(b"  # a"));
        assert!(is_note(b"\t// a"));
        assert!(!is_note(b"7g7f none 0 0 1"));
        assert!(!is_note(b""));
    }
}
