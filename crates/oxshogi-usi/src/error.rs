//! メッセージを読めない理由と、命令を作れない理由。

use std::error::Error;
use std::fmt;

/// エラーに入れる語の文字数の上限。エンジンが長い語を出力しても、エラーを大きくしない。
pub(crate) const MAX_SHOWN_WORD_CHARS: usize = 32;

pub(crate) fn shown_word(word: &str) -> String {
    word.chars().take(MAX_SHOWN_WORD_CHARS).collect()
}

/// USI のメッセージを読めない理由、または命令を作れない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidUsiMessageError {
    /// 行が空か、空白だけである。
    Empty,
    /// 行の途中に改行がある。命令を作る場合は、名前か値に改行か NUL がある。
    LineBreak,
    /// 最初の語が、知らない命令または返事である。語は先頭の 32 文字までを持つ。
    UnknownCommand(String),
    /// 最初の語に続く内容が正しくない。最初の語を持つ。
    Malformed(&'static str),
    /// `option` の行が正しくない。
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

/// `option` の行を読めない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidOptionLineError {
    /// `option` で始まらない。
    NotAnOptionLine,
    /// `option` の次が `name` でないか、名前が空である。
    MissingName,
    /// `type` がないか、`type` の次に語がない。
    MissingType,
    /// `type` の次の語が、知らない型である。語は先頭の 32 文字までを持つ。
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
