//! 文字列から棋譜の形式を見分ける。バイト列から文字コードを決めて文字列にし、
//! 形式を判定して読む関数と、書いた文字列を文字コードのバイト列にする関数も置く。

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
///
/// 機能 `tsify` では、JS の値を大文字の名前（`"KIF"` など）の文字列にする。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "UPPERCASE")
)]
pub enum RecordFormatType {
    /// USI の `position` の文字列（`position startpos moves …` など）。
    Usi,
    /// 局面の SFEN。
    Sfen,
    /// KIF。
    Kif,
    /// KI2。
    Ki2,
    /// CSA。
    Csa,
    /// JKF（JSON）。
    Jkf,
    /// USEN。
    Usen,
}

/// 文字列 `data` から棋譜の形式を推定する。
///
/// 決まった前置きと、行頭の字の数による簡易な判定で、返した形式として正しく読めるとは限らない。
/// 上から順に当て、最初に当たった形式を返す。
///
/// 1. USI: `position startpos`・`startpos` と等しいか、`position sfen `・`position startpos `・`sfen `・`startpos `・
///    `moves ` で始まる
/// 2. SFEN: [`Position::is_valid_sfen`] が真
/// 3. JKF: 前後の空白を除くと `{` で始まり `}` で終わる
/// 4. USEN: 先頭が USEN の形（`~0.7ku.` など）で、`~` か入力の終わりで切れる
/// 5. KIF・KI2・CSA: 行頭の字の数を比べる。KIF と KI2 は、行の頭の空白の後ろが見出しやコメントの頭の字か、
///    KIF は数字、KI2 は `▲` などの手番の記号の行を数える。CSA は、入力の頭か `,` か改行の直後にある文の頭の字を数える。
///    KIF が両方以上なら KIF、KI2 が CSA 以上なら KI2、ほかは CSA。どれも 0 なら KIF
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

/// JS の正規表現 `/^[\s\r\n]*{/` と `/}[\s\r\n]*$/` の両方に当たる。`$` は複数行の指定が無いので入力の終わりだけに当たる。
fn is_jkf(data: &str) -> bool {
    data.trim_start_matches(is_js_space).starts_with('{')
        && data.trim_end_matches(is_js_space).ends_with('}')
}

/// 正規表現 `/^[-_.A-Za-z0-9]*~[0-9]*\.[0-9A-Za-z]*\.[a-z]?(~|$)/` に当たる。
///
/// 正規表現の `*` は後戻りしうるが、どの段も次の段の区切りの字（`~`・`.`）を含まないか、区切りの字を含む段
/// （最初の段の `.`）では後戻りしても `~` の位置が変わらないので、先頭から1度だけ読めば同じ結果になる。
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

/// KIF と KI2 が共に行頭に置く字。見出し・コメント・終局の句・局面図の持駒と手番の行の頭の字。
///
/// `上`・`下` は tsshogi 2.3.4 に無い。駒落ちの局面図は持駒と手番の行を `上手の持駒`・`下手の持駒`・`上手番` で書き、
/// この2字を数えないと、KIF の行頭が CSA に数える盤の枠の行（2行）より少なくなる。
const KAKINOKI_LINE_HEADS: &str = "#開終棋手戦表持秒記消場掲備先後作発出完分受上下";

/// 正規表現 `/(^|\n)[ 　]*[#0-9開終棋手戦表持秒記消場掲備先後作発出完分受上下]/g` に当たる数。
fn count_kif_lines(data: &str) -> usize {
    count_line_heads(data, |c| {
        c.is_ascii_digit() || KAKINOKI_LINE_HEADS.contains(c)
    })
}

/// 正規表現 `/(^|\n)[ 　]*[#▲△▼▽☗☖開終棋手戦表持秒記消場掲備先後作発出完分受上下]/g` に当たる数。
fn count_ki2_lines(data: &str) -> usize {
    count_line_heads(data, |c| {
        "▲△▼▽☗☖".contains(c) || KAKINOKI_LINE_HEADS.contains(c)
    })
}

/// 行の頭の半角と全角の空白を除いた最初の字が `head` に当たる行の数。
///
/// 正規表現の当たりは改行から字までで、次の当たりに要る改行を含まないので、重ならずに行ごとに数えたのと同じになる。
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

/// 正規表現 `/(^|,|\n)[-+$%'VNPT]/g` に当たる数。入力の頭か `,` か改行の直後にある、CSA の文の頭の字の数。
///
/// 区切りの字は頭の字に当たらないので、当たりは重ならない。頭の字も区切りの字も ASCII で、UTF-8 では ASCII の字の
/// バイトがほかの字の中に現れないので、字でなくバイトの並びで数える。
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
