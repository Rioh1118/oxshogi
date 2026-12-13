//! 読みや操作が失敗した理由。tsshogi の `errors` の 11 種を、1種1つの型で持つ。
//!
//! どの型も、失敗した入力を [`data`](InvalidMoveError::data) に持ち、tsshogi と同じ文言を
//! `Display` で返す。2種以上を返しうる関数は、返しうる型だけを並べた enum を関数の側に置く。
//!
//! 形式の読み手が読み飛ばした行（[`SkippedLine`]）も置く。tsshogi には無い（要件 3）。

use std::error::Error;
use std::fmt;

/// エラーの型を1つ作る。11 種は持つものと作り方が同じで、違うのは名前と文言だけ。
macro_rules! error_type {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name {
            data: String,
        }

        // 非推奨の型も同じマクロで作るので、その型の実装の中では警告を出さない。
        #[allow(deprecated)]
        impl $name {
            /// 失敗した入力 `data` から作る。
            pub fn new(data: impl Into<String>) -> Self {
                Self { data: data.into() }
            }

            /// 失敗した入力。
            pub fn data(&self) -> &str {
                &self.data
            }
        }

        #[allow(deprecated)]
        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}{}", $prefix, self.data)
            }
        }

        #[allow(deprecated)]
        impl Error for $name {}
    };
}

error_type!(
    /// 駒の名前を読めなかった。
    InvalidPieceNameError,
    "Invalid piece name: "
);
error_type!(
    /// 手番を読めなかった。
    InvalidTurnError,
    "Invalid turn: "
);
error_type!(
    /// 指し手を読めなかった、または指せない手だった。
    InvalidMoveError,
    "Invalid move: "
);
error_type!(
    /// 手数を読めなかった。
    InvalidMoveNumberError,
    "Invalid move number: "
);
error_type!(
    /// 指し手の移動先を読めなかった。
    InvalidDestinationError,
    "Invalid destination: "
);
error_type!(
    /// 動かす駒が無かった。
    PieceNotExistsError,
    "Piece not exists: "
);
error_type!(
    /// 棋譜の行を読めなかった。
    InvalidLineError,
    "Invalid line: "
);
error_type!(
    /// 手合割を読めなかった。
    #[deprecated(note = "tsshogi 2.3.4 で非推奨。tsshogi はこの型を投げない")]
    InvalidHandicapError,
    "Invalid handicap: "
);
error_type!(
    /// 盤面を読めなかった。
    InvalidBoardError,
    "Invalid board: "
);
error_type!(
    /// 持ち駒を読めなかった。
    InvalidHandPieceError,
    "Invalid hand piece: "
);
error_type!(
    /// USI の文字列を読めなかった。
    InvalidUsiError,
    "Invalid USI: "
);

/// 形式の読み手が、書かれた意味のとおりに読めなかった入力の1行。tsshogi には無い（要件 3）。
///
/// どの種類の行とも読めずに飛ばした行のほか、木に別の意味で残した行（KIF の、指し手の形で書かれているが読めず、
/// 名前だけの特殊な指し手にした行など）も含む。どの行を返すかは形式の読み手の `///` に書く。
///
/// 行は入力を改行（`\n` か `\r\n`）で区切ったもの。読み手は入力の順に返す。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(rename_all = "camelCase")
)]
pub struct SkippedLine {
    /// 1 から数えた行番号。
    pub line_number: usize,
    /// 行の文字列。改行を含まない。
    pub text: String,
}
