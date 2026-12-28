//! 棋譜の形式と文字コードの判定。

mod encoding;
mod import;

pub use encoding::{
    decode_record_bytes, detect_declared_encoding, encode_record_text, DecodedText,
    InvalidCharacterError, TextEncoding, UnencodableCharacter,
};
pub use import::{
    import_record, import_record_bytes, DetectedRecord, InvalidRecordBytesError, InvalidRecordError,
};

use crate::helpers::string::is_js_space;
use crate::position::Position;

/// 棋譜の形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "UPPERCASE")
)]
pub enum RecordFormatType {
    /// USI の `position` の命令
    Usi,
    /// 局面の SFEN
    Sfen,
    /// KIF
    Kif,
    /// KI2
    Ki2,
    /// CSA
    Csa,
    /// JKF
    Jkf,
    /// USEN
    Usen,
}

/// 文字列の特徴から、棋譜の形式を推定する。
///
/// 簡易な判定であり、返した形式で読めるとは限らない。次の順に調べ、最初に該当した形式を返す。
///
/// 1. USI: `position startpos`、`sfen ` などで始まる
/// 2. SFEN: 局面の SFEN として正しい
/// 3. JKF: 空白を除くと `{` で始まり `}` で終わる
/// 4. USEN: 先頭が `~0.7ku.` のような形になっている
/// 5. KIF、KI2、CSA: それぞれの行頭に現れる文字の数が最も多い。同数なら KIF、KI2、CSA の順に選ぶ
pub fn detect_record_format(data: &str) -> RecordFormatType {
    if is_usi(data) {
        return RecordFormatType::Usi;
    }
    if Position::is_valid_sfen(data) {
        return RecordFormatType::Sfen;
    }
    if is_jkf(data) {
        return RecordFormatType::Jkf;
    }
    if is_usen(data) {
        return RecordFormatType::Usen;
    }
    let kif = count_kif_lines(data);
    let ki2 = count_ki2_lines(data);
    let csa = count_csa_statements(data);
    if kif >= csa && kif >= ki2 {
        RecordFormatType::Kif
    } else if ki2 >= csa {
        RecordFormatType::Ki2
    } else {
        RecordFormatType::Csa
    }
}

fn is_usi(data: &str) -> bool {
    data == "position startpos"
        || data == "startpos"
        || [
            "position sfen ",
            "position startpos ",
            "sfen ",
            "startpos ",
            "moves ",
        ]
        .iter()
        .any(|prefix| data.starts_with(prefix))
}

fn is_jkf(data: &str) -> bool {
    data.trim_start_matches(is_js_space).starts_with('{')
        && data.trim_end_matches(is_js_space).ends_with('}')
}

/// 正規表現 `^[-_.A-Za-z0-9]*~[0-9]*\.[0-9A-Za-z]*\.[a-z]?(~|$)` に一致すれば真を返す。
fn is_usen(data: &str) -> bool {
    let rest = data.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || "-_.".contains(c));
    let Some(rest) = rest.strip_prefix('~') else {
        return false;
    };
    let Some(rest) = rest
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .strip_prefix('.')
    else {
        return false;
    };
    let Some(rest) = rest
        .trim_start_matches(|c: char| c.is_ascii_alphanumeric())
        .strip_prefix('.')
    else {
        return false;
    };
    let ends = |rest: &str| rest.is_empty() || rest.starts_with('~');
    ends(rest)
        || rest
            .strip_prefix(|c: char| c.is_ascii_lowercase())
            .is_some_and(ends)
}

/// KIF と KI2 に共通する、行頭の文字。
///
/// `上` と `下` は tsshogi 2.3.4 にない。含めないと、駒落ちの局面図を CSA と誤判定する。
const KAKINOKI_LINE_HEADS: &str = "#開終棋手戦表持秒記消場掲備先後作発出完分受上下";

fn count_kif_lines(data: &str) -> usize {
    count_line_heads(data, |c| {
        c.is_ascii_digit() || KAKINOKI_LINE_HEADS.contains(c)
    })
}

fn count_ki2_lines(data: &str) -> usize {
    count_line_heads(data, |c| {
        "▲△▼▽☗☖".contains(c) || KAKINOKI_LINE_HEADS.contains(c)
    })
}

/// 行頭の空白を除いた最初の文字が `head` に該当する行を数える。
fn count_line_heads(data: &str, head: impl Fn(char) -> bool) -> usize {
    data.split('\n')
        .filter(|line| {
            line.trim_start_matches([' ', '\u{3000}'])
                .chars()
                .next()
                .is_some_and(&head)
        })
        .count()
}

/// 正規表現 `(^|,|\n)[-+$%'VNPT]` に一致する箇所を数える。
fn count_csa_statements(data: &str) -> usize {
    let is_head = |byte: &u8| b"-+$%'VNPT".contains(byte);
    let bytes = data.as_bytes();
    let at_start = usize::from(bytes.first().is_some_and(is_head));
    let after_separator = bytes
        .windows(2)
        .filter(|pair| matches!(pair, [b',' | b'\n', head] if is_head(head)))
        .count();
    at_start + after_separator
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usen_needs_every_section_and_an_end() {
        assert!(is_usen("~0.7ku."));
        assert!(is_usen("a-_.Z9~12.ab9.x~rest"));
        assert!(!is_usen("~0.7ku.\n"));
        assert!(!is_usen("~0.7ku.ab"));
        assert!(!is_usen("~0.7ku"));
        assert!(!is_usen("あ~0.0."));
    }

    #[test]
    fn a_tie_of_zero_lines_is_kif() {
        assert_eq!(detect_record_format(""), RecordFormatType::Kif);
        assert_eq!(detect_record_format("hello"), RecordFormatType::Kif);
    }

    #[test]
    fn line_heads_are_counted_after_spaces_and_csa_heads_after_commas() {
        assert_eq!(count_kif_lines(" \u{3000}1\n#\n▲"), 2);
        assert_eq!(count_ki2_lines(" \u{3000}1\n#\n▲"), 2);
        assert_eq!(count_csa_statements("+,-\n P\nT"), 3);
    }
}
