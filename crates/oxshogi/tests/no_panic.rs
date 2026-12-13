//! 壊れた入力で panic しないこと（要件 17）の速い段。題材を乱数で崩した文字列を、文字列を受ける入口の全部に流す。
//! 遅い段は `fuzz/` の cargo-fuzz で、同じ入口に同じ流し方（`support/entries.rs`）で流す。
//!
//! 種は固定し、毎回同じ入力を流す（`support/config.rs`）。fuzz で見つかった入力は、名前のある例のテストとしてこのファイルに足す。

// 題材をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use oxshogi::legacy::Format;
use proptest::prelude::*;
use serde_json::Value;

#[path = "support/config.rs"]
mod config;
#[path = "support/entries.rs"]
mod entries;
#[path = "support/subject_text.rs"]
mod subject_text;
use config::config;

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// 題材のファイルを、拡張子の形式ごとに、正解と同じ規則で文字列にして読む。`.json` は JKF。
fn subject_files() -> Vec<(Format, String)> {
    let mut subjects = Vec::new();
    for dir in ["kif", "ki2", "csa"] {
        let mut paths: Vec<PathBuf> = fs::read_dir(data_dir().join("tests").join(dir))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        paths.sort();
        for path in paths {
            let format = match path.extension().and_then(|e| e.to_str()) {
                Some("kif" | "kifu") => Format::Kif,
                Some("ki2" | "ki2u") => Format::Ki2,
                Some("csa") => Format::Csa,
                Some("json") => Format::Jkf,
                _ => continue,
            };
            let (text, _) = subject_text::decode_subject(&fs::read(&path).unwrap());
            subjects.push((format, text));
        }
    }
    subjects
}

/// 入口ごとの題材。
struct Subjects {
    kif: Vec<String>,
    ki2: Vec<String>,
    csa: Vec<String>,
    /// 題材の `.json` と、tsshogi が題材から書いた JKF。
    jkf: Vec<String>,
    sfen: Vec<String>,
    /// 1行目が局面の SFEN、2行目が USI の指し手。
    usi_move: Vec<String>,
    /// 1行目が局面の SFEN、2行目が CSA の指し手。
    csa_move: Vec<String>,
    /// 1行目が局面の SFEN、2行目が直前の手の USI（無ければ空）、3行目から後ろが指し手の並びの文字列。
    text_moves: Vec<String>,
    /// 棋譜の USI の文字列（tsshogi の `Record.newByUSI` の正解の入力）。
    usi: Vec<String>,
    /// 1行目が局面の SFEN、2行目から後ろが読み筋（USI の指し手を空白で区切ったものか、日本語の読み筋）。
    pv: Vec<String>,
}

static SUBJECTS: LazyLock<Subjects> = LazyLock::new(|| {
    let mut subjects = Subjects {
        kif: Vec::new(),
        ki2: Vec::new(),
        csa: Vec::new(),
        jkf: Vec::new(),
        sfen: Vec::new(),
        usi_move: Vec::new(),
        csa_move: Vec::new(),
        text_moves: Vec::new(),
        usi: Vec::new(),
        pv: Vec::new(),
    };
    for (format, text) in subject_files() {
        match format {
            Format::Kif => subjects.kif.push(text),
            Format::Ki2 => subjects.ki2.push(text),
            Format::Csa => subjects.csa.push(text),
            Format::Jkf => subjects.jkf.push(text),
        }
    }
    let mut golden: Vec<PathBuf> = ["kif", "ki2", "csa"]
        .iter()
        .flat_map(|dir| fs::read_dir(data_dir().join("tsshogi").join(dir)).unwrap())
        .map(|entry| entry.unwrap().path())
        .collect();
    golden.sort();
    for path in golden {
        if let Some(jkf) = read_json(&path).get("jkf") {
            subjects.jkf.push(jkf.to_string());
        }
    }

    let position = read_json(&data_dir().join("tsshogi-calls/position.json"));
    for call in position["calls"]["Position.sfen"].as_array().unwrap() {
        subjects
            .sfen
            .push(call["this"].as_str().unwrap().to_owned());
    }
    for call in position["calls"]["Position.createMoveByUSI"]
        .as_array()
        .unwrap()
    {
        let sfen = call["this"].as_str().unwrap();
        let usi = call["args"][0].as_str().unwrap();
        subjects.usi_move.push(format!("{sfen}\n{usi}"));
    }
    let csa = read_json(&data_dir().join("tsshogi-calls/csa.json"));
    for call in csa["calls"]["parseCSAMove"].as_array().unwrap() {
        let sfen = call["args"][0].as_str().unwrap();
        let csa_move = call["args"][1].as_str().unwrap();
        subjects.csa_move.push(format!("{sfen}\n{csa_move}"));
    }
    let text = read_json(&data_dir().join("tsshogi-calls/text.json"));
    for call in text["calls"]["parseMoves"].as_array().unwrap() {
        let sfen = call["args"][0].as_str().unwrap();
        let moves = call["args"][1].as_str().unwrap();
        let last = last_move_usi(&call["args"][2]);
        subjects.text_moves.push(format!("{sfen}\n{last}\n{moves}"));
    }
    for call in text["calls"]["parsePV"].as_array().unwrap() {
        let sfen = call["args"][0].as_str().unwrap();
        let pv = call["args"][1].as_str().unwrap();
        subjects.pv.push(format!("{sfen}\n{pv}"));
    }
    for call in text["calls"]["formatPV"].as_array().unwrap() {
        let sfen = call["args"][0].as_str().unwrap();
        let usi: Vec<String> = call["args"][1]
            .as_array()
            .unwrap()
            .iter()
            .map(move_usi)
            .collect();
        subjects.pv.push(format!("{sfen}\n{}", usi.join(" ")));
    }
    let record = read_json(&data_dir().join("tsshogi-calls/record.json"));
    for call in record["calls"]["static Record.newByUSI"]
        .as_array()
        .unwrap()
    {
        subjects
            .usi
            .push(call["args"][0].as_str().unwrap().to_owned());
    }
    subjects
});

