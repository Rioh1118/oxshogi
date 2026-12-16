//! 棋譜の USI の文字列（`position startpos moves …`・`position sfen … moves …`）の読み書き。
//!
//! 形の理由は `docs/decisions.md` の「棋譜の USI を読み書きすること」にある。

use super::{ImportedRecord, Node, NodePath, NodePathNotFound, Record, RecordCursor};
use crate::color::{reverse_color, Color};
use crate::errors::{InvalidMoveError, InvalidUsiError, SkippedLine};
use crate::helpers::string::{is_js_space, split_lines};
use crate::moves::{parse_usi_move, special_move, MoveOrSpecialMove, SpecialMove, SpecialMoveType};
use crate::position::{DoMoveOption, InitialPositionSfen, Position};
use std::error::Error;
use std::fmt;
use std::ops::Range;

/// 棋譜の USI の書き方の指定。既定は `startpos` だけが真。
///
/// 特殊な指し手の語は、指定した種類だけを書く。指定しない特殊な指し手は書かない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct UsiFormatOptions {
    /// 真なら、平手の開始局面を `position startpos` と書く。偽なら、どの開始局面も `position sfen …` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub startpos: bool,
    /// 投了を `resign` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub resign: bool,
    /// 千日手を `rep_draw` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub rep_draw: bool,
    /// 引き分けを `draw` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub draw: bool,
    /// 切れ負けを `timeout` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub timeout: bool,
    /// 中断を `break` と書く（`break` は Rust の予約語なので、欄の名前は特殊な指し手の種類の名前にした）。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    #[cfg_attr(feature = "tsify", serde(rename = "break"))]
    pub interrupt: bool,
    /// 入玉を `win` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub win: bool,
    /// 真なら、今の手の先も、選んでいる分岐を末端まで書く。偽なら今の手で止める。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub all_moves: bool,
}

impl Default for UsiFormatOptions {
    fn default() -> Self {
        Self {
            startpos: true,
            resign: false,
            rep_draw: false,
            draw: false,
            timeout: false,
            interrupt: false,
            win: false,
            all_moves: false,
        }
    }
}

impl UsiFormatOptions {
    /// 特殊な指し手の種類 `kind` を書くと指定していれば真。
    fn writes(&self, kind: SpecialMoveType) -> bool {
        match kind {
            SpecialMoveType::Resign => self.resign,
            SpecialMoveType::RepetitionDraw => self.rep_draw,
            SpecialMoveType::Draw => self.draw,
            SpecialMoveType::Timeout => self.timeout,
            SpecialMoveType::Interrupt => self.interrupt,
            SpecialMoveType::EnteringOfKing => self.win,
            _ => false,
        }
    }
}

/// USI の指し手の列に書く特殊な指し手の語と種類。読むときも書くときも、この6つだけ。
const SPECIAL_MOVE_WORDS: [(&str, SpecialMoveType); 6] = [
    ("resign", SpecialMoveType::Resign),
    ("rep_draw", SpecialMoveType::RepetitionDraw),
    ("draw", SpecialMoveType::Draw),
    ("timeout", SpecialMoveType::Timeout),
    ("break", SpecialMoveType::Interrupt),
    ("win", SpecialMoveType::EnteringOfKing),
];

impl RecordCursor {
    /// 棋譜 `record` の USI の文字列を、既定の書き方（[`UsiFormatOptions::default`]）で返す。
    ///
    /// `record` が今のノードを持たなければ `None`。
    pub fn usi(&self, record: &Record) -> Option<String> {
        self.usi_with_options(record, &UsiFormatOptions::default())
    }

