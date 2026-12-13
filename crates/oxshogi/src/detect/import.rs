//! 形式を判定して、形式の読み手で棋譜の木にする。

use std::error::Error;
use std::fmt;

use super::encoding::{decode_record_bytes, DecodedText, TextEncoding};
use super::{detect_record_format, RecordFormatType};
use crate::csa::{import_csa, InvalidCsaError};
use crate::jkf::{import_jkf_string, InvalidJkfError};
use crate::kakinoki::{import_ki2, import_kif, InvalidKakinokiError};
use crate::record::ImportedRecord;

/// 形式を判定して読んだ棋譜。
#[derive(Debug, Clone)]
pub struct DetectedRecord {
    /// 判定した形式。
    pub format: RecordFormatType,
    /// 形式の読み手が読んだ棋譜と、読み飛ばした行。JKF は行で読まないので、読み飛ばした行は空。
    pub imported: ImportedRecord,
}

/// 形式を判定した文字列を、棋譜として読めなかった理由。
#[derive(Debug, Clone, PartialEq)]
pub enum InvalidRecordError {
    /// 棋譜として読まない形式。USI と USEN は読み手がまだ無く、SFEN は局面だけで棋譜でない。
    Unsupported(RecordFormatType),
    /// KIF と判定したが、KIF の読み手が読めない。
    Kif(InvalidKakinokiError),
    /// KI2 と判定したが、KI2 の読み手が読めない。
    Ki2(InvalidKakinokiError),
    /// CSA と判定したが、CSA の読み手が読めない。
    Csa(InvalidCsaError),
    /// JKF と判定したが、JKF の読み手が読めない。
    Jkf(InvalidJkfError),
}

impl fmt::Display for InvalidRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported(format) => write!(f, "record format not supported: {format:?}"),
            Self::Kif(error) | Self::Ki2(error) => error.fmt(f),
            Self::Csa(error) => error.fmt(f),
            Self::Jkf(error) => error.fmt(f),
        }
    }
}

impl Error for InvalidRecordError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unsupported(_) => None,
            Self::Kif(error) | Self::Ki2(error) => Some(error),
            Self::Csa(error) => Some(error),
            Self::Jkf(error) => Some(error),
        }
    }
}

/// 文字列 `data` の形式を [`detect_record_format`] で判定し、その形式の読み手で読む。
///
/// KIF・KI2・CSA は [`import_kif`]・[`import_ki2`]・[`import_csa`]、JKF は [`import_jkf_string`] で読む。
/// 文字列はそのまま読み手に渡し、BOM も空白も除かない。USI・SFEN・USEN と判定したら
/// [`InvalidRecordError::Unsupported`] を返す。
pub fn import_record(data: &str) -> Result<DetectedRecord, InvalidRecordError> {
    let format = detect_record_format(data);
    let imported = match format {
        RecordFormatType::Kif => import_kif(data).map_err(InvalidRecordError::Kif)?,
        RecordFormatType::Ki2 => import_ki2(data).map_err(InvalidRecordError::Ki2)?,
        RecordFormatType::Csa => import_csa(data).map_err(InvalidRecordError::Csa)?,
        RecordFormatType::Jkf => ImportedRecord {
            record: import_jkf_string(data).map_err(InvalidRecordError::Jkf)?,
            skipped_lines: Vec::new(),
        },
        // TODO(#10): USI の棋譜の読み手ができたら読む。
        // TODO(#38): USEN の読み手ができたら読む。
        RecordFormatType::Usi | RecordFormatType::Sfen | RecordFormatType::Usen => {
            return Err(InvalidRecordError::Unsupported(format));
        }
    };
    Ok(DetectedRecord { format, imported })
}

/// バイト列を、棋譜として読めなかった理由。
#[derive(Debug, Clone, PartialEq)]
pub enum InvalidRecordBytesError {
    /// どの候補の文字コードでも、誤り無く文字列にできない（[`decode_record_bytes`]）。
    Undecodable,
    /// 文字列にはできたが、棋譜として読めない。
    Invalid {
        /// 文字列にしたときの文字コード。
        encoding: TextEncoding,
        /// 読めなかった理由。
        error: InvalidRecordError,
    },
}

impl fmt::Display for InvalidRecordBytesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undecodable => {
                f.write_str("no candidate encoding decodes the bytes without errors")
            }
            Self::Invalid { error, .. } => error.fmt(f),
        }
    }
}

impl Error for InvalidRecordBytesError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Undecodable => None,
            Self::Invalid { error, .. } => Some(error),
        }
    }
}

/// バイト列 `bytes` を [`decode_record_bytes`] で文字列にし、[`import_record`] で読む。
///
/// 返すのは、文字列にした結果と、読んだ棋譜。文字列は、同じバイト列を [`decode_record_bytes`] に渡したものと同じ。
/// ファイルは開かない。`Read` から読むときは、呼び出し側が全部を読んでから渡す。
pub fn import_record_bytes(
    bytes: &[u8],
) -> Result<(DecodedText, DetectedRecord), InvalidRecordBytesError> {
    let decoded = decode_record_bytes(bytes).ok_or(InvalidRecordBytesError::Undecodable)?;
    match import_record(&decoded.text) {
        Ok(detected) => Ok((decoded, detected)),
        Err(error) => Err(InvalidRecordBytesError::Invalid {
            encoding: decoded.encoding,
            error,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jkf::export_jkf_string;

    #[test]
    fn records_not_read_are_unsupported_with_their_format() {
        let sfen = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
        for (data, format) in [
            ("position startpos moves 7g7f", RecordFormatType::Usi),
            (sfen, RecordFormatType::Sfen),
            ("~0.7ku.", RecordFormatType::Usen),
        ] {
            assert_eq!(
                import_record(data).unwrap_err(),
                InvalidRecordError::Unsupported(format)
            );
        }
    }

    #[test]
    fn jkf_is_read_with_no_skipped_lines() {
        let detected = import_record(
            r#"{"header":{},"moves":[{},{"move":{"from":{"x":7,"y":7},"to":{"x":7,"y":6},"color":0,"piece":"FU"}}]}"#,
        )
        .unwrap();
        assert_eq!(detected.format, RecordFormatType::Jkf);
        assert!(detected.imported.skipped_lines.is_empty());
        assert_eq!(detected.imported.record.iter().count(), 2);
    }

    #[test]
    fn a_reader_error_keeps_the_format_it_was_read_as() {
        assert!(matches!(
            import_record("{}x}"),
            Err(InvalidRecordError::Jkf(InvalidJkfError::Json(_)))
        ));
    }

    #[test]
    fn bytes_that_decode_but_do_not_read_keep_the_encoding() {
        assert_eq!(
            import_record_bytes(b"startpos").unwrap_err(),
            InvalidRecordBytesError::Invalid {
                encoding: TextEncoding::Utf8,
                error: InvalidRecordError::Unsupported(RecordFormatType::Usi),
            }
        );
        assert_eq!(
            import_record_bytes(&[0x81, 0xFF, 0xFE, 0x81, 0xFF]).unwrap_err(),
            InvalidRecordBytesError::Undecodable
        );
    }

    #[test]
    fn the_text_returned_is_the_text_read() {
        let (decoded, detected) = import_record_bytes(b"\xEF\xBB\xBFPI\n+\n+7776FU\n").unwrap();
        assert_eq!(decoded.text, "PI\n+\n+7776FU\n");
        assert_eq!(detected.format, RecordFormatType::Csa);
        assert_eq!(
            export_jkf_string(&detected.imported.record),
            export_jkf_string(&import_csa(&decoded.text).unwrap().record)
        );
    }
}
