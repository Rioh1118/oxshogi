use crate::codec::{
    color_json, do_move_option_arg, error_json, metadata_arg, metadata_json, metadata_key_arg,
    metadata_key_json, move_or_special_move_arg, move_or_special_move_json, number_json,
    position_arg, position_json, record_arg, record_json, returns, returns_or_undefined, str_arg,
    with_after, RECORD_METADATA_KEY_NAMES,
};
use oxshogi::{
    black_player_name, black_player_name_prefer_short, export_jkf_string, import_usi,
    next_color_from_usi, white_player_name, white_player_name_prefer_short, InvalidUsiRecordError,
    Node, NodeId, NodeMut, Record, RecordCursor, RecordEditError, RecordMetadata, UsiFormatOptions,
};
use serde_json::{json, Map, Value};

pub(crate) fn call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let arg = |i: usize| &args[i];
    let metadata = || metadata_arg(this);
    let name = |found: Option<&str>| returns_or_undefined(found.map(|name| json!(name)));
    let outcome = match call {
        "RecordMetadataKey" => returns(
            RECORD_METADATA_KEY_NAMES
                .iter()
                .map(|&(_, key, name)| (key.to_owned(), json!(name)))
                .collect::<Map<_, _>>()
                .into(),
        ),
        "getBlackPlayerName" => name(black_player_name(&metadata_arg(arg(0)))),
        "getWhitePlayerName" => name(white_player_name(&metadata_arg(arg(0)))),
        "getBlackPlayerNamePreferShort" => {
            name(black_player_name_prefer_short(&metadata_arg(arg(0))))
        }
        "getWhitePlayerNamePreferShort" => {
            name(white_player_name_prefer_short(&metadata_arg(arg(0))))
        }
        "RecordMetadata.constructor" => returns(metadata_json(&RecordMetadata::new())),
        "static Record.newByUSI" => returns(read_usi_json(str_arg(arg(0)))),
        "getNextColorFromUSI" => returns(color_json(next_color_from_usi(str_arg(arg(0))))),
        "RecordMetadata.standardMetadataKeys" => returns(
            metadata()
                .standard_metadata_keys()
                .map(metadata_key_json)
                .collect(),
        ),
        "RecordMetadata.getStandardMetadata" => {
            name(metadata().standard_metadata(metadata_key_arg(arg(0))))
        }
        "RecordMetadata.setStandardMetadata" => {
            let mut changed = metadata();
            changed.set_standard_metadata(metadata_key_arg(arg(0)), str_arg(arg(1)));
            with_after(json!({ "undefined": true }), metadata_json(&changed))
        }
        "RecordMetadata.customMetadataKeys" => returns(
            metadata()
                .custom_metadata_keys()
                .map(|key| json!(key))
                .collect(),
        ),
        "RecordMetadata.getCustomMetadata" => name(metadata().custom_metadata(str_arg(arg(0)))),
        "RecordMetadata.setCustomMetadata" => {
            let mut changed = metadata();
            changed.set_custom_metadata(str_arg(arg(0)), str_arg(arg(1)));
            with_after(json!({ "undefined": true }), metadata_json(&changed))
        }
        _ => return record_call(call, this, args),
    };
    Some(outcome)
}

