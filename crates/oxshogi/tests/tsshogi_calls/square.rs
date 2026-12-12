use crate::codec::{
    direction_arg, direction_or_empty, int_arg, returns, square_arg, square_json, str_arg, usi_json,
};
use oxshogi::Square;
use serde_json::{json, Value};

/// `square.json` の呼び出し1つを Rust で行い、正解と同じ形（`returns` か `undefined`）で返す。
/// 知らない名前の呼び出しは `None`。
pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let square = || square_arg(this);
    let outcome = match call {
        "Square.constructor" => returns(square_json(Square::new(int_arg(arg(0)), int_arg(arg(1))))),
        "Square.file" => returns(json!(square().file())),
        "set Square.file" => {
            let mut changed = square();
            changed.set_file(int_arg(arg(0)));
            returns(square_json(changed))
        }
        "Square.rank" => returns(json!(square().rank())),
        "set Square.rank" => {
            let mut changed = square();
            changed.set_rank(int_arg(arg(0)));
            returns(square_json(changed))
        }
        "Square.x" => returns(json!(square().x())),
        "Square.y" => returns(json!(square().y())),
        "Square.index" => returns(json!(square().index())),
        "Square.opposite" => returns(square_json(square().opposite())),
        "Square.neighbor(direction)" => {
            returns(square_json(square().neighbor(direction_arg(arg(0)))))
        }
        "Square.neighbor(dx, dy)" => returns(square_json(
            square().neighbor_by_offset(int_arg(arg(0)), int_arg(arg(1))),
        )),
        "Square.directionTo" => returns(direction_or_empty(
            square().direction_to(square_arg(arg(0))),
        )),
        "Square.valid" => returns(json!(square().is_valid())),
        // tsshogi の `equals(null)` は、Rust では `Some(square) == None`。
        "Square.equals" => {
            let other = (!arg(0).is_null()).then(|| square_arg(arg(0)));
            returns(json!(Some(square()) == other))
        }
        "static Square.newByXY" => returns(square_json(Square::from_xy(
            int_arg(arg(0)),
            int_arg(arg(1)),
        ))),
        "static Square.newByIndex" => returns(square_json(Square::from_index(int_arg(arg(0))))),
        "static Square.all" => returns(Square::ALL.map(square_json).into()),
        "Square.sfen" => returns(usi_json(square().sfen())),
        "Square.usi" => returns(usi_json(square().usi())),
        "static Square.parseSFENSquare" => {
            returns(Square::parse_sfen_square(str_arg(arg(0))).map_or(Value::Null, square_json))
        }
        "static Square.newByUSI" => {
            returns(Square::from_usi(str_arg(arg(0))).map_or(Value::Null, square_json))
        }
        _ => return None,
    };
    Some(outcome)
}
