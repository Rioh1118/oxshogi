//! 往復のテスト: 棋譜の木を KIF・KI2・CSA・USEN に書いて同じ形式の読み手で読み戻すと、同じ木になる（要件 4）。
//! 局面図（BOD）は、書いたノードの局面が、KIF の読み手で読み戻した開始局面になる。
//!
//! 形式に書く所の無いもの（KI2 の消費時間、CSA の分岐など）は、`docs/spec/` の規定どおりに落ちる。テストは、書く前の木から
//! 落ちるものを落とした木（`carried_by_*`）を作り、読み戻した木と比べる。落とし方の1つずつに仕様の ID を書く。

// 題材と期待値をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

// 期待値の木を組む関数（`record_arg`）と、木を比べる形にする関数（`record_json`）を、呼び出しの回帰のテストと共有する。
#[allow(dead_code)]
#[path = "calls/codec.rs"]
mod codec;

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use oxshogi::__private::{
    any_special_move, csa_special_move_name, kakinoki_to_metadata_key, special_move,
};
use oxshogi::{
    black_player_name, detect_record_format, export_bod, export_csa, export_ki2, export_kif,
    import_csa, import_ki2, import_kif, import_record, import_usen, white_player_name, Color,
    CsaExportOptions, DoMoveOption, ImportedRecord, InitialPositionSfen, Ki2ExportOptions,
    KifExportOptions, MoveOrSpecialMove, Node, NodeId, Position, Record, RecordCursor,
    RecordFormatType, RecordMetadata, RecordMetadataKey, ReturnCode, SpecialMove, SpecialMoveType,
};
use serde_json::json;

const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

fn data_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data")
}

/// 題材の全部。木の期待値（`data/expected/subjects/`）がある `data/tests/` の棋譜の、`data/tests/` からの相対パス。
fn subjects() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![data_dir().join("expected/subjects")];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let expected: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            found.insert(expected["input"].as_str().unwrap().to_owned());
        }
    }
    found
}

/// 題材の木と、呼び出しの期待値で書き手に渡した、作った棋譜の木（`data/expected/calls/kakinoki.json`）。
/// 作った棋譜は、題材に無い形（全部の終局の語、秒より細かい消費時間、見出しの全部のキー）を持つ。
fn trees() -> Vec<(String, Record)> {
    let mut trees: Vec<(String, Record)> = subjects()
        .into_iter()
        .map(|input| {
            let record = subject_tree(&input);
            (input, record)
        })
        .collect();
    let expected: serde_json::Value =
        serde_json::from_slice(&fs::read(data_dir().join("expected/calls/kakinoki.json")).unwrap())
            .unwrap();
    for (index, call) in expected["calls"]["exportKIF"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let args = call["args"].as_array().unwrap();
        if args.len() == 1 && args[0].get("tree").is_some() {
            trees.push((
                format!("exportKIF の期待値の {index} 件目"),
                codec::record_arg(&args[0]).0,
            ));
        }
    }
    trees
}

/// 見出しの値のどれかに改行がある。見出しは1行で、値の中の改行を書く方法が無い（KIF・KI2 は R-KIF-004、CSA は R-CSA-004）。
fn has_newline_in_metadata_value(record: &Record) -> bool {
    let metadata = record.metadata();
    metadata
        .standard_metadata_keys()
        .filter_map(|key| metadata.standard_metadata(key))
        .chain(
            metadata
                .custom_metadata_keys()
                .filter_map(|key| metadata.custom_metadata(key)),
        )
        .any(|value| value.contains('\n'))
}

