//! 棋譜の USI（`position` の命令）の読み書き。

use super::{ImportedRecord, Node, NodePath, NodePathNotFound, Record, RecordCursor};
use crate::color::{reverse_color, Color};
use crate::errors::{InvalidMoveError, InvalidUsiError, SkippedLine};
use crate::helpers::string::{is_js_space, split_lines};
use crate::moves::{parse_usi_move, special_move, MoveOrSpecialMove, SpecialMove, SpecialMoveType};
use crate::position::{DoMoveOption, InitialPositionSfen, Position};
use std::error::Error;
use std::fmt;
use std::ops::Range;

/// USI を書くときの設定。既定は `startpos` だけが真。
///
/// 書くと指定していない種類の特殊な指し手は、書かない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct UsiFormatOptions {
    /// 真なら、平手の開始局面を `startpos` と書く。偽なら SFEN で書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub startpos: bool,
    /// 真なら、投了を `resign` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub resign: bool,
    /// 真なら、千日手を `rep_draw` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub rep_draw: bool,
    /// 真なら、引き分けを `draw` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub draw: bool,
    /// 真なら、切れ負けを `timeout` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub timeout: bool,
    /// 真なら、中断を `break` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    #[cfg_attr(feature = "tsify", serde(rename = "break"))]
    pub interrupt: bool,
    /// 真なら、入玉を `win` と書く。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub win: bool,
    /// 真なら、今の手より後の手も末端まで書く。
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

const SPECIAL_MOVE_WORDS: [(&str, SpecialMoveType); 6] = [
    ("resign", SpecialMoveType::Resign),
    ("rep_draw", SpecialMoveType::RepetitionDraw),
    ("draw", SpecialMoveType::Draw),
    ("timeout", SpecialMoveType::Timeout),
    ("break", SpecialMoveType::Interrupt),
    ("win", SpecialMoveType::EnteringOfKing),
];

impl RecordCursor {
    /// 開始局面から今の手までを、既定の設定で USI にする。今の手が棋譜になければ `None` を返す。
    pub fn usi(&self, record: &Record) -> Option<String> {
        self.usi_with_options(record, &UsiFormatOptions::default())
    }

    /// 開始局面から今の手までを USI にする。今の手が棋譜になければ `None` を返す。
    ///
    /// [`UsiFormatOptions::all_moves`] が真なら、選んでいる分岐の末端まで書く。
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
    /// 開始局面から `path` の位置までを USI にする。カーソルは使わない。
    ///
    /// [`UsiFormatOptions::all_moves`] が真なら、最初の分岐をたどって末端まで書く。
    ///
    /// # Errors
    ///
    /// [`Record::find_node`] と同じ。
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

/// USI を棋譜として読めない理由。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum InvalidUsiRecordError {
    /// 先頭の語、開始局面、`moves` のどれかを読めない。値は読めなかった部分。
    Usi(InvalidUsiError),
    /// 移動元に駒がない指し手。値はその指し手。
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

/// USI を読む。`position` は省略できる。語は空白1つで区切り、前後の空白は除かない。
///
/// 合法手かどうかは検査しない。特殊な指し手の後か、指し手として読めない語の前で読み終える。
/// 読まなかった語がある行と、指し手の後に余分な文字がある行（`2f2e8e`）を `skipped_lines` に入れる。
///
/// # Errors
///
/// 先頭の語、開始局面、`moves` の語のどれかを読めない場合と、移動元に駒がない指し手がある場合に返す。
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

/// 先頭の SFEN を読み、局面と、その後の部分が始まるバイトの位置を返す。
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
    let moves_at = sfen
        .iter()
        .map(|section| section.len() + 1)
        .sum::<usize>()
        .min(rest.len());
    Some((position, moves_at))
}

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
        let read = if promote { 5 } else { 4 };
        let rest_at = (read..=section.len())
            .find(|&index| section.is_char_boundary(index))
            .unwrap_or(section.len());
        unread.push(at + rest_at..at + section.len());
        at = unread_after;
    }
    Ok((record, unread))
}

/// 空白以外の文字が `unread` の範囲にある行を返す。
pub(super) fn lines_with_unread(data: &str, unread: &[Range<usize>]) -> Vec<SkippedLine> {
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

/// USI の最後の指し手を指した後の手番を、指し手を読まずに、語の数から求める。
///
/// USI の形をしているかどうかは検査しない。`position` を省いた USI では、正しい手番にならないことがある。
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

        /// `tests/support/config.rs` の設定に合わせる。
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

        /// 行ごとに全部の範囲と比べる、単純な実装。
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
                    // 文字の途中、文字列の外、始まりが終わりより後の範囲も作る。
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
