//! バイト列と文字列の変換と、文字コードの判定。
//!
//! obs-shogi の `src-tauri/crates/kifu-text`（MIT、Copyright (c) 2026 Rioh1118）を元にした。
//! 判定の方法は同じで、同じバイト列から obs-shogi と同じ文字列を得る。

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use encoding_rs::{
    EncoderResult, Encoding, EUC_JP, ISO_2022_JP, SHIFT_JIS, UTF_16BE, UTF_16LE, UTF_8,
};

/// 棋譜の文字コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub enum TextEncoding {
    /// UTF-8
    #[cfg_attr(feature = "tsify", serde(rename = "UTF-8"))]
    Utf8,
    /// EUC-JP
    #[cfg_attr(feature = "tsify", serde(rename = "EUC-JP"))]
    EucJp,
    /// Shift_JIS。WHATWG の Encoding Standard に従い、Windows の拡張文字を含む
    #[cfg_attr(feature = "tsify", serde(rename = "Shift_JIS"))]
    ShiftJis,
    /// ISO-2022-JP
    #[cfg_attr(feature = "tsify", serde(rename = "ISO-2022-JP"))]
    Iso2022Jp,
    /// UTF-16 のリトルエンディアン
    #[cfg_attr(feature = "tsify", serde(rename = "UTF-16LE"))]
    Utf16Le,
    /// UTF-16 のビッグエンディアン
    #[cfg_attr(feature = "tsify", serde(rename = "UTF-16BE"))]
    Utf16Be,
}

impl TextEncoding {
    /// BOM もエスケープシーケンスもないバイト列に対して、順に試す文字コード。
    ///
    /// EUC-JP は Shift_JIS より先に試す。EUC-JP の文字の多くは、Shift_JIS の半角カナの列としても読める。
    /// 逆に、Shift_JIS の先頭バイトに多い 0x81 から 0x9F は、EUC-JP ではエラーになる。
    ///
    /// UTF-16 は、ほとんどのバイト列をエラーなしで読めるため、最後に試す。
    pub const CANDIDATES: [TextEncoding; 6] = [
        Self::Utf8,
        Self::EucJp,
        Self::ShiftJis,
        Self::Iso2022Jp,
        Self::Utf16Le,
        Self::Utf16Be,
    ];

    /// WHATWG の Encoding Standard での名前を返す。
    pub fn name(self) -> &'static str {
        self.encoding().name()
    }

    fn encoding(self) -> &'static Encoding {
        match self {
            Self::Utf8 => UTF_8,
            Self::EucJp => EUC_JP,
            Self::ShiftJis => SHIFT_JIS,
            Self::Iso2022Jp => ISO_2022_JP,
            Self::Utf16Le => UTF_16LE,
            Self::Utf16Be => UTF_16BE,
        }
    }

    /// 文字コードの BOM を返す。BOM のない文字コードなら `None` を返す。
    ///
    /// [`encode_record_text`] は BOM を書かない。UTF-16 で保存する場合は、この値を先頭に加える。
    /// BOM がないと、[`decode_record_bytes`] が別の文字コードと判定することがある。
    pub fn bom(self) -> Option<&'static [u8]> {
        match self {
            Self::Utf8 => Some(b"\xEF\xBB\xBF"),
            Self::Utf16Le => Some(b"\xFF\xFE"),
            Self::Utf16Be => Some(b"\xFE\xFF"),
            Self::EucJp | Self::ShiftJis | Self::Iso2022Jp => None,
        }
    }

    fn of_bom(encoding: &'static Encoding) -> Option<Self> {
        [Self::Utf8, Self::Utf16Le, Self::Utf16Be]
            .into_iter()
            .find(|candidate| candidate.encoding() == encoding)
    }
}

/// バイト列から得た文字列と、判定した文字コード。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct DecodedText {
    /// BOM を除いた文字列。
    pub text: String,
    /// 判定した文字コード。
    pub encoding: TextEncoding,
}

