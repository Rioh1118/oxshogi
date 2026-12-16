//! エンジンから GUI への返事（`id`、`option`、`usiok`、`readyok`、`info`、`bestmove`、`checkmate`）。

use crate::error::{shown_word, InvalidUsiMessageError};
use crate::option::OptionDefinition;
use crate::words::{one_line, text_after, word_iter, Word};
use oxshogi::{parse_usi_move, MoveFrom, HAND_PIECE_TYPES};
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

/// エンジンから GUI への返事1行。
///
/// 読むのは [`FromStr`]、書くのは [`fmt::Display`]（行末の改行は付けない）。指し手（`bestmove`、`currmove`、`pv`、
/// `checkmate` の手）は、局面が無いと `oxshogi` の [`Move`](oxshogi::Move) にできないので、USI の文字列のまま持つ。
/// 読み筋は [`oxshogi::parse_usi_pv`] に局面と一緒に渡して指し手にする。1手は [`oxshogi::Position::create_move_by_usi`]。
///
/// 文字列の欄（名前、`info string` の文など）に改行を入れて書くと、行が割れる。読んだ値は改行を持たない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCommand {
    /// `id name …` / `id author …`。
    Id(Id),
    /// `usiok`。
    UsiOk,
    /// `readyok`。
    ReadyOk,
    /// `option name … type …`。
    Option(OptionDefinition),
    /// `info …`。欄は行に並んだ順。`info` だけの行は空の並び。
    Info(Vec<InfoField>),
    /// `bestmove …`。
    BestMove(BestMove),
    /// `checkmate …`。詰み探索（`go mate`）の答え。
    Checkmate(Checkmate),
}

/// `id` の欄。値は語の後ろから行末まで（行末の空白は落とす）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Id {
    /// `id name …`。エンジンの名前。
    Name(String),
    /// `id author …`。作者。
    Author(String),
}

/// `info` の欄1つ。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InfoField {
    /// `depth`。
    Depth(u64),
    /// `seldepth`。
    SelDepth(u64),
    /// `time`。ミリ秒。
    Time(Duration),
    /// `nodes`。
    Nodes(u64),
    /// `nps`。
    Nps(u64),
    /// `hashfull`。千分率。
    HashFull(u64),
    /// `multipv`。
    MultiPv(u64),
    /// `currmove`。いま調べている手の USI の文字列。
    CurrMove(String),
    /// `score`。
    Score(Score),
    /// `pv`。行末までの語を、読み筋の USI の指し手の並びとして持つ。
    Pv(Vec<String>),
    /// `string`。行末までの文。空白を詰めず、行末の空白だけを落とす。
    String(String),
}

/// `info score` の評価値。手番の側から見た値。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Score {
    /// 値。
    pub value: ScoreValue,
    /// `lowerbound` / `upperbound`。無ければ値は正確。
    pub bound: Option<ScoreBound>,
}

/// 評価値の値。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreValue {
    /// `cp <n>`。歩1枚を 100 とする点数。
    Cp(i64),
    /// `mate <n>`。詰みまでの手数。負なら詰まされる。
    Mate(i64),
    /// `mate +`。手数の分からない詰み。
    MateWinning,
    /// `mate -`。手数の分からない詰まされ。
    MateLosing,
}

/// 評価値が上限か下限か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreBound {
    /// `lowerbound`。本当の値はこれ以上。
    Lower,
    /// `upperbound`。本当の値はこれ以下。
    Upper,
}

/// `bestmove` の答え。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BestMove {
    /// 指す手と、先読みしてほしい相手の手。手は USI の文字列で、文字列を見ない（エンジンの返した語をそのまま持つ）。
    Move {
        /// 指す手。
        best: String,
        /// `ponder` の手。
        ponder: Option<String>,
    },
    /// `resign`。
    Resign,
    /// `win`。入玉宣言。
    Win,
}

