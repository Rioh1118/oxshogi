use crate::codec::{number_arg, returns};
use oxshogi::__private::{
    milliseconds_to_hhmmss, milliseconds_to_mss, seconds_to_hhmmss, seconds_to_mss,
};
use serde_json::{json, Value};

pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let convert = match call {
        "millisecondsToHHMMSS" => milliseconds_to_hhmmss,
        "millisecondsToMSS" => milliseconds_to_mss,
        "secondsToHHMMSS" => seconds_to_hhmmss,
        "secondsToMSS" => seconds_to_mss,
        _ => return None,
    };
    Some(returns(json!(convert(number_arg(&args[0])))))
}
