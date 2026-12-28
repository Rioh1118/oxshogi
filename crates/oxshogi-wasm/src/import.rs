//! 棋譜を読む関数と、文字コードの変換。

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
use crate::values::{seq_to_js, to_js};

/// 読んだ棋譜と、読まなかった行。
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
    /// 読んだ棋譜。何度取得しても、同じオブジェクトを返す。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.record.clone()
    }

    /// 今の手。`importUSEN` では指定した手を、他の形式では開始局面を指す。
    ///
    /// 取得するたびに、新しいカーソルを返す。
    #[wasm_bindgen(getter)]
    pub fn cursor(&self) -> JsRecordCursor {
        JsRecordCursor::new(self.cursor.clone())
    }

    /// 書かれたとおりに棋譜へ反映できなかった行。行番号の順に並ぶ。
    #[wasm_bindgen(getter, js_name = skippedLines, unchecked_return_type = "SkippedLine[]")]
    pub fn skipped_lines(&self) -> Result<JsValue, JsError> {
        seq_to_js::<SkippedLine, _>(&self.skipped_lines)
    }
}

/// 形式を判定して読んだ棋譜。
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
    /// 読んだ棋譜。何度取得しても、同じオブジェクトを返す。
    #[wasm_bindgen(getter, unchecked_return_type = "Record")]
    pub fn record(&self) -> JsValue {
        self.imported.record()
    }

    /// 書かれたとおりに棋譜へ反映できなかった行。行番号の順に並ぶ。
    #[wasm_bindgen(getter, js_name = skippedLines, unchecked_return_type = "SkippedLine[]")]
    pub fn skipped_lines(&self) -> Result<JsValue, JsError> {
        self.imported.skipped_lines()
    }

    /// 判定した形式。
    #[wasm_bindgen(getter)]
    pub fn format(&self) -> Result<Ts<RecordFormatType>, JsError> {
        to_js(&self.format)
    }

    /// 判定した文字コード。`importRecord` で読んだ場合は `undefined`。
    #[wasm_bindgen(getter)]
    pub fn encoding(&self) -> Result<Option<Ts<TextEncoding>>, JsError> {
        self.encoding.as_ref().map(to_js).transpose()
    }
}

/// KIF を棋譜として読む。合法手かどうかは検査しない。
///
/// # Errors
///
/// 読めなければ `Error` を投げる。`name` は `InvalidMoveError` などの種類、`data` は読めなかった文字列、`lineNumber` は行番号を表す。
#[wasm_bindgen(js_name = importKIF)]
pub fn import_kif(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_kif(data)
        .map(JsImportedRecord::new)
        .map_err(|error| kakinoki_error(&error))
}

/// KI2 を棋譜として読む。合法手かどうかは検査しない。
///
/// # Errors
///
/// 読めなければ、`importKIF` と同じ形の `Error` を投げる。
#[wasm_bindgen(js_name = importKI2)]
pub fn import_ki2(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_ki2(data)
        .map(JsImportedRecord::new)
        .map_err(|error| kakinoki_error(&error))
}

/// CSA を棋譜として読む。合法手かどうかは検査しない。複数の対局があれば、最初の対局だけを読む。
///
/// # Errors
///
/// 読めなければ、`importKIF` と同じ形の `Error` を投げる。
#[wasm_bindgen(js_name = importCSA)]
pub fn import_csa(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_csa(data)
        .map(JsImportedRecord::new)
        .map_err(|error| csa_error(&error))
}

/// JKF の JSON の文字列を棋譜として読む。合法手かどうかは検査しない。
///
/// # Errors
///
/// JSON が正しくない場合と、手合割、盤面、指し手のどれかを読めない場合に `Error` を投げる。`data` と `lineNumber` は持たない。
#[wasm_bindgen(js_name = importJKFString)]
pub fn import_jkf_string(data: &str) -> Result<JsRecord, JsValue> {
    oxshogi::import_jkf_string(data)
        .map(JsRecord::new)
        .map_err(|error| jkf_error(&error))
}

/// JKF のオブジェクトを棋譜として読む。`JSON.stringify` した文字列を `importJKFString` に渡すのと同じ。
///
/// # Errors
///
/// `importJKFString` が例外を投げる場合と、循環した値や `BigInt` のように JSON にできない値の場合に例外を投げる。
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

/// USI の `position` を棋譜として読む。合法手かどうかは検査しない。
///
/// # Errors
///
/// 読めなければ、`name` が `InvalidUSIError` か `InvalidMoveError` の `Error` を投げる。`data` は読めなかった文字列を表す。
#[wasm_bindgen(js_name = importUSI)]
pub fn import_usi(data: &str) -> Result<JsImportedRecord, JsValue> {
    oxshogi::import_usi(data)
        .map(JsImportedRecord::new)
        .map_err(|error| usi_record_error(&error))
}

/// USEN を棋譜として読む。合法手かどうかは検査しない。
///
/// 結果の `cursor` は、`branchIndex` 番の手順の `ply` 手目を指す。どちらも省くと 0 になる。該当する手がなければ、開始局面を指す。
///
/// # Errors
///
/// 読めなければ `Error` を投げる。`data` と `lineNumber` は持たない。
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

/// 形式を `detectRecordFormat` で判定して、文字列を棋譜として読む。
///
/// # Errors
///
/// 判定した形式で読めなければ、その形式の関数と同じ `Error` を投げる。別の形式は試さない。
#[wasm_bindgen(js_name = importRecord)]
pub fn import_record(data: &str) -> Result<JsDetectedRecord, JsValue> {
    oxshogi::import_record(data)
        .map(|detected| JsDetectedRecord::new(detected, None))
        .map_err(|error| record_error(&error))
}

/// 文字コードと形式を判定して、バイト列を棋譜として読む。
///
/// # Errors
///
/// どの文字コードでも文字列にできなければ `Error` を投げる。文字列にできた後は `importRecord` と同じ。
#[wasm_bindgen(js_name = importRecordBytes)]
pub fn import_record_bytes(bytes: &[u8]) -> Result<JsDetectedRecord, JsValue> {
    oxshogi::import_record_bytes(bytes)
        .map(|(decoded, detected)| JsDetectedRecord::new(detected, Some(decoded.encoding)))
        .map_err(|error| record_bytes_error(&error))
}

/// 文字コードを判定して、バイト列を文字列にする。BOM は除く。どの文字コードでも読めなければ `undefined` を返す。
#[wasm_bindgen(js_name = decodeRecordBytes)]
pub fn decode(bytes: &[u8]) -> Result<Option<Ts<DecodedText>>, JsError> {
    decode_record_bytes(bytes).as_ref().map(to_js).transpose()
}

/// 文字列を、指定の文字コードのバイト列にする。BOM は書かない。
///
/// # Errors
///
/// 文字コードで表せない文字があれば、その全部を `message` に書いた `Error` を投げる。
#[wasm_bindgen(js_name = encodeRecordText)]
pub fn encode(text: &str, encoding: Ts<TextEncoding>) -> Result<Vec<u8>, JsError> {
    let encoding = crate::values::from_js(&encoding)?;
    encode_record_text(text, encoding).map_err(|error| JsError::new(&error.to_string()))
}