/// `checkmate` の答え。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Checkmate {
    /// 詰み手順。どの手も USI の指し手の文字列（`7g7f`、`8h2b+`、`P*5e`）。局面に当てられるかは見ない。
    Mate(Vec<String>),
    /// `nomate`。詰まない。
    NoMate,
    /// `timeout`。時間内に決まらない。
    Timeout,
    /// `notimplemented`。詰み探索をしない。
    NotImplemented,
}

/// `token` が USI の指し手の文字列か（`7g7f`、`8h2b+`、`P*5e`）。局面に当てられるかは見ない。
///
/// 読むのは `oxshogi` の [`parse_usi_move`] で、読んだ手を書き直して同じ文字列になるかを見る。`parse_usi_move` は打つ駒の
/// 小文字（`p*5e`）、玉を打つ手、打って成る手、後ろの余計な字（`7g7fx`）も読むが、どれも断る。
pub(crate) fn is_usi_move_token(token: &str) -> bool {
    let Some((from, to, promote)) = parse_usi_move(token) else {
        return false;
    };
    let spelled = match from {
        MoveFrom::Square(from) => format!(
            "{}{}{}",
            from.usi(),
            to.usi(),
            if promote { "+" } else { "" }
        ),
        MoveFrom::Drop(kind) => {
            let piece = token.get(..1).unwrap_or_default();
            let hand_piece =
                HAND_PIECE_TYPES.contains(&kind) && piece.bytes().all(|b| b.is_ascii_uppercase());
            if !hand_piece {
                return false;
            }
            format!("{piece}*{}", to.usi())
        }
    };
    spelled == token
}

impl FromStr for EngineCommand {
    type Err = InvalidUsiMessageError;

    /// エンジンからの返事1行を読む。行末の `\r` と `\n` は落とす。`usiok` と `readyok` の後ろの語は読まない。
    ///
    /// # Errors
    ///
    /// 空白だけの行は [`InvalidUsiMessageError::Empty`]、行の途中に改行があれば [`InvalidUsiMessageError::LineBreak`]、
    /// 最初の語が返事の語でなければ [`InvalidUsiMessageError::UnknownCommand`]、`option` の行の形が崩れていれば
    /// [`InvalidUsiMessageError::Option`]、ほかの返事の後ろの語の並びが崩れていれば [`InvalidUsiMessageError::Malformed`]。
    /// `info` は、知らない欄、数と読めない値、`i64`（`depth` などは `u64`）に入らない数で崩れているとする。
    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let line = one_line(line)?;
        let mut all = word_iter(line);
        let Some(command) = all.next() else {
            return Err(InvalidUsiMessageError::Empty);
        };
        // 解析中は毎秒数千行届くので、`info` だけは語の列を作らずに、前から1語ずつ読む。
        if command.text == "info" {
            return Ok(Self::Info(read_info(line, all)?));
        }
        let rest: Vec<Word<'_>> = all.collect();
        let rest = rest.as_slice();
        Ok(match command.text {
            "id" => Self::Id(match rest.first() {
                Some(key) if key.text == "name" => Id::Name(text_after(line, key).to_string()),
                Some(key) if key.text == "author" => Id::Author(text_after(line, key).to_string()),
                _ => return Err(InvalidUsiMessageError::Malformed("id")),
            }),
            "usiok" => Self::UsiOk,
            "readyok" => Self::ReadyOk,
            "option" => Self::Option(line.parse()?),
            "bestmove" => Self::BestMove(read_bestmove(rest)?),
            "checkmate" => Self::Checkmate(read_checkmate(rest)?),
            other => return Err(InvalidUsiMessageError::UnknownCommand(shown_word(other))),
        })
    }
}

/// `info` の行の欄の数の見込み。エンジンが探索中に送る行（`depth`・`seldepth`・`score`・`nodes`・`nps`・`hashfull`・
/// `time`・`multipv`・`pv`）が、伸ばし直さずに収まる。
const USUAL_INFO_FIELDS: usize = 10;

