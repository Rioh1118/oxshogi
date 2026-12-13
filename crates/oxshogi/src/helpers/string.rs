//! 文字列の道具。tsshogi の `helpers/string` と同じく crate の中だけで使う。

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
