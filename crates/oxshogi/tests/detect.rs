//! バイト列から文字コードと形式を判定して読む関数（`import_record_bytes`）を、題材のファイルで見る。
//! 形式の判定そのものは、関数ごとの差分テスト（`tests/tsshogi_calls/detect.rs`）が tsshogi と比べる。

// 題材をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

#[path = "support/subject_text.rs"]
mod subject_text;

use std::fs;
use std::path::{Path, PathBuf};

use oxshogi::{
    decode_record_bytes, encode_record_text, export_csa, export_jkf_string, export_ki2, export_kif,
    import_csa, import_jkf_string, import_ki2, import_kif, import_record_bytes, import_usi,
    CsaExportOptions, ImportedRecord, InvalidRecordBytesError, Ki2ExportOptions, KifExportOptions,
    RecordCursor, RecordFormatType, TextEncoding, UsiFormatOptions,
};
use subject_text::decode_subject;

fn tests_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tests")
}

/// 題材の全部の、`data/tests/` からの相対パス。
fn subjects() -> Vec<String> {
    let mut found = Vec::new();
    for dir in ["kif", "ki2", "csa"] {
        for entry in fs::read_dir(tests_dir().join(dir)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            found.push(format!("{dir}/{name}"));
        }
    }
    found.sort();
    found
}

fn bytes_of(input: &str) -> Vec<u8> {
    fs::read(tests_dir().join(input)).unwrap()
}

fn format_of(input: &str) -> RecordFormatType {
    match input.rsplit('.').next().unwrap() {
        "kif" | "kifu" => RecordFormatType::Kif,
        "ki2" | "ki2u" => RecordFormatType::Ki2,
        "csa" => RecordFormatType::Csa,
        "json" => RecordFormatType::Jkf,
        other => panic!("知らない拡張子: {other}"),
    }
}

/// 形式 `format` の読み手で `text` を読む。
fn import_as(format: RecordFormatType, text: &str) -> Option<ImportedRecord> {
    match format {
        RecordFormatType::Kif => import_kif(text).ok(),
        RecordFormatType::Ki2 => import_ki2(text).ok(),
        RecordFormatType::Csa => import_csa(text).ok(),
        RecordFormatType::Jkf => import_jkf_string(text).ok().map(|record| ImportedRecord {
            record,
            skipped_lines: Vec::new(),
        }),
        RecordFormatType::Usi => import_usi(text).ok(),
        RecordFormatType::Sfen => import_usi(&format!("sfen {text}")).ok(),
        other => panic!("読み手の無い形式: {other:?}"),
    }
}

/// 値は Node 24 の `TextDecoder` が返したもの（`subjects.mjs` の `decode` に同じバイト列を渡した）。
#[test]
fn subject_bytes_decode_as_the_golden_script_decodes_them() {
    // BOM の後ろが UTF-8 として読めないので、BOM も含めて Shift_JIS で読む。`EF BB` は表に無く1字の誤り、`BF` は半角の `ｿ`
    assert_eq!(
        decode_subject(b"\xEF\xBB\xBF\x82\xA0\n\xFF"),
        (
            "\u{FFFD}\u{FF7F}\u{3042}\n\u{FFFD}".to_owned(),
            TextEncoding::ShiftJis
        )
    );
    // UTF-8 なら BOM を1つだけ除く
    assert_eq!(
        decode_subject(b"\xEF\xBB\xBF\xEF\xBB\xBFa"),
        ("\u{FEFF}a".to_owned(), TextEncoding::Utf8)
    );
}

#[test]
fn every_subject_decodes_to_the_text_the_golden_was_written_from() {
    let subjects = subjects();
    assert_eq!(subjects.len(), 51);
    for input in subjects {
        let bytes = bytes_of(&input);
        let decoded = decode_record_bytes(&bytes).unwrap_or_else(|| panic!("{input}"));
        let (text, encoding) = decode_subject(&bytes);
        assert_eq!(decoded.text, text, "{input}");
        assert_eq!(decoded.encoding, encoding, "{input}");
    }
}

#[test]
fn every_subject_is_read_as_its_extension_says_and_as_its_reader_reads_it() {
    for input in subjects() {
        let format = format_of(&input);
        let (text, _) = decode_subject(&bytes_of(&input));
        let expected = import_as(format, &text);
        match import_record_bytes(&bytes_of(&input)) {
            Ok((_, detected)) => {
                assert_eq!(detected.format, format, "{input}");
                let expected = expected.unwrap_or_else(|| panic!("{input}"));
                assert_eq!(
                    export_jkf_string(&detected.imported.record),
                    export_jkf_string(&expected.record),
                    "{input}"
                );
                assert_eq!(
                    detected.imported.skipped_lines, expected.skipped_lines,
                    "{input}"
                );
            }
            Err(InvalidRecordBytesError::Invalid { .. }) => assert!(expected.is_none(), "{input}"),
            Err(error) => panic!("{input}: {error}"),
        }
    }
}