/// 棋譜とノードの呼び出し。ノードは、正解の並び（tsshogi の forEach の順）の添字で書く。
fn record_call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    if this.get("steps").is_some() {
        return cursor_call(call, this, args);
    }
    let arg = |i: usize| &args[i];
    let outcome = match call {
        "Record.constructor" => returns(record_json(&match args.first() {
            None => Record::default(),
            Some(position) => Record::new(position_arg(position)),
        })),
        "Record.metadata" => returns(metadata_json(record_arg(this).0.metadata())),
        "set Record.metadata" => {
            let (mut changed, _) = record_arg(this);
            changed.set_metadata(metadata_arg(arg(0)));
            with_after(json!({ "undefined": true }), record_json(&changed))
        }
        "Record.initialPosition" => returns(position_json(record_arg(this).0.initial_position())),
        "Record.first" => {
            let (record, ids) = record_arg(this);
            returns(index_json(&ids, Some(record.first())))
        }
        "Record.clear" => {
            let (mut changed, _) = record_arg(this);
            changed.clear(args.first().map(position_arg));
            with_after(json!({ "undefined": true }), record_json(&changed))
        }
        "Record.bookmarks" => returns(json!(record_arg(this).0.bookmarks())),
        "Record.forEach" => {
            let (record, ids) = record_arg(this);
            returns(
                record
                    .iter()
                    .map(|node| index_json(&ids, Some(node)))
                    .collect(),
            )
        }
        "Node.prev" => each_node(this, |node, ids| index_json(ids, node.prev())),
        "Node.next" => each_node(this, |node, ids| index_json(ids, node.next())),
        "Node.branch" => each_node(this, |node, ids| index_json(ids, node.branch())),
        "Node.comment" => each_node(this, |node, _| json!(node.comment())),
        "set Node.comment" => set_node(this, args, |node, value| node.set_comment(str_arg(value))),
        "Node.bookmark" => each_node(this, |node, _| json!(node.bookmark())),
        "set Node.bookmark" => {
            set_node(this, args, |node, value| node.set_bookmark(str_arg(value)))
        }
        "Node.customData" => each_node(this, |node, _| {
            node.custom_data()
                .cloned()
                .unwrap_or_else(|| json!({ "undefined": true }))
        }),
        "set Node.customData" => set_node(this, args, |node, value| {
            node.set_custom_data(Some(value.clone()))
        }),
        "Node.setElapsedMs" => {
            let (mut changed, ids) = record_arg(this);
            let id = ids[arg(0).as_u64().unwrap() as usize];
            changed
                .node_mut(id)
                .unwrap()
                .set_elapsed_ms(arg(1).as_f64().unwrap());
            let totals: Vec<Value> = changed
                .iter()
                .map(|node| number_json(node.total_elapsed_ms()))
                .collect();
            let mut after = record_json(&changed);
            after["totalElapsedMs"] = json!(totals);
            with_after(json!({ "undefined": true }), after)
        }
        "Node.ply" => each_node(this, |node, _| json!(node.ply())),
        "Node.branchIndex" => each_node(this, |node, _| json!(node.branch_index())),
        "Node.nextColor" => each_node(this, |node, _| color_json(node.next_color())),
        "Node.move" => each_node(this, |node, _| {
            move_or_special_move_json(node.recorded_move())
        }),
        "Node.isCheck" => each_node(this, |node, _| json!(node.is_check())),
        "Node.sfen" => each_node(this, |node, _| json!(node.sfen())),
        "Node.displayText" => each_node(this, |node, _| json!(node.display_text())),
        "Node.timeText" => each_node(this, |node, _| json!(node.time_text())),
        "Node.hasBranch" => each_node(this, |node, _| json!(node.has_branch())),
        "Node.isFirstBranch" => each_node(this, |node, _| json!(node.is_first_branch())),
        "Node.isLastMove" => each_node(this, |node, _| json!(node.is_last_move())),
        "Node.elapsedMs" => each_node(this, |node, _| number_json(node.elapsed_ms())),
        "Node.totalElapsedMs" => each_node(this, |node, _| number_json(node.total_elapsed_ms())),
        _ => return None,
    };
    Some(outcome)
}

/// ノードを、正解の並びの添字で書く。無ければ `null`。
fn index_json(ids: &[NodeId], node: Option<Node>) -> Value {
    node.map_or(Value::Null, |node| {
        json!(ids.iter().position(|id| *id == node.id()).unwrap())
    })
}

/// 全部のノードの値を、正解の並びの順に配列で返す。
fn each_node(this: &Value, read: impl Fn(Node, &[NodeId]) -> Value) -> Value {
    let (record, ids) = record_arg(this);
    returns(
        ids.iter()
            .map(|id| read(record.node(*id).unwrap(), &ids))
            .collect(),
    )
}

