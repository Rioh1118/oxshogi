//! JS へ返す値のうち、`oxshogi` の型をそのまま書き出さないもの。版を借りた値（`Node<'_>`）を、版の外へ持ち出せる値に写す。

use oxshogi::{
    Color, ElapsedTotals, LineRow, MoveOrSpecialMove, Node, NodeId, NodePathNotFound,
    NodePathNotFoundKind, RecordMetadata, RecordMetadataKey,
};
use serde::Serialize;
use serde_json::Value;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{JsError, JsValue};

/// ノードの値。開始局面から指し直さずに引ける欄を持つ。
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
    /// 利用者のデータ。JSON で表せる値。無ければ `undefined`（キーを持たない）。`null` は値として持つ。
    #[serde(skip_serializing_if = "Option::is_none")]
    #[tsify(optional, type = "unknown")]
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
    pub(crate) fn of(node: Node<'_>, totals: &mut ElapsedTotals<'_>) -> Self {
        let total_elapsed_ms = totals.total_elapsed_ms(node);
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
            total_elapsed_ms,
            time_text: totals.time_text(node),
            has_branch: node.has_branch(),
            is_first_branch: node.is_first_branch(),
            is_last_move: node.is_last_move(),
        }
    }
}

/// 位置を探した結果。着けば `missing` が `null` で、`reached` が位置のノード。
#[derive(Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct FoundNode {
    /// 位置のノードか、着かなければ、経路の上で着いた一番深いノード。
    pub reached: NodeId,
    /// 着かなかった理由。着けば `null`。
    pub missing: Option<NodePathNotFoundKind>,
}

impl FoundNode {
    pub(crate) fn of(found: Result<Node<'_>, NodePathNotFound>) -> Self {
        match found {
            Ok(node) => Self {
                reached: node.id(),
                missing: None,
            },
            Err(error) => Self {
                reached: error.reached(),
                missing: Some(error.kind()),
            },
        }
    }
}

/// 1本の手順の1行（棋譜の一覧の1行）。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(hashmap_as_object, missing_as_null)]
pub struct LineRowView {
    /// ノードの値。
    pub node: NodeView,
    /// この手を指した後の局面の SFEN（手数は 1）。
    pub sfen: String,
    /// 手を表示する文字列（`☗７六歩`・`投了` など）。
    pub display_text: String,
}

impl LineRowView {
    pub(crate) fn of(row: &LineRow<'_>, totals: &mut ElapsedTotals<'_>) -> Self {
        Self {
            node: NodeView::of(row.node(), totals),
            sfen: row.position().sfen(),
            display_text: row.display_text(),
        }
    }
}

/// `value` を JS の値にする。`Ts<T>` の `into_ts` と同じ。
pub(crate) fn to_js<T: Tsify + Serialize>(value: &T) -> Result<Ts<T>, JsError> {
    Ok(Ts::from_rust(value)?)
}

/// JS の値を `T` にする。
///
/// 先に [`plain_copy`] で写すので、利用者のオブジェクトの getter や Proxy が投げても、例外にして返す。
///
/// # Errors
///
/// 写せないとき（getter や Proxy が投げた、入れ子が深すぎる）と、`T` の形でないとき。
pub(crate) fn from_js<T>(value: &Ts<T>) -> Result<T, JsError>
where
    T: Tsify + serde::de::DeserializeOwned,
    T::JsType: Clone,
{
    let copied = plain_copy(&value.js_value(), Accept::Any)
        .map_err(|reason| JsError::new(&format!("渡した値を読めない: {reason}")))?;
    Ok(Ts::<T>::new_unchecked(copied).to_rust()?)
}

/// JS の配列を `T` の並びにする。[`from_js`] と同じく、先に写してから読む。
///
/// 配列の引数を `Vec<T>` で受けると、wasm-bindgen の書き出す JS が要素を読む前に長さの分のメモリを確保し、要素を読む
/// getter や Proxy が投げると確保したメモリを返さない。
///
/// # Errors
///
/// 写せないとき（getter や Proxy が投げた、入れ子が深すぎる、長すぎる）と、`T` の並びの形でないとき。
pub(crate) fn vec_from_js<T: serde::de::DeserializeOwned>(
    value: &JsValue,
) -> Result<Vec<T>, JsError> {
    let copied = plain_copy(value, Accept::Any)
        .map_err(|reason| JsError::new(&format!("渡した値を読めない: {reason}")))?;
    Ok(serde_wasm_bindgen::from_value(copied)?)
}

