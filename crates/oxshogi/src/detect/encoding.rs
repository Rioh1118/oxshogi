//! 棋譜のバイト列を文字列にし、文字列を渡された文字コードのバイト列にする。文字コードを決める材料（候補と試す順、
//! BOM とエスケープの名乗り）はここだけに置く。
//!
//! obs-shogi の `src-tauri/crates/kifu-text`（MIT、Copyright (c) 2026 Rioh1118）を元にした。決め方は同じで、
//! obs-shogi が画面に開く棋譜は、ここでも同じ文字列になる。

use std::collections::HashMap;
use std::error::Error;
use std::fmt;

use encoding_rs::{
    EncoderResult, Encoding, EUC_JP, ISO_2022_JP, SHIFT_JIS, UTF_16BE, UTF_16LE, UTF_8,
};

/// 棋譜のバイト列の文字コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub enum TextEncoding {
    /// UTF-8。
    #[cfg_attr(feature = "tsify", serde(rename = "UTF-8"))]
    Utf8,
    /// EUC-JP。
    #[cfg_attr(feature = "tsify", serde(rename = "EUC-JP"))]
    EucJp,
    /// Shift_JIS（Windows の拡張を含む。WHATWG の Encoding Standard の `Shift_JIS`）。
    #[cfg_attr(feature = "tsify", serde(rename = "Shift_JIS"))]
    ShiftJis,
    /// ISO-2022-JP。
    #[cfg_attr(feature = "tsify", serde(rename = "ISO-2022-JP"))]
    Iso2022Jp,
    /// UTF-16 のリトルエンディアン。
    #[cfg_attr(feature = "tsify", serde(rename = "UTF-16LE"))]
    Utf16Le,
    /// UTF-16 のビッグエンディアン。
    #[cfg_attr(feature = "tsify", serde(rename = "UTF-16BE"))]
    Utf16Be,
}

impl TextEncoding {
    /// 名乗り（BOM・エスケープ）の無いバイト列で、上から順に試す文字コード。
    ///
    /// EUC-JP を Shift_JIS より先に試すのは、受ける範囲が狭いから。EUC-JP の全角の字は 0xA1〜0xFE のバイトで書かれ、
    /// Shift_JIS はそのうち 0xA1〜0xDF の1バイトを半角カナに当てるので、逆の順では EUC-JP の棋譜が半角カナの列として
    /// 誤り無く読めてしまう。Shift_JIS の第1バイトによく出る 0x81〜0x9F は EUC-JP の第1バイトにならないので、
    /// Shift_JIS の棋譜は EUC-JP では誤りが出て落ちる。
    ///
    /// UTF-16 を最後に置くのは、BOM が無いとほとんどのバイト列が誤り無く読めてしまうから。
    pub const CANDIDATES: [TextEncoding; 6] = [
        Self::Utf8,
        Self::EucJp,
        Self::ShiftJis,
        Self::Iso2022Jp,
        Self::Utf16Le,
        Self::Utf16Be,
    ];

    /// WHATWG の Encoding Standard の名前（`UTF-8`、`Shift_JIS` など）。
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

    /// この文字コードの BOM。BOM を持たない文字コード（EUC-JP・Shift_JIS・ISO-2022-JP）は `None`。
    ///
    /// [`encode_record_text`] は BOM を書かないので、BOM が要るなら、返したバイト列の前にこれを足す。
    /// UTF-16 は BOM が無いと [`decode_record_bytes`] が UTF-16 と判定しない（ASCII の字が UTF-8 として読めてしまう）。
    pub fn bom(self) -> Option<&'static [u8]> {
        match self {
            Self::Utf8 => Some(b"\xEF\xBB\xBF"),
            Self::Utf16Le => Some(b"\xFF\xFE"),
            Self::Utf16Be => Some(b"\xFE\xFF"),
            Self::EucJp | Self::ShiftJis | Self::Iso2022Jp => None,
        }
    }

    /// BOM の表す文字コード。`encoding_rs` は UTF-8・UTF-16LE・UTF-16BE の3つしか返さない。
    fn of_bom(encoding: &'static Encoding) -> Option<Self> {
        [Self::Utf8, Self::Utf16Le, Self::Utf16Be]
            .into_iter()
            .find(|candidate| candidate.encoding() == encoding)
    }
}

