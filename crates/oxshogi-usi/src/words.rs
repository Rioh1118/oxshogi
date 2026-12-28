//! 1行のメッセージを語に分ける。

use crate::error::InvalidUsiMessageError;

/// 行の中の語。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Word<'a> {
    /// 行の先頭からのバイト数。
    pub(crate) at: usize,
    pub(crate) text: &'a str,
}

impl Word<'_> {
    fn end(&self) -> usize {
        self.at + self.text.len()
    }
}

/// 行末の `\r` と `\n` を除いた1行を返す。
///
/// # Errors
///
/// 空白だけの行と、途中に改行がある行はエラーにする。
pub(crate) fn one_line(line: &str) -> Result<&str, InvalidUsiMessageError> {
    let line = line.trim_end_matches(['\r', '\n']);
    // `\n` と `\r` を別々に探す方が、`contains(['\r', '\n'])` で一度に探すより速い。
    if line.contains('\n') || line.contains('\r') {
        return Err(InvalidUsiMessageError::LineBreak);
    }
    if line.trim().is_empty() {
        return Err(InvalidUsiMessageError::Empty);
    }
    Ok(line)
}

pub(crate) fn words(line: &str) -> Vec<Word<'_>> {
    word_iter(line).collect()
}

pub(crate) fn word_iter(line: &str) -> impl Iterator<Item = Word<'_>> {
    // 語は `line` の一部なので、アドレスの差が行の中の位置になる。
    let start = line.as_ptr() as usize;
    line.split_whitespace().map(move |text| Word {
        at: (text.as_ptr() as usize).saturating_sub(start),
        text,
    })
}

pub(crate) fn join(words: &[Word<'_>]) -> String {
    words.iter().map(|w| w.text).collect::<Vec<_>>().join(" ")
}

/// `word` より後を返す。直後の空白1文字だけを除き、残りの空白は変えない。
pub(crate) fn rest_after<'a>(line: &'a str, word: &Word<'_>) -> &'a str {
    let after = line.get(word.end()..).unwrap_or_default();
    let mut chars = after.chars();
    match chars.next() {
        Some(c) if c.is_whitespace() => chars.as_str(),
        _ => after,
    }
}

/// [`rest_after`] の行末の空白を除いて返す。
pub(crate) fn text_after<'a>(line: &'a str, word: &Word<'_>) -> &'a str {
    rest_after(line, word).trim_end()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_ending_in_cr_lf_or_cr_reads_as_the_line_without_them() {
        assert_eq!(one_line("usiok\r\n"), Ok("usiok"));
        assert_eq!(one_line("usiok\r"), Ok("usiok"));
        assert_eq!(one_line("usiok\n"), Ok("usiok"));
        assert_eq!(one_line("usiok"), Ok("usiok"));
    }

    #[test]
    fn two_lines_given_as_one_are_refused() {
        assert_eq!(
            one_line("id name A\r\nusiok"),
            Err(InvalidUsiMessageError::LineBreak)
        );
        assert_eq!(
            one_line("id name A\rB"),
            Err(InvalidUsiMessageError::LineBreak)
        );
    }

    #[test]
    fn a_blank_line_is_empty() {
        for line in ["", " ", "\t", "\r\n", "\u{3000}"] {
            assert_eq!(
                one_line(line),
                Err(InvalidUsiMessageError::Empty),
                "{line:?}"
            );
        }
    }

    #[test]
    fn words_are_split_by_any_whitespace_and_keep_their_place() {
        let line = "a\tbb\u{3000}c  d";
        let found: Vec<(usize, &str)> = words(line).iter().map(|w| (w.at, w.text)).collect();
        assert_eq!(found, [(0, "a"), (2, "bb"), (7, "c"), (10, "d")]);
    }

    #[test]
    fn the_rest_of_a_line_keeps_inner_spaces() {
        let line = "setoption name X value C:\\a  b\tc ";
        let found = words(line);
        let value = found
            .iter()
            .find(|w| w.text == "value")
            .expect("value がある");
        assert_eq!(rest_after(line, value), "C:\\a  b\tc ");
        assert_eq!(text_after(line, value), "C:\\a  b\tc");
    }
}
