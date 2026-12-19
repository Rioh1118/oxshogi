//! 定跡を読めなかった理由・書けなかった理由と、局面を鍵にできなかった理由。

use std::error::Error;
use std::fmt;
use std::io;

use oxshogi::InvalidSfenError;

/// 理由に載せる入力の抜き書きの長さ（文字）。壊れたファイルの1行が長くても、エラーが大きくならないように切る。
pub(crate) const MAX_EXCERPT_CHARS: usize = 64;

/// 入力の抜き書き。制御文字を `\u{…}` の形にし（改行やタブが、ログの行を割らないように）、その後の長さで
/// [`MAX_EXCERPT_CHARS`] 文字に切る。切る前に形を変えないと、制御文字ばかりの行で抜き書きが5倍に伸びる。
pub(crate) fn excerpt(text: &str) -> String {
    let mut visible = text.chars().flat_map(|c| {
        let escaped = c.is_control().then(|| c.escape_unicode());
        let plain = escaped.is_none().then_some(c);
        escaped.into_iter().flatten().chain(plain)
    });
    let mut shown: String = visible.by_ref().take(MAX_EXCERPT_CHARS).collect();
    if visible.next().is_some() {
        shown.push('…');
    }
    shown
}

/// 定跡を読めなかった理由と、書けなかった理由。
///
/// 入力の行やバイト列が壊れているときは、位置（行番号かバイトの位置）と理由を持つ。読み手（`Read`）が返した失敗は
/// [`BookError::Io`] でそのまま返す。
#[derive(Debug)]
#[non_exhaustive]
pub enum BookError {
    /// 渡された読み手か書き手が返した失敗。
    Io(io::Error),
    /// やねうら王のテキスト定跡の、`line` 行目（1 から数える）が読めない。
    InvalidDbLine {
        /// 行番号。1 から数える。
        line: u64,
        /// 読めない理由。
        reason: InvalidDbLineError,
    },
    /// 局面の順に並んだテキスト定跡（[`crate::SortedYaneuraouDb`]）の、`offset` バイト目に始まる行が読めない。引くときは
    /// 行番号が分からないので、バイトの位置で指す。
    InvalidDbLineAt {
        /// 行が始まるバイトの位置。
        offset: u64,
        /// 読めない理由。
        reason: InvalidDbLineError,
    },
    /// やねうら王のテキスト定跡に、局面の行が1つも無い。何も記録していない定跡か、途中で切れたファイル。
    NoPositions,
    /// やねうら王のテキスト定跡が `# NOE:` で申告した局面の数より、局面の行が少ない。途中で切れたファイル。
    Truncated {
        /// `# NOE:` が申告した局面の数。
        declared: u64,
        /// 読めた局面の行（`sfen ` の行）の数。
        read: u64,
    },
    /// 展開した定跡の見積もりが、上限（[`crate::DbLimits::max_expanded_bytes`]、[`crate::read_shogigui_sbk`] の
    /// `max_expanded_bytes`）を超えた。
    TooLarge {
        /// 上限に当たるまでに読んだバイト数。テキスト定跡は局面の行から数え、`.sbk` は上限に当たった局面が始まる位置。
        /// この形の定跡なら、この大きさまでは展開できる。
        read_bytes: u64,
    },
    /// 局面の順に並んでいるはずの定跡が、並んでいない（[`crate::SortedYaneuraouDb`]・[`crate::YaneuraouYbb`]・
    /// [`crate::AperyBin`]）。
    NotSorted {
        /// 並びの崩れを見つけた局面の行か、`.ybb` の索引の1件か、Apery の `.bin` の項目の1件が始まるバイトの位置。
        offset: u64,
    },
    /// やねうら王のバイナリ定跡（`.ybb`）が壊れている。
    InvalidYbb(InvalidYbbError),
    /// Apery の定跡（`.bin`）が壊れている。
    InvalidAperyBin(InvalidAperyBinError),
    /// ShogiGUI の定跡（`.sbk`）が壊れている。
    InvalidSbk(InvalidSbkError),
    /// 定跡に書けない値がある。
    Unwritable(UnwritableError),
    /// 定跡を辿り始める局面を、局面にできなかった（[`crate::walk()`] の `start`）。
    InvalidKey(InvalidBookKeyError),
}

