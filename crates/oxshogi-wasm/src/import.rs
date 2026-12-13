//! 棋譜を開く関数（文字列・JKF・バイト列から版を作る）と、文字コードの変換。
//!
//! 読めた棋譜は、版のオブジェクト（`Record`）と読み飛ばした行を持つ `ImportedRecord` で返す。読めなければ、
//! tsshogi と同じ `name`・`message`・`data` の `Error` を投げる（[`crate::error`]）。

use oxshogi::{
    decode_record_bytes, encode_record_text, DecodedText, DetectedRecord, ImportedRecord,
    RecordCursor, RecordFormatType, SkippedLine, TextEncoding,
};
use tsify::Ts;
use wasm_bindgen::prelude::{wasm_bindgen, JsError, JsValue};

use crate::cursor::JsRecordCursor;
use crate::error::{
    csa_error, jkf_error, kakinoki_error, record_bytes_error, record_error, usen_error,
    usi_record_error,
};
use crate::record::JsRecord;
use crate::values::to_js;

/// 読んだ棋譜。版のオブジェクトと、読み飛ばした行を持つ。tsshogi の読み手は版だけを返す。
#[wasm_bindgen(js_name = ImportedRecord)]
pub struct JsImportedRecord {
    record: JsValue,
    cursor: RecordCursor,
    skipped_lines: Vec<SkippedLine>,
}

impl JsImportedRecord {
    fn new(imported: ImportedRecord) -> Self {
        let cursor = RecordCursor::new(&imported.record);
        Self::with_cursor(imported, cursor)
    }

    fn with_cursor(imported: ImportedRecord, cursor: RecordCursor) -> Self {
        Self {
            record: JsRecord::new(imported.record).into(),
            cursor,
            skipped_lines: imported.skipped_lines,
        }
    }
}

#[wasm_bindgen(js_class = ImportedRecord)]
impl JsImportedRecord {
    /// 読んだ版。何度引いても同じオブジェクト。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// 読んだ今の手。USEN は書かれた今の手、ほかの形式は開始局面にいる。カーソルは書き換わるので、引くたびに新しい写しを返す。
    #[wasm_bindgen(getter)]
    pub fn cursor(&self) -> JsRecordCursor {
        JsRecordCursor::new(self.cursor.clone())
    }

    /// 読み飛ばした行。種類（コメントとして捨てた行、2局目の行など）は持たない（`docs/decisions.md` の「CSA を読むこと」）。
    ///
    /// # Errors
    ///
    /// 行を JS の値にできなかったとき。
    #[wasm_bindgen(getter, js_name = skippedLines)]
    pub fn skipped_lines(&self) -> Result<Vec<Ts<SkippedLine>>, JsError> {
        self.skipped_lines.iter().map(to_js).collect()
    }
}

/// 形式を判定して読んだ棋譜。[`JsImportedRecord`] に、判定した形式と、バイト列から読んだときの文字コードを足す。
#[wasm_bindgen(js_name = DetectedRecord)]
pub struct JsDetectedRecord {
    imported: JsImportedRecord,
    format: RecordFormatType,
    encoding: Option<TextEncoding>,
}

impl JsDetectedRecord {
    fn new(detected: DetectedRecord, encoding: Option<TextEncoding>) -> Self {
        Self {
            imported: JsImportedRecord::new(detected.imported),
            format: detected.format,
            encoding,
        }
    }
}

#[wasm_bindgen(js_class = DetectedRecord)]
impl JsDetectedRecord {
    /// 読んだ版。何度引いても同じオブジェクト。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.imported.record()
    }

    /// 読み飛ばした行。
    ///
    /// # Errors
    ///
    /// 行を JS の値にできなかったとき。
    #[wasm_bindgen(getter, js_name = skippedLines)]
    pub fn skipped_lines(&self) -> Result<Vec<Ts<SkippedLine>>, JsError> {
        self.imported.skipped_lines()
    }

    /// 判定した形式。
    ///
    /// # Errors
    ///
    /// 形式を JS の値にできなかったとき。
    #[wasm_bindgen(getter)]
    pub fn format(&self) -> Result<Ts<RecordFormatType>, JsError> {
        to_js(&self.format)
    }

    /// バイト列から読んだときの文字コード。文字列から読んだときは `undefined`。
    ///
    /// # Errors
    ///
    /// 文字コードを JS の値にできなかったとき。
    #[wasm_bindgen(getter)]
    pub fn encoding(&self) -> Result<Option<Ts<TextEncoding>>, JsError> {
        self.encoding.as_ref().map(to_js).transpose()
    }
}

/// KIF の文字列を読む。tsshogi の `importKIF`。
///
/// # Errors
///
/// 読めない行があれば、その行の `InvalidLineError` などの `Error`（`data` と `lineNumber` を持つ）を投げる。
#[wasm_bindgen(js_name = importKIF)]
pub fn import_kif(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_kif(data)
        .map(JsImportedRecord::new)
        .map_err(|error| kakinoki_error(&error))
}

/// KI2 の文字列を読む。tsshogi の `importKI2`。
///
/// # Errors
///
/// `importKIF` と同じ。
#[wasm_bindgen(js_name = importKI2)]
pub fn import_ki2(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_ki2(data)
        .map(JsImportedRecord::new)
        .map_err(|error| kakinoki_error(&error))
}