/// 引数のノードの添字に値を書き、書いた後の木を返す。
fn set_node(this: &Value, args: &[Value], set: impl Fn(&mut NodeMut, &Value)) -> Value {
    let (mut changed, ids) = record_arg(this);
    let id = ids[args[0].as_u64().unwrap() as usize];
    set(&mut changed.node_mut(id).unwrap(), &args[1]);
    with_after(json!({ "undefined": true }), record_json(&changed))
}

/// 今の手と編集の呼び出し。`this` の棋譜で `RecordCursor::new` から `steps` の操作の列を流した後に、呼び出しを行う。
/// 操作の呼び出しは、操作の後に今の手から引いた値を `after` に書く（`tools/tsshogi/calls/record-cursor.mjs` の `observe`）。
/// 編集の呼び出しは、棋譜の USI と JKF も足す（`tools/tsshogi/calls/record-edit.mjs` の `observeEdit`）。
fn cursor_call(call: &str, this: &Value, args: &[Value]) -> Option<Value> {
    let (mut record, _) = record_arg(this);
    let mut cursor = RecordCursor::new(&record);
    for step in this["steps"].as_array().unwrap() {
        let step = step.as_array().unwrap();
        apply_step(
            &mut cursor,
            &mut record,
            step[0].as_str().unwrap(),
            &step[1..],
        )?;
    }
    let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
    let index = |id: NodeId| index_json(&ids, record.node(id));
    let nodes =
        |nodes: Vec<Node>| -> Value { nodes.into_iter().map(|node| index(node.id())).collect() };
    let outcome = match call {
        "Record.current" => returns(index(cursor.current())),
        "Record.position" => returns(position_json(cursor.position())),
        "Record.sfen" => returns(json!(cursor.sfen())),
        "Record.moves" => returns(nodes(cursor.moves(&record).unwrap())),
        "Record.movesBefore" => returns(nodes(cursor.moves_before(&record).unwrap())),
        "Record.length" => returns(json!(cursor.length(&record).unwrap())),
        "Record.branchBegin" => returns(index(cursor.branch_begin(&record).unwrap().id())),
        "Record.usi" => returns(json!(cursor.usi(&record).unwrap())),
        "Record.getUSI" => returns(json!(cursor
            .usi_with_options(&record, &usi_options_arg(args.first()))
            .unwrap())),
        "Node.activeBranch" => returns(
            ids.iter()
                .map(|id| json!(cursor.is_active_branch(record.node(*id).unwrap())))
                .collect(),
        ),
        "Record.repetition" => returns(json!(cursor.is_repetition())),
        "Record.getRepetitionCount" => {
            returns(json!(cursor.repetition_count(&position_arg(&args[0]))))
        }
        "Record.perpetualCheck" => {
            returns(cursor.perpetual_check().map_or(Value::Null, color_json))
        }
        _ => {
            let name = call.strip_prefix("Record.")?;
            let previous = record.clone();
            let before = record_json(&previous);
            let outcome = apply_step(&mut cursor, &mut record, name, args)?;
            if !EDIT_NAMES.contains(&name) {
                return Some(with_after(outcome, observe(&cursor, &record)));
            }
            // 要件 7: 編集は、複製しておいた前の版を変えない。
            if record_json(&previous) != before {
                return Some(json!({ "previous version changed": name }));
            }
            with_after(outcome, observe_edit(&cursor, &record))
        }
    };
    Some(outcome)
}

/// 編集の操作。tsshogi の `Record` の名前。
pub(crate) const EDIT_NAMES: [&str; 5] = [
    "append",
    "swapWithNextBranch",
    "swapWithPreviousBranch",
    "removeCurrentMove",
    "removeNextMove",
];