impl fmt::Display for BookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => write!(f, "{err}"),
            Self::InvalidDbLine { line, reason } => write!(f, "line {line}: {reason}"),
            Self::InvalidDbLineAt { offset, reason } => write!(f, "byte {offset}: {reason}"),
            Self::NoPositions => write!(f, "the book has no positions"),
            Self::Truncated { declared, read } => {
                write!(f, "the book declares {declared} positions but has {read}")
            }
            Self::TooLarge { read_bytes } => {
                write!(
                    f,
                    "the book is too large to expand (stopped after {read_bytes} bytes)"
                )
            }
            Self::NotSorted { offset } => {
                write!(f, "the book is not sorted by position (at byte {offset})")
            }
            Self::InvalidYbb(reason) => write!(f, "{reason}"),
            Self::InvalidAperyBin(reason) => write!(f, "{reason}"),
            Self::InvalidSbk(reason) => write!(f, "{reason}"),
            Self::Unwritable(reason) => write!(f, "{reason}"),
            Self::InvalidKey(reason) => write!(f, "{reason}"),
        }
    }
}

impl Error for BookError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<io::Error> for BookError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl From<InvalidYbbError> for BookError {
    fn from(reason: InvalidYbbError) -> Self {
        Self::InvalidYbb(reason)
    }
}

impl From<InvalidAperyBinError> for BookError {
    fn from(reason: InvalidAperyBinError) -> Self {
        Self::InvalidAperyBin(reason)
    }
}

impl From<InvalidSbkError> for BookError {
    fn from(reason: InvalidSbkError) -> Self {
        Self::InvalidSbk(reason)
    }
}

impl From<UnwritableError> for BookError {
    fn from(reason: UnwritableError) -> Self {
        Self::Unwritable(reason)
    }
}

/// やねうら王のテキスト定跡の1行が読めない理由。抜き書きは 64 文字に切って持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidDbLineError {
    /// 注記でない行が、上限（[`crate::DbLimits::max_line_bytes`]）より長い。
    TooLong,
    /// 注記でない行が UTF-8 として読めない。別の形式のファイルかもしれない。
    NotUtf8,
    /// 最初の局面の行より前に、指し手の形の行がある。先頭が切れたファイルかもしれない。
    MoveBeforePosition(String),
    /// 局面の行でも指し手の行でも注記でもない行がある。別の形式のファイルかもしれない。
    NotABookLine(String),
    /// 局面の行（`sfen ` の後ろ）を、鍵にできない。
    InvalidPosition(InvalidBookKeyError),
    /// 局面の後ろの行の先頭が、指し手の形でない。
    NotAMove(String),
}

impl fmt::Display for InvalidDbLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => write!(f, "the line is too long"),
            Self::NotUtf8 => write!(f, "the line is not UTF-8"),
            Self::MoveBeforePosition(line) => write!(f, "a move before any position `{line}`"),
            Self::NotABookLine(line) => write!(f, "not a line of a YaneuraOu book `{line}`"),
            Self::InvalidPosition(reason) => write!(f, "{reason}"),
            Self::NotAMove(word) => write!(f, "not a move `{word}`"),
        }
    }
}