/// KIF・KI2 に書けない値を持つ木。往復のテストから外し、下の1件ずつのテストで、読み戻すとどうなるかを固定する。
/// - 見出しの値の改行（[`has_newline_in_metadata_value`]）
/// - 自由な見出しのキーが、空か、`：` を含むか、標準の見出しの語と同じ: 見出しは `<キーワード>：<値>` の1行で、
///   キーは最初の `：` までの語（R-KIF-004）
/// - しおりの改行: しおりは `&` で始まる1行（R-KIF-011）
/// - 持ち駒の 19 枚以上: 局面図の持ち駒の枚数の漢数字は、18 までしか書かない（R-KIF-014 は一次資料が無い）。
///   1 種の駒が 19 枚以上ある局面は将棋の駒の数を越え、題材に無い
/// - 名前が空か空白を含む特殊な指し手: KIF の指し手の行は空白で区切る（R-KIF-005・R-KIF-007 の語は空でなく空白を含まない）
fn cannot_be_written_in_kakinoki(record: &Record) -> bool {
    let metadata = record.metadata();
    let unwritable_key = metadata
        .custom_metadata_keys()
        .any(|key| key.is_empty() || key.contains('：') || kakinoki_to_metadata_key(key).is_some());
    let newline_in_bookmark = record.iter().any(|node| node.bookmark().contains('\n'));
    let position = record.initial_position();
    let over_18_in_hand = [Color::Black, Color::White]
        .into_iter()
        .any(|color| position.hand(color).iter().any(|(_, count)| count > 18));
    let unwritable_name = record.iter().any(|node| {
        matches!(node.recorded_move(), MoveOrSpecialMove::Special(SpecialMove::Any(any))
            if any.name().is_empty() || any.name().contains(char::is_whitespace))
    });
    has_newline_in_metadata_value(record)
        || unwritable_key
        || newline_in_bookmark
        || over_18_in_hand
        || unwritable_name
}

/// 題材 `input` の木。木の期待値（`data/expected/subjects/`）から組む。
fn subject_tree(input: &str) -> Record {
    codec::record_arg(&json!({ "record": input })).0
}

/// 書く前の木の1つのノードから、読み戻した木に残る値。
struct Carried {
    recorded_move: MoveOrSpecialMove,
    comment: String,
    bookmark: String,
    elapsed_ms: f64,
}