/// 読み筋の手の数を見積もって先に確保する数の上限。実機の読み筋は数十手。
const MAX_PV_HINT: usize = 128;

fn read_info<'a>(
    line: &'a str,
    rest: impl Iterator<Item = Word<'a>>,
) -> Result<Vec<InfoField>, InvalidUsiMessageError> {
    let malformed = InvalidUsiMessageError::Malformed("info");
    let mut rest = rest.peekable();
    let mut fields = Vec::with_capacity(USUAL_INFO_FIELDS);
    while let Some(key) = rest.next() {
        // `pv` と `string` は行末までを取るので、最後の欄になる。
        match key.text {
            "pv" => {
                // USI の手は空白を含めて 5〜6 バイトなので、残りのバイト数の 1/5 で手の数を上から見積もる。空白の無い
                // 長い語を送られても、見積もりだけで大きく確保しないよう、上限で切る。
                let after = line.len().saturating_sub(key.at + key.text.len());
                let mut moves = Vec::with_capacity((after / 5).min(MAX_PV_HINT));
                moves.extend(rest.map(|w| w.text.to_string()));
                fields.push(InfoField::Pv(moves));
                break;
            }
            "string" => {
                fields.push(InfoField::String(text_after(line, &key).to_string()));
                break;
            }
            _ => {}
        }
        let value = rest.next().map(|w| w.text);
        let count = || {
            value
                .and_then(|v| v.parse::<u64>().ok())
                .ok_or(malformed.clone())
        };
        let field = match key.text {
            "depth" => InfoField::Depth(count()?),
            "seldepth" => InfoField::SelDepth(count()?),
            "time" => InfoField::Time(Duration::from_millis(count()?)),
            "nodes" => InfoField::Nodes(count()?),
            "nps" => InfoField::Nps(count()?),
            "hashfull" => InfoField::HashFull(count()?),
            "multipv" => InfoField::MultiPv(count()?),
            "currmove" => InfoField::CurrMove(value.ok_or(malformed.clone())?.to_string()),
            "score" => {
                let number = rest.next().map(|w| w.text);
                let score_value = match (value, number) {
                    (Some("cp"), Some(n)) => {
                        ScoreValue::Cp(n.parse().map_err(|_| malformed.clone())?)
                    }
                    (Some("mate"), Some("+")) => ScoreValue::MateWinning,
                    (Some("mate"), Some("-")) => ScoreValue::MateLosing,
                    (Some("mate"), Some(n)) => {
                        ScoreValue::Mate(n.parse().map_err(|_| malformed.clone())?)
                    }
                    _ => return Err(malformed),
                };
                let bound = match rest.peek().map(|w| w.text) {
                    Some("lowerbound") => Some(ScoreBound::Lower),
                    Some("upperbound") => Some(ScoreBound::Upper),
                    _ => None,
                };
                if bound.is_some() {
                    rest.next();
                }
                InfoField::Score(Score {
                    value: score_value,
                    bound,
                })
            }
            _ => return Err(malformed),
        };
        fields.push(field);
    }
    Ok(fields)
}