/// BOM か、ISO-2022-JP のエスケープシーケンス `ESC $ B` から文字コードを判定する。どちらもなければ `None` を返す。
///
/// CSA V3.0 の `'CSA encoding=`（R-CSA-001）と、KIF の `encoding=` は使わない。
/// 文字コードだけを変換したファイルでは、宣言と中身が一致しない。
/// `ESC ( B` は ASCII のファイルにも現れることがあり、NUL は Shift_JIS のファイルに混じることがあるため、判定に使わない。
pub fn detect_declared_encoding(bytes: &[u8]) -> Option<TextEncoding> {
    match Encoding::for_bom(bytes) {
        Some((encoding, _)) => TextEncoding::of_bom(encoding),
        None => has_jis_x0208_escape(bytes).then_some(TextEncoding::Iso2022Jp),
    }
}

fn has_jis_x0208_escape(bytes: &[u8]) -> bool {
    bytes.windows(3).any(|window| window == b"\x1b$B")
}

/// 棋譜のバイト列を文字列にする。どの文字コードでもエラーになれば `None` を返す。
///
/// BOM があれば、その文字コードだけを試す。なければ、`ESC $ B` があるときに ISO-2022-JP を試し、
/// 続けて [`TextEncoding::CANDIDATES`] を順に試す。
///
/// BOM が2つ続くファイルがあるため、2つ目も除く（R-KIF-001）。
pub fn decode_record_bytes(bytes: &[u8]) -> Option<DecodedText> {
    if let Some((encoding, bom_length)) = Encoding::for_bom(bytes) {
        let body = bytes.get(bom_length..).unwrap_or_default();
        return TextEncoding::of_bom(encoding).and_then(|encoding| decode_as(encoding, body));
    }
    let declared = has_jis_x0208_escape(bytes).then_some(TextEncoding::Iso2022Jp);
    declared
        .into_iter()
        .chain(TextEncoding::CANDIDATES)
        .find_map(|encoding| decode_as(encoding, bytes))
}

/// 指定の文字コードで読む。エラーがあれば、残りを変換せずに `None` を返す。
fn decode_as(encoding: TextEncoding, bytes: &[u8]) -> Option<DecodedText> {
    let text = encoding
        .encoding()
        .decode_without_bom_handling_and_without_replacement(bytes)?;
    let text = match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text.into_owned(),
    };
    Some(DecodedText { text, encoding })
}