/// JS の見出しを読み、見出しの約束（キーが重ならない、空の値を持たない）にそろえる。
///
/// 欄を [`RecordMetadata::set_standard_metadata`]・[`RecordMetadata::set_custom_metadata`] で前から順に入れ直す。
/// 同じキーが2つあれば、初めの位置に後の値が入り、空の値はキーを消す。
///
/// # Errors
///
/// [`from_js`] と同じ。
pub(crate) fn metadata_from_js(value: &Ts<RecordMetadata>) -> Result<RecordMetadata, JsError> {
    #[derive(serde::Deserialize)]
    struct Entries {
        standard: Vec<(RecordMetadataKey, String)>,
        custom: Vec<(String, String)>,
    }
    let copied = plain_copy(&value.js_value(), Accept::Any)
        .map_err(|reason| JsError::new(&format!("渡した値を読めない: {reason}")))?;
    let entries: Entries = serde_wasm_bindgen::from_value(copied)?;
    let mut metadata = RecordMetadata::new();
    for (key, value) in entries.standard {
        metadata.set_standard_metadata(key, value);
    }
    for (key, value) in entries.custom {
        metadata.set_custom_metadata(key, value);
    }
    Ok(metadata)
}

/// JS の値を、JSON で表せる値にする。`undefined` は `None`、`null` は JSON の `null`。
///
/// 受けるのは null・真偽・有限の数・文字列・配列・素のオブジェクト（`Object.prototype` か `null` を親に持つ）だけ。
/// `Date`・`Map`・`NaN`・中の `undefined` などは、変換すると黙って別の値（`{}`・`null`）になるので、例外にする。
pub(crate) fn json_from_js(value: JsValue) -> Result<Option<Value>, JsError> {
    if value.is_undefined() {
        return Ok(None);
    }
    let copied = plain_copy(&value, Accept::Json).map_err(|reason| {
        JsError::new(&format!("利用者のデータが JSON で表せる値でない: {reason}"))
    })?;
    serde_wasm_bindgen::from_value(copied)
        .map(Some)
        .map_err(|error| JsError::new(&format!("利用者のデータを JSON の値にできない: {error}")))
}

/// [`plain_copy`] が受ける値。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Accept {
    /// `T` の形に読む値。素のオブジェクトでないオブジェクトも、自分の列挙できる欄を写す（親から受け継いだ欄は写さない）。
    /// 関数・symbol・bigint は写さない。形は serde が見る。
    Any,
    /// JSON で表せる値だけ。
    Json,
}

// 循環した値を辿り続けないための、入れ子の深さの上限。
const MAX_DEPTH: usize = 128;

// 長さだけが大きい配列（疎な配列、長さを偽る Proxy）を辿り続けないための、配列の長さの上限。
const MAX_ARRAY_LENGTH: u32 = 1 << 24;

/// JS の値を、利用者のコードを呼ばない新しい配列と素のオブジェクトに写す。
///
/// 利用者の値は `Reflect` の関数（投げた例外を `Err` で返す）だけで辿る。WASM の中へ JS の例外が抜けると、
/// Rust の借用の印とスタックが戻らず、同じオブジェクトが使えなくなり、繰り返すとインスタンスが止まる（要件 17）。
/// 写した値は利用者のコードを呼ばないので、serde はそのまま読める。
fn plain_copy(value: &JsValue, accept: Accept) -> Result<JsValue, String> {
    copy_value(value, accept, 0)
}