/// `record` の全部の分岐を、ノードごとに `carry` の値で組み直す。見出しは `metadata`。
fn rebuild(
    record: &Record,
    metadata: RecordMetadata,
    carry: impl Fn(&Node<'_>) -> Carried,
) -> Record {
    let mut rebuilt = Record::new(record.initial_position().clone());
    rebuilt.set_metadata(metadata);
    let mut ids: HashMap<NodeId, NodeId> = HashMap::new();
    for node in record.iter() {
        let carried = carry(&node);
        let id = match node.prev() {
            None => rebuilt.first().id(),
            Some(prev) => rebuilt
                .append_after(ids[&prev.id()], carried.recorded_move, FORCED)
                .unwrap(),
        };
        let mut written = rebuilt.node_mut(id).unwrap();
        written.set_comment(carried.comment);
        written.set_bookmark(carried.bookmark);
        written.set_elapsed_ms(carried.elapsed_ms);
        ids.insert(node.id(), id);
    }
    rebuilt
}

/// KIF・KI2 のコメント。書き手は行ごとに `*` の行にし、読み手は行ごとに改行を足すので、改行で終わらないコメントは
/// 改行で終わる（R-KIF-010）。
fn kakinoki_comment(comment: &str) -> String {
    if comment.is_empty() || comment.ends_with('\n') {
        comment.to_owned()
    } else {
        format!("{comment}\n")
    }
}

/// KIF・KI2 の終局の語（R-KIF-007）で書いて読み戻した特殊な指し手。最大手数と引き分けは語が無く `持将棋` と書くので
/// 持将棋に、トライは語が無く `トライ` と書くので名前だけの特殊な指し手になる。
fn kakinoki_move(recorded_move: &MoveOrSpecialMove) -> MoveOrSpecialMove {
    let MoveOrSpecialMove::Special(SpecialMove::Predefined(predefined)) = recorded_move else {
        return recorded_move.clone();
    };
    let special: SpecialMove = match predefined.kind() {
        SpecialMoveType::MaxMoves | SpecialMoveType::Draw => {
            special_move(SpecialMoveType::Impass).into()
        }
        SpecialMoveType::Try => any_special_move("トライ").into(),
        _ => return recorded_move.clone(),
    };
    special.into()
}

/// KIF に書いて読み戻す木。消費時間は秒まで（R-KIF-008 の `分:秒`）で、開始局面のノードには書く所が無い。
/// 利用者のデータは書く所が無い。
fn carried_by_kif(record: &Record) -> Record {
    rebuild(record, record.metadata().clone(), |node| Carried {
        recorded_move: kakinoki_move(node.recorded_move()),
        comment: kakinoki_comment(node.comment()),
        bookmark: node.bookmark().to_owned(),
        elapsed_ms: if node.ply() == 0 {
            0.0
        } else {
            (node.elapsed_ms() / 1e3).floor() * 1e3
        },
    })
}

/// KI2 に書いて読み戻す木。KI2 は消費時間を書かない（31-ki2.md の冒頭、JKF の比較表）。ほかは KIF と同じ。
fn carried_by_ki2(record: &Record) -> Record {
    rebuild(record, record.metadata().clone(), |node| Carried {
        recorded_move: kakinoki_move(node.recorded_move()),
        comment: kakinoki_comment(node.comment()),
        bookmark: node.bookmark().to_owned(),
        elapsed_ms: 0.0,
    })
}

/// CSA の見出し（R-CSA-004）で書いて読み戻す見出し。`N+`・`N-` と `$` のキーのある標準の見出しだけが、書き手の書く順に残る。
/// 自由な見出しは書く所が無い。下手・上手と省略名は対局者名に、表題などは棋戦に、対局日は開始日時になる。
fn carried_by_csa_metadata(metadata: &RecordMetadata) -> RecordMetadata {
    use RecordMetadataKey as Key;
    let standard = |key| metadata.standard_metadata(key);
    let is_v3_time = |value: &&str| {
        value.split('+').count() == 3
            && value.split('+').all(|part| {
                !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            })
    };
    // 持ち時間は V2.2（`$TIME_LIMIT`）か V3.0（`$TIME`）の形なら残る。先手・後手の持ち時間（`$TIME+`・`$TIME-`）は V3.0 にしか無い。
    let is_time = |value: &&str| {
        let v3 = value.split('+').count() == 3
            && value.split('+').all(|part| {
                !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            });
        let v2 = value
            .split_once(':')
            .and_then(|(hours, rest)| Some((hours, rest.split_once('+')?)))
            .is_some_and(|(hours, (minutes, seconds))| {
                [hours, minutes, seconds]
                    .iter()
                    .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
                    && minutes.len() == 2
            });
        v2 || v3
    };
    let carried = [
        (Key::BlackName, black_player_name(metadata)),
        (Key::WhiteName, white_player_name(metadata)),
        (
            Key::Tournament,
            standard(Key::Tournament)
                .or_else(|| standard(Key::Title))
                .or_else(|| standard(Key::OpusName))
                .or_else(|| standard(Key::PublishedBy)),
        ),
        (Key::Place, standard(Key::Place)),
        (
            Key::StartDatetime,
            standard(Key::StartDatetime).or_else(|| standard(Key::Date)),
        ),
        (Key::EndDatetime, standard(Key::EndDatetime)),
        (Key::Strategy, standard(Key::Strategy)),
        (Key::TimeLimit, standard(Key::TimeLimit).filter(is_time)),
        (
            Key::BlackTimeLimit,
            standard(Key::BlackTimeLimit).filter(is_v3_time),
        ),
        (
            Key::WhiteTimeLimit,
            standard(Key::WhiteTimeLimit).filter(is_v3_time),
        ),
        (Key::MaxMoves, standard(Key::MaxMoves)),
        (Key::Jishogi, standard(Key::Jishogi)),
        (Key::Note, standard(Key::Note)),
    ];
    let mut kept = RecordMetadata::new();
    for (key, value) in carried {
        if let Some(value) = value {
            kept.set_standard_metadata(key, value);
        }
    }
    kept
}

/// CSA のコメント（R-CSA-008）。行ごとに `'*` の行にし、読み手は中身のある `'*` の行だけを、改行を足して読む。
fn csa_comment(comment: &str) -> String {
    comment
        .strip_suffix('\n')
        .unwrap_or(comment)
        .split('\n')
        .filter(|line| !line.is_empty())
        .map(|line| format!("{line}\n"))
        .collect()
}

/// CSA に書いて読み戻す木。CSA は分岐を書かず、本譜（最初の分岐）だけが残る（R-CSA-007 は1手1行で、分岐の書き方が無い）。
/// 消費時間は秒まで（`T<秒>`）、しおりと利用者のデータは書く所が無い。CSA の語の無い特殊な指し手（R-CSA-007 の
/// `%` の語に無いもの）は書かれず、そのコメントは前のノードのコメントに続く。
fn carried_by_csa(record: &Record) -> Record {
    let mut rebuilt = Record::new(record.initial_position().clone());
    rebuilt.set_metadata(carried_by_csa_metadata(record.metadata()));
    let mut last = rebuilt.first().id();
    let mut node = Some(record.first());
    while let Some(current) = node {
        let has_word = match current.recorded_move() {
            MoveOrSpecialMove::Move(_) => true,
            MoveOrSpecialMove::Special(special) => {
                csa_special_move_name(special, current.next_color()).is_some()
            }
        };
        if current.ply() != 0 && has_word {
            last = rebuilt
                .append_after(last, current.recorded_move().clone(), FORCED)
                .unwrap();
            let mut written = rebuilt.node_mut(last).unwrap();
            written.set_elapsed_ms((current.elapsed_ms() / 1e3).floor() * 1e3);
        }
        let comment = csa_comment(current.comment());
        if !comment.is_empty() {
            let joined = format!("{}{comment}", rebuilt.node(last).unwrap().comment());
            rebuilt.node_mut(last).unwrap().set_comment(joined);
        }
        node = current.next();
    }
    rebuilt
}

/// 読み飛ばしてよい行。CSA の空のコメントの行（`'*`）は、書き手が空の行として書き、読み手がコメントにせず読み飛ばした行として
/// 返す（R-CSA-008）。
fn is_empty_csa_comment(line: &str) -> bool {
    line == "'*"
}

/// 読み戻した木が `expected` と違えば、最初に違う所を返す。
fn read_back_problem(
    input: &str,
    format: &str,
    imported: ImportedRecord,
    expected: &Record,
) -> Option<String> {
    let unexpected: Vec<_> = imported
        .skipped_lines
        .iter()
        .filter(|skipped| !(format == "CSA" && is_empty_csa_comment(&skipped.text)))
        .collect();
    if !unexpected.is_empty() {
        return Some(format!("{input}: 読み飛ばした行 {unexpected:?}"));
    }
    let actual = codec::record_json(&imported.record);
    let expected = codec::record_json(expected);
    first_difference("", &actual, &expected).map(|(path, actual, expected)| {
        format!("{input}: {path} が 読み戻すと {actual}、期待は {expected}")
    })
}

fn first_difference(
    path: &str,
    actual: &serde_json::Value,
    expected: &serde_json::Value,
) -> Option<(String, String, String)> {
    use serde_json::Value;
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            let keys: BTreeSet<&String> = a.keys().chain(e.keys()).collect();
            keys.into_iter().find_map(|key| {
                first_difference(
                    &format!("{path}.{key}"),
                    a.get(key).unwrap_or(&Value::Null),
                    e.get(key).unwrap_or(&Value::Null),
                )
            })
        }
        (Value::Array(a), Value::Array(e)) if a.len() == e.len() => a
            .iter()
            .zip(e)
            .enumerate()
            .find_map(|(i, (a, e))| first_difference(&format!("{path}[{i}]"), a, e)),
        _ => (actual != expected)
            .then(|| (path.to_owned(), actual.to_string(), expected.to_string())),
    }
}