/// 正解の直前の手（`{"from": [筋, 段] か駒の種類, "to": [筋, 段]}`）の USI。打つ手の駒は `P` にする（読み手は移動先しか
/// 使わない）。直前の手が無ければ空。
fn last_move_usi(last: &Value) -> String {
    let square = |value: &Value| {
        let file = value[0].as_u64().unwrap();
        let rank = value[1].as_u64().unwrap();
        format!(
            "{file}{}",
            char::from(b'a' + u8::try_from(rank).unwrap() - 1)
        )
    };
    match &last["from"] {
        Value::Null => String::new(),
        Value::Array(_) => format!("{}{}", square(&last["from"]), square(&last["to"])),
        _ => format!("P*{}", square(&last["to"])),
    }
}

/// 正解の指し手（`{"from", "to", "promote", "pieceType", …}`）の USI。
fn move_usi(played: &Value) -> String {
    let square = |value: &Value| {
        let file = value[0].as_u64().unwrap();
        let rank = value[1].as_u64().unwrap();
        format!(
            "{file}{}",
            char::from(b'a' + u8::try_from(rank).unwrap() - 1)
        )
    };
    let to = square(&played["to"]);
    match &played["from"] {
        Value::Array(_) => {
            let promote = if played["promote"].as_bool().unwrap() {
                "+"
            } else {
                ""
            };
            format!("{}{to}{promote}", square(&played["from"]))
        }
        kind => {
            let letter = match kind.as_str().unwrap() {
                "lance" => "L",
                "knight" => "N",
                "silver" => "S",
                "gold" => "G",
                "bishop" => "B",
                "rook" => "R",
                "king" => "K",
                _ => "P",
            };
            format!("{letter}*{to}")
        }
    }
}

/// 崩すときに差し込む語。形式の記号、数の端の値、深い入れ子の始まり。
const TOKENS: &[&str] = &[
    "同",
    "成",
    "不成",
    "打",
    "右",
    "左",
    "直",
    "上",
    "引",
    "寄",
    "+",
    "-",
    "%TORYO",
    "変化：",
    "手数",
    "99999999999999999999",
    "-1",
    "0",
    "4294967296",
    "2147483648",
    "１",
    "９",
    "十",
    "\n",
    "\r\n",
    " ",
    "　",
    "*",
    "#",
    "まで",
    "手で",
    "先手",
    "後手",
    "下手",
    "上手",
    "手合割：",
    "平手",
    "香落ち",
    "その他",
    "P1",
    "PI",
    "P+",
    "P-",
    "00",
    "99",
    "FU",
    "OU",
    "TO",
    "'",
    "$",
    "T",
    "N+",
    "N-",
    "/",
    "(",
    ")",
    "（",
    "）",
    "▲",
    "△",
    "☗",
    "☖",
    "歩",
    "玉",
    "と",
    "龍",
    "竜",
    "馬",
    "\u{0}",
    "\u{FEFF}",
    "{",
    "}",
    "[",
    "]",
    "\"",
    ":",
    ",",
    "null",
    "true",
    "1e309",
    "-0",
    "\"forks\":[[",
    "\"moves\":[{}",
    "\"special\":\"\"",
    "\"comments\":[\"\"]",
    "+P",
    "b",
    "w",
    "9/9/9/9/9/9/9/9/9",
    "P*",
    "5e",
    "1a",
    "9i",
    "10",
];

