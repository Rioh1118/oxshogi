//! USEN の読み書きの呼び出し（`data/tsshogi-calls/record-usen.json`、`tools/tsshogi/calls/record-usen.mjs`）。

use crate::codec::{move_or_special_move_json, record_arg, returns, str_arg};
use crate::record::{apply_step, observe};
use oxshogi::{import_usen, InvalidUsenError, RecordCursor};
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
            let (usen, branch_index) = as_tsshogi_writes(&usen, branch_index);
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

/// `static Record.newByUSEN` の結果を縮めた値（`calls/record-usen.mjs` の `observeRead`）。読めた棋譜は今の手から引いた値と、
/// 欄の番号と手数が 0 の読みでは手の木（開始局面と、ノードごとの親の添字と手）。
fn read_usen_json(usen: &str, branch_index: usize, ply: usize) -> Value {
    let (imported, cursor) = match import_usen(usen, branch_index, ply) {
        Ok(read) => read,
        // DIFF-026: `.` の無い欄で、tsshogi は TypeError を投げる。正解の投げたエラーと比べる。
        Err(InvalidUsenError::MissingMoves) => {
            return json!({ "throws": {
                "name": "TypeError",
                "message": "Cannot read properties of undefined (reading 'length')",
            } })
        }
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

/// DIFF-025: Rust の書いた USEN と欄の番号を、tsshogi の書き方に読み替える。tsshogi は、手順の欄を替えるかを、最後に
/// 足した指し手（特殊な指し手は数えない）の手数の次から続くかで決め、終わりの字は最後に見た特殊な指し手の字を持ち越して
/// 書く。Rust の欄の始まりの手数が、それまでの最後の指し手の手数と同じなら、tsshogi はその欄を前の欄に続ける。
fn as_tsshogi_writes(usen: &str, branch_index: usize) -> (String, usize) {
    let mut sections = usen.split('~');
    let mut written = sections.next().unwrap().to_owned();
    let mut moves = String::from("0.");
    let mut end_mark = "";
    let mut last_move_ply = 0;
    let mut pushed = 0;
    let mut current_section = 0;
    for (index, section) in sections.enumerate() {
        let mut parts = section.split('.');
        let start: usize = parts.next().unwrap().parse().unwrap();
        let section_moves = parts.next().unwrap();
        let mark = parts.next().unwrap();
        if index > 0 && start != last_move_ply {
            written.push_str(&format!("~{moves}.{end_mark}"));
            moves = format!("{start}.");
            pushed += 1;
        }
        if index == branch_index {
            current_section = pushed;
        }
        moves.push_str(section_moves);
        if !section_moves.is_empty() {
            last_move_ply = start + section_moves.len() / 3;
        }
        if !mark.is_empty() {
            end_mark = mark;
        }
    }
    written.push_str(&format!("~{moves}.{end_mark}"));
    (written, current_section)
}
