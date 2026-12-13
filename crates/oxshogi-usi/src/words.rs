//! 1行を語に分ける道具。どのメッセージの読み手も、同じ決まりで行と語を切る。

use crate::error::InvalidUsiMessageError;

/// 語と、その語が行の中で始まる位置（バイト）。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Word<'a> {
    pub(crate) at: usize,
    pub(crate) text: &'a str,
}

impl Word<'_> {
    /// 語の直後の位置（バイト）。
    fn end(&self) -> usize {
        self.at + self.text.len()
    }
}

/// 行末の `\r` と `\n` を落とした1行を返す。Windows のエンジンは `\r\n` で行を終えるので、呼び出し側が `\r` を
/// 落とし忘れても同じに読む。
///
/// # Errors
///
/// 空白だけの行は [`InvalidUsiMessageError::Empty`]。行末より前に `\r` か `\n` があれば、2行を1つに渡したものとして
/// [`InvalidUsiMessageError::LineBreak`]。
pub(crate) fn one_line(line: &str) -> Result<&str, InvalidUsiMessageError> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.contains(['\r', '\n']) {
        return Err(InvalidUsiMessageError::LineBreak);
    }
    if line.trim().is_empty() {
        return Err(InvalidUsiMessageError::Empty);
    }
    Ok(line)
}

/// 空白（`char::is_whitespace`。タブと全角空白も含む）の連なりで区切った語。
pub(crate) fn words(line: &str) -> Vec<Word<'_>> {
    let mut out = Vec::new();
    let mut start = None;
    for (at, c) in line.char_indices() {
        match (c.is_whitespace(), start) {
            (true, Some(s)) => {
                out.push(Word {
                    at: s,
                    text: line.get(s..at).unwrap_or_default(),
                });
                start = None;
            }
            (false, None) => start = Some(at),
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push(Word {
            at: s,
            text: line.get(s..).unwrap_or_default(),
        });
    }
    out
}

/// 語を1つの空白で繋ぐ。
pub(crate) fn join(words: &[Word<'_>]) -> String {
    words.iter().map(|w| w.text).collect::<Vec<_>>().join(" ")
}

/// 語 `word` の後ろから行末までを、そのまま返す。語の直後の空白を1つだけ落とす。値の中の空白とタブは詰めない。
pub(crate) fn rest_after<'a>(line: &'a str, word: &Word<'_>) -> &'a str {
    let after = line.get(word.end()..).unwrap_or_default();
    let mut chars = after.chars();
    match chars.next() {
        Some(c) if c.is_whitespace() => chars.as_str(),
        _ => after,
    }
}

/// 語 `word` の後ろから行末までの文。[`rest_after`] の行末の空白も落とす（書き手の見えない空白を値にしない）。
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
