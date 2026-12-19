//! 形式の判定と文字コードの判定が、入力を素朴になめる形と同じ結果を返すことのテスト。
//!
//! 素朴な形は、tsshogi の正規表現を字ごとにそのまま当てる形と、候補の文字コードごとに入力の全部を置き換えつきで
//! 変換してから誤りを見る形。速くなめる形にしても結果が変わらないことを、乱数の入力で突き合わせる。
//!
//! 種は固定し、毎回同じ入力を流す（`support/config.rs`）。

use encoding_rs::Encoding;
use oxshogi::{
    decode_record_bytes, detect_record_format, DecodedText, Position, RecordFormatType,
    TextEncoding,
};
use proptest::prelude::*;

#[path = "support/config.rs"]
mod config;
use config::config;

/// JS の `\s` に当たる字。
fn is_js_space(c: char) -> bool {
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

/// tsshogi の `detectRecordFormat` を、字ごとにそのまま当てる形。行頭の字には、tsshogi に無い `上`・`下` を足してある
/// （駒落ちの局面図の持駒と手番の行の頭）。
fn detect_by_scan(data: &str) -> RecordFormatType {
    let is_usi = data == "position startpos"
        || data == "startpos"
        || [
            "position sfen ",
            "position startpos ",
            "sfen ",
            "startpos ",
            "moves ",
        ]
        .iter()
        .any(|prefix| data.starts_with(prefix));
    if is_usi {
        return RecordFormatType::Usi;
    }
    if Position::is_valid_sfen(data) {
        return RecordFormatType::Sfen;
    }
    if data.trim_start_matches(is_js_space).starts_with('{')
        && data.trim_end_matches(is_js_space).ends_with('}')
    {
        return RecordFormatType::Jkf;
    }
    if is_usen_by_scan(data) {
        return RecordFormatType::Usen;
    }
    const HEADS: &str = "#開終棋手戦表持秒記消場掲備先後作発出完分受上下";
    let count_line_heads = |head: &dyn Fn(char) -> bool| {
        data.split('\n')
            .filter(|line| {
                line.trim_start_matches([' ', '\u{3000}'])
                    .chars()
                    .next()
                    .is_some_and(head)
            })
            .count()
    };
    let kif = count_line_heads(&|c| c.is_ascii_digit() || HEADS.contains(c));
    let ki2 = count_line_heads(&|c| "▲△▼▽☗☖".contains(c) || HEADS.contains(c));
    let mut csa = 0;
    let mut previous = None;
    for c in data.chars() {
        if "-+$%'VNPT".contains(c) && matches!(previous, None | Some(',' | '\n')) {
            csa += 1;
        }
        previous = Some(c);
    }
    if kif >= csa && kif >= ki2 {
        RecordFormatType::Kif
    } else if ki2 >= csa {
        RecordFormatType::Ki2
    } else {
        RecordFormatType::Csa
    }
}

fn is_usen_by_scan(data: &str) -> bool {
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

/// 判定の分かれ目になる字と、ほかの字。
const PIECES: [&str; 26] = [
    "1", "9", "#", "開", "手", "上", "下", "▲", "△", "☖", "-", "+", "$", "%", "'", "V", "P", "T",
    ",", "\n", " ", "\u{3000}", "a", "歩", "{", "}",
];

/// 文字コードの候補を、BOM と名乗りを見て、置き換えつきで全部を変換してから誤りを見る形。
fn decode_by_scan(bytes: &[u8]) -> Option<DecodedText> {
    let decode = |encoding: TextEncoding, bytes: &[u8]| {
        let (text, had_errors) = Encoding::for_label(encoding.name().as_bytes())
            .unwrap()
            .decode_without_bom_handling(bytes);
        (!had_errors).then(|| DecodedText {
            text: text.strip_prefix('\u{feff}').unwrap_or(&text).to_owned(),
            encoding,
        })
    };
    if let Some((bom_encoding, bom_length)) = Encoding::for_bom(bytes) {
        let encoding = [
            TextEncoding::Utf8,
            TextEncoding::Utf16Le,
            TextEncoding::Utf16Be,
        ]
        .into_iter()
        .find(|candidate| candidate.name() == bom_encoding.name())?;
        return decode(encoding, &bytes[bom_length..]);
    }
    let declared = bytes
        .windows(3)
        .any(|window| window == b"\x1b$B")
        .then_some(TextEncoding::Iso2022Jp);
    declared
        .into_iter()
        .chain(TextEncoding::CANDIDATES)
        .find_map(|encoding| decode(encoding, bytes))
}

/// どの文字コードで読むかが分かれる、バイト列のかけら。
fn byte_pieces() -> Vec<Vec<u8>> {
    let mut pieces: Vec<Vec<u8>> = vec![
        b"\xEF\xBB\xBF".to_vec(),
        b"\xFF\xFE".to_vec(),
        b"\xFE\xFF".to_vec(),
        b"\x1b$B".to_vec(),
        b"\x1b(B".to_vec(),
        b"a".to_vec(),
        b"\n".to_vec(),
        vec![0x00],
        vec![0x80],
        vec![0xA4],
        vec![0xFF],
    ];
    for text in ["▲７六歩", "ｵ", "七七", "\u{feff}"] {
        for encoding in ["UTF-8", "Shift_JIS", "EUC-JP", "UTF-16LE"] {
            let encoding = Encoding::for_label(encoding.as_bytes()).unwrap();
            let encoded = if encoding == encoding_rs::UTF_16LE {
                text.encode_utf16().flat_map(u16::to_le_bytes).collect()
            } else {
                encoding.encode(text).0.into_owned()
            };
            pieces.push(encoded);
        }
    }
    pieces
}

proptest! {
    #![proptest_config(config(1024))]

    #[test]
    fn a_format_is_detected_as_a_scan_of_each_character_detects_it(
        picks in proptest::collection::vec(0..PIECES.len(), 0..48),
    ) {
        let data: String = picks.into_iter().map(|at| PIECES[at]).collect();
        prop_assert_eq!(detect_record_format(&data), detect_by_scan(&data), "{:?}", data);
    }

    #[test]
    fn bytes_are_decoded_as_decoding_every_candidate_in_full_decodes_them(
        picks in proptest::collection::vec(0..byte_pieces().len(), 0..24),
    ) {
        let pieces = byte_pieces();
        let bytes: Vec<u8> = picks.into_iter().flat_map(|at| pieces[at].clone()).collect();
        prop_assert_eq!(decode_record_bytes(&bytes), decode_by_scan(&bytes), "{:?}", bytes);
    }
}
