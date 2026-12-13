//! JS へ返す値のうち、`oxshogi` の型をそのまま書き出さないもの。版を借りた値（`Node<'_>`）を、版の外へ持ち出せる値に写す。

use oxshogi::{Color, MoveOrSpecialMove, Node, NodeId};
use serde::Serialize;
use serde_json::Value;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{JsError, JsValue};

/// ノードの値。tsshogi の `Node` のうち、開始局面から指し直さずに引ける欄を持つ。
///
/// 局面（`sfen`）と表示の文字列（`displayText`）は、引くたびに開始局面から指し直すので、ここに持たない。
/// 1本の手順の全部は `Record.lineThrough`、1つのノードは `Record.nodeSfen`・`Record.nodeDisplayText` で引く。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
// 利用者のデータの中の `null` を `undefined` にしないよう、無い値は `null` で書く。
#[tsify(hashmap_as_object, missing_as_null)]
pub struct NodeView {
    /// このノード。
    pub id: NodeId,
    /// 前のノード。開始局面のノードは持たない。
    pub prev: Option<NodeId>,
    /// 次のノードのうち最初の分岐。
    pub next: Option<NodeId>,
    /// 次の分岐（同じ親の、次の兄弟）。
    pub branch: Option<NodeId>,
    /// 手数。開始局面は 0。
    pub ply: usize,
    /// 分岐の番号。最初の分岐が 0。
    pub branch_index: usize,
    /// この手の後の手番。
    pub next_color: Color,
    /// 指し手か特殊な指し手。開始局面のノードは `{ type: "start" }`。
    #[serde(rename = "move")]
    pub recorded_move: MoveOrSpecialMove,
    /// この手が王手か。
    pub is_check: bool,
    /// コメント。
    pub comment: String,
    /// しおり。無ければ空の文字列。
    pub bookmark: String,
    /// 利用者のデータ。JSON で表せる値。
    #[tsify(type = "unknown")]
    pub custom_data: Option<Value>,
    /// この手の消費時間（ミリ秒）。
    pub elapsed_ms: f64,
    /// この手を指した側の合計の消費時間（ミリ秒）。
    pub total_elapsed_ms: f64,
    /// 消費時間を表示する文字列。
    pub time_text: String,
    /// 分岐を持つか（兄弟が2つ以上あるか）。
    pub has_branch: bool,
    /// 最初の分岐か。
    pub is_first_branch: bool,
    /// 最後の手か（次の手が無いか）。
    pub is_last_move: bool,
}

impl NodeView {
    pub(crate) fn of(node: Node<'_>) -> Self {
        Self {
            id: node.id(),
            prev: node.prev().map(|prev| prev.id()),
            next: node.next().map(|next| next.id()),
            branch: node.branch().map(|branch| branch.id()),
            ply: node.ply(),
            branch_index: node.branch_index(),
            next_color: node.next_color(),
            recorded_move: node.recorded_move().clone(),
            is_check: node.is_check(),
            comment: node.comment().to_owned(),
            bookmark: node.bookmark().to_owned(),
            custom_data: node.custom_data().cloned(),
            elapsed_ms: node.elapsed_ms(),
            total_elapsed_ms: node.total_elapsed_ms(),
            time_text: node.time_text(),
            has_branch: node.has_branch(),
            is_first_branch: node.is_first_branch(),
            is_last_move: node.is_last_move(),
        }
    }
}

/// `value` を JS の値にする。`Ts<T>` の `into_ts` と同じ。
pub(crate) fn to_js<T: Tsify + Serialize>(value: &T) -> Result<Ts<T>, JsError> {
    Ok(Ts::from_rust(value)?)
}

/// JS の値を `T` にする。
pub(crate) fn from_js<T>(value: &Ts<T>) -> Result<T, JsError>
where
    T: Tsify + serde::de::DeserializeOwned,
    T::JsType: Clone,
{
    Ok(value.to_rust()?)
}

/// JS の値を、JSON で表せる値にする。`undefined` と `null` は `None`。
///
/// 受けるのは null・真偽・有限の数・文字列・配列・素のオブジェクト（`Object.prototype` か `null` を親に持つ）だけ。
/// `Date`・`Map`・`NaN`・中の `undefined` などは、変換すると黙って別の値（`{}`・`null`）になるので、例外にする。
pub(crate) fn json_from_js(value: JsValue) -> Result<Option<Value>, JsError> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    check_json(&value, 0).map_err(|reason| {
        JsError::new(&format!("利用者のデータが JSON で表せる値でない: {reason}"))
    })?;
    serde_wasm_bindgen::from_value(value)
        .map(Some)
        .map_err(|error| JsError::new(&format!("利用者のデータを JSON の値にできない: {error}")))
}

// 循環した値を辿り続けないための、入れ子の深さの上限。
const MAX_JSON_DEPTH: usize = 128;

fn check_json(value: &JsValue, depth: usize) -> Result<(), String> {
    if depth > MAX_JSON_DEPTH {
        return Err(format!(
            "入れ子が {MAX_JSON_DEPTH} 段より深い（循環しているかもしれない）"
        ));
    }
    if value.is_null() || value.is_string() || value.as_bool().is_some() {
        return Ok(());
    }
    if let Some(number) = value.as_f64() {
        return if number.is_finite() {
            Ok(())
        } else {
            Err(format!("有限でない数 {number}"))
        };
    }
    if js_sys::Array::is_array(value) {
        return js_sys::Array::from(value)
            .iter()
            .try_for_each(|item| check_json(&item, depth + 1));
    }
    if value.is_object() && !value.is_function() {
        let object = js_sys::Object::from(value.clone());
        let prototype = js_sys::Object::get_prototype_of(value);
        // 素のオブジェクトの親は `null` か、別の realm でもよい `Object.prototype`（親が `null` で `hasOwnProperty` を持つ）。
        let plain = prototype.is_null()
            || (js_sys::Object::get_prototype_of(&prototype).is_null()
                && js_sys::Object::has_own(&prototype, &"hasOwnProperty".into()));
        if !plain {
            return Err(
                "素のオブジェクトでない値（Date・Map・クラスのインスタンスなど）".to_owned(),
            );
        }
        return js_sys::Object::values(&object)
            .iter()
            .try_for_each(|item| check_json(&item, depth + 1));
    }
    Err(format!(
        "JSON に無い種類の値 {}",
        value.js_typeof().as_string().unwrap_or_default()
    ))
}
