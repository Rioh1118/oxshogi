//! USEN の読み書きの呼び出し（`data/expected/calls/record-usen.json`）。

use crate::codec::{move_or_special_move_json, record_arg, returns, str_arg};
use crate::record::{apply_step, observe};
use oxshogi::{import_usen, RecordCursor};
use serde_json::{json, Value};

pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let outcome = match call {
        "Record.usen" => {
            let (mut record, _) = record_arg(this);
            let mut cursor = RecordCursor::new(&record);
            for step in this["steps"].as_array().unwrap() {
                let step = step.as_array().unwrap();
                apply_step(&mut cursor, &mut record, step[0].as_str()?, &step[1..])?;
            }
            let (usen, branch_index) = cursor.usen(&record).unwrap();
            returns(json!([usen, branch_index]))
        }
        "static Record.newByUSEN" => read_usen_json(
            str_arg(&args[0]),
            args[1].as_u64().unwrap() as usize,
            args[2].as_u64().unwrap() as usize,
        ),
        _ => return None,
    };
    Some(outcome)
}

/// `static Record.newByUSEN` の結果を縮めた値。読めた棋譜は今の手から引いた値と、
/// 欄の番号と手数が 0 の読みでは手の木（開始局面と、ノードごとの親の添字と手）。
fn read_usen_json(usen: &str, branch_index: usize, ply: usize) -> Value {
    let (imported, cursor) = match import_usen(usen, branch_index, ply) {
        Ok(read) => read,
        Err(error) => return returns(json!({ "name": "Error", "message": error.to_string() })),
    };
    let record = &imported.record;
    let mut observed = json!({ "cursor": observe(&cursor, record) });
    if branch_index == 0 && ply == 0 {
        let ids: Vec<_> = record.iter().map(|node| node.id()).collect();
        let index = |node: oxshogi::Node| ids.iter().position(|id| *id == node.id()).unwrap();
        let nodes: Vec<Value> = record
            .iter()
            .skip(1)
            .map(|node| {
                json!([
                    index(node.prev().unwrap()),
                    move_or_special_move_json(node.recorded_move())
                ])
            })
            .collect();
        observed["tree"] = json!({
            "initialPosition": record.initial_position().sfen(),
            "nodes": nodes,
        });
    }
    returns(observed)
}
