//! 題材のバイト列を、正解を書き出すスクリプト（`tools/tsshogi/subjects.mjs`）と同じ規則で文字列にする。
//! 題材を読むテストのファイルが `#[path]` で読み込む。

use oxshogi::TextEncoding;

/// UTF-8 として読めれば UTF-8 で、先頭の BOM を1つだけ除く。読めなければ、元のバイト列（BOM も含む）を Shift_JIS で読む。
/// JS の `TextDecoder` は UTF-8 のときだけ BOM を見る。`encoding_rs` の `Encoding::decode` は Shift_JIS でも BOM を見て
/// UTF-8 に替えるので使わない。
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