/// 文字列を崩す1つの操作。位置は文字の数で割った余りにする。
#[derive(Debug, Clone)]
enum Edit {
    Remove { at: usize, len: usize },
    Insert { at: usize, token: &'static str },
    Replace { at: usize, with: char },
    Truncate { at: usize },
    DuplicateLine { at: usize },
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        (any::<usize>(), 1..40usize).prop_map(|(at, len)| Edit::Remove { at, len }),
        (any::<usize>(), proptest::sample::select(TOKENS))
            .prop_map(|(at, token)| Edit::Insert { at, token }),
        (any::<usize>(), any::<char>()).prop_map(|(at, with)| Edit::Replace { at, with }),
        any::<usize>().prop_map(|at| Edit::Truncate { at }),
        any::<usize>().prop_map(|at| Edit::DuplicateLine { at }),
    ]
}

fn apply(text: &str, edits: &[Edit]) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for edit in edits {
        let len = chars.len();
        match *edit {
            Edit::Remove { at, len: removed } if len > 0 => {
                let start = at % len;
                chars.drain(start..(start + removed).min(len));
            }
            Edit::Insert { at, token } => {
                let at = at % (len + 1);
                chars.splice(at..at, token.chars());
            }
            Edit::Replace { at, with } if len > 0 => chars[at % len] = with,
            Edit::Truncate { at } if len > 0 => chars.truncate(at % len),
            Edit::DuplicateLine { at } if len > 0 => {
                let joined: String = chars.iter().collect();
                let mut lines: Vec<&str> = joined.split('\n').collect();
                let at = at % lines.len();
                lines.insert(at, lines[at]);
                chars = lines.join("\n").chars().collect();
            }
            _ => {}
        }
    }
    chars.into_iter().collect()
}

/// 崩した文字列を Shift_JIS のバイト列にして、取り込んだ読み手のバイト列の入口に流す。半分で切ったものも流し、
/// 2バイトの字の途中で終わる列も作る。
fn shift_jis_bytes(format: Format, text: &str) {
    let bytes = encoding_rs::SHIFT_JIS.encode(text).0;
    entries::legacy_bytes(format, &bytes);
    entries::legacy_bytes(format, bytes.get(..bytes.len() / 2).unwrap_or_default());
}

/// 形式を判定して読む入口の題材。KIF・KI2・CSA・JKF の題材の全部。
static RECORDS: LazyLock<Vec<String>> = LazyLock::new(|| {
    [&SUBJECTS.kif, &SUBJECTS.ki2, &SUBJECTS.csa, &SUBJECTS.jkf]
        .into_iter()
        .flatten()
        .cloned()
        .collect()
});

/// 崩した文字列を、判定する文字コードの全部と BOM の有り無しでバイト列にし、半分で切ったものも足す。
/// `encoding_rs` は UTF-16 へ書けない（UTF-8 で書く）ので、UTF-16 は手で並べる。
fn encoded_in_every_candidate(text: &str) -> Vec<Vec<u8>> {
    let utf16 = |to_bytes: fn(u16) -> [u8; 2]| -> Vec<u8> {
        text.encode_utf16().flat_map(to_bytes).collect()
    };
    let mut all = vec![
        text.as_bytes().to_vec(),
        [b"\xEF\xBB\xBF".as_slice(), text.as_bytes()].concat(),
        encoding_rs::EUC_JP.encode(text).0.into_owned(),
        encoding_rs::SHIFT_JIS.encode(text).0.into_owned(),
        encoding_rs::ISO_2022_JP.encode(text).0.into_owned(),
        [vec![0xFF, 0xFE], utf16(u16::to_le_bytes)].concat(),
        [vec![0xFE, 0xFF], utf16(u16::to_be_bytes)].concat(),
        utf16(u16::to_le_bytes),
    ];
    let halves: Vec<Vec<u8>> = all
        .iter()
        .map(|bytes| bytes[..bytes.len() / 2].to_vec())
        .collect();
    all.extend(halves);
    all
}

/// 題材の1つを選んで崩した文字列。
fn broken(subjects: &'static [String]) -> impl Strategy<Value = String> {
    (0..subjects.len(), proptest::collection::vec(edit(), 1..5))
        .prop_map(move |(index, edits)| apply(&subjects[index], &edits))
}