/// 操作1つを Rust で行い、正解と同じ形の結果を返す。ノードの添字は、操作の前の棋譜の forEach の順。
///
/// tsshogi が何も返さない `goto`・`resetAllBranchSelection` は `undefined` と書き、Rust の戻り値が意味（`goto` は着いたか、
/// `resetAllBranchSelection` は版が今のノードを持つか）と食い違えば、その食い違いを結果に書いて違いにする。編集は、
/// tsshogi が偽を返す所で、Rust がその理由のエラーを返せば `false` と書き、別の理由なら理由を結果に書いて違いにする。
/// 編集の並べ替えと後続の消去は、tsshogi と同じく今の手に当てる。知らない操作は `None`。
pub(crate) fn apply_step(
    cursor: &mut RecordCursor,
    record: &mut Record,
    name: &str,
    args: &[Value],
) -> Option<Value> {
    let arg = args.first();
    let index_arg = || arg.unwrap().as_u64().unwrap() as usize;
    let current = cursor.current();
    let edited = |result: Result<(), RecordEditError>, refused: RecordEditError| match result {
        Ok(()) => returns(json!(true)),
        Err(error) if error == refused => returns(json!(false)),
        Err(error) => json!({ "edit failed": format!("{error:?}") }),
    };
    let moved = match name {
        "goBack" => cursor.go_back(record),
        "goForward" => cursor.go_forward(record),
        "goto" => {
            let ply = index_arg();
            let reached = cursor.goto(record, ply);
            let at = record.node(cursor.current()).unwrap().ply();
            return Some(if reached == (at == ply) {
                json!({ "undefined": true })
            } else {
                json!({ "goto returned": reached, "ply": at })
            });
        }
        "gotoNode" => {
            let target = if arg.unwrap().get("otherRecord").is_some() {
                Record::default().first().id()
            } else {
                record.iter().nth(index_arg()).unwrap().id()
            };
            cursor.goto_node(record, target)
        }
        "switchBranchByIndex" | "_switchBranchByIndex" => {
            cursor.switch_branch_by_index(record, index_arg())
        }
        "resetAllBranchSelection" => {
            return Some(if cursor.reset_all_branch_selection(record) {
                json!({ "undefined": true })
            } else {
                json!({ "resetAllBranchSelection returned": false })
            });
        }
        "jumpToBookmark" => cursor.jump_to_bookmark(record, str_arg(arg.unwrap())),
        "append" => {
            let result = record.append(
                cursor,
                move_or_special_move_arg(arg.unwrap()),
                do_move_option_arg(args.get(1)),
            );
            return Some(edited(result, RecordEditError::InvalidMove));
        }
        "swapWithNextBranch" => {
            let result = record.swap_with_next_branch(current, cursor);
            return Some(edited(result, RecordEditError::NoNextBranch));
        }
        "swapWithPreviousBranch" => {
            let result = record.swap_with_previous_branch(current, cursor);
            return Some(edited(result, RecordEditError::NoPreviousBranch));
        }
        "removeCurrentMove" => {
            let result = record.remove_current_move(cursor);
            return Some(edited(result, RecordEditError::NoNextMove));
        }
        "removeNextMove" => {
            let result = record.remove_next_move(current);
            return Some(edited(result, RecordEditError::NoNextMove));
        }
        "setBookmark" | "setComment" | "setElapsedMs" => {
            let mut node = record.node_mut(current).unwrap();
            match name {
                "setBookmark" => node.set_bookmark(str_arg(arg.unwrap())),
                "setComment" => node.set_comment(str_arg(arg.unwrap())),
                _ => node.set_elapsed_ms(arg.unwrap().as_f64().unwrap()),
            }
            return Some(json!({ "undefined": true }));
        }
        _ => return None,
    };
    Some(returns(json!(moved)))
}

/// 操作の後に今の手から引く値。手順は長さと末端のノード、分岐の選択は最初の分岐と違うノードの添字だけ。
pub(crate) fn observe(cursor: &RecordCursor, record: &Record) -> Value {
    let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
    let index = |node: Node| index_json(&ids, Some(node));
    let moves = cursor.moves(record).unwrap();
    json!({
        "current": index(record.node(cursor.current()).unwrap()),
        "sfen": cursor.sfen(),
        "moves": moves.len(),
        "movesLast": index(*moves.last().unwrap()),
        "movesBefore": cursor.moves_before(record).unwrap().len(),
        "length": cursor.length(record).unwrap(),
        "branchBegin": index(cursor.branch_begin(record).unwrap()),
        "activeBranch": active_branch_json(cursor, record),
    })
}

