//! 版を保存用の文字列と JKF に書く関数。
//!
//! JKF は、`oxshogi` の書き手が書いた JSON の文字列を `JSON.parse` して返す。見出しのキーの順（`JkfHeader`）と数の enum の
//! 手番（`JkfColor`）は serde を手で書いていて tsify が型を作れないので、TS の型は下の `JKF_TYPES` に手で書く
//! （`docs/decisions.md` の「JS の API を揃えたこと」）。

use oxshogi::{
    export_bod, export_csa, export_jkf_string, export_ki2, export_kif, CsaExportOptions,
    Ki2ExportOptions, KifExportOptions, NodeId, ReturnCode,
};
use tsify::Ts;
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::record::JsRecord;
use crate::values::from_js;

#[wasm_bindgen(typescript_custom_section)]
const JKF_TYPES: &'static str = r#"
/** JKF の棋譜。tsshogi の `JKF` と同じ形。 */
export type JKF = {
    header: { [key: string]: string };
    initial?: JKFInitial;
    moves: JKFMoveWithForksAndInfo[];
};
export type JKFInitial = { preset: string; data?: JKFInitialData | null };
export type JKFInitialData = {
    color: JKFColor;
    board: JKFSquare[][] | { [key: string]: object };
    hands: JKFHands;
};
export type JKFSquare = { color: JKFColor; kind: JKFKind } | { color?: null; kind?: null };
export type JKFHands = [JKFHand, JKFHand];
export type JKFHand = { [kind in JKFKind]?: number };
/** 0 が先手、1 が後手。 */
export type JKFColor = 0 | 1;
export type JKFMoveWithForksAndInfo = {
    comments?: string[] | null;
    move?: JKFMove | null;
    time?: JKFConsumption | null;
    special?: JKFSpecial | null;
    forks?: JKFForks | null;
};
/** tsshogi の 15 語（`TORYO` など）と封じ手の `FUUJITE`。ほかの語は名前だけの特殊な指し手として読む。 */
export type JKFSpecial = string;
export type JKFForks = JKFFork[];
export type JKFFork = JKFMoveWithForksAndInfo[];
export type JKFConsumption = { now: JKFTime; total: JKFTime };
export type JKFMove = {
    color: JKFColor;
    from?: JKFPlaceFormat | null;
    to?: JKFPlaceFormat;
    piece: JKFKind;
    same?: boolean | null;
    promote?: boolean | null;
    capture?: JKFKind | null;
    relative?: string | null;
};
export type JKFTime = { h?: number | null; m: number; s: number };
export type JKFPlaceFormat = { x: number; y: number };
export type JKFKind =
    | "FU" | "KY" | "KE" | "GI" | "KI" | "KA" | "HI" | "OU"
    | "TO" | "NY" | "NK" | "NG" | "UM" | "RY";
"#;

fn options<T>(options: Option<Ts<T>>) -> Result<T, JsError>
where
    T: tsify::Tsify + serde::de::DeserializeOwned + Default,
    T::JsType: Clone,
{
    options.map_or_else(|| Ok(T::default()), |options| from_js(&options))
}

/// 版を KIF の文字列に書く。tsshogi の `exportKIF`。
///
/// # Errors
///
/// `options` が `KifExportOptions` の形でないとき。
#[wasm_bindgen(js_name = exportKIF)]
pub fn export_kif_text(
    record: &JsRecord,
    options: Option<Ts<KifExportOptions>>,
) -> Result<String, JsError> {
    Ok(export_kif(record.record(), &self::options(options)?))
}

/// 版を KI2 の文字列に書く。tsshogi の `exportKI2`。
///
/// # Errors
///
/// `options` が `Ki2ExportOptions` の形でないとき。
#[wasm_bindgen(js_name = exportKI2)]
pub fn export_ki2_text(
    record: &JsRecord,
    options: Option<Ts<Ki2ExportOptions>>,
) -> Result<String, JsError> {
    Ok(export_ki2(record.record(), self::options(options)?))
}

/// 版を CSA の文字列に書く。tsshogi の `exportCSA`。
///
/// # Errors
///
/// `options` が `CsaExportOptions` の形でないとき。
#[wasm_bindgen(js_name = exportCSA)]
pub fn export_csa_text(
    record: &JsRecord,
    options: Option<Ts<CsaExportOptions>>,
) -> Result<String, JsError> {
    Ok(export_csa(record.record(), &self::options(options)?))
}

/// 版を JKF の文字列に書く。tsshogi の `exportJKFString`。
#[wasm_bindgen(js_name = exportJKFString)]
pub fn export_jkf_text(record: &JsRecord) -> String {
    export_jkf_string(record.record())
}

/// 版を JKF のオブジェクトに書く。tsshogi の `exportJKF`。
///
/// # Errors
///
/// 書いた文字列を `JSON.parse` できなかったとき（`oxshogi` の書き手が JSON を書く限り起きない）。
#[wasm_bindgen(js_name = exportJKF, unchecked_return_type = "JKF")]
pub fn export_jkf_object(record: &JsRecord) -> Result<JsValue, JsValue> {
    js_sys::JSON::parse(&export_jkf_string(record.record()))
}

/// 版のノード `node` の局面を BOD の文字列に書く。tsshogi の `exportBOD`。
///
/// # Errors
///
/// 版がノードを持たないとき、`returnCode` が改行の文字列（`"\n"`・`"\r\n"`）でないとき。
#[wasm_bindgen(js_name = exportBOD)]
pub fn export_bod_text(
    record: &JsRecord,
    node: Ts<NodeId>,
    #[wasm_bindgen(js_name = returnCode)] return_code: Option<Ts<ReturnCode>>,
) -> Result<String, JsError> {
    let id = from_js(&node)?;
    let node = record
        .record()
        .node(id)
        .ok_or_else(|| JsError::new("版がノードを持たない"))?;
    Ok(export_bod(node, options(return_code)?))
}