/// 文字列を、指定の文字コードのバイト列にする。BOM は書かない。
///
/// BOM のないバイト列を [`decode_record_bytes`] で読むと、短い文字列では別の文字コードと判定することがある。
/// たとえば、Shift_JIS の `七七` は EUC-JP の `ｵｵ` とも読める。
///
/// # Errors
///
/// 文字コードで表せない文字があれば、その全部を持つ [`InvalidCharacterError`] を返す。
pub fn encode_record_text(
    text: &str,
    encoding: TextEncoding,
) -> Result<Vec<u8>, InvalidCharacterError> {
    match encoding {
        TextEncoding::Utf8 => Ok(text.as_bytes().to_vec()),
        // `encoding_rs` は、UTF-16 への変換に対応していない。
        TextEncoding::Utf16Le => Ok(text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
        TextEncoding::Utf16Be => Ok(text.encode_utf16().flat_map(u16::to_be_bytes).collect()),
        TextEncoding::EucJp | TextEncoding::ShiftJis | TextEncoding::Iso2022Jp => {
            encode_with_encoding_rs(text, encoding)
        }
    }
}

/// 読み戻すと別の文字になるものも、表せない文字とする。
///
/// WHATWG の変換では、`¥` が `\` になるように、エラーなしで別の文字になる場合がある。
fn encode_with_encoding_rs(
    text: &str,
    encoding: TextEncoding,
) -> Result<Vec<u8>, InvalidCharacterError> {
    let mut verdicts: HashMap<char, bool> = HashMap::new();
    let mut line_number = 1;
    let mut characters = Vec::new();
    for (index, character) in text.char_indices() {
        let encodable = *verdicts
            .entry(character)
            .or_insert_with(|| round_trips(encoding, character));
        if !encodable {
            characters.push(UnencodableCharacter {
                character,
                index,
                line_number,
            });
        }
        if character == '\n' {
            line_number += 1;
        }
    }
    if !characters.is_empty() {
        return Err(InvalidCharacterError {
            encoding,
            characters,
        });
    }
    Ok(encoding.encoding().encode(text).0.into_owned())
}

fn round_trips(encoding: TextEncoding, character: char) -> bool {
    let mut source = [0u8; 4];
    let source = character.encode_utf8(&mut source);
    // ISO-2022-JP の1文字は、前後のエスケープシーケンスを含めて8バイトに収まる。
    let mut buffer = [0u8; 16];
    let (result, _, written) = encoding
        .encoding()
        .new_encoder()
        .encode_from_utf8_without_replacement(source, &mut buffer, true);
    let written = buffer.get(..written).unwrap_or_default();
    result == EncoderResult::InputEmpty
        && encoding.encoding().decode_without_bom_handling(written).0 == *source
}

/// 文字コードで表せない文字。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnencodableCharacter {
    /// 表せない文字。
    pub character: char,
    /// 文字列の中の位置。バイトで数える。
    pub index: usize,
    /// 行の番号。1 から数える。
    pub line_number: usize,
}

/// 文字列に、文字コードで表せない文字がある。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidCharacterError {
    /// 指定された文字コード。
    pub encoding: TextEncoding,
    /// 表せない文字の一覧。文字列に現れた順に並ぶ。
    pub characters: Vec<UnencodableCharacter>,
}

impl fmt::Display for InvalidCharacterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "characters not encodable in {}:", self.encoding.name())?;
        for unencodable in &self.characters {
            write!(
                f,
                " {:?} (line {})",
                unencodable.character, unencodable.line_number
            )?;
        }
        Ok(())
    }
}