fn copy_value(value: &JsValue, accept: Accept, depth: usize) -> Result<JsValue, String> {
    if depth > MAX_DEPTH {
        return Err(format!(
            "入れ子が {MAX_DEPTH} 段より深い（循環しているかもしれない）"
        ));
    }
    if value.is_null() || value.is_string() || value.as_bool().is_some() {
        return Ok(value.clone());
    }
    if value.is_undefined() {
        return match accept {
            Accept::Any => Ok(value.clone()),
            Accept::Json => Err("undefined".to_owned()),
        };
    }
    if let Some(number) = value.as_f64() {
        return match accept {
            Accept::Json if !number.is_finite() => Err(format!("有限でない数 {number}")),
            _ => Ok(value.clone()),
        };
    }
    if !value.is_object() || value.is_function() {
        // `T` の形に読む値では、関数・symbol・bigint は読まない欄の値として飛ばす（serde-wasm-bindgen も読まない欄は
        // 見ない）。読む欄にあれば、serde が無い値として扱う。
        if accept == Accept::Any {
            return Ok(JsValue::UNDEFINED);
        }
        return Err(format!(
            "JSON に無い種類の値 {}",
            value.js_typeof().as_string().unwrap_or_default()
        ));
    }
    let prototype = js_sys::Reflect::get_prototype_of(value).map_err(thrown)?;
    // 取り消した Proxy には Array.isArray も投げる（getPrototypeOf の罠の中で取り消すこともできる）。
    if is_array(value).map_err(thrown)? {
        return copy_array(value, accept, depth);
    }
    if accept == Accept::Json && !is_plain_prototype(&prototype)? {
        return Err("素のオブジェクトでない値（Date・Map・クラスのインスタンスなど）".to_owned());
    }
    copy_object(value, accept, depth)
}

fn copy_array(value: &JsValue, accept: Accept, depth: usize) -> Result<JsValue, String> {
    let length = js_sys::Reflect::get(value, &"length".into())
        .map_err(thrown)?
        .as_f64()
        .unwrap_or(0.0);
    if !(0.0..=f64::from(MAX_ARRAY_LENGTH)).contains(&length) {
        return Err(format!(
            "配列の長さ {length} が {MAX_ARRAY_LENGTH} を超える"
        ));
    }
    let copied = js_sys::Array::new();
    // 上で 0 以上 2^24 以下に絞った。
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    for index in 0..length as u32 {
        let item = js_sys::Reflect::get_u32(value, index).map_err(thrown)?;
        copied.push(&copy_value(&item, accept, depth + 1)?);
    }
    Ok(copied.into())
}

fn copy_object(value: &JsValue, accept: Accept, depth: usize) -> Result<JsValue, String> {
    let object = js_sys::Object::from(value.clone());
    let copied = js_sys::Object::new();
    for key in js_sys::Reflect::own_keys(value).map_err(thrown)?.iter() {
        if !key.is_string() {
            continue;
        }
        let descriptor =
            js_sys::Reflect::get_own_property_descriptor(&object, &key).map_err(thrown)?;
        if descriptor.is_undefined() {
            continue;
        }
        // 記述子は JS が作る新しい素のオブジェクトで、利用者のコードを呼ばない。
        let enumerable = js_sys::Reflect::get(&descriptor, &"enumerable".into()).map_err(thrown)?;
        if enumerable.as_bool() != Some(true) {
            continue;
        }
        let item = js_sys::Reflect::get(value, &key).map_err(thrown)?;
        js_sys::Reflect::set(&copied, &key, &copy_value(&item, accept, depth + 1)?)
            .map_err(thrown)?;
    }
    Ok(copied.into())
}

#[wasm_bindgen::prelude::wasm_bindgen]
extern "C" {
    // js_sys::Array::is_array は投げた例外を受けない。
    #[wasm_bindgen(js_namespace = Array, js_name = isArray, catch)]
    fn is_array(value: &JsValue) -> Result<bool, JsValue>;
}

/// 素のオブジェクトの親か。`null` か、別の realm でもよい `Object.prototype`（親が `null` で `hasOwnProperty` を持つ）。
fn is_plain_prototype(prototype: &js_sys::Object) -> Result<bool, String> {
    if prototype.is_null() {
        return Ok(true);
    }
    let grandparent = js_sys::Reflect::get_prototype_of(prototype).map_err(thrown)?;
    let own = js_sys::Reflect::get_own_property_descriptor(prototype, &"hasOwnProperty".into())
        .map_err(thrown)?;
    Ok(grandparent.is_null() && !own.is_undefined())
}

/// 利用者のコードが投げた値を、例外の文にする。
fn thrown(error: JsValue) -> String {
    let message = js_sys::Reflect::get(&error, &"message".into())
        .ok()
        .and_then(|message| message.as_string());
    format!(
        "読む途中で例外が投げられた: {}",
        message.or_else(|| error.as_string()).unwrap_or_default()
    )
}