/// 誤り無く文字列にできたバイト列と、そのときの文字コード。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify)
)]
pub struct DecodedText {
    /// 文字列。先頭の BOM を含まない。
    pub text: String,
    /// 使った文字コード。
    pub encoding: TextEncoding,
}

/// バイト列 `bytes` が名乗る文字コード。名乗りが無ければ `None`。
///
/// 見るのは、そのバイト列にしか現れない印だけ。BOM（UTF-8・UTF-16LE・UTF-16BE）と、JIS X 0208 へ切り替える
/// エスケープ `ESC $ B`（ISO-2022-JP）。`ESC ( B` は ASCII へ戻す指示で、ASCII のファイルにも現れうるので見ない。
/// NUL の数や偏りから UTF-16 を当てることはしない。Shift_JIS に NUL が1バイト混じっただけで UTF-16 になるなど、
/// どの規則にも棋譜の中身による反例がある。
///
/// CSA V3.0 の1行目の文字コードの宣言（`'CSA encoding=`、R-CSA-001）は名乗りに数えない。変換の道具で中身だけを
/// 変えた棋譜は宣言が中身と食い違い、宣言を先に試すと化けた文字列を読めたことにしうる（題材 `kif/Shogidokoro.kif` は
/// KIF の `encoding=UTF-8` の宣言のまま Shift_JIS になっている）。
pub fn detect_declared_encoding(bytes: &[u8]) -> Option<TextEncoding> {
    match Encoding::for_bom(bytes) {
        Some((encoding, _)) => TextEncoding::of_bom(encoding),
        None => has_jis_x0208_escape(bytes).then_some(TextEncoding::Iso2022Jp),
    }
}

fn has_jis_x0208_escape(bytes: &[u8]) -> bool {
    bytes.windows(3).any(|window| window == b"\x1b$B")
}

/// 棋譜のバイト列 `bytes` を、誤りの出ない文字コードで文字列にする。どの候補でも誤りが出れば `None`。
///
/// BOM があれば、その文字コードだけで読み、BOM を除く。BOM の後ろの中身がその文字コードで誤りを出せば `None`。
/// BOM が無ければ、エスケープ `ESC $ B` があれば ISO-2022-JP を先に試し、続けて [`TextEncoding::CANDIDATES`] を
/// 順に試して、最初に誤り無く読めたものを採る。読み手が通るかは見ない。どの読み手で読む棋譜も、同じバイト列なら
/// 同じ文字列になる。
///
/// 文字列の先頭にもう1つ BOM（U+FEFF）が残っていれば、それも除く。BOM が2つ続くファイルがあり、残すと1行目が
/// どの行とも読めなくなる（R-KIF-001）。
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

/// `bytes` を `encoding` で読む。誤りが出れば `None`。BOM は見ない。
fn decode_as(encoding: TextEncoding, bytes: &[u8]) -> Option<DecodedText> {
    // 誤りの出る候補は、誤りの所で止める。候補を順に試すので、全部を変換してから誤りを見ると、先の候補の数だけ
    // 入力を変換し直す。
    let text = encoding
        .encoding()
        .decode_without_bom_handling_and_without_replacement(bytes)?;
    let text = match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text.into_owned(),
    };
    Some(DecodedText { text, encoding })
}

