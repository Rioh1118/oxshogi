use crate::codec::{move_arg, position_arg, returns};
use oxshogi::direction_modifier;
use serde_json::{json, Value};

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "getDirectionModifier" => returns(json!(direction_modifier(
            move_arg(&args[0]),
            &position_arg(&args[1])
        ))),
        _ => return None,
    };
    Some(outcome)
}
