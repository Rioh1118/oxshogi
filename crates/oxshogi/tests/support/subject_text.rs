//! 棋譜のバイト列を、期待値を作ったときと同じ規則で文字列にする。

use oxshogi::TextEncoding;

/// UTF-8 として読めなければ Shift_JIS で読む。UTF-8 の場合だけ、BOM を1つ除く。
///
/// `Encoding::decode` は、Shift_JIS を指定しても BOM があれば UTF-8 に切り替えるため使わない。
pub fn decode_subject(bytes: &[u8]) -> (String, TextEncoding) {
    let without_bom = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(without_bom) {
        Ok(text) => (text.to_owned(), TextEncoding::Utf8),
        Err(_) => (
            encoding_rs::SHIFT_JIS
                .decode_without_bom_handling(bytes)
                .0
                .into_owned(),
            TextEncoding::ShiftJis,
        ),
    }
}
