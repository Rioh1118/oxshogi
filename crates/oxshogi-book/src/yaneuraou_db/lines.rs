//! テキスト定跡の行の読み取りと、行の種類の判定。

use std::io::{BufRead, Read};

use crate::error::{BookError, InvalidDbLineError};

/// 形式の名前を書く行の先頭。版は区別しない。
pub(crate) const HEADER_PREFIX: &str = "#YANEURAOU-DB";
/// 書き出すときの、形式の名前の行（やねうら王 wiki「定跡の作成」の「基本構造」）。
pub(crate) const HEADER: &str = "#YANEURAOU-DB2016 1.00";
/// 局面の行の先頭。
pub(crate) const POSITION_PREFIX: &str = "sfen ";
/// 局面の数を書く行の先頭（やねうら王 wiki「定跡の作成」の「基本構造」）。
pub(crate) const DECLARED_COUNT_PREFIX: &str = "# NOE:";

const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReadLine {
    /// 改行で終わっていれば真。
    pub(crate) terminated: bool,
    /// 読んだバイト数。改行と、読み捨てた部分を含む。
    pub(crate) bytes: u64,
}

/// 1行を、行末の改行を除いて `buffer` に読む。`first` なら先頭の BOM も除く。終わりに達していれば `None` を返す。
///
/// 長すぎる行と UTF-8 でない行は、注記なら `buffer` を `#` だけにし、注記でなければエラーを返す。長い注記や Shift_JIS の注記を
/// 持つ正しい定跡があり、やねうら王も注記の中身を見ない。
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

    // BOM が残っていると、次の判定で注記と分からない。
    if first && raw.starts_with(&BOM) {
        raw.drain(..BOM.len());
    }

    // BOM を除いた後の長さで比べると、上限を3バイト超えた行を通してしまう。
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

/// 改行まで読み捨て、読んだバイト数を返す。一度に確保するメモリは `max_line_bytes` までにする。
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

/// 空行か注記なら真を返す。
pub(crate) fn is_skippable(line: &str) -> bool {
    line.is_empty() || is_note(line.as_bytes())
}

/// 注記（`#` か `//` で始まる行）なら真を返す。行頭の空白は無視する。文字コードが分からない行にも使う。
///
/// `//` も注記にしないと、局面の行の直後の `//` を最善手として読んでしまう。
pub(crate) fn is_note(raw: &[u8]) -> bool {
    let body = raw
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .and_then(|at| raw.get(at..))
        .unwrap_or_default();
    body.starts_with(b"#") || body.starts_with(b"//")
}

/// `# NOE:` の行に書かれた局面の数を返す。
///
/// 入力の値なので、メモリの確保には使わない。使うと、巨大な値が書かれたファイルで、確保に失敗して止まる。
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

    #[test]
    fn an_indented_note_is_still_a_note() {
        assert!(is_note(b"# a"));
        assert!(is_note(b"  # a"));
        assert!(is_note(b"\t// a"));
        assert!(!is_note(b"7g7f none 0 0 1"));
        assert!(!is_note(b""));
    }
}
