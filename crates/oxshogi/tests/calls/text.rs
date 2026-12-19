use crate::codec::{
    color_arg, color_json, error_json, int_arg, move_arg, move_json, optional_arg, piece_type_arg,
    piece_type_json, position_arg, returns, returns_or_undefined, special_move_arg, str_arg,
};
use oxshogi::__private::{
    direction_modifier, file_to_multi_byte_char, number_to_kanji, piece_type_to_string_for_move,
    rank_to_kanji, string_to_number, string_to_piece_type,
};
use oxshogi::{
    format_kif_move, format_move, format_pv, format_special_move, parse_moves, parse_pv,
    parse_usi_pv, piece_type_to_string_for_board, DoMoveOption, FormatKifMoveOptions,
    FormatMoveOptions,
};
use serde_json::{json, Value};

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "stringToNumber" => {
            returns_or_undefined(string_to_number(str_arg(&args[0])).map(|n| json!(n)))
        }
        "stringToPieceType" => {
            returns_or_undefined(string_to_piece_type(str_arg(&args[0])).map(piece_type_json))
        }
        "numberToKanji" => {
            returns_or_undefined(number_to_kanji(int_arg(&args[0])).map(|s| json!(s)))
        }
        "fileToMultiByteChar" => {
            returns_or_undefined(file_to_multi_byte_char(int_arg(&args[0])).map(|s| json!(s)))
        }
        "rankToKanji" => returns_or_undefined(rank_to_kanji(int_arg(&args[0])).map(|s| json!(s))),
        "pieceTypeToStringForMove" => returns(json!(piece_type_to_string_for_move(
            piece_type_arg(&args[0])
        ))),
        "pieceTypeToStringForBoard" => returns(json!(piece_type_to_string_for_board(
            piece_type_arg(&args[0])
        ))),
        "formatSpecialMove" => returns(json!(format_special_move(
            &special_move_arg(&args[0]),
            optional_arg(args.get(1), color_arg)
        ))),
        "getDirectionModifier" => returns(json!(direction_modifier(
            move_arg(&args[0]),
            &position_arg(&args[1])
        ))),
        "formatMove" => {
            let options = args.get(2).filter(|options| !options.is_null());
            let options = FormatMoveOptions {
                last_move: optional_arg(options.and_then(|o| o.get("lastMove")), move_arg),
                compatible: options
                    .and_then(|o| o.get("compatible"))
                    .is_some_and(|compatible| compatible.as_bool().unwrap()),
            };
            returns(json!(format_move(
                &position_arg(&args[0]),
                move_arg(&args[1]),
                options
            )))
        }
        "parseMoves" => {
            let (moves, error) = parse_moves(
                &position_arg(&args[0]),
                str_arg(&args[1]),
                optional_arg(args.get(2), move_arg),
            );
            let error = error.map_or(Value::Null, |error| {
                error_json("InvalidMoveError", error.to_string(), error.data())
            });
            let moves: Vec<Value> = moves.into_iter().map(move_json).collect();
            returns(json!([moves, error]))
        }
        "formatPV" => {
            let pv: Vec<_> = args[1].as_array().unwrap().iter().map(move_arg).collect();
            returns(json!(format_pv(&position_arg(&args[0]), &pv)))
        }
        "parsePV" => {
            let moves = parse_pv(&position_arg(&args[0]), str_arg(&args[1]));
            returns(json!(moves.into_iter().map(move_json).collect::<Vec<_>>()))
        }
        "formatUSIPVMoves" => format_usi_pv_moves_one_by_one(args),
        _ => return None,
    };
    Some(outcome)
}

/// WASM だけが出す `formatUSIPVMoves` の期待値。利用者がしていたとおり、`parseUSIPV` で読んだ手を1手ずつ
/// `formatMove`（`kif` なら `formatKIFMove`）で書き、`doMove` で進め、進めた局面の `checked` を見る。
fn format_usi_pv_moves_one_by_one(args: &[Value]) -> Value {
    let mut position = position_arg(&args[0]);
    let usi_moves: Vec<&str> = args[1].as_array().unwrap().iter().map(str_arg).collect();
    let options = args.get(2).filter(|options| !options.is_null());
    let flag = |key: &str| {
        options
            .and_then(|o| o.get(key))
            .is_some_and(|flag| flag.as_bool().unwrap())
    };
    let mut last_move = optional_arg(options.and_then(|o| o.get("lastMove")), move_arg);
    let (played, invalid) = parse_usi_pv(&position, usi_moves);
    let mut moves = Vec::new();
    for played in played {
        let display_text = if flag("kif") {
            format_kif_move(
                played,
                FormatKifMoveOptions {
                    prev: last_move,
                    padding: false,
                },
            )
        } else {
            format_move(
                &position,
                played,
                FormatMoveOptions {
                    last_move,
                    compatible: flag("compatible"),
                },
            )
        };
        assert!(position.do_move(played, DoMoveOption::default()));
        moves.push(json!({
            "displayText": display_text,
            "color": color_json(played.color()),
            "isCheck": position.is_checked(),
        }));
        last_move = Some(played);
    }
    let invalid = invalid.map_or(Value::Null, |error| json!(error.data()));
    returns(json!({ "moves": moves, "invalid": invalid }))
}