fn assert_no_problems(format: &str, problems: Vec<String>) {
    assert!(
        problems.is_empty(),
        "{format} に書いて読み戻すと、{} 件が違う木になる:\n{}",
        problems.len(),
        problems.join("\n")
    );
}

#[test]
fn every_subject_is_read_back_from_kif_as_the_same_tree() {
    let mut problems = Vec::new();
    for (input, record) in trees() {
        for return_code in [ReturnCode::Lf, ReturnCode::CrLf] {
            if cannot_be_written_in_kakinoki(&record) {
                continue;
            }
            let options = KifExportOptions {
                return_code,
                comment: String::new(),
            };
            let imported = import_kif(&export_kif(&record, &options)).unwrap();
            problems.extend(read_back_problem(
                &input,
                "KIF",
                imported,
                &carried_by_kif(&record),
            ));
        }
    }
    assert_no_problems("KIF", problems);
}

#[test]
fn every_subject_is_read_back_from_ki2_as_the_same_tree() {
    let mut problems = Vec::new();
    for (input, record) in trees() {
        for return_code in [ReturnCode::Lf, ReturnCode::CrLf] {
            if cannot_be_written_in_kakinoki(&record) {
                continue;
            }
            let text = export_ki2(&record, &Ki2ExportOptions { return_code });
            let imported = import_ki2(&text).unwrap();
            problems.extend(read_back_problem(
                &input,
                "KI2",
                imported,
                &carried_by_ki2(&record),
            ));
        }
    }
    assert_no_problems("KI2", problems);
}