#[test]
fn the_same_record_in_shift_jis_and_utf_8_reads_to_the_same_tree() {
    let pairs: Vec<(String, String)> = subjects()
        .into_iter()
        .filter(|input| input.ends_with(".kif") || input.ends_with(".ki2"))
        .map(|input| (input.clone(), format!("{input}u")))
        .filter(|(_, utf8)| tests_dir().join(utf8).exists())
        .collect();
    assert_eq!(pairs.len(), 9);
    for (shift_jis, utf8) in pairs {
        let (sjis_text, sjis) = import_record_bytes(&bytes_of(&shift_jis)).unwrap();
        let (utf8_text, utf8_read) = import_record_bytes(&bytes_of(&utf8)).unwrap();
        assert_eq!(sjis_text.encoding, TextEncoding::ShiftJis, "{shift_jis}");
        assert_eq!(utf8_text.encoding, TextEncoding::Utf8, "{utf8}");
        assert_eq!(sjis.format, utf8_read.format, "{shift_jis}");
        assert_eq!(
            export_jkf_string(&sjis.imported.record),
            export_jkf_string(&utf8_read.imported.record),
            "{shift_jis}"
        );
        assert_eq!(
            sjis.imported.skipped_lines, utf8_read.imported.skipped_lines,
            "{shift_jis}"
        );
    }
}

#[test]
fn the_first_line_of_a_kif_with_a_bom_is_not_skipped() {
    // 題材の中で BOM を持つのはこれだけ。1行目は `#KIF version=2.0 encoding=UTF-8`。
    let bytes = bytes_of("kif/Shogidokoro.kifu");
    assert!(bytes.starts_with(b"\xEF\xBB\xBF"));
    let (_, detected) = import_record_bytes(&bytes).unwrap();
    assert_eq!(detected.format, RecordFormatType::Kif);
    assert!(
        detected
            .imported
            .skipped_lines
            .iter()
            .all(|line| line.line_number != 1),
        "{:?}",
        detected.imported.skipped_lines
    );
}

#[test]
fn the_first_line_of_a_csa_with_a_bom_is_not_skipped() {
    let csa = "'CSA encoding=UTF-8\nV3.0\nN+先手\nN-後手\nPI\n+\n+7776FU\n-3334FU\n%TORYO\n";
    for bytes in [
        [b"\xEF\xBB\xBF".as_slice(), csa.as_bytes()].concat(),
        [0xFF, 0xFE]
            .into_iter()
            .chain(csa.encode_utf16().flat_map(u16::to_le_bytes))
            .collect(),
    ] {
        let (_, detected) = import_record_bytes(&bytes).unwrap();
        assert_eq!(detected.format, RecordFormatType::Csa);
        assert_eq!(detected.imported.skipped_lines, []);
        assert_eq!(detected.imported.record.iter().count(), 4);
    }
}

#[test]
fn a_csa_declaring_utf_8_in_shift_jis_is_read_as_shift_jis() {
    let csa = "'CSA encoding=UTF-8\nV3.0\nN+先手の名前\nPI\n+\n+7776FU\n";
    let bytes = encoding_rs::SHIFT_JIS.encode(csa).0;
    let (decoded, detected) = import_record_bytes(&bytes).unwrap();
    assert_eq!(decoded.encoding, TextEncoding::ShiftJis);
    assert_eq!(decoded.text, csa);
    assert_eq!(detected.imported.skipped_lines, []);
}

#[test]
fn a_bom_that_disagrees_with_the_body_is_refused_without_a_panic() {
    let body = encoding_rs::SHIFT_JIS
        .encode("手合割：平手\n1 ７六歩(77)\n")
        .0;
    let bytes = [b"\xEF\xBB\xBF".as_slice(), &body].concat();
    assert_eq!(
        import_record_bytes(&bytes).unwrap_err(),
        InvalidRecordBytesError::Undecodable
    );
}

#[test]
fn bytes_no_candidate_decodes_are_refused_without_a_panic() {
    assert_eq!(
        import_record_bytes(&[0x81, 0xFF, 0xFE, 0x81, 0xFF]).unwrap_err(),
        InvalidRecordBytesError::Undecodable
    );
}

/// 題材を形式の書き手で書いた文字列。JKF の題材は `None`。
fn written_in_its_format(input: &str) -> Option<(RecordFormatType, String)> {
    let format = format_of(input);
    // 題材の文字列は、上のテストで差分テストの規則と同じと見た `decode_record_bytes` で作る。
    let text = decode_record_bytes(&bytes_of(input))?.text;
    let record = import_as(format, &text)?.record;
    let written = match format {
        RecordFormatType::Kif => export_kif(&record, &KifExportOptions::default()),
        RecordFormatType::Ki2 => export_ki2(&record, Ki2ExportOptions::default()),
        RecordFormatType::Csa => export_csa(&record, &CsaExportOptions::default()),
        _ => return None,
    };
    Some((format, written))
}

