//! 定跡の読み書きのエラー。

use std::error::Error;
use std::fmt;
use std::io;

use oxshogi::InvalidSfenError;

/// エラーに引用する文字数の上限。
pub(crate) const MAX_EXCERPT_CHARS: usize = 64;

/// 入力の先頭を、エラーに引用する長さで返す。
///
/// 改行やタブがログの行を崩さないように、制御文字を `\u{…}` の形にする。長さは、その形にした後の文字数で数える。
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

/// 定跡を読み書きできない理由。
///
/// 理由の説明は `Display` に含める。`source` で返すのは [`BookError::Io`] の中身だけ。
#[derive(Debug)]
#[non_exhaustive]
pub enum BookError {
    /// 渡された `Read` / `Write` が返したエラー。
    Io(io::Error),
    /// テキスト定跡に読めない行がある。
    InvalidDbLine {
        /// 行番号。1 から数える。
        line: u64,
        /// 読めない理由。
        reason: InvalidDbLineError,
    },
    /// 並んだ定跡（[`crate::SortedYaneuraouDb`]）に読めない行がある。途中から読むため、行番号の代わりにバイト位置を持つ。
    InvalidDbLineAt {
        /// 行の先頭の、ファイルの先頭からのバイト位置。
        offset: u64,
        /// 読めない理由。
        reason: InvalidDbLineError,
    },
    /// テキスト定跡に局面が1つもない。空の定跡か、途中で切れたファイル。
    NoPositions,
    /// テキスト定跡の局面の行が、`# NOE:` に書かれた数より少ない。途中で切れたファイル。
    Truncated {
        /// `# NOE:` に書かれた局面の数。
        declared: u64,
        /// 読めた局面の行の数。
        read: u64,
    },
    /// 展開した後の大きさの見積もりが、上限（[`crate::DbLimits::max_expanded_bytes`]、または
    /// [`crate::read_shogigui_sbk`] の `max_expanded_bytes`）を超えた。
    TooLarge {
        /// 上限を超えるまでに読んだバイト数。展開できるファイルの大きさの目安になる。
        ///
        /// [`crate::read_yaneuraou_db`] では、最初の局面の行から数える。[`crate::SortedYaneuraouDb`] では、引いた局面の行の次から数える。
        /// `.sbk` では、上限を超えた局面が始まる位置。
        read_bytes: u64,
    },
    /// 並んでいる必要のある定跡が、並んでいない（[`crate::SortedYaneuraouDb`]、[`crate::YaneuraouYbb`]、[`crate::AperyBin`]）。
    NotSorted {
        /// 順序が崩れている箇所の、ファイルの先頭からのバイト位置。局面の行、`.ybb` の索引の1件、または Apery の項目の先頭を指す。
        offset: u64,
    },
    /// バイナリ定跡（`.ybb`）が壊れている。
    InvalidYbb(InvalidYbbError),
    /// Apery の定跡（`.bin`）が壊れている。
    InvalidAperyBin(InvalidAperyBinError),
    /// ShogiGUI の定跡（`.sbk`）が壊れている。
    InvalidSbk(InvalidSbkError),
    /// 定跡の内容を、書き出す形式で表せない。
    Unwritable(UnwritableError),
    /// 局面を定跡の鍵にできない。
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

/// テキスト定跡の行を読めない理由。入力の引用は 64 文字までで切る。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidDbLineError {
    /// 行が上限（[`crate::DbLimits::max_line_bytes`]）より長い。注記の行には返さない。
    TooLong,
    /// UTF-8 として読めない。別の形式のファイルの可能性がある。注記の行には返さない。
    NotUtf8,
    /// 最初の局面の行より前に、指し手の形の行がある。先頭が切れたファイルの可能性がある。
    MoveBeforePosition(String),
    /// 最初の局面の行より前に、局面でも指し手でも注記でもない行がある。別の形式のファイルの可能性がある。
    NotABookLine(String),
    /// 局面の行（`sfen ` の後）を定跡の鍵にできない。
    InvalidPosition(InvalidBookKeyError),
    /// 指し手の行の先頭が、指し手の形ではない。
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

/// 局面の文字列を定跡の鍵にできない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidBookKeyError {
    /// 空白しかない。
    Empty,
    /// 盤面、手番、持ち駒のどれかの欄がない。
    Incomplete,
    /// 局面の後に `moves` がある。呼び出し側で、指し手を指した後の局面にしてから渡す。
    MovesAttached,
    /// 局面の後に余分な語がある。
    ExtraToken(String),
    /// [`oxshogi::Position::parse_sfen`] で読めない。
    InvalidSfen {
        /// 読めない SFEN の引用。
        excerpt: String,
        /// 読めない理由。
        reason: InvalidSfenError,
    },
    /// 駒の数が1組を超えるか、片方の側に玉が2枚以上ある。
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

impl Error for InvalidBookKeyError {}

impl From<InvalidBookKeyError> for BookError {
    fn from(reason: InvalidBookKeyError) -> Self {
        Self::InvalidKey(reason)
    }
}

/// バイナリ定跡を読めない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidYbbError {
    /// ファイルが、先頭の 32 バイトに足りない。
    ShortHeader,
    /// 先頭の 16 バイトが `YANE-BINBOOK-V1\0` でない。
    Magic,
    /// フラグに未知のビットが立っている。フラグ全体の値を持つ。
    UnknownFlags(u64),
    /// 局面の数だけの索引が、ファイルに収まらない。
    IndexOutOfFile,
    /// 索引か指し手の途中でファイルが終わった。
    Truncated,
    /// 索引の指し手の位置が、ファイルの外を指している。
    MovesOutOfFile,
    /// 指し手として読めない。16 ビットの値を持つ。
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

/// Apery の定跡を読めない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidAperyBinError {
    /// ファイルの大きさが、項目の 16 バイトの倍数でない。途中で切れたか、別の形式のファイル。大きさをバイト数で持つ。
    UnalignedSize(u64),
    /// 項目の途中でファイルが終わった。開いた後にファイルが短くなった場合に起きる。
    Truncated,
    /// 指し手として読めない。16 ビットの値を持つ。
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

/// ShogiGUI の定跡を読めない理由。局面は、0 から数えた並びの番号で示す。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidSbkError {
    /// Protocol Buffers として読めない。途中で切れている、知らない符号化がある、欄の型が違う、文字列が UTF-8 でない、のいずれか。
    /// 別の形式のファイルの可能性がある。
    Malformed {
        /// 読めない欄の、ファイルの先頭からのバイト位置。
        offset: u64,
    },
    /// 局面の `Id` が、並びの番号と違う。
    IdMismatch {
        /// 局面の番号。
        state: u64,
    },
    /// 指し手の `NextStateId` が、並びの範囲にない。
    NextStateOutOfRange {
        /// 指し手を持つ局面の番号。
        state: u64,
    },
    /// 指し手として読めない。
    InvalidMove {
        /// 指し手を持つ局面の番号。
        state: u64,
        /// 指し手の 32 ビットの値。
        raw: u32,
    },
    /// 局面の SFEN を定跡の鍵にできない。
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

impl Error for InvalidSbkError {}

/// 定跡の内容を、書き出す形式で表せない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum UnwritableError {
    /// 指し手か応手を、その形式で書けないか、書いても同じ指し手に読み戻せない。入力の引用を持つ。
    Move(String),
    /// 値が、その形式の欄の範囲に収まらない。欄の名前を持つ。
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
    // 次の3つのテストは、obs-shogi の `src-tauri/src/book/error.rs`（版 `8645ca30`）から移した。
    use super::*;

    #[test]
    fn an_excerpt_stays_within_its_budget() {
        for input in ["\u{7}".repeat(10_000), "a".repeat(10_000)] {
            let out = excerpt(&input);
            assert_eq!(out.chars().count(), MAX_EXCERPT_CHARS + 1, "{out:.40}");
            assert!(out.ends_with('…'), "{out:.40}");
        }
    }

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