impl Error for InvalidCharacterError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(text: &str, encoding: &'static Encoding) -> Vec<u8> {
        encoding.encode(text).0.into_owned()
    }

    fn utf16le_with_bom(text: &str) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        bytes
    }

    #[test]
    fn neither_euc_jp_nor_shift_jis_is_taken_for_the_other() {
        // 「山田太郎」の EUC-JP のバイト列は、Shift_JIS の半角カナとしても読める。
        let kifu = "V2.2\nN+山田太郎\nPI\n+\n+7776FU\n%TORYO\n";
        assert!(!SHIFT_JIS.decode(&encoded(kifu, EUC_JP)).2);

        for (encoding, expected) in [
            (EUC_JP, TextEncoding::EucJp),
            (SHIFT_JIS, TextEncoding::ShiftJis),
        ] {
            let decoded = decode_record_bytes(&encoded(kifu, encoding)).unwrap();
            assert_eq!(decoded.text, kifu);
            assert_eq!(decoded.encoding, expected);
        }
    }

    #[test]
    fn a_jis_x0208_escape_wins_over_utf_8() {
        // ISO-2022-JP は7ビットのため、UTF-8 としても読める。
        let kifu = "先手：山田太郎\n手合割：平手\n";
        let decoded = decode_record_bytes(&encoded(kifu, ISO_2022_JP)).unwrap();
        assert_eq!(decoded.encoding, TextEncoding::Iso2022Jp);
        assert_eq!(decoded.text, kifu);
    }

    #[test]
    fn a_jis_x0208_escape_in_eight_bit_bytes_falls_back_to_the_candidates() {
        let mut bytes = encoded("先手：山田\n", SHIFT_JIS);
        bytes.extend(b"\x1b$B");
        let decoded = decode_record_bytes(&bytes).unwrap();
        assert_eq!(decoded.encoding, TextEncoding::ShiftJis);
        assert_eq!(decoded.text, "先手：山田\n\u{1b}$B");
    }

    #[test]
    fn bytes_no_candidate_decodes_cleanly_are_refused() {
        // どの文字コードでも不正なバイト列。UTF-16 では、バイト数が奇数になる。
        assert_eq!(decode_record_bytes(&[0x81, 0xFF, 0xFE, 0x81, 0xFF]), None);
    }

    #[test]
    fn a_bom_is_removed_and_its_encoding_is_the_only_one_tried() {
        let decoded = decode_record_bytes(b"\xEF\xBB\xBF#KIF\n").unwrap();
        assert_eq!(decoded.text, "#KIF\n");
        assert_eq!(decoded.encoding, TextEncoding::Utf8);

        let decoded = decode_record_bytes(&utf16le_with_bom("手合割：平手\n")).unwrap();
        assert_eq!(decoded.text, "手合割：平手\n");
        assert_eq!(decoded.encoding, TextEncoding::Utf16Le);

        // UTF-8 の BOM の後に、Shift_JIS の文字列を置く。
        let mut bytes = b"\xEF\xBB\xBF".to_vec();
        bytes.extend(encoded("先手：山田\n", SHIFT_JIS));
        assert_eq!(decode_record_bytes(&bytes), None);
    }

    #[test]
    fn a_second_bom_is_removed_too() {
        let decoded = decode_record_bytes(b"\xEF\xBB\xBF\xEF\xBB\xBF#KIF\n").unwrap();
        assert_eq!(decoded.text, "#KIF\n");
    }

    #[test]
    fn empty_bytes_are_an_empty_utf_8_text() {
        let decoded = decode_record_bytes(b"").unwrap();
        assert_eq!(decoded.text, "");
        assert_eq!(decoded.encoding, TextEncoding::Utf8);
    }

    #[test]
    fn only_a_bom_or_a_switch_to_jis_x0208_declares_an_encoding() {
        assert_eq!(
            detect_declared_encoding(b"\xEF\xBB\xBFabc"),
            Some(TextEncoding::Utf8)
        );
        assert_eq!(
            detect_declared_encoding(b"\xFF\xFEa\x00"),
            Some(TextEncoding::Utf16Le)
        );
        assert_eq!(
            detect_declared_encoding(b"\xFE\xFF\x00a"),
            Some(TextEncoding::Utf16Be)
        );
        assert_eq!(
            detect_declared_encoding(b"abc\x1b$Bdef"),
            Some(TextEncoding::Iso2022Jp)
        );
        assert_eq!(detect_declared_encoding(b"abc\x1b(Bdef"), None);
        assert_eq!(detect_declared_encoding(b"'CSA encoding=UTF-8\n"), None);
        assert_eq!(detect_declared_encoding(b"plain ascii"), None);
    }

    #[test]
    fn names_are_those_of_the_encoding_standard() {
        let names: Vec<&str> = TextEncoding::CANDIDATES.iter().map(|e| e.name()).collect();
        assert_eq!(
            names,
            [
                "UTF-8",
                "EUC-JP",
                "Shift_JIS",
                "ISO-2022-JP",
                "UTF-16LE",
                "UTF-16BE"
            ]
        );
    }

    #[test]
    fn text_is_encoded_in_each_encoding_and_decoded_back() {
        let kifu = "先手：山田太郎\n手合割：平手\n▲７六歩\n";
        for encoding in TextEncoding::CANDIDATES {
            let mut bytes = encoding.bom().unwrap_or_default().to_vec();
            bytes.extend(encode_record_text(kifu, encoding).unwrap());
            let decoded = decode_record_bytes(&bytes).unwrap();
            assert_eq!(decoded.text, kifu, "{encoding:?}");
            assert_eq!(decoded.encoding, encoding, "{encoding:?}");
        }
    }

    #[test]
    fn no_bom_is_written() {
        assert_eq!(encode_record_text("a", TextEncoding::Utf8).unwrap(), b"a");
        assert_eq!(
            encode_record_text("a", TextEncoding::Utf16Le).unwrap(),
            b"a\0"
        );
        assert_eq!(
            encode_record_text("a", TextEncoding::Utf16Be).unwrap(),
            b"\0a"
        );
    }

    #[test]
    fn characters_shift_jis_cannot_encode_are_all_returned_with_their_places() {
        let kifu = "先手：😀\n後手：𠮷野\n*😀\n";
        let error = encode_record_text(kifu, TextEncoding::ShiftJis).unwrap_err();
        assert_eq!(error.encoding, TextEncoding::ShiftJis);
        assert_eq!(
            error.characters,
            [
                UnencodableCharacter {
                    character: '😀',
                    index: 9,
                    line_number: 1
                },
                UnencodableCharacter {
                    character: '𠮷',
                    index: 23,
                    line_number: 2
                },
                UnencodableCharacter {
                    character: '😀',
                    index: 32,
                    line_number: 3
                },
            ]
        );
        assert_eq!(
            error.to_string(),
            "characters not encodable in Shift_JIS: '😀' (line 1) '𠮷' (line 2) '😀' (line 3)"
        );
    }

    #[test]
    fn characters_the_whatwg_encoders_replace_silently_are_unencodable() {
        // ISO-2022-JP は、`¥` と `‾` を JIS X 0201 で表せる。半角カナは全角カナになる。
        let unencodable = |text: &str, encoding| match encode_record_text(text, encoding) {
            Ok(_) => Vec::new(),
            Err(error) => error.characters.iter().map(|c| c.character).collect(),
        };
        assert_eq!(unencodable("¥‾−ｱ", TextEncoding::ShiftJis), ['¥', '‾', '−']);
        assert_eq!(unencodable("¥‾−ｱ", TextEncoding::EucJp), ['¥', '‾', '−']);
        assert_eq!(unencodable("¥‾−ｱ", TextEncoding::Iso2022Jp), ['−', 'ｱ']);
        assert_eq!(unencodable("¥‾−ｱ", TextEncoding::Utf8), Vec::<char>::new());
    }

    #[test]
    fn windows_extensions_are_encoded_in_shift_jis() {
        assert_eq!(
            encode_record_text("①", TextEncoding::ShiftJis).unwrap(),
            b"\x87\x40"
        );
        assert_eq!(
            encode_record_text("髙", TextEncoding::ShiftJis).unwrap(),
            b"\xFB\xFC"
        );
    }

    #[test]
    fn control_characters_iso_2022_jp_cannot_encode_are_unencodable() {
        let error =
            encode_record_text("a\u{1b}b\u{e}\u{f}\n", TextEncoding::Iso2022Jp).unwrap_err();
        let characters: Vec<char> = error.characters.iter().map(|c| c.character).collect();
        assert_eq!(characters, ['\u{1b}', '\u{e}', '\u{f}']);
        assert!(encode_record_text("a\u{1b}b", TextEncoding::ShiftJis).is_ok());
    }

    #[test]
    fn iso_2022_jp_returns_to_ascii_at_the_end() {
        assert_eq!(
            encode_record_text("山", TextEncoding::Iso2022Jp).unwrap(),
            b"\x1b$B;3\x1b(B"
        );
    }

    #[test]
    fn a_long_text_is_encoded_past_one_buffer() {
        let kifu = "７六歩\n".repeat(1000);
        let bytes = encode_record_text(&kifu, TextEncoding::ShiftJis).unwrap();
        assert_eq!(bytes.len(), 7 * 1000);
        assert_eq!(decode_record_bytes(&bytes).unwrap().text, kifu);
    }
}
