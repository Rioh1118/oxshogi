//! 正解の値と Rust の値の間の書き方。正解を書くスクリプト（`tools/tsshogi/calls/encode.mjs`）と同じ形で読み書きする。

use oxshogi::{
    any_special_move, special_move, Board, Color, Direction, DoMoveOption, Hand,
    InitialPositionSfen, InitialPositionType, Move, MoveFrom, MoveOrSpecialMove, MoveType, Node,
    NodeId, Piece, PieceCounts, PieceType, Position, PowerDetectionOption, Record, RecordMetadata,
    RecordMetadataKey, ReturnCode, SpecialMove, SpecialMoveType, Square, PIECE_TYPES,
};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

pub(crate) const COLOR_NAMES: [(Color, &str); 2] =
    [(Color::Black, "black"), (Color::White, "white")];
pub(crate) const PIECE_TYPE_NAMES: [(PieceType, &str); 14] = [
    (PieceType::Pawn, "pawn"),
    (PieceType::Lance, "lance"),
    (PieceType::Knight, "knight"),
    (PieceType::Silver, "silver"),
    (PieceType::Gold, "gold"),
    (PieceType::Bishop, "bishop"),
    (PieceType::Rook, "rook"),
    (PieceType::King, "king"),
    (PieceType::PromPawn, "promPawn"),
    (PieceType::PromLance, "promLance"),
    (PieceType::PromKnight, "promKnight"),
    (PieceType::PromSilver, "promSilver"),
    (PieceType::Horse, "horse"),
    (PieceType::Dragon, "dragon"),
];
pub(crate) const DIRECTION_NAMES: [(Direction, &str); 12] = [
    (Direction::Up, "up"),
    (Direction::Down, "down"),
    (Direction::Left, "left"),
    (Direction::Right, "right"),
    (Direction::LeftUp, "left_up"),
    (Direction::RightUp, "right_up"),
    (Direction::LeftDown, "left_down"),
    (Direction::RightDown, "right_down"),
    (Direction::LeftUpKnight, "left_up_knight"),
    (Direction::RightUpKnight, "right_up_knight"),
    (Direction::LeftDownKnight, "left_down_knight"),
    (Direction::RightDownKnight, "right_down_knight"),
];

pub(crate) const SPECIAL_MOVE_TYPE_NAMES: [(SpecialMoveType, &str); 16] = [
    (SpecialMoveType::Start, "start"),
    (SpecialMoveType::Interrupt, "interrupt"),
    (SpecialMoveType::Resign, "resign"),
    (SpecialMoveType::MaxMoves, "maxMoves"),
    (SpecialMoveType::Impass, "impass"),
    (SpecialMoveType::Draw, "draw"),
    (SpecialMoveType::RepetitionDraw, "repetitionDraw"),
    (SpecialMoveType::Mate, "mate"),
    (SpecialMoveType::NoMate, "noMate"),
    (SpecialMoveType::Timeout, "timeout"),
    (SpecialMoveType::FoulWin, "foulWin"),
    (SpecialMoveType::FoulLose, "foulLose"),
    (SpecialMoveType::EnteringOfKing, "enteringOfKing"),
    (SpecialMoveType::WinByDefault, "winByDefault"),
    (SpecialMoveType::LoseByDefault, "loseByDefault"),
    (SpecialMoveType::Try, "try"),
];

pub(crate) const INITIAL_POSITION_TYPE_NAMES: [(InitialPositionType, &str); 14] = [
    (InitialPositionType::Standard, "standard"),
    (InitialPositionType::Empty, "empty"),
    (InitialPositionType::HandicapLance, "handicapLance"),
    (
        InitialPositionType::HandicapRightLance,
        "handicapRightLance",
    ),
    (InitialPositionType::HandicapBishop, "handicapBishop"),
    (InitialPositionType::HandicapRook, "handicapRook"),
    (InitialPositionType::HandicapRookLance, "handicapRookLance"),
    (InitialPositionType::Handicap2Pieces, "handicap2Pieces"),
    (InitialPositionType::Handicap4Pieces, "handicap4Pieces"),
    (InitialPositionType::Handicap6Pieces, "handicap6Pieces"),
    (InitialPositionType::Handicap8Pieces, "handicap8Pieces"),
    (InitialPositionType::Handicap10Pieces, "handicap10Pieces"),
    (InitialPositionType::TsumeShogi, "tsumeShogi"),
    (InitialPositionType::TsumeShogi2Kings, "tsumeShogi2Kings"),
];

