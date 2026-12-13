//! 棋譜のバイト列を文字列にする。文字コードを決める材料（候補と試す順、BOM とエスケープの名乗り）はここだけに置く。
//!
//! obs-shogi の `src-tauri/crates/kifu-text`（MIT、Copyright (c) 2026 Rioh1118）を元にした。決め方は同じで、
//! obs-shogi が画面に開く棋譜は、ここでも同じ文字列になる。

use encoding_rs::{Encoding, EUC_JP, ISO_2022_JP, SHIFT_JIS, UTF_16BE, UTF_16LE, UTF_8};

/// 棋譜のバイト列の文字コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextEncoding {
    /// UTF-8。
    Utf8,
    /// EUC-JP。
    EucJp,
    /// Shift_JIS（Windows の拡張を含む。WHATWG の Encoding Standard の `Shift_JIS`）。
    ShiftJis,
    /// ISO-2022-JP。
    Iso2022Jp,
    /// UTF-16 のリトルエンディアン。
    Utf16Le,
    /// UTF-16 のビッグエンディアン。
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

    /// BOM の表す文字コード。`encoding_rs` は UTF-8・UTF-16LE・UTF-16BE の3つしか返さない。
    fn of_bom(encoding: &'static Encoding) -> Option<Self> {
        [Self::Utf8, Self::Utf16Le, Self::Utf16Be]
            .into_iter()
            .find(|candidate| candidate.encoding() == encoding)
    }
}

/// 誤り無く文字列にできたバイト列と、そのときの文字コード。
#[derive(Debug, Clone, PartialEq, Eq)]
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
    let (text, had_errors) = encoding.encoding().decode_without_bom_handling(bytes);
    if had_errors {
        return None;
    }
    let text = match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text.into_owned(),
    };
    Some(DecodedText { text, encoding })
}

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
}