/// CSA の文字列を読む。tsshogi の `importCSA`。
///
/// # Errors
///
/// 読めない行があれば、その行の `InvalidLineError` などの `Error`（`data` と `lineNumber` を持つ）を投げる。
#[wasm_bindgen(js_name = importCSA)]
pub fn import_csa(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_csa(data)
        .map(JsImportedRecord::new)
        .map_err(|error| csa_error(&error))
}

/// JKF の文字列を読む。tsshogi の `importJKFString`。
///
/// # Errors
///
/// JSON として読めない、JKF の型に合わない、指せない手があるときに `Error` を投げる。
#[wasm_bindgen(js_name = importJKFString)]
pub fn import_jkf_string(data: &str) -> Result<JsRecord, JsValue> {
    oxshogi::import_jkf_string(data)
        .map(JsRecord::new)
        .map_err(|error| jkf_error(&error))
}

/// JKF のオブジェクトを読む。tsshogi の `importJKF`。
///
/// `JSON.stringify` した文字列を `importJKFString` で読むのと同じ。見出しのキーは、オブジェクトのキーの順に読む。
///
/// # Errors
///
/// `JSON.stringify` が投げる値（循環したオブジェクト・`BigInt`）なら `Error` を投げる。ほかは `importJKFString` と同じ。
#[wasm_bindgen(js_name = importJKF)]
pub fn import_jkf(
    #[wasm_bindgen(unchecked_param_type = "JKF")] jkf: JsValue,
) -> Result<JsRecord, JsValue> {
    let text = js_sys::JSON::stringify(&jkf)?;
    let text = text
        .as_string()
        .ok_or_else(|| JsValue::from(JsError::new("JKF が JSON で表せる値でない")))?;
    import_jkf_string(&text)
}

/// USI の `position` の文字列を読む。tsshogi の `Record.newByUSI`。
///
/// # Errors
///
/// 読めなければ `InvalidUSIError` か `InvalidMoveError` を投げる。
#[wasm_bindgen(js_name = importUSI)]
pub fn import_usi(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_usi(data)
        .map(JsImportedRecord::new)
        .map_err(|error| usi_record_error(&error))
}

/// USEN の文字列を読み、手順の欄 `branchIndex`（省くと 0）の手数 `ply`（省くと 0）を今の手にする。
/// tsshogi の `Record.newByUSEN`。今の手は `cursor` で引く。
///
/// # Errors
///
/// 読めなければ `Error` を投げる。文は tsshogi と同じ（DIFF-026: `.` の無い欄は、tsshogi は TypeError を投げる）。
#[wasm_bindgen(js_name = importUSEN)]
pub fn import_usen(
    usen: &str,
    #[wasm_bindgen(js_name = branchIndex)] branch_index: Option<usize>,
    ply: Option<usize>,
) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_usen(usen, branch_index.unwrap_or(0), ply.unwrap_or(0))
        .map(|(imported, cursor)| JsImportedRecord::with_cursor(imported, cursor))
        .map_err(|error| usen_error(&error))
}

/// 文字列の形式を判定して読む。tsshogi に無い（`detectRecordFormat` と各形式の読み手を続けて呼ぶのと同じ）。
///
/// # Errors
///
/// 判定した形式の読み手が投げる `Error`。
#[wasm_bindgen(js_name = importRecord)]
pub fn import_record(data: &str) -> Result<JsDetectedRecord, JsValue> {
    oxshogi::import_record(data)
        .map(|detected| JsDetectedRecord::new(detected, None))
        .map_err(|error| record_error(&error))
}

/// バイト列を文字列にしてから、形式を判定して読む。文字コードの判定は `decodeRecordBytes` と同じ。
///
/// # Errors
///
/// どの文字コードでも読めなければ `Error`。ほかは `importRecord` と同じ。
#[wasm_bindgen(js_name = importRecordBytes)]
pub fn import_record_bytes(bytes: &[u8]) -> Result<JsDetectedRecord, JsValue> {
    oxshogi::import_record_bytes(bytes)
        .map(|(decoded, detected)| JsDetectedRecord::new(detected, Some(decoded.encoding)))
        .map_err(|error| record_bytes_error(&error))
}

/// バイト列を、文字コードを判定して文字列にする。どの文字コードでも読めなければ `undefined`。
///
/// # Errors
///
/// 結果を JS の値にできなかったとき。
#[wasm_bindgen(js_name = decodeRecordBytes)]
pub fn decode(bytes: &[u8]) -> Result<Option<Ts<DecodedText>>, JsError> {
    decode_record_bytes(bytes).as_ref().map(to_js).transpose()
}

/// 文字列を、文字コード `encoding` のバイト列にする。BOM は書かない。
///
/// # Errors
///
/// その文字コードで書けない字があれば、書けない字の全部を `message` に並べた `Error` を投げる。
#[wasm_bindgen(js_name = encodeRecordText)]
pub fn encode(text: &str, encoding: Ts<TextEncoding>) -> Result<Vec<u8>, JsError> {
    let encoding = crate::values::from_js(&encoding)?;
    encode_record_text(text, encoding).map_err(|error| JsError::new(&error.to_string()))
}