fn read_bestmove(rest: &[Word<'_>]) -> Result<BestMove, InvalidUsiMessageError> {
    let texts: Vec<&str> = rest.iter().map(|w| w.text).collect();
    Ok(match texts.as_slice() {
        ["resign"] => BestMove::Resign,
        ["win"] => BestMove::Win,
        [best] => BestMove::Move {
            best: (*best).to_string(),
            ponder: None,
        },
        [best, "ponder", ponder] => BestMove::Move {
            best: (*best).to_string(),
            ponder: Some((*ponder).to_string()),
        },
        _ => return Err(InvalidUsiMessageError::Malformed("bestmove")),
    })
}

fn read_checkmate(rest: &[Word<'_>]) -> Result<Checkmate, InvalidUsiMessageError> {
    let texts: Vec<&str> = rest.iter().map(|w| w.text).collect();
    Ok(match texts.as_slice() {
        ["nomate"] => Checkmate::NoMate,
        ["timeout"] => Checkmate::Timeout,
        ["notimplemented"] => Checkmate::NotImplemented,
        moves if !moves.is_empty() && moves.iter().all(|m| is_usi_move_token(m)) => {
            Checkmate::Mate(moves.iter().map(|m| (*m).to_string()).collect())
        }
        _ => return Err(InvalidUsiMessageError::Malformed("checkmate")),
    })
}

impl fmt::Display for EngineCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Id(Id::Name(name)) => write!(f, "id name {name}"),
            Self::Id(Id::Author(author)) => write!(f, "id author {author}"),
            Self::UsiOk => write!(f, "usiok"),
            Self::ReadyOk => write!(f, "readyok"),
            Self::Option(option) => write!(f, "{option}"),
            Self::Info(fields) => {
                write!(f, "info")?;
                for field in fields {
                    write!(f, " {field}")?;
                }
                Ok(())
            }
            Self::BestMove(BestMove::Move { best, ponder }) => {
                write!(f, "bestmove {best}")?;
                if let Some(ponder) = ponder {
                    write!(f, " ponder {ponder}")?;
                }
                Ok(())
            }
            Self::BestMove(BestMove::Resign) => write!(f, "bestmove resign"),
            Self::BestMove(BestMove::Win) => write!(f, "bestmove win"),
            Self::Checkmate(Checkmate::Mate(moves)) => write!(f, "checkmate {}", moves.join(" ")),
            Self::Checkmate(Checkmate::NoMate) => write!(f, "checkmate nomate"),
            Self::Checkmate(Checkmate::Timeout) => write!(f, "checkmate timeout"),
            Self::Checkmate(Checkmate::NotImplemented) => write!(f, "checkmate notimplemented"),
        }
    }
}

