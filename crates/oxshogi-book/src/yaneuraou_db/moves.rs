//! 指し手の行を1つの候補手に読む。
//!
//! 行は空白で区切った5つの欄 `指し手 応手 評価値 深さ 回数`（やねうら王 wiki「定跡の作成」の「基本構造」）。後ろの欄ほど
//! 配布元によって欠ける。欠けや読めない欄は失敗にせず、読めなかった欄を数えて返す。1つの欄のために数百 MB の定跡を
//! 捨てないため。

use crate::book::BookMove;

/// 読めずに捨てた欄の数。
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

/// 指し手の行を1つ読む。
///
/// 区切りは空白1つで数え、連なった空白を1つにまとめない。ShogiHome の v1.20.0 までは評価値と深さを省くときに空の欄を
/// 書いたので、まとめると欄が1つずつずれ、深さが評価値として読まれる。
pub(crate) fn parse_move(line: &str, dropped: &mut DroppedFields) -> BookMove {
    // 6つ目からは形式に無い。残りを1つにまとめて、後ろに何か付いていても欄をずらさない。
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

/// 指し手の文字列としてありうる最長。USI の指し手は最長5字（`7g7f+`）、「指し手が無い」の `resign` は6字。
const MAX_MOVE_CHARS: usize = 7;

/// 指し手の文字列としてありうる形か。短い ASCII の英数字と `*`・`+` だけでできていること。
///
/// 文字列の一覧は持たない。定跡が使う文字列を網羅できないので、一覧で断ると読めるはずの定跡が開けなくなる。
/// 「指し手が無い」の文字列（[`ABSENT_MOVE`]）もこの形を満たす。落とすのは呼び出し側。
pub(crate) fn looks_like_a_move(token: &str) -> bool {
    // `sfen` の行の途中で切れたファイルでは、この語が指し手の位置に来る。形は満たすので、文字列で外す。
    if token == "sfen" {
        return false;
    }
    !token.is_empty()
        && token.chars().count() <= MAX_MOVE_CHARS
        && token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '*' || c == '+')
}

/// 欄が無いことを表す文字列。やねうら王 wiki「定跡の作成」の「基本構造」は応手の無いときに `none` と書くとし、ShogiHome は
/// 評価値と深さを省くときにも `none` と書く（[ShogiHome src/background/book/yaneuraou.ts](https://github.com/sunfish-shogi/shogihome/blob/v1.29.0/src/background/book/yaneuraou.ts)
/// の `SCORE_NONE`・`DEPTH_NONE`）。`None`・`resign` は obs-shogi の読み手が、やねうら王 `source/book/book.cpp:114-115`
/// （`v9.40`）を読んで足したもの。指し手の欄と応手の欄の両方で見る。
pub(crate) const ABSENT_MOVE: [&str; 3] = ["none", "None", "resign"];

fn optional_move(token: Option<&str>, dropped: &mut DroppedFields) -> Option<String> {
    let token = token?.trim();
    if token.is_empty() || ABSENT_MOVE.contains(&token) {
        return None;
    }
    // 形を満たさない応手は捨てる。候補手そのものは残るので、定跡は引ける。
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
    // 省いた欄は「読めなかった」ではないので数えない。数えると、正しい定跡と読み損ねた定跡が見分けられない。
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

/// 行の先頭の語。区切りは空白1つ（[`parse_move`] と同じ数え方）。
pub(crate) fn first_token(line: &str) -> &str {
    line.split(' ').next().unwrap_or(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `sfen` の行の途中で切れたファイルでは、`sfen` が指し手の位置に来る。形は満たすので、文字列で外す。
    #[test]
    fn the_sfen_keyword_is_not_a_candidate_move() {
        assert!(!looks_like_a_move("sfen"));
        assert!(looks_like_a_move("7g7f"));
    }

    /// 形の検査は USI の文法ではない。狭めると、知らない文字列を使った定跡をファイルごと断ることになる。
    #[test]
    fn the_shape_check_is_not_a_usi_grammar() {
        for token in ["+", "*", "0", "win", "abcdefg"] {
            assert!(looks_like_a_move(token), "{token}");
        }
        for token in ["", "これは指し手ではない", "<html>", "12345678"] {
            assert!(!looks_like_a_move(token), "{token}");
        }
    }

    /// 捨てた欄を数える。数えないと、読み損ねたことに気づく手がかりが無い。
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

    /// 省いた欄は捨てた欄に数えない。ShogiHome の今の書き方（`7g7f none none none 103`）でも数えない。
    #[test]
    fn an_omitted_field_is_not_counted_as_dropped() {
        for line in ["7g7f none  32 5", "7g7f none none none 103"] {
            let mut dropped = DroppedFields::default();
            parse_move(line, &mut dropped);
            assert_eq!(dropped.total(), 0, "{line}");
        }
    }
}