#[test]
fn every_subject_is_read_back_from_csa_as_the_same_tree() {
    let mut problems = Vec::new();
    for (input, record) in trees() {
        if has_newline_in_metadata_value(&record) {
            continue;
        }
        for return_code in [ReturnCode::Lf, ReturnCode::CrLf] {
            let options = CsaExportOptions {
                return_code,
                ..CsaExportOptions::default()
            };
            let imported = import_csa(&export_csa(&record, &options)).unwrap();
            problems.extend(read_back_problem(
                &input,
                "CSA",
                imported,
                &carried_by_csa(&record),
            ));
        }
    }
    assert_no_problems("CSA", problems);
}

fn kif_read_back(record: &Record) -> Record {
    import_kif(&export_kif(record, &KifExportOptions::default()))
        .unwrap()
        .record
}

fn standard_record(metadata: RecordMetadata) -> Record {
    let mut record = Record::new(Position::new());
    record.set_metadata(metadata);
    record
}

#[test]
fn a_kif_header_value_is_read_back_without_its_trailing_newline() {
    let mut metadata = RecordMetadata::new();
    metadata.set_standard_metadata(RecordMetadataKey::TimeLimit, "12:34+56\n");
    let read_back = kif_read_back(&standard_record(metadata));
    assert_eq!(
        read_back
            .metadata()
            .standard_metadata(RecordMetadataKey::TimeLimit),
        Some("12:34+56")
    );
}

#[test]
fn a_kif_header_with_an_empty_key_is_skipped_when_read_back() {
    let mut metadata = RecordMetadata::new();
    metadata.set_custom_metadata("", "空のキー");
    let record = standard_record(metadata);
    let imported = import_kif(&export_kif(&record, &KifExportOptions::default())).unwrap();
    assert_eq!(imported.record.metadata().custom_metadata_keys().count(), 0);
    assert_eq!(
        imported
            .skipped_lines
            .iter()
            .map(|skipped| skipped.text.as_str())
            .collect::<Vec<_>>(),
        vec!["：空のキー"]
    );
}

#[test]
fn nineteen_pieces_of_a_kind_in_hand_are_read_back_from_kif_as_one() {
    let record = Record::new(Position::from_sfen("8k/9/9/9/9/9/9/9/K8 b 19p 1").unwrap());
    let text = export_kif(&record, &KifExportOptions::default());
    assert!(text.contains("後手の持駒：歩undefined　"), "{text}");
    assert_eq!(
        kif_read_back(&record).initial_position().sfen(),
        "8k/9/9/9/9/9/9/9/K8 b p 1"
    );
}

