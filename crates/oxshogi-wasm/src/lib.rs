//! [`oxshogi`] を JavaScript から使うための WASM のラッパー。
//!
//! workspace の crate のうち `oxshogi` だけに依存し、USI のメッセージと定跡は含めない（要件 20）。
//! 公開する関数の `///` は、wasm-bindgen が生成する `.d.ts` の説明になる。パッケージは `scripts/build-wasm.sh` で作る。
//!
//! - `Record` は変わらない。編集する関数は、新しい `Record` を返す
//! - `RecordCursor` は今の手を持ち、動かす関数で変わる
//! - 局面は SFEN の文字列で受け渡す。盤面と持ち駒は `positionFromSFEN` で得る
//! - 棋譜を読めなければ `Error` を投げる。`name`、`message` のほかに、分かる場合は `data` と `lineNumber` を持つ

#![warn(missing_docs)]
// 他人が書いたファイルを読むため、入力によって panic すると WASM のインスタンス全体が使えなくなる。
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

// tsify は Rust の型名をそのまま使う。関数の名前と揃えて、略語を大文字で書く別名を加える。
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

/// 文字列の特徴から、棋譜の形式を推定する。
///
/// 簡易な判定であり、返した形式で読めるとは限らない。どの形式の特徴もなければ `"KIF"` を返す。
#[wasm_bindgen(js_name = detectRecordFormat)]
pub fn detect_record_format(data: &str) -> Result<Ts<RecordFormatType>, JsError> {
    Ok(oxshogi::detect_record_format(data).into_ts()?)
}
