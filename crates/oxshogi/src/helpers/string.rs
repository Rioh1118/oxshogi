//! 文字列の道具。crate の中だけで使う。書き手の改行（[`ReturnCode`]）だけは公開する。

/// 形式の書き手が行の終わりに書く改行。既定は LF。
///
/// 書き手は動いている OS に依らず、同じ木と同じ改行から同じ文字列を書く。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "tsify", derive(serde::Serialize, serde::Deserialize))]
pub enum ReturnCode {
    /// `\n`。
    #[default]
    #[cfg_attr(feature = "tsify", serde(rename = "\n"))]
    Lf,
    /// `\r\n`。
    #[cfg_attr(feature = "tsify", serde(rename = "\r\n"))]
    CrLf,
}

// tsify の derive は値の文字列の改行をエスケープせずに TS へ書くので、型を手で書く（`NodeId` と同じ書き方）。
#[cfg(feature = "tsify")]
const _: () = {
    use wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen]
    extern "C" {
        #[derive(Clone)]
        #[wasm_bindgen(typescript_type = "ReturnCode")]
        pub type JsType;
    }

    impl tsify::Tsify for ReturnCode {
        type JsType = JsType;
        const DECL: &'static str = r#"export type ReturnCode = "\n" | "\r\n";"#;
    }

    #[wasm_bindgen(typescript_custom_section)]
    const RETURN_CODE_DECL: &'static str = r#"/** 書き手が行の終わりに書く改行。 */
export type ReturnCode = "\n" | "\r\n";"#;
};

impl ReturnCode {
    /// 改行の文字列。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
        }
    }
}

/// JS の正規表現の `\s`（Unicode の空白と改行と BOM）と全角の空白。JS の `trim` が除く字も同じ。
/// Rust の `char::is_whitespace` とは、U+0085 を含まず U+FEFF を含む所が違う。
pub(crate) fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// JS の `String.prototype.trim` と同じく、前後の [`is_js_space`] の字を除く。
pub(crate) fn trim_js(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `text` の後ろに行 `line` を足す。どちらも改行で終わらなければ改行を足す。
///
/// `text` を写し直さずに後ろへ足すので、行を1つずつ足しても全部で長さに比例する。
pub(crate) fn push_line(text: &mut String, line: &str) {
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(line);
    if !line.ends_with('\n') {
        text.push('\n');
    }
}

/// JS の `split(/\r?\n/)` と同じく行に区切る。`\r` を除くのは後ろに `\n` が続くときだけで、最後の行の末尾の
/// `\r` は残る。`\n` で終わる入力の後ろの空の行は返さない（形式の読み手は空の行を読まないので同じ）。
pub(crate) fn split_lines(data: &str) -> impl Iterator<Item = &str> {
    data.split_inclusive('\n')
        .map(|line| match line.strip_suffix('\n') {
            Some(line) => line.strip_suffix('\r').unwrap_or(line),
            None => line,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pushed(text: &str, line: &str) -> String {
        let mut text = text.to_owned();
        push_line(&mut text, line);
        text
    }

    #[test]
    fn a_line_is_appended_with_a_line_break_after_each_part() {
        assert_eq!(pushed("", "a"), "a\n");
        assert_eq!(pushed("a", "b"), "a\nb\n");
        assert_eq!(pushed("a\n", "b\n"), "a\nb\n");
        assert_eq!(pushed("a", ""), "a\n\n");
        assert_eq!(pushed("", ""), "\n");
    }

    // 前の文字列と行を、新しい文字列に写して繋ぐ形。行を足すたびに全体を写すので、行の数の2乗になる。
    fn joined_by_copy(text: &str, line: &str) -> String {
        let mut joined = String::new();
        for part in [text, line].into_iter().skip(usize::from(text.is_empty())) {
            joined.push_str(part);
            if !part.ends_with('\n') {
                joined.push('\n');
            }
        }
        joined
    }

    #[test]
    fn lines_pushed_one_by_one_join_as_copying_the_whole_text_each_time_joins_them() {
        const PARTS: [&str; 5] = ["", "a", "a\n", "\n", "b\r"];
        // 4 行までの全部の並び。
        let mut sequences: Vec<Vec<&str>> = vec![Vec::new()];
        let mut longest: Vec<Vec<&str>> = vec![Vec::new()];
        for _ in 0..4 {
            longest = longest
                .iter()
                .flat_map(|sequence| {
                    PARTS.iter().map(move |part| {
                        let mut next = sequence.clone();
                        next.push(*part);
                        next
                    })
                })
                .collect();
            sequences.extend(longest.iter().cloned());
        }
        for sequence in &sequences {
            let mut text = String::new();
            let mut copied = String::new();
            for line in sequence {
                push_line(&mut text, line);
                copied = joined_by_copy(&copied, line);
            }
            assert_eq!(text, copied, "{sequence:?}");
        }
    }

    #[test]
    fn js_trim_removes_the_bom_and_the_ideographic_space_but_not_u0085() {
        assert_eq!(trim_js("\u{FEFF}\u{3000} 平手\t\u{85}"), "平手\t\u{85}");
    }
}