/// tsshogi の `InitialPositionSFEN` の鍵と、Rust の定数。
pub(crate) const INITIAL_POSITION_SFENS: [(&str, &str); 14] = [
    ("STANDARD", InitialPositionSfen::STANDARD),
    ("EMPTY", InitialPositionSfen::EMPTY),
    ("HANDICAP_LANCE", InitialPositionSfen::HANDICAP_LANCE),
    (
        "HANDICAP_RIGHT_LANCE",
        InitialPositionSfen::HANDICAP_RIGHT_LANCE,
    ),
    ("HANDICAP_BISHOP", InitialPositionSfen::HANDICAP_BISHOP),
    ("HANDICAP_ROOK", InitialPositionSfen::HANDICAP_ROOK),
    (
        "HANDICAP_ROOK_LANCE",
        InitialPositionSfen::HANDICAP_ROOK_LANCE,
    ),
    ("HANDICAP_2PIECES", InitialPositionSfen::HANDICAP_2PIECES),
    ("HANDICAP_4PIECES", InitialPositionSfen::HANDICAP_4PIECES),
    ("HANDICAP_6PIECES", InitialPositionSfen::HANDICAP_6PIECES),
    ("HANDICAP_8PIECES", InitialPositionSfen::HANDICAP_8PIECES),
    ("HANDICAP_10PIECES", InitialPositionSfen::HANDICAP_10PIECES),
    ("TSUME_SHOGI", InitialPositionSfen::TSUME_SHOGI),
    (
        "TSUME_SHOGI_2KINGS",
        InitialPositionSfen::TSUME_SHOGI_2KINGS,
    ),
];

pub(crate) const RECORD_METADATA_KEY_NAMES: [(RecordMetadataKey, &str, &str); 33] = [
    (RecordMetadataKey::Title, "TITLE", "title"),
    (RecordMetadataKey::BlackName, "BLACK_NAME", "blackName"),
    (RecordMetadataKey::WhiteName, "WHITE_NAME", "whiteName"),
    (
        RecordMetadataKey::ShitateName,
        "SHITATE_NAME",
        "shitateName",
    ),
    (RecordMetadataKey::UwateName, "UWATE_NAME", "uwateName"),
    (
        RecordMetadataKey::BlackShortName,
        "BLACK_SHORT_NAME",
        "blackShortName",
    ),
    (
        RecordMetadataKey::WhiteShortName,
        "WHITE_SHORT_NAME",
        "whiteShortName",
    ),
    (
        RecordMetadataKey::StartDatetime,
        "START_DATETIME",
        "startDatetime",
    ),
    (
        RecordMetadataKey::EndDatetime,
        "END_DATETIME",
        "endDatetime",
    ),
    (RecordMetadataKey::Date, "DATE", "date"),
    (RecordMetadataKey::Tournament, "TOURNAMENT", "tournament"),
    (RecordMetadataKey::Strategy, "STRATEGY", "strategy"),
    (RecordMetadataKey::TimeLimit, "TIME_LIMIT", "timeLimit"),
    (
        RecordMetadataKey::BlackTimeLimit,
        "BLACK_TIME_LIMIT",
        "blackTimeLimit",
    ),
    (
        RecordMetadataKey::WhiteTimeLimit,
        "WHITE_TIME_LIMIT",
        "whiteTimeLimit",
    ),
    (RecordMetadataKey::Byoyomi, "BYOYOMI", "byoyomi"),
    (RecordMetadataKey::TimeSpent, "TIME_SPENT", "timeSpent"),
    (RecordMetadataKey::MaxMoves, "MAX_MOVES", "maxMoves"),
    (RecordMetadataKey::Jishogi, "JISHOGI", "jishogi"),
    (RecordMetadataKey::Place, "PLACE", "place"),
    (RecordMetadataKey::PostedOn, "POSTED_ON", "postedOn"),
    (RecordMetadataKey::Note, "NOTE", "note"),
    (RecordMetadataKey::Scorekeeper, "SCOREKEEPER", "scorekeeper"),
    (RecordMetadataKey::OpusNo, "OPUS_NO", "opusNo"),
    (RecordMetadataKey::OpusName, "OPUS_NAME", "opusName"),
    (RecordMetadataKey::Author, "AUTHOR", "author"),
    (
        RecordMetadataKey::PublishedBy,
        "PUBLISHED_BY",
        "publishedBy",
    ),
    (
        RecordMetadataKey::PublishedAt,
        "PUBLISHED_AT",
        "publishedAt",
    ),
    (RecordMetadataKey::Source, "SOURCE", "source"),
    (RecordMetadataKey::Length, "LENGTH", "length"),
    (RecordMetadataKey::Integrity, "INTEGRITY", "integrity"),
    (RecordMetadataKey::Category, "CATEGORY", "category"),
    (RecordMetadataKey::Award, "AWARD", "award"),
];

