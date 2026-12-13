use crate::codec::{
    color_arg, returns, returns_or_undefined, special_move_arg, special_move_json, str_arg,
};
use oxshogi::{csa_special_move_name, special_move_by_name};
use serde_json::{json, Value};

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "getSpecialMoveByName" => returns(special_move_json(&special_move_by_name(
            str_arg(&args[0]),
            color_arg(&args[1]),
        ))),
        "getCSASpecialMoveName" => returns_or_undefined(
            csa_special_move_name(&special_move_arg(&args[0]), color_arg(&args[1]))
                .map(|name| json!(name)),
        ),
        _ => return None,
    };
    Some(outcome)
}
