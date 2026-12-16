//! # oxshogi-wasm
//!
//! [`oxshogi`] を JS から呼ぶための WASM のラッパー。依存する workspace の crate は `oxshogi` だけで、USI のメッセージと
//! 手順・定跡は載せない（要件 20）。TS の型は、`oxshogi` の `tsify` の機能が Rust の型から作り、wasm-bindgen が
//! 書き出す `.d.ts` に入る（`docs/decisions.md` の 3）。
//!
//! JS に出す関数とクラスの名前は、形式の略語を大文字で書く（`importKIF`・`exportJKF`・`createMoveByUSI` など）。
//!
//! - 版は変わらない `Record` のオブジェクト。編集は新しい版を返し、前の版は変わらない。今の手は `RecordCursor`
//! - 局面は SFEN の文字列で渡す。局面から引く関数（`doMove`・`listLegalMoves` など）は SFEN を受け、変えた局面も SFEN で
//!   返す。盤と持ち駒は `positionFromSFEN` の `PositionView` で引く
//! - 読み手は読めない入力で `Error` を投げる。`Error` は `name` と `message`・`data` を持ち、読み手が行を
//!   知っていれば `lineNumber` を持つ
//!
//! 初期化は、wasm-bindgen が `--target web` で書き出す `initSync`（同期）か既定の関数（非同期）で行う。
//! パッケージを作るのは `scripts/build-wasm.sh`。

// 利用者は Tauri のアプリと WASM で、panic はインスタンスごと止める。入力は他人が書いたファイルなので、
// 入力から届く経路に panic を置かない。
#![warn(missing_docs)]
#![cfg_attr(not(test), deny(clippy::unimplemented, clippy::todo))]
#![cfg_attr(not(test), deny(clippy::unreachable, clippy::panic))]
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]
#![cfg_attr(not(test), deny(clippy::indexing_slicing))]
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]

mod cursor;
mod error;
mod export;
mod import;
mod notation;
mod packed;
mod position;
mod record;
mod values;

use oxshogi::RecordFormatType;
use tsify::{Ts, Tsify};
use wasm_bindgen::prelude::{wasm_bindgen, JsError};

// TS の型名は tsify が Rust の名前で作る。JS の関数の名前と同じく略語を大文字で書く別名も置く。
#[wasm_bindgen(typescript_custom_section)]
const UPPERCASE_TYPE_ALIASES: &'static str = r#"
/** `UsiFormatOptions` の別名。 */
export type USIFormatOptions = UsiFormatOptions;
/** `CsaV3Options` の別名。 */
export type CSAV3Options = CsaV3Options;
/** `CsaExportOptions` の別名。 */
export type CSAExportOptions = CsaExportOptions;
/** `KifExportOptions` の別名。 */
export type KIFExportOptions = KifExportOptions;
/** `Ki2ExportOptions` の別名。 */
export type KI2ExportOptions = Ki2ExportOptions;
"#;

/// 文字列 `data` から棋譜の形式を推定する。判定の決め方は
/// [`oxshogi::detect_record_format`] にある。
///
/// # Errors
///
/// 形式を JS の値（名前の文字列）にできなかったとき。
#[wasm_bindgen(js_name = detectRecordFormat)]
pub fn detect_record_format(data: &str) -> Result<Ts<RecordFormatType>, JsError> {
    Ok(oxshogi::detect_record_format(data).into_ts()?)
}