impl fmt::Display for InfoField {
    /// 欄を、前に空白を置かずに書く（`depth 10`、`score cp 50 lowerbound`、`pv 7g7f 3c3d`）。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Depth(n) => write!(f, "depth {n}"),
            Self::SelDepth(n) => write!(f, "seldepth {n}"),
            Self::Time(time) => write!(f, "time {}", time.as_millis()),
            Self::Nodes(n) => write!(f, "nodes {n}"),
            Self::Nps(n) => write!(f, "nps {n}"),
            Self::HashFull(n) => write!(f, "hashfull {n}"),
            Self::MultiPv(n) => write!(f, "multipv {n}"),
            Self::CurrMove(played) => write!(f, "currmove {played}"),
            Self::Score(score) => {
                match score.value {
                    ScoreValue::Cp(n) => write!(f, "score cp {n}")?,
                    ScoreValue::Mate(n) => write!(f, "score mate {n}")?,
                    ScoreValue::MateWinning => write!(f, "score mate +")?,
                    ScoreValue::MateLosing => write!(f, "score mate -")?,
                }
                match score.bound {
                    Some(ScoreBound::Lower) => write!(f, " lowerbound"),
                    Some(ScoreBound::Upper) => write!(f, " upperbound"),
                    None => Ok(()),
                }
            }
            Self::Pv(moves) => {
                write!(f, "pv")?;
                for played in moves {
                    write!(f, " {played}")?;
                }
                Ok(())
            }
            Self::String(text) if text.is_empty() => write!(f, "string"),
            Self::String(text) => write!(f, "string {text}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxshogi::{parse_usi_pv, Position};

    fn parse(line: &str) -> EngineCommand {
        line.parse().unwrap_or_else(|e| panic!("{e}: {line}"))
    }

    fn error(line: &str) -> InvalidUsiMessageError {
        line.parse::<EngineCommand>().unwrap_err()
    }

    /// 返事の種類ごとに、読んで書くと同じ行に戻る
    #[test]
    fn every_kind_of_reply_is_written_back_as_it_was() {
        for line in [
            "id name YaneuraOu NNUE V9.00Git 64APPLEM1 TOURNAMENT",
            "id author by  yaneurao",
            "usiok",
            "readyok",
            "option name Threads type spin default 4 min 1 max 1024",
            "info depth 10 seldepth 14 score cp 52 nodes 123456 nps 987654 hashfull 12 time 1141 pv 7g7f 3c3d 2g2f",
            "info multipv 2 score cp -1521 upperbound depth 3 pv 3a3b L*4h 4c4d",
            "info score mate 5 lowerbound pv G*8f 9f9g",
            "info score mate -3",
            "info score mate +",
            "info score mate - upperbound",
            "info currmove 7g7f",
            "info nodes 120000 nps 116391 multipv 1 currmove 1 hashfull 104",
            "info string 7g7f (70%)  評価値  あり",
            "info string",
            "info pv",
            "info",
            "bestmove 7g7f",
            "bestmove 8h2b+ ponder 3a2b",
            "bestmove resign",
            "bestmove win",
            "checkmate G*8f 9f9g 8f8g 9g9h 8g8h+",
            "checkmate nomate",
            "checkmate timeout",
            "checkmate notimplemented",
        ] {
            assert_eq!(parse(line).to_string(), line);
        }
    }

    /// `i32` を超える数を読む（usi crate 0.6.2 は行ごと読めない）
    #[test]
    fn numbers_beyond_i32_are_read() {
        assert_eq!(
            parse("info nodes 5000000000 nps 3000000000 time 4000000000 score cp -3000000000"),
            EngineCommand::Info(vec![
                InfoField::Nodes(5_000_000_000),
                InfoField::Nps(3_000_000_000),
                InfoField::Time(Duration::from_millis(4_000_000_000)),
                InfoField::Score(Score {
                    value: ScoreValue::Cp(-3_000_000_000),
                    bound: None
                }),
            ])
        );
        assert_eq!(
            error("info score cp 99999999999999999999"),
            InvalidUsiMessageError::Malformed("info")
        );
    }

    /// 行末の `score` を落とさない（usi crate 0.6.2 は後ろに語が無い `score` を黙って落とす）
    #[test]
    fn a_score_at_the_end_of_the_line_is_kept() {
        assert_eq!(
            parse("info depth 1 score cp 50"),
            EngineCommand::Info(vec![
                InfoField::Depth(1),
                InfoField::Score(Score {
                    value: ScoreValue::Cp(50),
                    bound: None
                }),
            ])
        );
    }

    /// `seldepth` は `depth` の直後でなくてもよい
    #[test]
    fn seldepth_may_stand_alone() {
        assert_eq!(
            parse("info seldepth 5"),
            EngineCommand::Info(vec![InfoField::SelDepth(5)])
        );
    }

    /// 読み筋は oxshogi の `parse_usi_pv`（#22）で局面の上の指し手にする
    #[test]
    fn the_pv_of_an_info_line_is_read_with_the_position() {
        let EngineCommand::Info(fields) = parse("info depth 3 score cp 30 pv 7g7f 3c3d 8h2b+")
        else {
            panic!("info として読めていない");
        };
        let Some(InfoField::Pv(pv)) = fields.last() else {
            panic!("読み筋が無い");
        };
        let (moves, error) = parse_usi_pv(&Position::new(), pv);
        assert_eq!(error, None);
        let spelled: Vec<String> = moves.iter().map(|m| m.usi()).collect();
        assert_eq!(spelled, ["7g7f", "3c3d", "8h2b+"]);
    }

    #[test]
    fn the_string_keeps_inner_spaces_and_drops_trailing_ones() {
        assert_eq!(
            parse("info string a  b\tc  \r"),
            EngineCommand::Info(vec![InfoField::String("a  b\tc".to_string())])
        );
    }

    #[test]
    fn a_bestmove_keeps_the_word_the_engine_returned() {
        assert_eq!(
            parse("bestmove none"),
            EngineCommand::BestMove(BestMove::Move {
                best: "none".to_string(),
                ponder: None
            })
        );
    }

    /// `checkmate` は5つの答えのどれかに読む。`notimplemented` を `nomate` と同じにせず、`none` を手と読まない
    #[test]
    fn a_checkmate_line_is_read_into_one_of_four_answers_or_refused() {
        assert_eq!(
            parse("checkmate notimplemented"),
            EngineCommand::Checkmate(Checkmate::NotImplemented)
        );
        for unreadable in [
            "checkmate none",
            "checkmate",
            "checkmate nomate extra",
            "checkmate 7g7f none",
            "checkmate K*5e",
            "checkmate p*5e",
            "checkmate P*5e+",
            "checkmate 7g7fx",
            "checkmate 0a1b",
        ] {
            assert_eq!(
                error(unreadable),
                InvalidUsiMessageError::Malformed("checkmate"),
                "{unreadable}"
            );
        }
    }

    #[test]
    fn broken_replies_are_errors() {
        for (line, expected) in [
            ("", InvalidUsiMessageError::Empty),
            (
                "unknown command",
                InvalidUsiMessageError::UnknownCommand("unknown".to_string()),
            ),
            ("id foo bar", InvalidUsiMessageError::Malformed("id")),
            ("id", InvalidUsiMessageError::Malformed("id")),
            ("info depth foo", InvalidUsiMessageError::Malformed("info")),
            (
                "info depth 1 seldepth foo",
                InvalidUsiMessageError::Malformed("info"),
            ),
            ("info depth -1", InvalidUsiMessageError::Malformed("info")),
            (
                "info multipv foo",
                InvalidUsiMessageError::Malformed("info"),
            ),
            (
                "info score foo 1",
                InvalidUsiMessageError::Malformed("info"),
            ),
            ("info score cp", InvalidUsiMessageError::Malformed("info")),
            ("info currmove", InvalidUsiMessageError::Malformed("info")),
            ("info foo bar", InvalidUsiMessageError::Malformed("info")),
            ("bestmove", InvalidUsiMessageError::Malformed("bestmove")),
            (
                "bestmove 7g7f 3c3d",
                InvalidUsiMessageError::Malformed("bestmove"),
            ),
            (
                "bestmove 7g7f ponder",
                InvalidUsiMessageError::Malformed("bestmove"),
            ),
        ] {
            assert_eq!(error(line), expected, "{line:?}");
        }
        assert!(matches!(
            error("option foo bar baz"),
            InvalidUsiMessageError::Option(_)
        ));
    }

    /// Windows のエンジンの `\r\n` の行を、`\n` で切って `\r` が残っても、`lines` で切っても同じに読む
    #[test]
    fn replies_joined_by_cr_lf_read_the_same_however_the_caller_cuts_them() {
        let output = "id name Engine\r\nid author 作者\r\noption name Book Path type string default C:\\book dir\\a.db\r\nusiok\r\nreadyok\r\ninfo depth 1 score cp 10 pv 7g7f\r\nbestmove 7g7f\r\n";
        let by_lines: Vec<EngineCommand> = output.lines().map(parse).collect();
        let by_lf: Vec<EngineCommand> = output
            .split('\n')
            .filter(|line| !line.is_empty())
            .map(parse)
            .collect();
        assert_eq!(by_lines, by_lf);
        assert_eq!(by_lines.len(), 7);
        assert_eq!(
            by_lines.first(),
            Some(&EngineCommand::Id(Id::Name("Engine".to_string())))
        );
    }

    /// 呼び出し側が UTF-8 でないバイトを置き換え文字にした行も、panic せずに読むか断る
    #[test]
    fn replies_with_replacement_characters_read_without_panicking() {
        assert_eq!(
            parse("id name \u{fffd}\u{fffd}将棋"),
            EngineCommand::Id(Id::Name("\u{fffd}\u{fffd}将棋".to_string()))
        );
        assert_eq!(
            parse("info string \u{fffd}"),
            EngineCommand::Info(vec![InfoField::String("\u{fffd}".to_string())])
        );
        assert_eq!(
            error("\u{fffd}\u{fffd}"),
            InvalidUsiMessageError::UnknownCommand("\u{fffd}\u{fffd}".to_string())
        );
        assert_eq!(
            error("checkmate \u{fffd}"),
            InvalidUsiMessageError::Malformed("checkmate")
        );
        assert_eq!(
            error("info depth \u{fffd}"),
            InvalidUsiMessageError::Malformed("info")
        );
    }

    #[test]
    fn usi_move_tokens_are_the_spellings_of_moves() {
        for token in ["7g7f", "8h2b+", "P*5e", "L*1a", "R*9i", "1a1b+"] {
            assert!(is_usi_move_token(token), "{token}");
        }
        for token in [
            "", "7g", "7g7", "7g7f+x", "K*5e", "+P*5e", "p*5e", "P*5e+", "0a1b", "7j7f", "7g7f++",
        ] {
            assert!(!is_usi_move_token(token), "{token}");
        }
    }

    /// 直す前の `info` の読み手。先に行の全部の語を列にしてから、添字で欄を読んでいた。
    fn info_from_the_word_list(line: &str) -> Result<Vec<InfoField>, InvalidUsiMessageError> {
        let line = one_line(line)?;
        let all = crate::words::words(line);
        let rest = all.get(1..).unwrap_or_default();
        let malformed = InvalidUsiMessageError::Malformed("info");
        let mut fields = Vec::new();
        let mut i = 0;
        while let Some(key) = rest.get(i) {
            let value = rest.get(i + 1).map(|w| w.text);
            let count = || {
                value
                    .and_then(|v| v.parse::<u64>().ok())
                    .ok_or(malformed.clone())
            };
            let mut used = 2;
            let field = match key.text {
                "depth" => InfoField::Depth(count()?),
                "seldepth" => InfoField::SelDepth(count()?),
                "time" => InfoField::Time(Duration::from_millis(count()?)),
                "nodes" => InfoField::Nodes(count()?),
                "nps" => InfoField::Nps(count()?),
                "hashfull" => InfoField::HashFull(count()?),
                "multipv" => InfoField::MultiPv(count()?),
                "currmove" => InfoField::CurrMove(value.ok_or(malformed.clone())?.to_string()),
                "score" => {
                    let number = rest.get(i + 2).map(|w| w.text);
                    let score_value = match (value, number) {
                        (Some("cp"), Some(n)) => {
                            ScoreValue::Cp(n.parse().map_err(|_| malformed.clone())?)
                        }
                        (Some("mate"), Some("+")) => ScoreValue::MateWinning,
                        (Some("mate"), Some("-")) => ScoreValue::MateLosing,
                        (Some("mate"), Some(n)) => {
                            ScoreValue::Mate(n.parse().map_err(|_| malformed.clone())?)
                        }
                        _ => return Err(malformed),
                    };
                    used = 3;
                    let bound = match rest.get(i + 3).map(|w| w.text) {
                        Some("lowerbound") => Some(ScoreBound::Lower),
                        Some("upperbound") => Some(ScoreBound::Upper),
                        _ => None,
                    };
                    if bound.is_some() {
                        used = 4;
                    }
                    InfoField::Score(Score {
                        value: score_value,
                        bound,
                    })
                }
                "pv" => {
                    let moves = rest.get(i + 1..).unwrap_or_default();
                    fields.push(InfoField::Pv(
                        moves.iter().map(|w| w.text.to_string()).collect(),
                    ));
                    break;
                }
                "string" => {
                    fields.push(InfoField::String(text_after(line, key).to_string()));
                    break;
                }
                _ => return Err(malformed),
            };
            fields.push(field);
            i += used;
        }
        Ok(fields)
    }

    fn read_by_both(
        line: &str,
    ) -> (
        Result<Vec<InfoField>, InvalidUsiMessageError>,
        Result<Vec<InfoField>, InvalidUsiMessageError>,
    ) {
        let read = line.parse::<EngineCommand>().map(|command| match command {
            EngineCommand::Info(fields) => fields,
            other => panic!("info でない: {other:?}"),
        });
        (read, info_from_the_word_list(line))
    }

    /// テストに書いた `info` の行。
    const INFO_LINES: &[&str] = &[
        "info depth 10 seldepth 14 score cp 52 nodes 123456 nps 987654 hashfull 12 time 1141 pv 7g7f 3c3d 2g2f",
        "info depth 10 seldepth 14 score cp 52 lowerbound nodes 123456 nps 987654 hashfull 12 time 1141 multipv 1 currmove 7g7f pv 7g7f 3c3d",
        "info multipv 2 score cp -1521 upperbound depth 3 pv 3a3b L*4h 4c4d",
        "info score mate 5 lowerbound pv G*8f 9f9g",
        "info score mate -3",
        "info score mate +",
        "info score mate - upperbound",
        "info currmove 7g7f",
        "info nodes 120000 nps 116391 multipv 1 currmove 1 hashfull 104",
        "info string 7g7f (70%)  評価値  あり",
        "info string 7g7f (70%)",
        "info string",
        "info pv",
        "info nodes 5000000000 nps 3000000000 time 4000000000 score cp -3000000000",
        "info score cp 99999999999999999999",
        "info depth 1 score cp 50",
        "info seldepth 5",
        "info depth 3 score cp 30 pv 7g7f 3c3d 8h2b+",
        "info string a  b\tc  \r",
        "info string \u{fffd}",
        "info depth \u{fffd}",
        "info depth foo",
        "info depth 1 seldepth foo",
        "info depth -1",
        "info multipv foo",
        "info score foo 1",
        "info score cp",
        "info currmove",
        "info foo bar",
        "info",
        "info\u{3000}depth\t3\u{3000}pv\u{3000}7g7f",
    ];

    #[test]
    fn the_info_lines_of_the_tests_read_the_same_as_the_word_list() {
        for line in INFO_LINES {
            let (read, expected) = read_by_both(line);
            assert_eq!(read, expected, "{line:?}");
        }
    }

    proptest::proptest! {
        #![proptest_config(crate::test_config::config(4096))]

        /// 欄の語・数・読み筋の手・壊れた語を、Unicode の空白で繋いだ行も、直す前と同じ値と同じエラーになる。
        #[test]
        fn random_info_lines_read_the_same_as_the_word_list(
            words in proptest::collection::vec(
                proptest::sample::select(vec![
                    "depth", "seldepth", "time", "nodes", "nps", "hashfull", "multipv", "currmove",
                    "score", "cp", "mate", "+", "-", "lowerbound", "upperbound", "pv", "string",
                    "0", "1", "-1", "52", "18446744073709551616", "7g7f", "P*5e", "8h2b+", "foo",
                    "評価値", "\u{fffd}",
                ]),
                0..14,
            ),
            separators in proptest::collection::vec(
                proptest::sample::select(vec![" ", "  ", "\t", "\u{3000}", " \u{3000} "]),
                14,
            ),
            trailing in proptest::sample::select(vec!["", " ", "\r", "\r\n", "\t"]),
        ) {
            let mut line = String::from("info");
            for (word, separator) in words.iter().zip(&separators) {
                line.push_str(separator);
                line.push_str(word);
            }
            line.push_str(trailing);
            let (read, expected) = read_by_both(&line);
            proptest::prop_assert_eq!(read, expected, "{:?}", line);
        }
    }
}
