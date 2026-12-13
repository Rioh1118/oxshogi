//! 合流と切り出しの呼び出し（`data/tsshogi-calls/record-merge.json`、`tools/tsshogi/calls/record-merge.mjs`）。

use crate::codec::{do_move_option_arg, record_arg, record_json, returns, with_after};
use crate::record::{apply_step, observe};
use oxshogi::{Record, RecordCursor, RecordMergeError};
use serde_json::{json, Value};

pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let (mut record, _) = record_arg(this);
    let mut cursor = RecordCursor::new(&record);
    for step in this["steps"].as_array().unwrap() {
        let step = step.as_array().unwrap();
        apply_step(&mut cursor, &mut record, step[0].as_str()?, &step[1..])?;
    }
    let outcome = match call {
        "Record.merge" => {
            let (other, _) = record_arg(&args[0]);
            let merged = match record.merge(&mut cursor, &other) {
                Ok(_) => json!(true),
                Err(RecordMergeError::InitialPositionMismatch) => json!(false),
                Err(error) => json!({ "merge failed": format!("{error:?}") }),
            };
            with_after(returns(merged), observe_with_tree(&cursor, &record))
        }
        "Record.mergeIntoCurrentPosition" => {
            let (other, _) = record_arg(&args[0]);
            let option = do_move_option_arg(args.get(1));
            let counts = match record.merge_into_current_position(&mut cursor, &other, option) {
                Ok(counts) => json!({
                    "successCount": counts.success_count,
                    "skipCount": counts.skip_count,
                }),
                Err(error) => json!({ "merge failed": format!("{error:?}") }),
            };
            with_after(returns(counts), observe_with_tree(&cursor, &record))
        }
        "Record.getSubtree" => {
            let (subtree, subtree_cursor) = cursor.subtree(&record).unwrap();
            returns(observe_with_tree(&subtree_cursor, &subtree))
        }
        _ => return None,
    };
    Some(outcome)
}

fn observe_with_tree(cursor: &RecordCursor, record: &Record) -> Value {
    let mut observed = observe(cursor, record);
    observed["tree"] = record_json(record)["tree"].clone();
    observed
}
