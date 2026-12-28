//! 形式を判定して棋譜を読む関数。

use std::error::Error;
use std::fmt;

use super::encoding::{decode_record_bytes, DecodedText, TextEncoding};
use super::{detect_record_format, RecordFormatType};
use crate::csa::{import_csa, InvalidCsaError};
use crate::jkf::{import_jkf_string, InvalidJkfError};
use crate::kakinoki::{import_ki2, import_kif, InvalidKakinokiError};
use crate::record::{
    import_usen, import_usi, ImportedRecord, InvalidUsenError, InvalidUsiRecordError,
};

/// 判定した形式と、読んだ棋譜。
#[derive(Debug, Clone)]
pub struct DetectedRecord {
    /// 判定した形式。
    pub format: RecordFormatType,
    /// 読んだ棋譜と、読み飛ばした行。JKF と SFEN では、読み飛ばした行は常に空になる。
    pub imported: ImportedRecord,
}

/// 判定した形式で棋譜を読めなかった理由。
#[derive(Debug, Clone, PartialEq)]
pub enum InvalidRecordError {
    /// USI か SFEN
    Usi(InvalidUsiRecordError),
    /// USEN
    Usen(InvalidUsenError),
    /// KIF
    Kif(InvalidKakinokiError),
    /// KI2
    Ki2(InvalidKakinokiError),
    /// CSA
    Csa(InvalidCsaError),
    /// JKF
    Jkf(InvalidJkfError),
}

impl fmt::Display for InvalidRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Kif(error) | Self::Ki2(error) => error.fmt(f),
            Self::Csa(error) => error.fmt(f),
            Self::Jkf(error) => error.fmt(f),
            Self::Usi(error) => error.fmt(f),
            Self::Usen(error) => error.fmt(f),
        }
    }
}

impl Error for InvalidRecordError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Kif(error) | Self::Ki2(error) => Some(error),
            Self::Csa(error) => Some(error),
            Self::Jkf(error) => Some(error),
            Self::Usi(error) => Some(error),
            Self::Usen(error) => Some(error),
        }
    }
}

/// 形式を判定して、文字列を棋譜として読む。
///
/// SFEN は、その局面から始まる、指し手のない棋譜にする。BOM は除かない。
///
/// # Errors
///
/// 判定した形式で読めなければ [`InvalidRecordError`] を返す。別の形式は試さない。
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
        RecordFormatType::Usi => import_usi(data).map_err(InvalidRecordError::Usi)?,
        RecordFormatType::Sfen => {
            import_usi(&format!("sfen {data}")).map_err(InvalidRecordError::Usi)?
        }
        RecordFormatType::Usen => import_usen(data, 0, 0).map_err(InvalidRecordError::Usen)?.0,
    };
    Ok(DetectedRecord { format, imported })
}

/// バイト列を棋譜として読めなかった理由。
#[derive(Debug, Clone, PartialEq)]
pub enum InvalidRecordBytesError {
    /// どの文字コードでも文字列にできない。
    Undecodable,
    /// 文字列にはできたが、棋譜として読めない。
    Invalid {
        /// 判定した文字コード。
        encoding: TextEncoding,
        /// 棋譜として読めなかった理由。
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

/// 文字コードと形式を判定して、バイト列を棋譜として読む。変換した文字列も返す。
///
/// # Errors
///
/// 文字列にできないか、判定した形式で読めなければ [`InvalidRecordBytesError`] を返す。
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
    use crate::errors::{InvalidMoveError, InvalidUsiError};
    use crate::jkf::export_jkf_string;

    #[test]
    fn usen_is_read_by_the_usen_reader() {
        let detected = import_record("~0.7ku.r").unwrap();
        assert_eq!(detected.format, RecordFormatType::Usen);
        assert_eq!(
            export_jkf_string(&detected.imported.record),
            export_jkf_string(&import_usen("~0.7ku.r", 0, 0).unwrap().0.record)
        );
        assert_eq!(detected.imported.record.iter().count(), 3);
        assert_eq!(
            import_record("~0.zzz.").unwrap_err(),
            InvalidRecordError::Usen(InvalidUsenError::InvalidMove)
        );
    }

    #[test]
    fn usi_is_read_by_the_usi_reader() {
        let detected = import_record("position startpos moves 7g7f 3c3d").unwrap();
        assert_eq!(detected.format, RecordFormatType::Usi);
        assert_eq!(
            export_jkf_string(&detected.imported.record),
            export_jkf_string(
                &import_usi("position startpos moves 7g7f 3c3d")
                    .unwrap()
                    .record
            )
        );
        assert_eq!(
            import_record("position startpos moves 5e5d").unwrap_err(),
            InvalidRecordError::Usi(InvalidUsiRecordError::Move(InvalidMoveError::new("5e5d")))
        );
    }

    #[test]
    fn sfen_is_read_as_a_record_with_no_moves_from_that_position() {
        let sfen = "lnsgkgsnl/1r7/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
        let detected = import_record(sfen).unwrap();
        assert_eq!(detected.format, RecordFormatType::Sfen);
        assert!(detected.imported.skipped_lines.is_empty());
        assert_eq!(detected.imported.record.initial_position().sfen(), sfen);
        assert_eq!(detected.imported.record.iter().count(), 1);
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
            import_record_bytes(b"position sfen x y z").unwrap_err(),
            InvalidRecordBytesError::Invalid {
                encoding: TextEncoding::Utf8,
                error: InvalidRecordError::Usi(InvalidUsiRecordError::Usi(InvalidUsiError::new(
                    "x y z"
                ))),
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
