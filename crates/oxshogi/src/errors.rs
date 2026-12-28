//! 複数のモジュールが返すエラーの型と、読み飛ばした行の型。

use std::error::Error;
use std::fmt;

macro_rules! error_type {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name {
            data: String,
        }

        impl $name {
            /// 読めなかった、または受け付けられなかった入力から作る。
            pub fn new(data: impl Into<String>) -> Self {
                Self { data: data.into() }
            }

            /// エラーの原因になった入力。
            pub fn data(&self) -> &str {
                &self.data
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}{}", $prefix, self.data)
            }
        }

        impl Error for $name {}
    };
}

error_type!(
    /// 駒の名前として読めない文字列。
    InvalidPieceNameError,
    "Invalid piece name: "
);
error_type!(
    /// 手番として読めない文字列。
    InvalidTurnError,
    "Invalid turn: "
);
error_type!(
    /// 指し手として読めない文字列。または、その局面で指せない手。
    InvalidMoveError,
    "Invalid move: "
);
error_type!(
    /// 手数として読めない文字列。
    InvalidMoveNumberError,
    "Invalid move number: "
);
error_type!(
    /// 移動先として読めない文字列。
    InvalidDestinationError,
    "Invalid destination: "
);
error_type!(
    /// 動かす駒がない。
    PieceNotExistsError,
    "Piece not exists: "
);
error_type!(
    /// 棋譜の行として読めない文字列。
    InvalidLineError,
    "Invalid line: "
);
error_type!(
    /// 盤面として読めない文字列。
    InvalidBoardError,
    "Invalid board: "
);
error_type!(
    /// 持ち駒として読めない文字列。
    InvalidHandPieceError,
    "Invalid hand piece: "
);
error_type!(
    /// USI の文字列として読めない文字列。
    InvalidUsiError,
    "Invalid USI: "
);

/// SFEN の文字列を局面として読めない理由。値は入力を切り詰めずに持ち、`Display` の文だけを短くする。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InvalidSfenError {
    /// 欄の数が、手数を省いた3つでも、手数を含む4つでもない。値は、先頭の `sfen` を除いて数えた欄の数。
    FieldCount(usize),
    /// 手番の欄が `b` でも `w` でもない。値は手番の欄。
    InvalidColor(String),
    /// 手数の欄に ASCII の数字がない。値は手数の欄。
    InvalidPly(String),
    /// 盤面の段が9つではない。値は段の数。
    RankCount(usize),
    /// 9マスちょうどではない段がある。値は1から数えた段の番号。
    RankLength(usize),
    /// 盤面に、駒として読めない文字がある。値はその文字。`+` で始まる場合は次の文字も含む。
    InvalidPiece(String),
    /// 持ち駒の欄に読めない部分がある。値は、読めない位置から次の駒の文字まで（`x2P`、`123P`）。
    /// 欄の全体を読めない場合は、欄の全体。
    InvalidHand(String),
}

/// `InvalidSfenError` の文に含める、入力の文字数の上限。
const SHOWN_CHARS: usize = 32;

fn write_shown(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    // エスケープした後に数える。先に切り詰めると、制御文字1つが最大 10 文字に伸びて上限を超える。
    let mut escaped = text.escape_debug();
    let shown: String = escaped.by_ref().take(SHOWN_CHARS).collect();
    let cut = if escaped.next().is_some() { "…" } else { "" };
    write!(f, "\"{shown}\"{cut}")
}

impl fmt::Display for InvalidSfenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (label, text) = match self {
            Self::FieldCount(count) => {
                return write!(f, "Invalid SFEN: expected 3 or 4 fields, found {count}")
            }
            Self::RankCount(count) => {
                return write!(f, "Invalid SFEN: expected 9 ranks, found {count}")
            }
            Self::RankLength(rank) => {
                return write!(f, "Invalid SFEN: rank {rank} does not have 9 squares")
            }
            Self::InvalidColor(text) => ("invalid side to move", text),
            Self::InvalidPly(text) => ("invalid move number", text),
            Self::InvalidPiece(text) => ("invalid piece", text),
            Self::InvalidHand(text) => ("invalid pieces in hand", text),
        };
        write!(f, "Invalid SFEN: {label} ")?;
        write_shown(f, text)
    }
}

impl Error for InvalidSfenError {}

/// 読み手が、書かれた意味のとおりに棋譜へ反映できなかった行（要件 3）。
///
/// 飛ばした行のほかに、別の意味で棋譜に残した行も含む。どの行が該当するかは、各形式の読み手に記載する。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub struct SkippedLine {
    /// 1から数えた行番号。
    pub line_number: usize,
    /// 行の文字列。改行は含まない。
    pub text: String,
}