/// 拡張子の形式の文字コード。`.kifu`・`.ki2u` は UTF-8（R-KIF-001）、ほかの KIF・KI2 と CSA は Shift_JIS
/// （R-KIF-001、R-CSA-001 の宣言が無いとき）。
fn encoding_of_extension(input: &str) -> TextEncoding {
    match input.rsplit('.').next() {
        Some("kifu" | "ki2u") => TextEncoding::Utf8,
        _ => TextEncoding::ShiftJis,
    }
}

#[test]
fn every_written_subject_is_read_back_from_the_bytes_of_its_extension_as_the_same_tree() {
    let mut count = 0;
    for input in subjects() {
        let Some((format, written)) = written_in_its_format(&input) else {
            continue;
        };
        let encoding = encoding_of_extension(&input);
        let bytes = encode_record_text(&written, encoding)
            .unwrap_or_else(|error| panic!("{input}: {error}"));
        let (decoded, detected) =
            import_record_bytes(&bytes).unwrap_or_else(|error| panic!("{input}: {error}"));
        assert_eq!(decoded.text, written, "{input}");
        // ASCII だけの文字列は、Shift_JIS で書いても UTF-8 と判定する。
        if !written.is_ascii() {
            assert_eq!(decoded.encoding, encoding, "{input}");
        }
        assert_eq!(detected.format, format, "{input}");
        assert_eq!(
            export_jkf_string(&detected.imported.record),
            export_jkf_string(&import_as(format, &written).unwrap().record),
            "{input}"
        );
        count += 1;
    }
    assert_eq!(count, 30);
}

#[test]
fn every_written_subject_is_read_back_from_the_bytes_of_every_encoding_with_its_bom() {
    for input in subjects() {
        let Some((_, written)) = written_in_its_format(&input) else {
            continue;
        };
        for encoding in TextEncoding::CANDIDATES {
            let mut bytes = encoding.bom().unwrap_or_default().to_vec();
            bytes.extend(
                encode_record_text(&written, encoding)
                    .unwrap_or_else(|error| panic!("{input}: {error}")),
            );
            let decoded =
                decode_record_bytes(&bytes).unwrap_or_else(|| panic!("{input} {encoding:?}"));
            assert_eq!(decoded.text, written, "{input} {encoding:?}");
        }
    }
}

#[test]
fn a_record_with_a_character_shift_jis_cannot_encode_is_refused_with_the_character() {
    let written = export_kif(
        &import_kif("先手：😀\n手合割：平手\n   1 ７六歩(77)\n*👍\n")
            .unwrap()
            .record,
        &KifExportOptions::default(),
    );
    let error = encode_record_text(&written, TextEncoding::ShiftJis).unwrap_err();
    let characters: Vec<char> = error.characters.iter().map(|c| c.character).collect();
    assert_eq!(characters, ['😀', '👍']);
    assert!(encode_record_text(&written, TextEncoding::Utf8).is_ok());
}

/// 全部の手と特殊な指し手の語を、末端まで書く指定。
const EVERY_MOVE: UsiFormatOptions = UsiFormatOptions {
    startpos: true,
    resign: true,
    rep_draw: true,
    draw: true,
    timeout: true,
    interrupt: true,
    win: true,
    all_moves: true,
};

#[test]
fn every_subject_written_as_usi_and_sfen_is_read_back_from_the_bytes_of_every_encoding_with_its_bom(
) {
    let mut count = 0;
    for input in subjects() {
        let text = decode_record_bytes(&bytes_of(&input)).unwrap().text;
        let Some(imported) = import_as(format_of(&input), &text) else {
            continue;
        };
        let record = imported.record;
        let usi = RecordCursor::new(&record)
            .usi_with_options(&record, &EVERY_MOVE)
            .unwrap();
        let sfen = record.initial_position().sfen();
        for (written, format) in [
            (&usi, RecordFormatType::Usi),
            (&sfen, RecordFormatType::Sfen),
        ] {
            for encoding in TextEncoding::CANDIDATES {
                // BOM の無い UTF-16 は、ASCII の字が NUL と組になり、UTF-8 として誤り無く読めてしまう。
                let mut bytes = encoding.bom().unwrap_or_default().to_vec();
                bytes.extend(encode_record_text(written, encoding).unwrap());
                let (_, detected) = import_record_bytes(&bytes)
                    .unwrap_or_else(|error| panic!("{input} {encoding:?}: {error}"));
                assert_eq!(detected.format, format, "{input}");
                assert!(detected.imported.skipped_lines.is_empty(), "{input}");
                assert_eq!(
                    export_jkf_string(&detected.imported.record),
                    export_jkf_string(&import_as(format, written).unwrap().record),
                    "{input} {format:?}"
                );
            }
        }
        // 書いた USI を読んだ棋譜は、同じ USI を書く。
        let read = import_usi(&usi).unwrap().record;
        assert_eq!(
            RecordCursor::new(&read).usi_with_options(&read, &EVERY_MOVE),
            Some(usi),
            "{input}"
        );
        count += 1;
    }
    assert_eq!(count, 51);
}