    /// 棋譜 `record` の USI の文字列を返す。
    ///
    /// 開始局面から、分岐点ごとにこのカーソルが選んでいる分岐を辿り、今の手で止める（`all_moves` なら末端まで）。
    /// 手が無ければ `moves` を書かない。`record` が今のノードを持たなければ `None`。
    pub fn usi_with_options(&self, record: &Record, options: &UsiFormatOptions) -> Option<String> {
        record.node(self.current())?;
        let mut line = Vec::new();
        let mut node = record.first();
        loop {
            line.push(node);
            if !options.all_moves && node.id() == self.current() {
                break;
            }
            match std::iter::successors(node.next(), Node::branch)
                .find(|child| self.is_active_branch(*child))
            {
                Some(child) => node = child,
                None => break,
            }
        }
        Some(write_usi(record.initial_position(), line, options))
    }
}

impl Record {
    /// 位置 `path` までの手順の USI の文字列を返す。
    ///
    /// 位置の手順の上にカーソルを置いて [`RecordCursor::usi_with_options`] を呼んだのと同じ文字列になる。`all_moves` なら、
    /// 位置より後は最初の分岐を末端まで書く（[`Record::line_through`] と同じ手順）。
    ///
    /// # Errors
    ///
    /// 位置に着かなければ [`NodePathNotFound`]（[`Record::find_node`] と同じ）。
    pub fn usi_at(
        &self,
        path: &NodePath,
        options: &UsiFormatOptions,
    ) -> Result<String, NodePathNotFound> {
        let target = self.find_node(path)?;
        let mut line: Vec<Node<'_>> = std::iter::successors(Some(target), Node::prev).collect();
        line.reverse();
        if options.all_moves {
            line.extend(std::iter::successors(target.next(), Node::next));
        }
        Ok(write_usi(self.initial_position(), line, options))
    }
}

/// 開始局面 `initial` と手順 `line` の USI の文字列。
fn write_usi<'a>(
    initial: &Position,
    line: impl IntoIterator<Item = Node<'a>>,
    options: &UsiFormatOptions,
) -> String {
    let sfen = initial.sfen();
    let mut usi = if options.startpos && sfen == InitialPositionSfen::STANDARD {
        "position startpos".to_owned()
    } else {
        format!("position sfen {sfen}")
    };
    let mut wrote_moves = false;
    for node in line {
        let separator = if wrote_moves { " " } else { " moves " };
        match node.recorded_move() {
            MoveOrSpecialMove::Move(played) => {
                usi.push_str(separator);
                // String へ書く `fmt::Write` は失敗しない。
                let _ = played.write_usi(&mut usi);
            }
            MoveOrSpecialMove::Special(SpecialMove::Predefined(special))
                if options.writes(special.kind()) =>
            {
                let Some((word, _)) = SPECIAL_MOVE_WORDS
                    .iter()
                    .find(|(_, kind)| *kind == special.kind())
                else {
                    continue;
                };
                usi.push_str(separator);
                usi.push_str(word);
            }
            MoveOrSpecialMove::Special(_) => continue,
        }
        wrote_moves = true;
    }
    usi
}

/// USI の文字列を棋譜として読めなかった理由。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InvalidUsiRecordError {
    /// 前置き（`position startpos ` など）、局面の SFEN、`moves` の語を読めない。読めなかった部分の
    /// 文字列を持つ（前置きを読めなければ全部、SFEN を読めなければ前置きの後ろ、`moves` を読めなければ局面の後ろ）。
    Usi(InvalidUsiError),
    /// 指し手の移動元の升に駒が無い。その指し手の欄を持つ。
    Move(InvalidMoveError),
}

impl fmt::Display for InvalidUsiRecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usi(error) => error.fmt(f),
            Self::Move(error) => error.fmt(f),
        }
    }
}

impl Error for InvalidUsiRecordError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Usi(error) => Some(error),
            Self::Move(error) => Some(error),
        }
    }
}

