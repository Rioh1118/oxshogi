use crate::codec::{
    color_arg, hand_arg, hand_json, int_arg, piece_type_arg, piece_type_json, returns,
    returns_nothing, str_arg, with_after,
};
use oxshogi::Hand;
use serde_json::{json, Value};

/// `hand.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let hand = || hand_arg(this);
    let outcome = match call {
        "Hand.constructor" => returns(hand_json(&Hand::new())),
        "Hand.counts" => returns(
            hand()
                .counts()
                .into_iter()
                .map(|(kind, count)| json!({ "type": piece_type_json(kind), "count": count }))
                .collect(),
        ),
        "Hand.count" => returns(json!(hand().count(piece_type_arg(arg(0))))),
        "Hand.set" => {
            let mut changed = hand();
            changed.set(piece_type_arg(arg(0)), int_arg(arg(1)));
            with_after(returns_nothing(), hand_json(&changed))
        }
        "Hand.add" => {
            let mut changed = hand();
            let count = changed.add(piece_type_arg(arg(0)), int_arg(arg(1)));
            with_after(returns(json!(count)), hand_json(&changed))
        }
        "Hand.reduce" => {
            let mut changed = hand();
            let count = changed.reduce(piece_type_arg(arg(0)), int_arg(arg(1)));
            with_after(returns(json!(count)), hand_json(&changed))
        }
        "Hand.forEach" => returns(
            hand()
                .iter()
                .map(|(kind, n)| json!([piece_type_json(kind), n]))
                .collect(),
        ),
        "Hand.sfenBlack" => returns(json!(hand().sfen_black())),
        "Hand.sfenWhite" => returns(json!(hand().sfen_white())),
        "Hand.formatSFEN" => returns(json!(hand().format_sfen_for(color_arg(arg(0))))),
        "static Hand.formatSFEN" => returns(json!(Hand::format_sfen(
            &hand_arg(arg(0)),
            &hand_arg(arg(1)),
        ))),
        "static Hand.isValidSFEN" => returns(json!(Hand::is_valid_sfen(str_arg(arg(0))))),
        "static Hand.parseSFEN" => returns(Hand::parse_sfen(str_arg(arg(0))).map_or(
            Value::Null,
            |(black, white)| json!({ "black": hand_json(&black), "white": hand_json(&white) }),
        )),
        "Hand.copyFrom" => {
            let mut changed = hand();
            changed.clone_from(&hand_arg(arg(0)));
            with_after(returns_nothing(), hand_json(&changed))
        }
        _ => return None,
    };
    Some(outcome)
}
