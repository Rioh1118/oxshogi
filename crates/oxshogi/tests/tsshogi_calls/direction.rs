use crate::codec::{
    direction_arg, direction_json, int_arg, move_type_json, name_of, piece_arg, returns,
    returns_or_undefined, DIRECTION_NAMES,
};
use oxshogi::{
    direction_to_h_direction, direction_to_v_direction, movable_directions, resolve_move_type,
    reverse_direction, vector_to_direction_and_distance, HDirection, VDirection, DIRECTIONS,
    DIRECTION_TO_DELTA_MAP,
};
use serde_json::{json, Map, Value};

/// `direction.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, _this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let outcome = match call {
        "reverseDirection" => returns(direction_json(reverse_direction(direction_arg(arg(0))))),
        "directions" => returns(DIRECTIONS.map(direction_json).into()),
        "movableDirections" => returns(
            movable_directions(piece_arg(arg(0)))
                .into_iter()
                .map(direction_json)
                .collect(),
        ),
        "resolveMoveType" => returns_or_undefined(
            resolve_move_type(piece_arg(arg(0)), direction_arg(arg(1))).map(move_type_json),
        ),
        "directionToDeltaMap" => returns(
            DIRECTIONS
                .iter()
                .map(|&direction| {
                    let (x, y) = DIRECTION_TO_DELTA_MAP[direction];
                    (
                        name_of(&DIRECTION_NAMES, direction).to_owned(),
                        json!({ "x": x, "y": y }),
                    )
                })
                .collect::<Map<_, _>>()
                .into(),
        ),
        "vectorToDirectionAndDistance" => returns(
            match vector_to_direction_and_distance(int_arg(arg(0)), int_arg(arg(1))) {
                Some((direction, distance)) => {
                    json!({ "direction": direction_json(direction), "distance": distance, "ok": true })
                }
                None => json!({ "direction": "", "distance": 0, "ok": false }),
            },
        ),
        "directionToVDirection" => returns(json!(
            match direction_to_v_direction(direction_arg(arg(0))) {
                VDirection::Up => "up",
                VDirection::None => "none",
                VDirection::Down => "down",
            }
        )),
        "directionToHDirection" => returns(json!(
            match direction_to_h_direction(direction_arg(arg(0))) {
                HDirection::Left => "left",
                HDirection::None => "none",
                HDirection::Right => "right",
            }
        )),
        _ => return None,
    };
    Some(outcome)
}
