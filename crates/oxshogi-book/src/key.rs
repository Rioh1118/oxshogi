//! 局面を、定跡を引く鍵にする。
//!
//! SFEN の中身は `oxshogi` の読み手（[`Position::parse_sfen`]）が読み、書き手（[`Position::sfen`]）が書く。ここが持つのは、
//! SFEN の前後に付く語（`position`・`sfen`・`startpos`・手数・`moves`）の扱いと、駒の数の検査だけ。

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use oxshogi::{count_not_existing_pieces, Color, PieceType, Position, Square};

use crate::error::{excerpt, InvalidBookKeyError};

/// 定跡の鍵。局面の SFEN から手数を落とした `盤 手番 持ち駒` の文字列。
///
/// 同じ局面は、空きの升の数字の分け方・持ち駒の並び・手数・前置きによらず同じ鍵になる。定跡は同じ局面を手数違いで
/// 別の項目にしないので、手数は鍵に入れない（やねうら王の `IgnoreBookPly` を有効にしたときと同じ引き方）。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BookKey(String);

impl BookKey {
    /// 局面の鍵を作る。
    ///
    /// 駒の数が1組の駒（歩 18、香・桂・銀・金 4、角・飛・玉 2）を超えるか、同じ側に玉が2枚以上あれば
    /// [`InvalidBookKeyError::TooManyPieces`]。そういう局面はどの定跡にも載らないので、「定跡に無い」と見分けられるように断る。
    pub fn from_position(position: &Position) -> Result<Self, InvalidBookKeyError> {
        check_piece_counts(position)?;
        let mut key = position.sfen_without_ply();
        // 定跡を展開している間ずっと持つので、余分な容量を持たせない。
        key.shrink_to_fit();
        Ok(Self(key))
    }

    /// 鍵の文字列（`盤 手番 持ち駒`）。
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 鍵の局面。
    ///
    /// # Errors
    ///
    /// 鍵の文字列を局面として読めなければ [`InvalidBookKeyError::InvalidSfen`]。[`BookKey`] の読み手を通った鍵では起きない。
    pub fn to_position(&self) -> Result<Position, InvalidBookKeyError> {
        parse_sfen(&self.0)
    }
}

impl fmt::Display for BookKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for BookKey {
    type Err = InvalidBookKeyError;

    /// 局面の文字列から鍵を作る。
    ///
    /// 受けるのは、SFEN（手数は省いてよい）と、その前に `sfen`・`position sfen` を付けたもの、`startpos`・`position startpos`。
    /// 語の間の空白はいくつでもよい。`moves` と指し手の並びが付いたものは、指し手を当てずに捨てると別の局面の候補手を返すので
    /// [`InvalidBookKeyError::MovesAttached`] で断る。
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse_position(text).map(|(key, _)| key)
    }
}

/// 局面の文字列を読み、鍵と、書いてあれば手数を返す。手数の欄が 10 進の `u32` として読めなければ手数は `None`。
pub(crate) fn parse_position(text: &str) -> Result<(BookKey, Option<u32>), InvalidBookKeyError> {
    let mut words = text.split_whitespace().peekable();
    if words.peek() == Some(&"position") {
        words.next();
    }
    if words.peek() == Some(&"startpos") {
        words.next();
        reject_rest(&mut words)?;
        return Ok((BookKey::from_position(&Position::new())?, None));
    }
    if words.peek() == Some(&"sfen") {
        words.next();
    }
    let board = words.next().ok_or(InvalidBookKeyError::Empty)?;
    let (Some(color), Some(hand)) = (words.next(), words.next()) else {
        return Err(InvalidBookKeyError::Incomplete);
    };
    let ply = match words.next() {
        Some("moves") => return Err(InvalidBookKeyError::MovesAttached),
        ply => ply,
    };
    reject_rest(&mut words)?;

    let fields = [Some(board), Some(color), Some(hand), ply];
    let sfen = joined_by_single_spaces(text, &fields).map_or_else(
        || {
            Cow::Owned(
                fields
                    .iter()
                    .flatten()
                    .copied()
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        },
        Cow::Borrowed,
    );
    let position = parse_sfen(&sfen)?;
    let ply = ply.and_then(|ply| {
        ply.bytes()
            .all(|byte| byte.is_ascii_digit())
            .then(|| ply.parse().ok())
            .flatten()
    });
    Ok((BookKey::from_position(&position)?, ply))
}

/// `text` の中で、`fields` の語が空白1つずつで並んでいれば、その範囲を返す。語は `text` を切り出したもの。
///
/// 定跡の局面の行はほとんどがこの形なので、組み直さずに読み手へ渡せる。
fn joined_by_single_spaces<'a>(text: &'a str, fields: &[Option<&str>]) -> Option<&'a str> {
    let mut words = fields.iter().flatten();
    let first = words.next()?;
    let start = (first.as_ptr() as usize).checked_sub(text.as_ptr() as usize)?;
    let mut end = start + first.len();
    for word in words {
        let at = (word.as_ptr() as usize).checked_sub(text.as_ptr() as usize)?;
        if at != end + 1 || text.as_bytes().get(end) != Some(&b' ') {
            return None;
        }
        end = at + word.len();
    }
    text.get(start..end)
}

fn parse_sfen(sfen: &str) -> Result<Position, InvalidBookKeyError> {
    Position::parse_sfen(sfen).map_err(|reason| InvalidBookKeyError::InvalidSfen {
        excerpt: excerpt(sfen),
        reason,
    })
}

fn reject_rest<'a>(words: &mut impl Iterator<Item = &'a str>) -> Result<(), InvalidBookKeyError> {
    match words.next() {
        None => Ok(()),
        Some("moves") => Err(InvalidBookKeyError::MovesAttached),
        Some(extra) => Err(InvalidBookKeyError::ExtraToken(excerpt(extra))),
    }
}

fn check_piece_counts(position: &Position) -> Result<(), InvalidBookKeyError> {
    let missing = count_not_existing_pieces(position);
    let unpromoted = [
        PieceType::Pawn,
        PieceType::Lance,
        PieceType::Knight,
        PieceType::Silver,
        PieceType::Gold,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::King,
    ];
    if unpromoted.into_iter().any(|kind| missing[kind] < 0) {
        return Err(InvalidBookKeyError::TooManyPieces);
    }
    // 合計の2枚だけを見ると、片側に2枚・もう片側に0枚の局面が通る。
    let (mut black_kings, mut white_kings) = (0, 0);
    for square in Square::ALL {
        match position.board().at(square) {
            Some(piece) if piece.kind() == PieceType::King => match piece.color() {
                Color::Black => black_kings += 1,
                Color::White => white_kings += 1,
            },
            _ => {}
        }
    }
    if black_kings > 1 || white_kings > 1 {
        return Err(InvalidBookKeyError::TooManyPieces);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