/// 編集の後に引く値。今の手の値に、棋譜の USI と JKF を足す。
fn observe_edit(cursor: &RecordCursor, record: &Record) -> Value {
    let mut observed = observe(cursor, record);
    add_current_flags(&mut observed, cursor, record);
    observed["usi"] = json!(usi_json(cursor, record));
    observed["jkf"] = json!(export_jkf_string(record));
    observed
}

/// 今のノードの王手と次の手番（`tools/tsshogi/calls/record-edit.mjs` の `currentFlags`）。版が今のノードを持たなければ足さない。
pub(crate) fn add_current_flags(observed: &mut Value, cursor: &RecordCursor, record: &Record) {
    if let Some(current) = record.node(cursor.current()) {
        observed["isCheck"] = json!(current.is_check());
        observed["nextColor"] = color_json(current.next_color());
    }
}

/// 分岐の選択のうち、最初の分岐と違うノードの添字（forEach の順）。
pub(crate) fn active_branch_json(cursor: &RecordCursor, record: &Record) -> Value {
    let found: Vec<usize> = record
        .iter()
        .enumerate()
        .filter(|(_, node)| cursor.is_active_branch(*node) != node.is_first_branch())
        .map(|(at, _)| at)
        .collect();
    json!(found)
}

/// tsshogi の `Record.getUSI()`（選択肢なし）。
pub(crate) fn usi_json(cursor: &RecordCursor, record: &Record) -> Value {
    json!(cursor.usi(record).unwrap())
}

/// tsshogi の `USIFormatOptions`。無ければ既定。書いていない値は偽（`startpos` は真）。
fn usi_options_arg(json: Option<&Value>) -> UsiFormatOptions {
    let flag = |name: &str| json.and_then(|json| json[name].as_bool());
    UsiFormatOptions {
        startpos: flag("startpos").unwrap_or(true),
        resign: flag("resign").unwrap_or(false),
        rep_draw: flag("repDraw").unwrap_or(false),
        draw: flag("draw").unwrap_or(false),
        timeout: flag("timeout").unwrap_or(false),
        interrupt: flag("break").unwrap_or(false),
        win: flag("win").unwrap_or(false),
        all_moves: flag("allMoves").unwrap_or(false),
    }
}

/// `static Record.newByUSI` の結果を縮めた値（`tools/tsshogi/calls/record-usi.mjs` の `observeRead`）。読めた棋譜は、
/// 全部の手と特殊な指し手の語を書いた USI、最後の手の局面の SFEN と手数。tsshogi の返す棋譜は今の手が最後の手にあり、
/// Rust は `RecordCursor::goto` で末端へ進めて同じ所にする。
fn read_usi_json(data: &str) -> Value {
    let record = match import_usi(data) {
        Ok(imported) => imported.record,
        Err(InvalidUsiRecordError::Usi(error)) => {
            return error_json("InvalidUSIError", error.to_string(), error.data())
        }
        Err(InvalidUsiRecordError::Move(error)) => {
            return error_json("InvalidMoveError", error.to_string(), error.data())
        }
    };
    let mut cursor = RecordCursor::new(&record);
    cursor.goto(&record, usize::MAX);
    let everything = UsiFormatOptions {
        resign: true,
        rep_draw: true,
        draw: true,
        timeout: true,
        interrupt: true,
        win: true,
        all_moves: true,
        ..UsiFormatOptions::default()
    };
    json!({
        "usi": cursor.usi_with_options(&record, &everything).unwrap(),
        "sfen": cursor.sfen(),
        "ply": record.node(cursor.current()).unwrap().ply(),
    })
}
