//! 読み手のエラーを、tsshogi と同じ `name`・`message`・`data` を持つ JS の `Error` にする。
//!
//! tsshogi の読み手はエラーの値を返し、利用者は `instanceof Error` と `name` で見分ける。WASM の読み手は例外を投げるので、
//! 投げる `Error` に同じ3つを持たせる。行の番号が分かるものは `lineNumber` も持たせる（tsshogi に無い）。

use js_sys::{Error, Reflect};
use oxshogi::{
    InvalidCsaError, InvalidCsaReason, InvalidJkfError, InvalidKakinokiError,
    InvalidKakinokiReason, InvalidRecordBytesError, InvalidRecordError, InvalidUsenError,
    InvalidUsiRecordError,
};
use wasm_bindgen::JsValue;

/// `name`・`message` と、あれば `data`・`lineNumber` を持つ `Error`。
fn js_error(name: &str, message: &str, data: Option<&str>, line_number: Option<usize>) -> JsValue {
    let error = Error::new(message);
    error.set_name(name);
    // 作ったばかりの素のオブジェクトへの書き込みは失敗しない。失敗しても `name` と `message` は残る。
    if let Some(data) = data {
        let _ = Reflect::set(&error, &"data".into(), &data.into());
    }
    if let Some(line_number) = line_number {
        // 行の番号は 2^53 より小さい。
        let _ = Reflect::set(&error, &"lineNumber".into(), &(line_number as f64).into());
    }
    error.into()
}

pub(crate) fn kakinoki_error(error: &InvalidKakinokiError) -> JsValue {
    let (name, data) = match &error.reason {
        InvalidKakinokiReason::Line(e) => ("InvalidLineError", e.data()),
        InvalidKakinokiReason::Board(e) => ("InvalidBoardError", e.data()),
        InvalidKakinokiReason::HandPiece(e) => ("InvalidHandPieceError", e.data()),
        InvalidKakinokiReason::Move(e) => ("InvalidMoveError", e.data()),
        InvalidKakinokiReason::MoveNumber(e) => ("InvalidMoveNumberError", e.data()),
        InvalidKakinokiReason::Destination(e) => ("InvalidDestinationError", e.data()),
    };
    js_error(
        name,
        &error.to_string(),
        Some(data),
        Some(error.line_number),
    )
}

pub(crate) fn csa_error(error: &InvalidCsaError) -> JsValue {
    let (name, data) = match &error.reason {
        InvalidCsaReason::Line(e) => ("InvalidLineError", e.data()),
        InvalidCsaReason::PieceName(e) => ("InvalidPieceNameError", e.data()),
        InvalidCsaReason::Turn(e) => ("InvalidTurnError", e.data()),
        InvalidCsaReason::Move(e) => ("InvalidMoveError", e.data()),
        InvalidCsaReason::PieceNotExists(e) => ("PieceNotExistsError", e.data()),
    };
    js_error(
        name,
        &error.to_string(),
        Some(data),
        Some(error.line_number),
    )
}

/// DIFF-015: JKF の読めなかった理由の文は tsshogi と違うので、`name` は素の `Error` にする。
pub(crate) fn jkf_error(error: &InvalidJkfError) -> JsValue {
    js_error("Error", &error.to_string(), None, None)
}

pub(crate) fn usi_record_error(error: &InvalidUsiRecordError) -> JsValue {
    match error {
        InvalidUsiRecordError::Usi(e) => {
            js_error("InvalidUSIError", &e.to_string(), Some(e.data()), None)
        }
        InvalidUsiRecordError::Move(e) => {
            js_error("InvalidMoveError", &e.to_string(), Some(e.data()), None)
        }
    }
}

/// tsshogi の `Record.newByUSEN` は素の `Error` を返す。文は tsshogi と同じ（DIFF-026 の `.` の無い欄を除く）。
pub(crate) fn usen_error(error: &InvalidUsenError) -> JsValue {
    js_error("Error", &error.to_string(), None, None)
}

pub(crate) fn record_error(error: &InvalidRecordError) -> JsValue {
    match error {
        InvalidRecordError::Usi(e) => usi_record_error(e),
        InvalidRecordError::Usen(e) => usen_error(e),
        InvalidRecordError::Kif(e) | InvalidRecordError::Ki2(e) => kakinoki_error(e),
        InvalidRecordError::Csa(e) => csa_error(e),
        InvalidRecordError::Jkf(e) => jkf_error(e),
    }
}

pub(crate) fn record_bytes_error(error: &InvalidRecordBytesError) -> JsValue {
    match error {
        InvalidRecordBytesError::Undecodable => js_error("Error", &error.to_string(), None, None),
        InvalidRecordBytesError::Invalid { error, .. } => record_error(error),
    }
}