/// USI の文字列 `data` を読み、手を1本に並べた棋譜と、読まずに捨てた欄を含む行を返す。
///
/// 受けるのは `position startpos`・`startpos` と、`position startpos `・`position sfen `・`startpos `・`sfen `・`moves `
/// で始まる文字列で、前後の空白を除かない。欄は空白1つで区切る。局面の SFEN の手数の欄は省いてよい。
/// 指し手は移動元の駒を動かし、確認せずに指す（反則の手も読む）。`resign`・`rep_draw`・`draw`・`timeout`・`break`・`win` は
/// 特殊な指し手として足し、そこで読むのをやめる。
///
/// 棋譜に入れずに捨てた欄（特殊な指し手の後ろの欄と、USI の指し手と読めない欄から後ろ）があれば、その欄を含む行を [`ImportedRecord::skipped_lines`] に返す（要件 3）。空白だけの欄は数えない。
/// 指し手の欄の5文字目（成る手は6文字目）より後ろは、読まずに捨て、空白でない字があればその行を返す
/// （`7g7f\n3c3d` の2行目、空白の抜けた `2f2e8e`）。
///
/// 読んだ棋譜の最後の手の局面は、最後のノードの [`Node::position`] で引ける。カーソルを最後の手へ動かすなら、
/// [`RecordCursor::goto`] で末端へ進む。
///
/// # Errors
///
/// 前置き・SFEN・`moves` の語を読めなければ [`InvalidUsiRecordError::Usi`]、指し手の移動元の升に駒が無ければ
/// [`InvalidUsiRecordError::Move`]。途中までの棋譜は返さない。
pub fn import_usi(data: &str) -> Result<ImportedRecord, InvalidUsiRecordError> {
    let invalid = |part: &str| InvalidUsiRecordError::Usi(InvalidUsiError::new(part));
    if data == "position startpos" || data == "startpos" {
        return Ok(ImportedRecord {
            record: Record::default(),
            skipped_lines: Vec::new(),
        });
    }
    let (initial_position, moves_at) = if data.starts_with("position startpos ") {
        (Position::new(), "position startpos ".len())
    } else if let Some(rest) = data.strip_prefix("position sfen ") {
        let (position, moves_at) = split_sfen(rest).ok_or_else(|| invalid(rest))?;
        (position, "position sfen ".len() + moves_at)
    } else if data.starts_with("startpos ") {
        (Position::new(), "startpos ".len())
    } else if let Some(rest) = data.strip_prefix("sfen ") {
        let (position, moves_at) = split_sfen(rest).ok_or_else(|| invalid(rest))?;
        (position, "sfen ".len() + moves_at)
    } else if data.starts_with("moves ") {
        (Position::new(), 0)
    } else {
        return Err(invalid(data));
    };
    // 前置きと SFEN は ASCII の語と空白で読んだので、`moves_at` は文字の境目。SFEN の後ろに何も無ければ `data` の長さ。
    let moves = data.get(moves_at..).unwrap_or("");
    let (record, unread) = append_usi_moves(initial_position, moves)?;
    let unread: Vec<Range<usize>> = unread
        .into_iter()
        .map(|range| moves_at + range.start..moves_at + range.end)
        .collect();
    let skipped_lines = lines_with_unread(data, &unread);
    Ok(ImportedRecord {
        record,
        skipped_lines,
    })
}

/// 前置きの後ろの `rest` を、局面の SFEN と指し手の列に分ける。返すのは局面と、
/// 指し手の列が `rest` の中で始まるバイトの位置。欄が3つに足りないか、局面を読めなければ `None`。
///
/// 4つ目の欄が `moves` なら手数の欄を省いたとみなし、そうでなければ4つ目を手数の欄とする。
fn split_sfen(rest: &str) -> Option<(Position, usize)> {
    let sections: Vec<&str> = rest.split(' ').collect();
    if sections.len() < 3 {
        return None;
    }
    let sfen_sections = match sections.get(3) {
        None | Some(&"moves") => 3,
        Some(_) => 4,
    };
    let sfen = sections.get(..sfen_sections)?;
    let position = Position::from_sfen(&sfen.join(" "))?;
    // 欄と、その後ろの空白1つずつの長さ。最後の欄の後ろに空白は無いので、`rest` の長さを越えない。
    let moves_at = sfen
        .iter()
        .map(|section| section.len() + 1)
        .sum::<usize>()
        .min(rest.len());
    Some((position, moves_at))
}

