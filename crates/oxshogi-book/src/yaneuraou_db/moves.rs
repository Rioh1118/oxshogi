//! テキスト定跡の指し手の行。
//!
//! 行は、空白で区切った `指し手 応手 評価値 深さ 回数` の5つの欄を持つ（やねうら王 wiki「定跡の作成」の「基本構造」）。
//! 配布元によっては、後ろの欄が欠ける。数百 MB の定跡が1つの欄のために読めなくならないように、読めない欄は捨てて数える。

use crate::book::BookMove;

/// 読めずに捨てた欄の数。省略された欄は数えない。
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct DroppedFields {
    pub(crate) ponder: u64,
    pub(crate) numbers: u64,
}

impl DroppedFields {
    pub(crate) fn total(self) -> u64 {
        self.ponder + self.numbers
    }
}

/// 指し手の行を読む。
///
/// 続いた空白を1つの区切りとして扱わない。ShogiHome の v1.20.0 までは、評価値と深さを省くときに空の欄を書いたので、
/// まとめると深さを評価値として読んでしまう。
pub(crate) fn parse_move(line: &str, dropped: &mut DroppedFields) -> BookMove {
    let mut fields = line.splitn(6, ' ');
    let usi_move = fields.next().unwrap_or_default().to_string();
    BookMove {
        usi_move,
        ponder: optional_move(fields.next(), dropped),
        value: optional_number(fields.next(), dropped),
        depth: optional_number(fields.next(), dropped),
        count: optional_number(fields.next(), dropped),
    }
}

/// 指し手の文字数の上限。USI の指し手は最長で5字（`7g7f+`）、`resign` は6字。
const MAX_MOVE_CHARS: usize = 7;

/// 指し手の形（短い ASCII の英数字と `*`、`+`）なら真を返す。[`ABSENT_MOVE`] の語でも真を返す。
///
/// 定跡に現れる語を網羅できないため、USI の文法では検査しない。
pub(crate) fn looks_like_a_move(token: &str) -> bool {
    // 局面の行が途中で切れたファイルでは、指し手の位置に `sfen` が来る。
    if token == "sfen" {
        return false;
    }
    !token.is_empty()
        && token.chars().count() <= MAX_MOVE_CHARS
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '*' || c == '+')
}

/// 値がないことを表す語。
///
/// やねうら王 wiki「定跡の作成」の「基本構造」は、応手がないときに `none` と書くとする。ShogiHome は、評価値と深さを省くときにも
/// `none` と書く（[ShogiHome src/background/book/yaneuraou.ts](https://github.com/sunfish-shogi/shogihome/blob/v1.29.0/src/background/book/yaneuraou.ts)
/// の `SCORE_NONE`・`DEPTH_NONE`）。`None`・`resign` は obs-shogi の読み手が、やねうら王 `source/book/book.cpp:114-115`
/// （`v9.40`）を読んで足したもの。
pub(crate) const ABSENT_MOVE: [&str; 3] = ["none", "None", "resign"];

fn optional_move(token: Option<&str>, dropped: &mut DroppedFields) -> Option<String> {
    let token = token?.trim();
    if token.is_empty() || ABSENT_MOVE.contains(&token) {
        return None;
    }
    if !looks_like_a_move(token) {
        dropped.ponder += 1;
        return None;
    }
    Some(token.to_string())
}

fn optional_number<T: std::str::FromStr>(
    token: Option<&str>,
    dropped: &mut DroppedFields,
) -> Option<T> {
    let token = token?.trim();
    if token.is_empty() || ABSENT_MOVE.contains(&token) {
        return None;
    }
    match token.parse() {
        Ok(value) => Some(value),
        Err(_) => {
            dropped.numbers += 1;
            None
        }
    }
}

pub(crate) fn first_token(line: &str) -> &str {
    line.split(' ').next().unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sfen_keyword_is_not_a_candidate_move() {
        assert!(!looks_like_a_move("sfen"));
        assert!(looks_like_a_move("7g7f"));
    }

    #[test]
    fn the_shape_check_is_not_a_usi_grammar() {
        for token in ["+", "*", "0", "win", "abcdefg"] {
            assert!(looks_like_a_move(token), "{token}");
        }
        for token in ["", "これは指し手ではない", "<html>", "12345678"] {
            assert!(!looks_like_a_move(token), "{token}");
        }
    }

    #[test]
    fn dropped_fields_are_counted() {
        let mut dropped = DroppedFields::default();
        let parsed = parse_move("7g7f ここには指し手が来るはず x 32 1", &mut dropped);
        assert_eq!(parsed.usi_move, "7g7f");
        assert_eq!(parsed.ponder, None);
        assert_eq!(parsed.value, None);
        assert_eq!(dropped.ponder, 1);
        assert_eq!(dropped.numbers, 1);
    }

    #[test]
    fn an_omitted_field_is_not_counted_as_dropped() {
        for line in ["7g7f none  32 5", "7g7f none none none 103"] {
            let mut dropped = DroppedFields::default();
            parse_move(line, &mut dropped);
            assert_eq!(dropped.total(), 0, "{line}");
        }
    }
}