/// JSON の値を崩す。選んだ値を、端の値か別の型の値に替えるか、配列の要素と欄を消すか増やす。
fn break_json(value: &mut Value, choices: &mut impl Iterator<Item = u32>) {
    let mut next = |n: u32| choices.next().unwrap_or(0) % n;
    match value {
        Value::Object(map) if !map.is_empty() => {
            let keys: Vec<String> = map.keys().cloned().collect();
            let key = &keys[next(keys.len() as u32) as usize];
            if next(6) == 0 {
                map.remove(key);
            } else if let Some(inner) = map.get_mut(key) {
                break_json(inner, choices);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            let at = next(items.len() as u32) as usize;
            match next(6) {
                0 => {
                    items.remove(at);
                }
                1 => {
                    let copied = items[at].clone();
                    items.insert(at, copied);
                }
                _ => break_json(&mut items[at], choices),
            }
        }
        _ => {
            *value = match next(10) {
                0 => serde_json::json!(-1),
                1 => serde_json::json!(0),
                2 => serde_json::json!(10),
                3 => serde_json::json!(2_147_483_648_i64),
                4 => serde_json::json!(-2_147_483_649_i64),
                5 => serde_json::json!(1e300),
                6 => serde_json::json!("FU"),
                7 => Value::Null,
                8 => serde_json::json!({}),
                _ => serde_json::json!([]),
            };
        }
    }
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn broken_kif_does_not_panic(text in broken(&SUBJECTS.kif)) {
        entries::kif(&text);
        entries::legacy_str(Format::Kif, &text);
        entries::legacy_bytes(Format::Kif, text.as_bytes());
        shift_jis_bytes(Format::Kif, &text);
    }

    #[test]
    fn broken_ki2_does_not_panic(text in broken(&SUBJECTS.ki2)) {
        entries::ki2(&text);
        entries::legacy_str(Format::Ki2, &text);
        entries::legacy_bytes(Format::Ki2, text.as_bytes());
        shift_jis_bytes(Format::Ki2, &text);
    }

    #[test]
    fn broken_csa_does_not_panic(text in broken(&SUBJECTS.csa)) {
        entries::csa(&text);
        entries::legacy_str(Format::Csa, &text);
        entries::legacy_bytes(Format::Csa, text.as_bytes());
        shift_jis_bytes(Format::Csa, &text);
    }

    #[test]
    fn broken_jkf_text_does_not_panic(text in broken(&SUBJECTS.jkf)) {
        entries::jkf(&text);
        entries::legacy_str(Format::Jkf, &text);
    }

    // 文字を崩すと JSON として読めない入力がほとんどなので、JSON として読める形のまま値を崩す。
    #[test]
    fn broken_jkf_values_do_not_panic(
        index in 0..SUBJECTS.jkf.len(),
        choices in proptest::collection::vec(any::<u32>(), 1..60),
        rounds in 1..4usize,
    ) {
        let mut value: Value = serde_json::from_str(&SUBJECTS.jkf[index]).unwrap();
        let mut choices = choices.into_iter();
        for _ in 0..rounds {
            break_json(&mut value, &mut choices);
        }
        let text = value.to_string();
        entries::jkf(&text);
        entries::legacy_str(Format::Jkf, &text);
    }

    #[test]
    fn broken_sfen_does_not_panic(text in broken(&SUBJECTS.sfen)) {
        entries::sfen(&text);
    }

    #[test]
    fn broken_usi_move_does_not_panic(text in broken(&SUBJECTS.usi_move)) {
        entries::usi_move(&text);
    }

    #[test]
    fn broken_csa_move_does_not_panic(text in broken(&SUBJECTS.csa_move)) {
        entries::csa_move(&text);
    }

    #[test]
    fn broken_text_moves_do_not_panic(text in broken(&SUBJECTS.text_moves)) {
        entries::text_moves(&text);
    }

    #[test]
    fn broken_pv_does_not_panic(text in broken(&SUBJECTS.pv)) {
        entries::pv(&text);
    }

    #[test]
    fn broken_usi_does_not_panic(text in broken(&SUBJECTS.usi)) {
        entries::usi(&text);
        entries::pv(&text);
        entries::record(&text);
    }

    #[test]
    fn broken_records_detected_and_read_do_not_panic(text in broken(&RECORDS)) {
        entries::record(&text);
        entries::encoded_text(&text);
        for bytes in encoded_in_every_candidate(&text) {
            entries::record_bytes(&bytes);
        }
    }

    // 文字列にならないバイト列も、文字コードの判定に流す。
    #[test]
    fn any_bytes_do_not_panic(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
        entries::record_bytes(&bytes);
    }

    // 題材を崩した形に限らない、任意の文字列。
    #[test]
    fn any_string_does_not_panic(text in "\\PC{0,200}|[\\x00-\\x7f]{0,200}") {
        entries::jkf(&text);
        entries::kif(&text);
        entries::ki2(&text);
        entries::csa(&text);
        entries::csa_move(&text);
        entries::sfen(&text);
        entries::usi_move(&text);
        entries::text_moves(&text);
        entries::usi(&text);
        entries::record(&text);
        entries::encoded_text(&text);
        for format in [Format::Kif, Format::Ki2, Format::Csa, Format::Jkf] {
            entries::legacy_str(format, &text);
        }
    }
}