pub(crate) fn name_of<T: PartialEq + Copy>(names: &[(T, &'static str)], value: T) -> &'static str {
    names.iter().find(|(v, _)| *v == value).unwrap().1
}

pub(crate) fn value_of<T: Copy>(names: &[(T, &'static str)], json: &Value) -> T {
    let name = json.as_str().unwrap();
    names
        .iter()
        .find(|(_, n)| *n == name)
        .unwrap_or_else(|| panic!("知らない名前: {name}"))
        .0
}

pub(crate) fn color_json(color: Color) -> Value {
    json!(name_of(&COLOR_NAMES, color))
}

pub(crate) fn piece_type_json(kind: PieceType) -> Value {
    json!(name_of(&PIECE_TYPE_NAMES, kind))
}

pub(crate) fn direction_json(direction: Direction) -> Value {
    json!(name_of(&DIRECTION_NAMES, direction))
}

pub(crate) fn move_type_json(move_type: MoveType) -> Value {
    json!(match move_type {
        MoveType::Short => "short",
        MoveType::Long => "long",
    })
}

pub(crate) fn piece_json(piece: Piece) -> Value {
    json!([color_json(piece.color()), piece_type_json(piece.kind())])
}

pub(crate) fn square_json(square: Square) -> Value {
    json!([square.file(), square.rank()])
}

pub(crate) fn color_arg(json: &Value) -> Color {
    value_of(&COLOR_NAMES, json)
}

pub(crate) fn piece_type_arg(json: &Value) -> PieceType {
    value_of(&PIECE_TYPE_NAMES, json)
}

pub(crate) fn direction_arg(json: &Value) -> Direction {
    value_of(&DIRECTION_NAMES, json)
}

pub(crate) fn piece_arg(json: &Value) -> Piece {
    Piece::new(color_arg(&json[0]), piece_type_arg(&json[1]))
}

pub(crate) fn square_arg(json: &Value) -> Square {
    Square::new(int_arg(&json[0]), int_arg(&json[1]))
}

pub(crate) fn int_arg(json: &Value) -> i32 {
    i32::try_from(json.as_i64().unwrap()).unwrap()
}

pub(crate) fn str_arg(json: &Value) -> &str {
    json.as_str().unwrap()
}

pub(crate) fn squares_json(squares: Vec<Square>) -> Value {
    squares.into_iter().map(square_json).collect()
}

pub(crate) fn optional_piece_type_json(kind: Option<PieceType>) -> Value {
    kind.map_or(Value::Null, piece_type_json)
}

pub(crate) fn optional_piece_type_arg(json: &Value) -> Option<PieceType> {
    (!json.is_null()).then(|| piece_type_arg(json))
}

/// 盤は盤の SFEN で書く。
pub(crate) fn board_json(board: &Board) -> Value {
    json!(board.sfen())
}

pub(crate) fn board_arg(json: &Value) -> Board {
    let mut board = Board::new();
    assert!(board.reset_by_sfen(str_arg(json)), "{json}");
    board
}

/// 持ち駒は、持ち駒になる駒の種類ごとの丸めない枚数で書く。
///
/// 玉と成った駒の枚数は書かないので、`Hand.set` でそれらに書いた後の値はここでは比べない。
/// tsshogi は一度も書いていないそれらの枚数を NaN と返し、Rust の 0 と比べられない（DIFF-001）。
pub(crate) fn hand_json(hand: &Hand) -> Value {
    hand.iter()
        .map(|(kind, n)| (name_of(&PIECE_TYPE_NAMES, kind).to_owned(), json!(n)))
        .collect::<Map<_, _>>()
        .into()
}

pub(crate) fn hand_arg(json: &Value) -> Hand {
    let mut hand = Hand::new();
    for (kind, n) in json.as_object().unwrap() {
        hand.set(value_of(&PIECE_TYPE_NAMES, &json!(kind)), int_arg(n));
    }
    hand
}

/// 移動元は、升なら [筋, 段]、打つ手なら駒の種類。
pub(crate) fn move_from_json(from: MoveFrom) -> Value {
    match from {
        MoveFrom::Square(square) => square_json(square),
        MoveFrom::Drop(kind) => piece_type_json(kind),
    }
}

pub(crate) fn move_from_arg(json: &Value) -> MoveFrom {
    if json.is_array() {
        MoveFrom::Square(square_arg(json))
    } else {
        MoveFrom::Drop(piece_type_arg(json))
    }
}

pub(crate) fn move_json(played: Move) -> Value {
    json!({
        "from": move_from_json(played.from()),
        "to": square_json(played.to()),
        "promote": played.promote(),
        "color": color_json(played.color()),
        "pieceType": piece_type_json(played.piece_type()),
        "capturedPieceType": optional_piece_type_json(played.captured_piece_type()),
    })
}

pub(crate) fn move_arg(json: &Value) -> Move {
    Move::new(
        move_from_arg(&json["from"]),
        square_arg(&json["to"]),
        json["promote"].as_bool().unwrap(),
        color_arg(&json["color"]),
        piece_type_arg(&json["pieceType"]),
        optional_piece_type_arg(&json["capturedPieceType"]),
    )
}

/// 特殊な指し手は、決まった種類なら { type }、名前だけなら { type: "any", name }。
pub(crate) fn special_move_json(special: &SpecialMove) -> Value {
    match special {
        SpecialMove::Predefined(predefined) => {
            json!({ "type": name_of(&SPECIAL_MOVE_TYPE_NAMES, predefined.kind()) })
        }
        SpecialMove::Any(any) => json!({ "type": "any", "name": any.name() }),
    }
}

pub(crate) fn special_move_arg(json: &Value) -> SpecialMove {
    if json["type"] == "any" {
        any_special_move(str_arg(&json["name"])).into()
    } else {
        special_move(value_of(&SPECIAL_MOVE_TYPE_NAMES, &json["type"])).into()
    }
}

/// 指し手は `from` を持ち、特殊な指し手は持たない。
pub(crate) fn move_or_special_move_arg(json: &Value) -> MoveOrSpecialMove {
    if json.get("from").is_some() {
        MoveOrSpecialMove::Move(move_arg(json))
    } else {
        MoveOrSpecialMove::Special(special_move_arg(json))
    }
}

/// 局面は、手数の欄を 1 にした局面の SFEN で書く。
pub(crate) fn position_json(position: &Position) -> Value {
    json!(position.sfen())
}

pub(crate) fn position_arg(json: &Value) -> Position {
    Position::from_sfen(str_arg(json)).unwrap_or_else(|| panic!("読めない局面: {json}"))
}

/// 利きを調べるときに仮に変える升。tsshogi で省いた引数は `null`。
pub(crate) fn power_detection_option_arg(json: &Value) -> PowerDetectionOption {
    let square = |key: &str| json.get(key).map(square_arg);
    PowerDetectionOption {
        filled: square("filled"),
        ignore: square("ignore"),
    }
}

/// `doMove` の2つ目の引数。省いたときは引数が1つ。
pub(crate) fn do_move_option_arg(json: Option<&Value>) -> DoMoveOption {
    DoMoveOption {
        ignore_validation: json.is_some_and(|option| option["ignoreValidation"] == true),
    }
}

/// 駒の種類ごとの枚数は、駒の種類を鍵にしたオブジェクトで書く。
pub(crate) fn piece_counts_json(counts: PieceCounts) -> Value {
    PIECE_TYPES
        .iter()
        .map(|&kind| {
            (
                name_of(&PIECE_TYPE_NAMES, kind).to_owned(),
                json!(counts[kind]),
            )
        })
        .collect::<Map<_, _>>()
        .into()
}

pub(crate) fn returns(value: Value) -> Value {
    json!({ "returns": value })
}

/// 値を返さない呼び出し。tsshogi の `void` は `undefined` を返す。
pub(crate) fn returns_nothing() -> Value {
    json!({ "undefined": true })
}

/// 中身を書き換える呼び出しの結果に、呼んだ後の値を足す。
pub(crate) fn with_after(outcome: Value, after: Value) -> Value {
    let mut outcome = outcome;
    outcome["after"] = after;
    outcome
}

/// 盤の升の駒。番号が 0〜80 の外の升は、tsshogi では配列の外を読んで `undefined` になる。Rust は `None` を返す。
pub(crate) fn piece_on_board_json(square: Square, piece: Option<Piece>) -> Value {
    match piece {
        Some(piece) => returns(piece_json(piece)),
        None if (0..81).contains(&square.index()) => returns(Value::Null),
        None => returns_nothing(),
    }
}

/// tsshogi が `undefined` を返す所で、Rust は `None` を返す。
pub(crate) fn returns_or_undefined(value: Option<Value>) -> Value {
    value.map_or_else(|| json!({ "undefined": true }), returns)
}

/// tsshogi が向きの代わりに空の文字列を返す所で、Rust は `None` を返す（DIFF-005）。
pub(crate) fn direction_or_empty(direction: Option<Direction>) -> Value {
    direction.map_or_else(|| json!(""), direction_json)
}

/// 盤の外の段の `Square.usi` は、tsshogi では数の NaN で、Rust では文字列の `NaN`（DIFF-004）。
pub(crate) fn usi_json(usi: String) -> Value {
    if usi == "NaN" {
        json!({ "number": "NaN" })
    } else {
        json!(usi)
    }
}

pub(crate) fn error_json(name: &str, message: String, data: &str) -> Value {
    json!({ "name": name, "message": message, "data": data })
}

pub(crate) fn metadata_key_json(key: RecordMetadataKey) -> Value {
    let (_, _, name) = RECORD_METADATA_KEY_NAMES
        .iter()
        .find(|(held, _, _)| *held == key)
        .unwrap();
    json!(name)
}

pub(crate) fn metadata_key_arg(json: &Value) -> RecordMetadataKey {
    let name = json.as_str().unwrap();
    RECORD_METADATA_KEY_NAMES
        .iter()
        .find(|(_, _, held)| *held == name)
        .unwrap_or_else(|| panic!("知らない見出しのキー: {name}"))
        .0
}

/// 見出しは、入れた順の [キー, 値] の組を `standard` と `custom` に並べる。
pub(crate) fn metadata_json(metadata: &RecordMetadata) -> Value {
    let standard: Vec<Value> = metadata
        .standard_metadata_keys()
        .map(|key| json!([metadata_key_json(key), metadata.standard_metadata(key)]))
        .collect();
    let custom: Vec<Value> = metadata
        .custom_metadata_keys()
        .map(|key| json!([key, metadata.custom_metadata(key)]))
        .collect();
    json!({ "standard": standard, "custom": custom })
}

pub(crate) fn metadata_arg(json: &Value) -> RecordMetadata {
    let mut metadata = RecordMetadata::new();
    for pair in json["standard"].as_array().unwrap() {
        metadata.set_standard_metadata(metadata_key_arg(&pair[0]), str_arg(&pair[1]));
    }
    for pair in json["custom"].as_array().unwrap() {
        metadata.set_custom_metadata(str_arg(&pair[0]), str_arg(&pair[1]));
    }
    metadata
}

/// 題材の棋譜の木。#1 の正解（`data/tsshogi/<名前>.json`）にあり、関数ごとの正解は名前で指す。
fn subject_tree(name: &str) -> &'static Value {
    static TREES: OnceLock<HashMap<String, Value>> = OnceLock::new();
    TREES
        .get_or_init(|| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/tsshogi");
            let mut trees = HashMap::new();
            let mut dirs = vec![root.clone()];
            while let Some(dir) = dirs.pop() {
                for entry in fs::read_dir(&dir).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        dirs.push(path);
                        continue;
                    }
                    let golden: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
                    trees.insert(golden["input"].as_str().unwrap().to_owned(), golden);
                }
            }
            trees
        })
        .get(name)
        .unwrap_or_else(|| panic!("題材の正解が無い: {name}"))
}

/// 正解の棋譜を組み、正解の並び（forEach の順）の添字ごとのノードを返す。
///
/// 題材の棋譜は `{ record: 名前 }`、名前の無い棋譜は `{ tree: 木 }`。木は開始局面・見出し・ノードの並びで、
/// ノードは親の添字・手と、既定でない入力の欄（コメント・しおり・消費時間・利用者のデータ）を持つ。
pub(crate) fn record_arg(json: &Value) -> (Record, Vec<NodeId>) {
    let tree = match json.get("record") {
        Some(name) => subject_tree(str_arg(name)),
        None => &json["tree"],
    };
    let mut record = Record::new(position_arg(&tree["initialPosition"]));
    record.set_metadata(metadata_arg(&tree["metadata"]));
    let mut ids: Vec<NodeId> = Vec::new();
    for node in tree["nodes"].as_array().unwrap() {
        let id = match node["prev"].as_u64() {
            None => record.first().id(),
            Some(prev) => record
                .append_after(
                    ids[prev as usize],
                    move_or_special_move_arg(&node["move"]),
                    DoMoveOption {
                        ignore_validation: true,
                    },
                )
                .unwrap(),
        };
        let mut written = record.node_mut(id).unwrap();
        if let Some(comment) = node.get("comment") {
            written.set_comment(str_arg(comment));
        }
        if let Some(bookmark) = node.get("bookmark") {
            written.set_bookmark(str_arg(bookmark));
        }
        if let Some(elapsed_ms) = node.get("elapsedMs") {
            written.set_elapsed_ms(elapsed_ms.as_f64().unwrap());
        }
        if let Some(custom_data) = node.get("customData") {
            written.set_custom_data(Some(custom_data.clone()));
        }
        ids.push(id);
    }
    (record, ids)
}

/// 名前の無い棋譜を、正解と同じ形 `{ tree: 木 }` で書く。ノードは Rust の `iter` の順に並べる。
pub(crate) fn record_json(record: &Record) -> Value {
    let order: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
    let index_of = |node: Option<Node>| {
        node.map_or(Value::Null, |node| {
            json!(order.iter().position(|id| *id == node.id()).unwrap())
        })
    };
    let nodes: Vec<Value> = record
        .iter()
        .map(|node| {
            let mut written = json!({
                "prev": index_of(node.prev()),
                "move": move_or_special_move_json(node.recorded_move()),
            });
            if !node.comment().is_empty() {
                written["comment"] = json!(node.comment());
            }
            if !node.bookmark().is_empty() {
                written["bookmark"] = json!(node.bookmark());
            }
            if node.elapsed_ms() != 0.0 {
                written["elapsedMs"] = number_json(node.elapsed_ms());
            }
            if let Some(custom_data) = node.custom_data() {
                written["customData"] = custom_data.clone();
            }
            written
        })
        .collect();
    json!({ "tree": {
        "initialPosition": position_json(record.initial_position()),
        "metadata": metadata_json(record.metadata()),
        "nodes": nodes,
    } })
}

pub(crate) fn move_or_special_move_json(recorded_move: &MoveOrSpecialMove) -> Value {
    match recorded_move {
        MoveOrSpecialMove::Move(played) => move_json(*played),
        MoveOrSpecialMove::Special(special) => special_move_json(special),
    }
}

/// JS の数は整数と小数を書き分けないので、整数の値は整数で書く。有限でない数は `encode.mjs` と同じく `{ number }`。
/// `JSON.stringify` は絶対値が 1e21 より小さい整数の値を指数を使わずに書き、serde_json はそれを `u64`・`i64` に
/// 収まれば整数、収まらなければ小数として読む。同じ分け方で作る。
pub(crate) fn number_json(number: f64) -> Value {
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    if !number.is_finite() {
        json!({ "number": number.to_string() })
    } else if number.fract() == 0.0 && (0.0..2.0 * TWO_POW_63).contains(&number) {
        json!(number as u64)
    } else if number.fract() == 0.0 && (-TWO_POW_63..0.0).contains(&number) {
        json!(number as i64)
    } else {
        json!(number)
    }
}

/// JS の数。有限でない数は `encode.mjs` と同じく `{ number }` で書かれる。
pub(crate) fn number_arg(json: &Value) -> f64 {
    match json.get("number") {
        Some(written) => match str_arg(written) {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("読めない数: {other}"),
        },
        None => json.as_f64().unwrap(),
    }
}

/// 省いた引数か `undefined` は、配列の中で `null` と書かれる。
pub(crate) fn optional_arg<T>(json: Option<&Value>, read: impl Fn(&Value) -> T) -> Option<T> {
    json.filter(|value| !value.is_null()).map(read)
}

/// 書き手の改行。tsshogi の `returnCode` が無いか空なら LF（tsshogi の既定）。正解には LF と CR LF だけを並べる。
pub(crate) fn return_code_arg(options: Option<&Value>) -> ReturnCode {
    match options
        .and_then(|options| options.get("returnCode"))
        .and_then(Value::as_str)
    {
        None | Some("") | Some("\n") => ReturnCode::Lf,
        Some("\r\n") => ReturnCode::CrLf,
        Some(other) => panic!("正解に無いはずの改行: {other:?}"),
    }
}