/// 局面の文字列を、定跡の鍵にできない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidBookKeyError {
    /// 空白だけの文字列。
    Empty,
    /// 盤・手番・持ち駒の3つの欄がそろっていない。
    Incomplete,
    /// 局面の後ろに `moves` と指し手の並びがある。指し手を当てた局面は、呼び出し側が作って渡す。
    MovesAttached,
    /// 局面の後ろ（手数の後ろ）に余分な語がある。抜き書きを持つ。
    ExtraToken(String),
    /// `oxshogi` の SFEN の読み手（[`oxshogi::Position::parse_sfen`]）が読めない。
    InvalidSfen {
        /// 読めなかった SFEN の抜き書き。
        excerpt: String,
        /// 読み手が返した理由。
        reason: InvalidSfenError,
    },
    /// 駒の数が1組の駒を超えるか、同じ側に玉が2枚以上ある。どの定跡にも載らない局面。
    TooManyPieces,
}

impl fmt::Display for InvalidBookKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty position"),
            Self::Incomplete => write!(f, "a position needs a board, a side to move and hands"),
            Self::MovesAttached => write!(f, "moves after a position"),
            Self::ExtraToken(word) => write!(f, "an extra token after a position `{word}`"),
            Self::InvalidSfen { excerpt, reason } => write!(f, "{reason} in `{excerpt}`"),
            Self::TooManyPieces => write!(f, "more pieces than one set"),
        }
    }
}

// 理由の文は `Display` に含めるので、`source` では返さない（原因を辿って並べる表示で2度出ないように）。
impl Error for InvalidBookKeyError {}

impl From<InvalidBookKeyError> for BookError {
    fn from(reason: InvalidBookKeyError) -> Self {
        Self::InvalidKey(reason)
    }
}

/// やねうら王のバイナリ定跡（`.ybb`）が壊れている理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidYbbError {
    /// 頭の 32 バイトがそろっていない。
    ShortHeader,
    /// 先頭の 16 バイトが `YANE-BINBOOK-V1\0` でない。
    Magic,
    /// フラグに、知らないビットが立っている。持つのはフラグの全体。
    UnknownFlags(u64),
    /// 局面の数ぶんの索引が、ファイルに収まらない。
    IndexOutOfFile,
    /// 索引か指し手が、途中で切れている。
    Truncated,
    /// 索引の指し手の位置が、ファイルの外を指している。
    MovesOutOfFile,
    /// 指し手の 16 ビットが、指し手として読めない。持つのはその値。
    InvalidMove(u16),
}

impl fmt::Display for InvalidYbbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShortHeader => write!(f, "the .ybb header is shorter than 32 bytes"),
            Self::Magic => write!(f, "not a .ybb file (wrong magic)"),
            Self::UnknownFlags(flags) => write!(f, "unknown .ybb flags {flags:#x}"),
            Self::IndexOutOfFile => write!(f, "the .ybb index does not fit in the file"),
            Self::Truncated => write!(f, "the .ybb file is truncated"),
            Self::MovesOutOfFile => write!(f, "a .ybb move list points outside the file"),
            Self::InvalidMove(raw) => write!(f, "an unreadable .ybb move {raw:#06x}"),
        }
    }
}

impl Error for InvalidYbbError {}

/// Apery の定跡（`.bin`）が壊れている理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidAperyBinError {
    /// 大きさが項目（16 バイト）の倍数でない。途中で切れたファイルか、別の形式のファイル。持つのは大きさ（バイト）。
    UnalignedSize(u64),
    /// 項目が途中で切れている。開いた後にファイルが短くなった。
    Truncated,
    /// 指し手の 16 ビットが、指し手として読めない。持つのはその値。
    InvalidMove(u16),
}

impl fmt::Display for InvalidAperyBinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnalignedSize(size) => {
                write!(
                    f,
                    "the Apery book size {size} is not a multiple of 16 bytes"
                )
            }
            Self::Truncated => write!(f, "the Apery book is truncated"),
            Self::InvalidMove(raw) => write!(f, "an unreadable Apery book move {raw:#06x}"),
        }
    }
}

impl Error for InvalidAperyBinError {}

