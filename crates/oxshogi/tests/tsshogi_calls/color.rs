use crate::codec::{color_arg, color_json, returns, str_arg};
use oxshogi::{color_to_sfen, is_valid_sfen_color, parse_sfen_color, reverse_color};
use serde_json::{json, Value};

/// `color.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let outcome = match call {
        "reverseColor" => returns(color_json(reverse_color(color_arg(arg(0))))),
        "colorToSFEN" => returns(json!(color_to_sfen(color_arg(arg(0))))),
        "isValidSFENColor" => returns(json!(is_valid_sfen_color(str_arg(arg(0))))),
        "parseSFENColor" => returns(color_json(parse_sfen_color(str_arg(arg(0))))),
        _ => return None,
    };
    Some(outcome)
}