/// 開始局面 `initial_position` から指し手の列 `moves`（`moves 7g7f …`。空でもよい）を指して棋譜を作る。
/// 返すのは棋譜と、読まずに捨てた所の `moves` の中のバイトの範囲。捨てた所は、読んだ指し手の
/// 欄の5文字目（成る手は6文字目）から後ろと、読まずに捨てた最初の欄から末尾まで。
fn append_usi_moves(
    initial_position: Position,
    moves: &str,
) -> Result<(Record, Vec<Range<usize>>), InvalidUsiRecordError> {
    let mut record = Record::new(initial_position);
    let mut unread = Vec::new();
    if moves.is_empty() {
        return Ok((record, unread));
    }
    let mut cursor = RecordCursor::new(&record);
    let mut sections = moves.split(' ');
    if sections.next() != Some("moves") {
        return Err(InvalidUsiRecordError::Usi(InvalidUsiError::new(moves)));
    }
    let mut at = "moves ".len();
    for section in sections {
        let unread_after = at + section.len() + 1;
        let unread_here = at..moves.len();
        let special = SPECIAL_MOVE_WORDS
            .iter()
            .find(|(word, _)| *word == section)
            .map(|(_, kind)| *kind);
        if let Some(kind) = special {
            if record
                .append(
                    &mut cursor,
                    SpecialMove::from(special_move(kind)),
                    DoMoveOption::default(),
                )
                .is_err()
            {
                unread.push(unread_here);
                return Ok((record, unread));
            }
            unread.push(unread_after.min(moves.len())..moves.len());
            return Ok((record, unread));
        }
        let Some((from, to, promote)) = parse_usi_move(section) else {
            unread.push(unread_here);
            return Ok((record, unread));
        };
        let Some(created) = cursor.position().create_move(from, to) else {
            return Err(InvalidUsiRecordError::Move(InvalidMoveError::new(section)));
        };
        let played = if promote {
            created.with_promote()
        } else {
            created
        };
        if record
            .append(
                &mut cursor,
                played,
                DoMoveOption {
                    ignore_validation: true,
                },
            )
            .is_err()
        {
            unread.push(unread_here);
            return Ok((record, unread));
        }
        // `parse_usi_move` は4文字（成る手は `+` までの5文字）だけを読み、後ろを捨てる（`7g7f\n3c3d`、`2f2e8e`）。
        let read = if promote { 5 } else { 4 };
        let rest_at = (read..=section.len())
            .find(|&index| section.is_char_boundary(index))
            .unwrap_or(section.len());
        unread.push(at + rest_at..at + section.len());
        at = unread_after;
    }
    Ok((record, unread))
}

/// `data` の行のうち、範囲 `unread` のどれかと重なる所に空白でない字を持つ行。行の区切り方は、ほかの形式の読み手と
/// 同じ（`helpers::string::split_lines`）。
///
/// 範囲ごとに、重なる行だけを二分探索で探して見る。読み手の範囲は重ならないので、行の数と、範囲の数に行の数の対数を
/// 掛けたものの和に比例する。
pub(super) fn lines_with_unread(data: &str, unread: &[Range<usize>]) -> Vec<SkippedLine> {
    // 行の始まり、改行を除いた行の終わり、行、読まなかった字があるか。
    let mut lines: Vec<(usize, usize, &str, bool)> = Vec::new();
    let mut line_start = 0;
    for (line, text) in data.split_inclusive('\n').zip(split_lines(data)) {
        lines.push((line_start, line_start + text.len(), text, false));
        line_start += line.len();
    }
    for range in unread {
        let first = lines.partition_point(|&(_, text_end, _, _)| text_end <= range.start);
        for (line_start, text_end, _, has_unread) in lines.iter_mut().skip(first) {
            if *line_start >= range.end {
                break;
            }
            *has_unread = *has_unread
                || data
                    .get(range.start.max(*line_start)..range.end.min(*text_end))
                    .is_some_and(|part| part.chars().any(|c| !is_js_space(c)));
        }
    }
    lines
        .into_iter()
        .enumerate()
        .filter(|(_, (_, _, _, has_unread))| *has_unread)
        .map(|(index, (_, _, text, _))| SkippedLine {
            line_number: index + 1,
            text: text.to_owned(),
        })
        .collect()
}

