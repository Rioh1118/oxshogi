use crate::codec::{
    color_json, metadata_arg, metadata_json, metadata_key_arg, metadata_key_json,
    move_or_special_move_json, number_json, position_arg, position_json, record_arg, record_json,
    returns, returns_or_undefined, str_arg, with_after, RECORD_METADATA_KEY_NAMES,
};
use oxshogi::{
    black_player_name, black_player_name_prefer_short, white_player_name,
    white_player_name_prefer_short, Node, NodeId, NodeMut, Record, RecordMetadata,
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
