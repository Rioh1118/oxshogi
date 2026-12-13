use crate::codec::{color_arg, color_json, returns, str_arg};
use oxshogi::__private::{color_to_sfen, is_valid_sfen_color, parse_sfen_color, reverse_color};
use serde_json::{json, Value};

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