#[test]
fn a_special_move_name_with_a_space_is_read_back_from_kif_up_to_the_space() {
    let mut record = standard_record(RecordMetadata::new());
    let first = record.first().id();
    record
        .append_after(
            first,
            SpecialMove::from(any_special_move("名前 空白")),
            FORCED,
        )
        .unwrap();
    let read_back = kif_read_back(&record);
    let names: Vec<String> = read_back
        .iter()
        .filter_map(|node| match node.recorded_move() {
            MoveOrSpecialMove::Special(SpecialMove::Any(any)) => Some(any.name().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(names, vec!["名前"]);
}

/// 開始局面の SFEN `sfen` から USI の手 `moves` を指した木と、最後の手のノード。
fn record_after(sfen: &str, moves: &[&str]) -> (Record, NodeId) {
    let mut record = Record::new(Position::from_sfen(sfen).unwrap());
    let mut last = record.first().id();
    for usi_move in moves {
        let played = record
            .node(last)
            .unwrap()
            .position()
            .create_move_by_usi(usi_move)
            .unwrap();
        last = record.append_after(last, played, FORCED).unwrap();
    }
    (record, last)
}

#[test]
fn a_bod_is_read_back_as_a_kif_without_moves_from_the_same_position() {
    let cases = [
        ("平手", InitialPositionSfen::STANDARD, &[][..]),
        ("駒落ち", InitialPositionSfen::HANDICAP_ROOK, &[][..]),
        ("後手番", InitialPositionSfen::STANDARD, &["7g7f"][..]),
        (
            "持ち駒",
            InitialPositionSfen::STANDARD,
            &["7g7f", "3c3d", "8h2b+", "3a2b"][..],
        ),
        ("詰将棋", InitialPositionSfen::TSUME_SHOGI, &[][..]),
    ];
    for (name, sfen, moves) in cases {
        let (record, last) = record_after(sfen, moves);
        let node = record.node(last).unwrap();
        for return_code in [ReturnCode::CrLf, ReturnCode::Lf] {
            let with_ply = export_bod(node, return_code);
            let without_ply = with_ply
                .trim_end_matches(return_code.as_str())
                .rsplit_once(return_code.as_str())
                .unwrap()
                .0
                .to_owned();
            assert!(without_ply.ends_with("番"), "{without_ply}");
            for text in [with_ply, without_ply] {
                let imported = import_kif(&text).unwrap();
                assert_eq!(
                    imported.record.initial_position().sfen(),
                    node.position().sfen(),
                    "{name}\n{text}"
                );
                assert_eq!(imported.skipped_lines, vec![], "{name}\n{text}");
                assert_eq!(imported.record.iter().count(), 1, "{name}\n{text}");

                let detected = import_record(&text).unwrap();
                assert_eq!(detected.format, RecordFormatType::Kif, "{name}\n{text}");
                assert_eq!(
                    detected.imported.record.initial_position().sfen(),
                    node.position().sfen(),
                    "{name}\n{text}"
                );
            }
        }
    }
}

/// 局面図の持駒と手番の行の `先手`・`後手` を、駒落ちの局面のコピーの書き方の `下手`・`上手` にする。
fn to_uwate_and_shitate(bod: &str) -> String {
    bod.replace("後手の持駒", "上手の持駒")
        .replace("先手の持駒", "下手の持駒")
        .replace("後手番", "上手番")
        .replace("先手番", "下手番")
}

#[test]
fn a_bod_written_with_uwate_and_shitate_is_read_back_as_a_kif_from_the_same_position() {
    let cases = [
        (
            "駒落ちの開始局面",
            InitialPositionSfen::HANDICAP_ROOK,
            &[][..],
        ),
        (
            "下手番",
            InitialPositionSfen::HANDICAP_2PIECES,
            &["3c3d"][..],
        ),
        (
            "持ち駒",
            InitialPositionSfen::HANDICAP_ROOK,
            &["3c3d", "7g7f", "2b8h+", "7i8h"][..],
        ),
    ];
    for (name, sfen, moves) in cases {
        let (record, last) = record_after(sfen, moves);
        let node = record.node(last).unwrap();
        for return_code in [ReturnCode::CrLf, ReturnCode::Lf] {
            let with_ply = to_uwate_and_shitate(&export_bod(node, return_code));
            let without_ply = with_ply
                .trim_end_matches(return_code.as_str())
                .rsplit_once(return_code.as_str())
                .unwrap()
                .0
                .to_owned();
            for text in [with_ply, without_ply] {
                assert!(
                    text.contains("上手の持駒") && text.contains("下手の持駒"),
                    "{name}\n{text}"
                );
                assert!(
                    !text.contains("先手") && !text.contains("後手"),
                    "{name}\n{text}"
                );
                let imported = import_kif(&text).unwrap();
                assert_eq!(
                    imported.record.initial_position().sfen(),
                    node.position().sfen(),
                    "{name}\n{text}"
                );

                assert_eq!(
                    detect_record_format(&text),
                    RecordFormatType::Kif,
                    "{name}\n{text}"
                );
                let detected = import_record(&text).unwrap();
                assert_eq!(
                    detected.imported.record.initial_position().sfen(),
                    node.position().sfen(),
                    "{name}\n{text}"
                );
                assert_eq!(detected.imported.skipped_lines, vec![], "{name}\n{text}");
            }
        }
    }
}

/// 改行の指定は、行の終わりの字だけを変える。値に改行のある木は、値の中の改行が `\n` のまま書かれるので外す。
#[test]
fn the_return_code_changes_only_the_line_endings() {
    for (input, record) in trees() {
        if has_newline_in_metadata_value(&record)
            || record.iter().any(|node| node.bookmark().contains('\n'))
        {
            continue;
        }
        let pairs = [
            (
                export_kif(&record, &KifExportOptions::default()),
                export_kif(
                    &record,
                    &KifExportOptions {
                        return_code: ReturnCode::CrLf,
                        comment: String::new(),
                    },
                ),
            ),
            (
                export_ki2(&record, &Ki2ExportOptions::default()),
                export_ki2(
                    &record,
                    &Ki2ExportOptions {
                        return_code: ReturnCode::CrLf,
                    },
                ),
            ),
            (
                export_csa(&record, &CsaExportOptions::default()),
                export_csa(
                    &record,
                    &CsaExportOptions {
                        return_code: ReturnCode::CrLf,
                        ..CsaExportOptions::default()
                    },
                ),
            ),
        ];
        for (lf, crlf) in pairs {
            assert!(!lf.contains('\r'), "{input}");
            assert_eq!(crlf, lf.replace('\n', "\r\n"), "{input}");
        }
    }
}

#[test]
fn a_custom_kif_header_named_like_a_standard_one_is_read_back_as_the_standard_one() {
    let mut metadata = RecordMetadata::new();
    metadata.set_custom_metadata("先手", "x");
    let read_back = kif_read_back(&standard_record(metadata));
    assert_eq!(read_back.metadata().custom_metadata_keys().count(), 0);
    assert_eq!(
        read_back
            .metadata()
            .standard_metadata(RecordMetadataKey::BlackName),
        Some("x")
    );
}

#[test]
fn a_custom_kif_header_key_is_read_back_up_to_its_first_colon() {
    let mut metadata = RecordMetadata::new();
    metadata.set_custom_metadata("a：b", "c");
    let read_back = kif_read_back(&standard_record(metadata));
    assert_eq!(read_back.metadata().custom_metadata("a"), Some("b：c"));
}

#[test]
fn a_kif_bookmark_is_read_back_up_to_its_first_newline() {
    let mut record = standard_record(RecordMetadata::new());
    let first = record.first().id();
    record.node_mut(first).unwrap().set_bookmark("a\nb");
    let imported = import_kif(&export_kif(&record, &KifExportOptions::default())).unwrap();
    assert_eq!(imported.record.first().bookmark(), "a");
    assert_eq!(
        imported
            .skipped_lines
            .iter()
            .map(|skipped| skipped.text.as_str())
            .collect::<Vec<_>>(),
        vec!["b"]
    );
}

// 名前が空の特殊な指し手を KIF に書くと手数の後ろが空白だけの行になり、続く消費時間の `(` を名前と読む。
#[test]
fn a_special_move_with_an_empty_name_is_read_back_from_kif_named_after_the_time() {
    let mut record = standard_record(RecordMetadata::new());
    let first = record.first().id();
    record
        .append_after(first, SpecialMove::from(any_special_move("")), FORCED)
        .unwrap();
    let read_back = kif_read_back(&record);
    let names: Vec<String> = read_back
        .iter()
        .filter_map(|node| match node.recorded_move() {
            MoveOrSpecialMove::Special(SpecialMove::Any(any)) => Some(any.name().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(names, vec!["("]);
}

/// USEN の終わりの字が持てる特殊な指し手。投了・切れ負けはそのまま、最大手数・持将棋・引き分けは持将棋、ほかは中断になる。
fn usen_move(recorded_move: &MoveOrSpecialMove) -> MoveOrSpecialMove {
    let MoveOrSpecialMove::Special(special) = recorded_move else {
        return recorded_move.clone();
    };
    let kind = match special {
        SpecialMove::Predefined(predefined) => match predefined.kind() {
            SpecialMoveType::Resign => SpecialMoveType::Resign,
            SpecialMoveType::Timeout => SpecialMoveType::Timeout,
            SpecialMoveType::MaxMoves | SpecialMoveType::Impass | SpecialMoveType::Draw => {
                SpecialMoveType::Impass
            }
            _ => SpecialMoveType::Interrupt,
        },
        SpecialMove::Any(_) => SpecialMoveType::Interrupt,
    };
    MoveOrSpecialMove::Special(SpecialMove::from(special_move(kind)))
}

/// USEN が運ぶのは開始局面と手だけ。見出し・コメント・しおり・消費時間・利用者のデータは落ち、特殊な指し手は
/// [`usen_move`] になる。同じ手になった兄弟は1つになる（読み手が同じ手を選び直す）。
fn carried_by_usen(record: &Record) -> Record {
    rebuild(record, RecordMetadata::new(), |node| Carried {
        recorded_move: usen_move(node.recorded_move()),
        comment: String::new(),
        bookmark: String::new(),
        elapsed_ms: 0.0,
    })
}

/// 今の手を全部のノードに置いて USEN と欄の番号を書き、その番号と手数で読み戻すと、同じ木の同じ手順の所に着く。
#[test]
fn every_subject_is_read_back_from_usen_as_the_same_tree_and_current_move() {
    let mut problems = Vec::new();
    for (input, record) in trees() {
        let mut cursor = RecordCursor::new(&record);
        let (usen, _) = cursor.usen(&record).unwrap();
        let (imported, _) = import_usen(&usen, 0, 0).unwrap();
        let expected = carried_by_usen(&record);
        problems.extend(read_back_problem(&input, "USEN", imported, &expected));
        for node in record.iter() {
            cursor.goto_node(&record, node.id());
            let (usen, branch_index) = cursor.usen(&record).unwrap();
            let (imported, read_cursor) = import_usen(&usen, branch_index, node.ply()).unwrap();
            let route = |cursor: &RecordCursor, record: &Record| -> Vec<MoveOrSpecialMove> {
                cursor
                    .moves_before(record)
                    .unwrap()
                    .iter()
                    .map(|node| usen_move(node.recorded_move()))
                    .collect()
            };
            if route(&read_cursor, &imported.record) != route(&cursor, &record) {
                problems.push(format!(
                    "{input}: ノード {:?} の今の手に戻らない",
                    node.path()
                ));
            }
        }
    }
    assert_no_problems("USEN", problems);
}
