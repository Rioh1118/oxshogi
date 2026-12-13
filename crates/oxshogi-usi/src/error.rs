//! メッセージを読めなかった理由と、命令を作れなかった理由。

use std::error::Error;
use std::fmt;

/// 理由に載せる、エンジンが返した語の長さ（文字）。長い語を吐き続けるエンジンでも、エラーが大きくならないように切る。
pub(crate) const MAX_SHOWN_WORD_CHARS: usize = 32;

/// 語を理由に載せる長さに切る。
pub(crate) fn shown_word(word: &str) -> String {
    word.chars().take(MAX_SHOWN_WORD_CHARS).collect()
}

/// USI のメッセージ1行を読めなかった理由と、命令を作れなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidUsiMessageError {
    /// 空白だけの行。
    Empty,
    /// 行の途中に `\r` か `\n` がある。読むときは2行を1つに渡した行、作るときは書くと2行に割れる値。
    LineBreak,
    /// 最初の語が、その向きのメッセージの語でない。語は長さを切って持つ。
    UnknownCommand(String),
    /// 最初の語はメッセージの語だが、後ろの語の並びが USI の形でない。持つのはメッセージの語（`go`、`info` など）。
    Malformed(&'static str),
    /// `option` の行の形が崩れている。
    Option(InvalidOptionLineError),
}

impl fmt::Display for InvalidUsiMessageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty line"),
            Self::LineBreak => write!(f, "a line break inside a line"),
            Self::UnknownCommand(word) => write!(f, "unknown command `{word}`"),
            Self::Malformed(command) => write!(f, "malformed `{command}`"),
            Self::Option(reason) => write!(f, "{reason}"),
        }
    }
}

impl Error for InvalidUsiMessageError {}

impl From<InvalidOptionLineError> for InvalidUsiMessageError {
    fn from(reason: InvalidOptionLineError) -> Self {
        Self::Option(reason)
    }
}

/// `option` の行を読めなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidOptionLineError {
    /// `option` で始まっていない。
    NotAnOptionLine,
    /// `option` の次が `name` でないか、名前が空（`name` の直後が型の欄の `type`、または `name` の後に何も無い）。
    MissingName,
    /// `type` の語が無いか、`type` の次に語が無い。
    MissingType,
    /// `type` の次の語が型の名前でない。語はエンジンが返したものなので、長さを切って持つ。
    UnknownType(String),
}

impl fmt::Display for InvalidOptionLineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnOptionLine => write!(f, "not an option line"),
            Self::MissingName => write!(f, "no name"),
            Self::MissingType => write!(f, "no `type`"),
            Self::UnknownType(kind) => write!(f, "unknown type `{kind}`"),
        }
    }
}

impl Error for InvalidOptionLineError {}