/// ShogiGUI の定跡（`.sbk`）が壊れている理由。局面は、並びの中の番号（0 から数える。`Id` と同じ）で指す。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidSbkError {
    /// Protocol Buffers として読めない（途中で切れている、知らない符号化、欄の型が違う、文字列が UTF-8 でない）。持つのは、
    /// 読めなかった欄が始まるバイトの位置。別の形式のファイルかもしれない。
    Malformed {
        /// 読めなかった欄が始まるバイトの位置。
        offset: u64,
    },
    /// 局面の `Id` が、並びの中の番号と違う。
    IdMismatch {
        /// 局面の番号。
        state: u64,
    },
    /// 指し手の `NextStateId` が、並びの外を指す。
    NextStateOutOfRange {
        /// 指し手を持つ局面の番号。
        state: u64,
    },
    /// 指し手の 32 ビットが、指し手として読めない。
    InvalidMove {
        /// 指し手を持つ局面の番号。
        state: u64,
        /// 指し手の値。
        raw: u32,
    },
    /// 局面の SFEN を、定跡の鍵にできない。
    InvalidPosition {
        /// 局面の番号。
        state: u64,
        /// 鍵にできない理由。
        reason: InvalidBookKeyError,
    },
}

impl fmt::Display for InvalidSbkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed { offset } => write!(f, "the .sbk file is malformed at byte {offset}"),
            Self::IdMismatch { state } => write!(f, ".sbk state {state} has a different Id"),
            Self::NextStateOutOfRange { state } => {
                write!(f, "a move of .sbk state {state} points outside the states")
            }
            Self::InvalidMove { state, raw } => {
                write!(f, "an unreadable move {raw:#010x} in .sbk state {state}")
            }
            Self::InvalidPosition { state, reason } => {
                write!(f, ".sbk state {state}: {reason}")
            }
        }
    }
}

// 理由の文は `Display` に含めるので、`source` では返さない（`InvalidBookKeyError` と同じ）。
impl Error for InvalidSbkError {}

/// 定跡に書けない値。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnwritableError {
    /// 指し手か応手が、その形式で書けないか、書いても読み戻せない文字列。抜き書きを持つ。
    Move(String),
    /// 局面・評価値・深さ・手数・指し手の数が、その形式の欄の幅に収まらない。持つのは欄の名前。
    OutOfRange(&'static str),
}

impl fmt::Display for UnwritableError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Move(word) => write!(f, "a move that cannot be written `{word}`"),
            Self::OutOfRange(field) => write!(f, "{field} out of range"),
        }
    }
}

impl Error for UnwritableError {}

#[cfg(test)]
mod tests {
    use super::*;

    // ここから3本は obs-shogi の `src-tauri/src/book/error.rs` のテストを移したもの（版 `8645ca30`）。

    /// 制御文字を見える形にした後の長さで切る。制御文字ばかりの行でも抜き書きが長くならない。
    #[test]
    fn an_excerpt_stays_within_its_budget() {
        for input in ["\u{7}".repeat(10_000), "a".repeat(10_000)] {
            let out = excerpt(&input);
            assert_eq!(out.chars().count(), MAX_EXCERPT_CHARS + 1, "{out:.40}");
            assert!(out.ends_with('…'), "{out:.40}");
        }
    }

    /// 制御文字は見える形にする。タブで欄を区切った行がタブのまま出ると、どこも壊れて見えない。
    #[test]
    fn an_excerpt_shows_control_characters() {
        let out = excerpt("8c8d\tnone\t1");
        assert!(!out.contains('\t'), "{out}");
        assert_eq!(out, "8c8d\\u{9}none\\u{9}1");
        assert_eq!(excerpt("a\u{1b}b"), "a\\u{1b}b");
    }

    #[test]
    fn a_short_excerpt_is_not_marked_as_truncated() {
        assert_eq!(excerpt("7g7f"), "7g7f");
        let exact = "a".repeat(MAX_EXCERPT_CHARS);
        assert_eq!(excerpt(&exact), exact);
    }
}