/// USI の文字列 `usi` の局面で、次に指す手番を返す。
///
/// 前後の空白（JS の `trim`）を除いて空白1つで欄に分け、欄の数だけで決める。指し手は読まない。
/// 2つ目の欄が `startpos` か、4つ目の欄が `b` なら開始局面を先手番とし、指し手の欄の数が奇数なら手番を替える。
/// 指し手の欄は、`startpos` なら3つ目（`moves` が無ければ2つ目）から、そうでなければ7つ目（`moves` が無ければ6つ目）から
/// 数える。USI の文字列と読めない入力にも、同じ決め方で手番を返す。
pub fn next_color_from_usi(usi: &str) -> Color {
    let sections: Vec<&str> = usi.trim_matches(is_js_space).split(' ').collect();
    let section = |index: usize| sections.get(index).copied();
    let startpos = section(1) == Some("startpos");
    let initial_color = if startpos || section(3) == Some("b") {
        Color::Black
    } else {
        Color::White
    };
    let first_move_at: usize = match (startpos, section(2), section(6)) {
        (true, Some("moves"), _) => 3,
        (true, _, _) => 2,
        (false, _, Some("moves")) => 7,
        (false, _, _) => 6,
    };
    // (欄の数 - 最初の指し手の欄) % 2 で決める。欄が足りず負になっても、偶奇は欄の数と最初の欄の偶奇の差で決まる。
    if sections.len() % 2 == first_move_at % 2 {
        initial_color
    } else {
        reverse_color(initial_color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jkf::export_jkf_string;

    fn skipped(data: &str) -> Vec<(usize, String)> {
        import_usi(data)
            .unwrap()
            .skipped_lines
            .into_iter()
            .map(|line| (line.line_number, line.text))
            .collect()
    }

    fn line_usi(data: &str) -> String {
        let record = import_usi(data).unwrap().record;
        let options = UsiFormatOptions {
            resign: true,
            all_moves: true,
            ..UsiFormatOptions::default()
        };
        RecordCursor::new(&record)
            .usi_with_options(&record, &options)
            .unwrap()
    }

    #[test]
    fn moves_after_an_unreadable_section_are_dropped_and_reported() {
        let data = "position startpos moves 7g7f xx 3c3d";
        assert_eq!(line_usi(data), "position startpos moves 7g7f");
        assert_eq!(skipped(data), [(1, data.to_owned())]);
    }

    #[test]
    fn moves_after_a_special_move_are_dropped_and_reported() {
        let data = "startpos moves 7g7f resign 3c3d";
        assert_eq!(line_usi(data), "position startpos moves 7g7f resign");
        assert_eq!(skipped(data), [(1, data.to_owned())]);
        assert!(skipped("startpos moves 7g7f resign").is_empty());
    }

    #[test]
    fn empty_sections_alone_are_not_reported() {
        assert!(skipped("position startpos moves 7g7f ").is_empty());
        assert!(skipped("position startpos moves 7g7f resign  ").is_empty());
        assert_eq!(
            skipped("position startpos moves 7g7f  3c3d"),
            [(1, "position startpos moves 7g7f  3c3d".to_owned())]
        );
    }

    #[test]
    fn only_lines_holding_unread_sections_are_reported() {
        assert_eq!(
            skipped("position startpos moves 7g7f x\r\n\r\n3c3d\n"),
            [
                (1, "position startpos moves 7g7f x".to_owned()),
                (3, "3c3d".to_owned())
            ]
        );
    }

    #[test]
    fn what_follows_the_read_letters_of_a_move_is_dropped_and_reported() {
        let data = "position startpos moves 7g7f\r\n3c3d\r\n";
        assert_eq!(line_usi(data), "position startpos moves 7g7f");
        assert_eq!(skipped(data), [(2, "3c3d".to_owned())]);

        let data = "position startpos moves 7g7f\n3c3d 2g2f";
        assert_eq!(line_usi(data), "position startpos moves 7g7f 2g2f");
        assert_eq!(skipped(data), [(2, "3c3d 2g2f".to_owned())]);

        let data = "position startpos moves 2g2f 8c8d 2f2e8e";
        assert_eq!(line_usi(data), "position startpos moves 2g2f 8c8d 2f2e");
        assert_eq!(skipped(data), [(1, data.to_owned())]);

        let data = "position startpos moves 7g7f 3c3d 8h2b+é";
        assert_eq!(skipped(data), [(1, data.to_owned())]);
        assert!(skipped("position startpos moves 7g7f 3c3d 8h2b+").is_empty());
        assert!(skipped("position startpos moves 7g7f\r\n").is_empty());
    }

    #[test]
    fn a_line_ending_in_a_carriage_return_is_reported_as_other_readers_do() {
        assert_eq!(
            skipped("position startpos moves 7g7f x\r"),
            [(1, "position startpos moves 7g7f x\r".to_owned())]
        );
    }

    #[test]
    fn a_missing_piece_is_an_invalid_move_and_no_record() {
        assert_eq!(
            import_usi("position startpos moves 7g7f 7g7f").unwrap_err(),
            InvalidUsiRecordError::Move(InvalidMoveError::new("7g7f"))
        );
    }

    #[test]
    fn invalid_parts_hold_the_part_that_could_not_be_read() {
        let usi = |part: &str| InvalidUsiRecordError::Usi(InvalidUsiError::new(part));
        for (data, part) in [
            ("position", "position"),
            ("position startpos 7g7f", "7g7f"),
            ("position sfen a b", "a b"),
            ("sfen x y z moves", "x y z moves"),
            ("position sfen 9/9/9/9/9/9/9/9/9 b - 1 7g7f", "7g7f"),
        ] {
            assert_eq!(import_usi(data).unwrap_err(), usi(part), "{data}");
        }
    }

    #[test]
    fn sfen_may_omit_its_ply_before_moves() {
        let record = import_usi("position sfen 4k4/9/9/9/9/9/9/9/4K4 b G moves G*5b")
            .unwrap()
            .record;
        assert_eq!(
            record.initial_position().sfen(),
            "4k4/9/9/9/9/9/9/9/4K4 b G 1"
        );
        assert_eq!(record.iter().count(), 2);
    }

    #[test]
    fn usi_written_and_read_back_is_the_same_record() {
        let data = "position sfen lnsgkgsnl/1r7/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1 moves 3c3d 7g7f 8b2b timeout";
        let record = import_usi(data).unwrap().record;
        let options = UsiFormatOptions {
            timeout: true,
            all_moves: true,
            ..UsiFormatOptions::default()
        };
        let written = RecordCursor::new(&record)
            .usi_with_options(&record, &options)
            .unwrap();
        assert_eq!(written, data);
        assert_eq!(
            export_jkf_string(&import_usi(&written).unwrap().record),
            export_jkf_string(&record)
        );
    }

    #[test]
    fn the_usi_at_a_path_is_the_usi_of_a_cursor_moved_there() {
        let mut record = import_usi("position startpos moves 7g7f 3c3d 2g2f resign")
            .unwrap()
            .record;
        let mut cursor = RecordCursor::new(&record);
        cursor.goto(&record, 1);
        for usi in ["8c8d", "2g2f"] {
            let played = cursor.position().create_move_by_usi(usi).unwrap();
            record
                .append(&mut cursor, played, DoMoveOption::default())
                .unwrap();
        }
        let ids: Vec<_> = record.iter().map(|node| node.id()).collect();
        for all_moves in [false, true] {
            let options = UsiFormatOptions {
                all_moves,
                resign: true,
                ..UsiFormatOptions::default()
            };
            for id in &ids {
                let node = record.node(*id).unwrap();
                let mut moved = RecordCursor::new(&record);
                assert!(moved.goto_node(&record, *id));
                assert_eq!(
                    record.usi_at(&node.path(), &options).unwrap(),
                    moved.usi_with_options(&record, &options).unwrap()
                );
            }
        }
    }

    #[test]
    fn a_cursor_on_a_node_the_record_lacks_writes_nothing() {
        let record = import_usi("startpos moves 7g7f").unwrap().record;
        let mut cursor = RecordCursor::new(&record);
        cursor.goto(&record, 1);
        assert_eq!(cursor.usi(&Record::default()), None);
    }

    #[test]
    fn the_next_color_counts_the_move_sections() {
        let sfen = "lnsgkgsnl/1r7/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";
        for (usi, color) in [
            ("position startpos", Color::Black),
            ("position startpos moves", Color::Black),
            ("position startpos moves 7g7f", Color::White),
            (" position startpos moves 7g7f 3c3d\n", Color::Black),
            (&format!("position sfen {sfen}"), Color::White),
            (&format!("position sfen {sfen} moves 3c3d"), Color::Black),
            ("", Color::Black),
        ] {
            assert_eq!(next_color_from_usi(usi), color, "{usi:?}");
        }
    }

    mod properties {
        use super::*;
        use proptest::prelude::*;
        use proptest::test_runner::RngSeed;

        /// `tests/support/config.rs` と同じ決まり: 種と件数を固定し、反例をファイルに残さない。環境変数で渡せば、それを使う。
        fn config(cases: u32) -> ProptestConfig {
            let from_env = ProptestConfig::default();
            ProptestConfig {
                cases: if std::env::var_os("PROPTEST_CASES").is_some() {
                    from_env.cases
                } else {
                    cases
                },
                rng_seed: if std::env::var_os("PROPTEST_RNG_SEED").is_some() {
                    from_env.rng_seed
                } else {
                    RngSeed::Fixed(0x6f78_7368_6f67_6939)
                },
                failure_persistence: None,
                ..from_env
            }
        }

        /// 行ごとに、範囲の全部と比べる形。行の数と範囲の数の積に比例する。
        fn lines_with_unread_by_scan(data: &str, unread: &[Range<usize>]) -> Vec<SkippedLine> {
            let mut skipped = Vec::new();
            let mut line_start = 0;
            for (index, (line, text)) in data
                .split_inclusive('\n')
                .zip(split_lines(data))
                .enumerate()
            {
                let text_end = line_start + text.len();
                let has_unread = unread.iter().any(|range| {
                    data.get(range.start.max(line_start)..range.end.min(text_end))
                        .is_some_and(|part| part.chars().any(|c| !is_js_space(c)))
                });
                if has_unread {
                    skipped.push(SkippedLine {
                        line_number: index + 1,
                        text: text.to_owned(),
                    });
                }
                line_start += line.len();
            }
            skipped
        }

        /// 行の区切り（`\n`・`\r\n`・末尾の `\r`）、空白、複数のバイトの字を混ぜた文字列。
        fn data() -> impl Strategy<Value = String> {
            proptest::collection::vec(
                proptest::sample::select(&["a", " ", "\n", "\r\n", "\r", "\u{3000}", "歩"][..]),
                0..24,
            )
            .prop_map(|parts| parts.concat())
        }

        proptest! {
            #![proptest_config(config(512))]

            #[test]
            fn lines_with_unread_are_the_lines_a_scan_over_every_range_finds(
                (data, unread) in data().prop_flat_map(|data| {
                    // 字の途中と、文字列の外を指す端も混ぜる。範囲は重なってよく、逆向き（始まりが終わりより後）も来る。
                    let bound = data.len() + 2;
                    let ranges = proptest::collection::vec((0..bound, 0..bound), 0..6)
                        .prop_map(|ends| ends.into_iter().map(|(start, end)| start..end).collect::<Vec<_>>());
                    (Just(data), ranges)
                }),
            ) {
                prop_assert_eq!(
                    lines_with_unread(&data, &unread),
                    lines_with_unread_by_scan(&data, &unread)
                );
            }
        }
    }
}