/// 文字列 `text` を、文字コード `encoding` のバイト列にする。BOM は書かない（[`TextEncoding::bom`]）。
///
/// EUC-JP・Shift_JIS・ISO-2022-JP で書けない字（絵文字、JIS X 0208 とその文字コードの拡張の外の字）があれば、
/// 置き換えずに、書けない字の全部を [`InvalidCharacterError`] で返す。UTF-8 と UTF-16 は全部の字を書ける。
/// Shift_JIS は WHATWG の Encoding Standard の `Shift_JIS`（Windows の拡張を含む表）で、[`decode_record_bytes`] が
/// 読む表と同じ。
///
/// 書いたバイト列を [`decode_record_bytes`] で読み戻して同じ文字列になるのは、読む側が同じ文字コードと判定したとき。
/// BOM の無いバイト列は中身で判定するので、短い文字列では別の文字コードと判定しうる（Shift_JIS の `七七` は EUC-JP の
/// `ｵｵ` としても誤り無く読める）。先頭の U+FEFF は、UTF-8・UTF-16 では BOM と同じバイト列になり、読むときに除かれる。
pub fn encode_record_text(
    text: &str,
    encoding: TextEncoding,
) -> Result<Vec<u8>, InvalidCharacterError> {
    match encoding {
        TextEncoding::Utf8 => Ok(text.as_bytes().to_vec()),
        // encoding_rs は UTF-16 へ書かない（UTF-16 の `Encoding` の書き手は UTF-8 で書く）。
        TextEncoding::Utf16Le => Ok(text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
        TextEncoding::Utf16Be => Ok(text.encode_utf16().flat_map(u16::to_be_bytes).collect()),
        TextEncoding::EucJp | TextEncoding::ShiftJis | TextEncoding::Iso2022Jp => {
            encode_with_encoding_rs(text, encoding)
        }
    }
}

/// 書けない字は、その字だけを書いて読み戻すと同じ字に戻らない字。`encoding_rs` が書けないと返す字（`Encoding::encode` は
/// 数値文字参照 `&#NNNN;` に置き換える）のほか、WHATWG の書き方が黙って別の字にする字（`¥`・`‾` を ASCII の `\`・`~` に、
/// `−` を `－` に、ISO-2022-JP で半角カナを全角カナに）も含む。全部の字が書けるときだけ、全体を書く。
fn encode_with_encoding_rs(
    text: &str,
    encoding: TextEncoding,
) -> Result<Vec<u8>, InvalidCharacterError> {
    // ASCII も見る。ISO-2022-JP は ESC・SO・SI（U+001B・U+000E・U+000F）を書けない。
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

/// `character` だけを `encoding` で書いて読み戻すと、同じ字に戻るか。
fn round_trips(encoding: TextEncoding, character: char) -> bool {
    let mut source = [0u8; 4];
    let source = character.encode_utf8(&mut source);
    // ISO-2022-JP の切り替えのエスケープ（3 バイトずつ）と字（2 バイト）でも 8 バイトに収まる。
    let mut buffer = [0u8; 16];
    let (result, _, written) = encoding
        .encoding()
        .new_encoder()
        .encode_from_utf8_without_replacement(source, &mut buffer, true);
    let written = buffer.get(..written).unwrap_or_default();
    result == EncoderResult::InputEmpty
        && encoding.encoding().decode_without_bom_handling(written).0 == *source
}

/// 文字コードで書けない字の1つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnencodableCharacter {
    /// 書けない字。
    pub character: char,
    /// 字が始まる、文字列の中のバイトの位置。
    pub index: usize,
    /// 字のある行。1 から数える。
    pub line_number: usize,
}

/// 文字列に、文字コードで書けない字があった（[`encode_record_text`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidCharacterError {
    /// 書こうとした文字コード。
    pub encoding: TextEncoding,
    /// 書けない字の全部。文字列に現れた順。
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
        // `山田太郎` は EUC-JP で全バイトが 0xA1〜0xDF に入り、Shift_JIS でも半角カナとして誤り無く読めてしまう。
        // 順を逆にすると EUC-JP の棋譜が化ける題材であることを、先に確認する。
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
        // ISO-2022-JP は 7bit なので、UTF-8 でも誤り無く読めてしまう。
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
        // UTF-8 として不正で、EUC-JP・Shift_JIS の第1バイトとしても続きが揃わず、UTF-16 には奇数のバイト。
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

        // UTF-8 の BOM の後ろが Shift_JIS。Shift_JIS では読めるが、BOM と食い違うので読まない。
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
        // WHATWG の書き方は ¥・‾ を ASCII の 0x5C・0x7E に、− を － の位置に書き、読み戻すと別の字になる。
        // ISO-2022-JP は ¥・‾ を JIS X 0201 のローマ字に切り替えて書くので戻る。半角カナは全角カナに書く。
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
        // ① は NEC の特殊文字、髙 は IBM の拡張文字。JIS X 0208 に無く、Windows の拡張を含む表にはある。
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
