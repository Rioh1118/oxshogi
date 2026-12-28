//! JavaScript に返す値の型と、受け取った値の変換。

use oxshogi::{
    Color, ElapsedTotals, LineRow, MoveOrSpecialMove, Node, NodeId, NodePathNotFound,
    NodePathNotFoundKind, RecordMetadata, RecordMetadataKey,
};
use serde::Serialize;
use serde_json::Value;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{JsError, JsValue};

/// 棋譜のノードの内容。
///
/// 局面と指し手の表記は、開始局面から指し直すため含まない。`Record.lineThrough`、`Record.nodeSfen`、
/// `Record.nodeDisplayText` で得る。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(hashmap_as_object, missing_as_null)]
pub struct NodeView {
    /// 識別子。
    pub id: NodeId,
    /// 前の手のノード。最初のノードなら `null`。
    pub prev: Option<NodeId>,
    /// 次の手のうち、最初の分岐のノード。なければ `null`。
    pub next: Option<NodeId>,
    /// 同じ局面から指した、次の分岐のノード。なければ `null`。
    pub branch: Option<NodeId>,
    /// 手数。最初のノードは 0。
    pub ply: usize,
    /// 同じ局面から指した手の中での番号。最初の分岐と、最初のノードは 0。
    pub branch_index: usize,
    /// この手を指した後の手番。
    pub next_color: Color,
    /// 指し手または特殊な指し手。最初のノードは `{ type: "start" }`。
    #[serde(rename = "move")]
    pub recorded_move: MoveOrSpecialMove,
    /// 王手なら `true`。
    pub is_check: bool,
    /// コメント。なければ空の文字列。
    pub comment: String,
    /// しおりの名前。なければ空の文字列。
    pub bookmark: String,
    /// ライブラリの利用者が付けたデータ。なければ、このキーを持たない。`null` は値として扱う。
    #[serde(skip_serializing_if = "Option::is_none")]
    #[tsify(optional, type = "unknown")]
    pub custom_data: Option<Value>,
    /// この手の消費時間（ミリ秒）。
    pub elapsed_ms: f64,
    /// この手を指した側の、この手までの消費時間の合計（ミリ秒）。
    pub total_elapsed_ms: f64,
    /// この手の消費時間と合計の消費時間。`M:SS / HH:MM:SS` の形で書く。
    pub time_text: String,
    /// 同じ局面から指した手が他にもあれば `true`。
    pub has_branch: bool,
    /// 最初の分岐なら `true`。最初のノードも `true` になる。
    pub is_first_branch: bool,
    /// この後に指し手がなければ `true`。特殊な指し手は、指し手として数えない。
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

/// `Record.findNode` の結果。
#[derive(Serialize, Tsify)]
#[tsify(missing_as_null)]
pub struct FoundNode {
    /// 位置のノード。見つからなければ、位置に沿って進めた最後のノード。
    pub reached: NodeId,
    /// 進めなくなった理由。見つかれば `null`。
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

/// 手順の1行。
#[derive(Serialize, Tsify)]
#[serde(rename_all = "camelCase")]
#[tsify(hashmap_as_object, missing_as_null)]
pub struct LineRowView {
    /// ノードの内容。
    pub node: NodeView,
    /// この手を指した後の局面の SFEN。手数の欄は 1 になる。
    pub sfen: String,
    /// 手の日本語の表記（`☗７六歩`、`投了`）。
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

pub(crate) use crate::packed::{seq_to_js, to_js};

/// JavaScript の値を `T` にする。[`plain_copy`] で複製してから読む。
pub(crate) fn from_js<T>(value: &Ts<T>) -> Result<T, JsError>
where
    T: Tsify + serde::de::DeserializeOwned,
    T::JsType: Clone,
{
    let copied = plain_copy(&value.js_value(), Accept::Any)
        .map_err(|reason| JsError::new(&format!("渡した値を読めない: {reason}")))?;
    Ok(Ts::<T>::new_unchecked(copied).to_rust()?)
}

/// JavaScript の配列を `Vec<T>` にする。
///
/// 引数の型を `Vec<T>` にすると、wasm-bindgen が生成する JavaScript は、要素を読む前にメモリを確保する。
/// 要素の getter や Proxy が例外を投げると、そのメモリが解放されない。
pub(crate) fn vec_from_js<T: serde::de::DeserializeOwned>(
    value: &JsValue,
) -> Result<Vec<T>, JsError> {
    let copied = plain_copy(value, Accept::Any)
        .map_err(|reason| JsError::new(&format!("渡した値を読めない: {reason}")))?;
    Ok(serde_wasm_bindgen::from_value(copied)?)
}

/// JavaScript の見出しを読む。
///
/// 同じキーが2つあれば、最初の位置に最後の値を入れる。空の値はキーを削除する。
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

/// JavaScript の値を JSON の値にする。`undefined` は `None` に、`null` は JSON の `null` にする。
///
/// `Date`、`Map`、`NaN` などは、変換すると `{}` や `null` になり、元の値が失われるため、エラーにする。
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

/// [`plain_copy`] が受け取る値の範囲。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Accept {
    /// 全部の値。オブジェクトは、自身が持つ列挙可能なプロパティだけを複製する。関数、シンボル、BigInt は `undefined` にする。
    Any,
    /// JSON で表せる値だけ。
    Json,
}

/// 入れ子の深さの上限。循環した値で処理が終わらなくなるのを防ぐ。
const MAX_DEPTH: u32 = 128;

/// 配列の長さの上限。`length` だけが大きい疎な配列や Proxy で、処理が終わらなくなるのを防ぐ。
const MAX_ARRAY_LENGTH: u32 = 1 << 24;

/// JavaScript の値を、getter や Proxy を含まない配列とオブジェクトに複製する。
///
/// getter や Proxy の例外は、JavaScript の側で捕まえる。例外が WASM の関数を抜けると、Rust の借用の状態とスタックが戻らない。
/// その結果、同じオブジェクトが使えなくなり、繰り返すとインスタンスが止まる（要件 17）。
fn plain_copy(value: &JsValue, accept: Accept) -> Result<JsValue, String> {
    plain_copy_in_js(value, accept == Accept::Json, MAX_DEPTH, MAX_ARRAY_LENGTH)
        .map_err(|failure| CopyRefusal::of(failure).to_string())
}

#[wasm_bindgen::prelude::wasm_bindgen(module = "/src/plain_copy.js")]
extern "C" {
    /// 複製できなければ `CopyFailure` を投げる。スタックを使い切った場合は、他の値を投げることもある。
    #[wasm_bindgen(js_name = plainCopy, catch)]
    fn plain_copy_in_js(
        value: &JsValue,
        json: bool,
        max_depth: u32,
        max_array_length: u32,
    ) -> Result<JsValue, JsValue>;
}

/// [`plain_copy`] が複製できなかった理由。
enum CopyRefusal {
    TooDeep,
    Undefined,
    NonFinite(f64),
    NotJsonType(String),
    NotPlainObject,
    ArrayTooLong(f64),
    /// getter や Proxy が投げた値。
    Thrown(JsValue),
}

impl CopyRefusal {
    /// `plain_copy.js` が投げた値から作る。
    fn of(failure: JsValue) -> Self {
        let field = |name: &str| js_sys::Reflect::get(&failure, &name.into()).ok();
        let Some(kind) = field("kind").and_then(|kind| kind.as_string()) else {
            return Self::Thrown(failure);
        };
        let detail = field("detail").unwrap_or(JsValue::UNDEFINED);
        match kind.as_str() {
            "tooDeep" => Self::TooDeep,
            "undefined" => Self::Undefined,
            "nonFinite" => Self::NonFinite(detail.as_f64().unwrap_or(f64::NAN)),
            "notJsonType" => Self::NotJsonType(detail.as_string().unwrap_or_default()),
            "notPlainObject" => Self::NotPlainObject,
            "arrayTooLong" => Self::ArrayTooLong(detail.as_f64().unwrap_or(f64::NAN)),
            "thrown" => Self::Thrown(detail),
            // `Object.prototype` に `kind` があると、`CopyFailure` でない値もここに来る。
            _ => Self::Thrown(failure),
        }
    }
}

impl std::fmt::Display for CopyRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooDeep => write!(
                f,
                "入れ子が {MAX_DEPTH} 段より深い（循環しているかもしれない）"
            ),
            Self::Undefined => f.write_str("undefined"),
            Self::NonFinite(number) => write!(f, "有限でない数 {number}"),
            Self::NotJsonType(type_name) => write!(f, "JSON に無い種類の値 {type_name}"),
            Self::NotPlainObject => {
                f.write_str("素のオブジェクトでない値（Date・Map・クラスのインスタンスなど）")
            }
            Self::ArrayTooLong(length) => {
                write!(f, "配列の長さ {length} が {MAX_ARRAY_LENGTH} を超える")
            }
            Self::Thrown(error) => f.write_str(&thrown(error)),
        }
    }
}

fn thrown(error: &JsValue) -> String {
    let message = js_sys::Reflect::get(error, &"message".into())
        .ok()
        .and_then(|message| message.as_string());
    format!(
        "読む途中で例外が投げられた: {}",
        message.or_else(|| error.as_string()).unwrap_or_default()
    )
}
