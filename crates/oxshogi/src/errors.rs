//! 読みや操作が失敗した理由。10 種を、1種1つの型で持つ。
//!
//! どの型も、失敗した入力を [`data`](InvalidMoveError::data) に持ち、種類ごとに決まった英語の文言の後ろに入力を繋いで
//! `Display` で返す。2種以上を返しうる関数は、返しうる型だけを並べた enum を関数の側に置く。
//!
//! 局面の SFEN を読めなかった理由（[`InvalidSfenError`]）もここに置く。盤（`board`）・持ち駒（`hand`）・局面
//! （`position`）の読み手が返すので、その3つより下の層に置く。
//!
//! 形式の読み手が読み飛ばした行（[`SkippedLine`]）も置く（要件 3）。

use std::error::Error;
use std::fmt;

/// エラーの型を1つ作る。10 種は持つものと作り方が同じで、違うのは名前と文言だけ。
macro_rules! error_type {
    ($(#[$doc:meta])* $name:ident, $prefix:literal) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub struct $name {
            data: String,
        }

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

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}{}", $prefix, self.data)
            }
        }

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

/// 局面の SFEN を読めなかった理由。[`Position::parse_sfen`](crate::Position::parse_sfen) が返す。
///
/// 欄・盤・持ち駒の文字列は、読めなかった入力の一部をそのまま持つ。長さは切らない。`Display` は、入力の文字列を
/// 32 字で切り、`…` を付けて書く。理由の文が画面や記録に長く出ないように。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InvalidSfenError {
    /// 空白1つで区切った欄の数が合わない。盤・手番・持ち駒の3つに、省いてよい手数と、前に置いてよい `sfen` を足した
    /// 数まで。数えた欄の数（前置きの `sfen` を含む）を持つ。
    FieldCount(usize),
    /// 手番の欄が `b` でも `w` でもない。その欄を持つ。
    InvalidColor(String),
    /// 手数の欄に ASCII の数字が1つも無い。その欄を持つ。
    InvalidPly(String),
    /// 盤の欄の段の数が 9 でない。`/` で区切った数を持つ。
    RankCount(usize),
    /// 盤の欄の、この段（1 から数えた段）の升の数が 9 でない。
    RankLength(usize),
    /// 盤の欄の、駒として読めない文字列。`+` が付いていれば `+` も含む（`+G`）。
    InvalidPiece(String),
    /// 持ち駒の欄の、読めない所。駒の字でない字、3桁以上の枚数、駒の字の続かない枚数を、読めない所から次の駒の字まで
    /// 持つ（`x2P`、`123P`）。欄の全部が読めなければ欄の全部（空の欄なら空の文字列）。
    InvalidHand(String),
}

/// [`InvalidSfenError`] の `Display` が書く、入力の文字列の字数の上限。
const SHOWN_CHARS: usize = 32;

/// `text` を、エスケープした（`{:?}` と同じく制御文字・引用符・`\\` を書き換えた）後の [`SHOWN_CHARS`] 字までを、
/// 引用符で囲んで書く。超えた分は書かずに `…` を付ける。エスケープの前に切ると、制御文字1字が10字まで伸びる。
fn write_shown(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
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

/// 形式の読み手が、書かれた意味のとおりに読めなかった入力の1行（要件 3）。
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
