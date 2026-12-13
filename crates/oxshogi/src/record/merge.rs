//! 棋譜の合流と切り出し（tsshogi の `Record` の `merge`・`mergeIntoCurrentPosition`・`getSubtree`）。
//!
//! 形の理由は `docs/decisions.md` の「棋譜の合流と切り出しを置いたこと」にある。

use super::{Node, Record, RecordCursor, RecordEditError, RecordMetadata};
use crate::position::DoMoveOption;
use serde_json::Value;
use std::error::Error;
use std::fmt;

/// 棋譜を合流させられなかった理由。[`Record::merge`] がこれを返すときは、版もカーソルも変えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordMergeError {
    /// 合流させる棋譜の開始局面が、この棋譜の開始局面と違う（SFEN で比べる）。tsshogi の `merge` は `false` を返す。
    InitialPositionMismatch,
    /// 版が、カーソルの今のノードを持たない。
    NodeNotFound,
    /// ノードの数が、[`super::NodeId`] の添字で数えられる上限に達した。
    TooManyNodes,
}

impl fmt::Display for RecordMergeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InitialPositionMismatch => "開始局面が違う棋譜は合流できない",
            Self::NodeNotFound => "棋譜にそのノードが無い",
            Self::TooManyNodes => "棋譜のノードが多すぎる",
        })
    }
}

impl Error for RecordMergeError {}

impl From<RecordEditError> for RecordMergeError {
    fn from(error: RecordEditError) -> Self {
        match error {
            RecordEditError::TooManyNodes => Self::TooManyNodes,
            _ => Self::NodeNotFound,
        }
    }
}

/// 合流で足せた手と、足せずに飛ばした手の数（tsshogi の `mergeIntoCurrentPosition` の戻り値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MergeCounts {
    /// 足した手（同じ手が既にあって、その手へ進んだものも数える）。
    pub success_count: usize,
    /// 今の局面で指せずに足さなかった手と、その先にあって飛ばした手。
    pub skip_count: usize,
}

const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

impl Record {
    /// 開始局面が同じ棋譜 `other` の全部の手を、この棋譜の開始局面から合流させる（tsshogi の `Record.merge`）。
    ///
    /// [`Record::merge_into_current_position`] を開始局面から、手を確認して流し、カーソルを元の今の手へ戻す。戻る手順の
    /// 分岐点では、その手順の分岐を選ぶ。戻る手を今の局面で指せなければ、tsshogi と同じくその手を飛ばして続ける。
    ///
    /// # Errors
    ///
    /// 版もカーソルも変えずに、次を返す。
    ///
    /// - 開始局面の SFEN が違う: [`RecordMergeError::InitialPositionMismatch`]
    /// - 版がカーソルの今のノードを持たない: [`RecordMergeError::NodeNotFound`]
    /// - ノードを足す添字が無い: [`RecordMergeError::TooManyNodes`]
    pub fn merge(
        &mut self,
        cursor: &mut RecordCursor,
        other: &Record,
    ) -> Result<MergeCounts, RecordMergeError> {
        if self.initial_position().sfen() != other.initial_position().sfen() {
            return Err(RecordMergeError::InitialPositionMismatch);
        }
        let route: Vec<_> = cursor
            .moves_before(self)
            .ok_or(RecordMergeError::NodeNotFound)?
            .iter()
            .skip(1)
            .map(|node| node.recorded_move().clone())
            .collect();
        let mut edited = self.clone();
        let mut moved = cursor.clone();
        moved.goto(&edited, 0);
        let counts =
            edited.merge_into_current_position(&mut moved, other, DoMoveOption::default())?;
        for recorded_move in route {
            // tsshogi は戻る手を指せなくても（確認せずに指した手を戻した局面のずれで、移動元が空になったとき）、結果を見ずに
            // 次の手へ進む。
            match edited.append(&mut moved, recorded_move, FORCED) {
                Ok(()) | Err(RecordEditError::InvalidMove) => {}
                Err(error) => return Err(error.into()),
            }
        }
        *self = edited;
        *cursor = moved;
        Ok(counts)
    }

    /// 棋譜 `other` の開始局面より後の全部のノードを、カーソルの今の手から先へ足す
    /// （tsshogi の `Record.mergeIntoCurrentPosition`）。開始局面が違っていてもよい。
    ///
    /// `other` のノードを [`Record::iter`] の順に、今の手の手数に `other` の手数を足した所（の1つ前の手）から、
    /// カーソルの今の局面で `option` に従って指して足す（[`Record::append`]）。指せない手は足さず、その先の手は、
    /// 同じ手数か浅い手数の次のノードまで飛ばす。足した手のノードの消費時間・コメント・しおり・利用者のデータは、
    /// この棋譜の側が空（0、空の文字列、JS で偽になる値）のときだけ `other` の値にする。終わったら元の手数へ戻る。
    ///
    /// # Errors
    ///
    /// 版もカーソルも変えずに、版がカーソルの今のノードを持たなければ [`RecordEditError::NodeNotFound`]、ノードを足す
    /// 添字が無ければ [`RecordEditError::TooManyNodes`] を返す。手を指せないことはエラーにせず、`skip_count` に数える。
    pub fn merge_into_current_position(
        &mut self,
        cursor: &mut RecordCursor,
        other: &Record,
        option: DoMoveOption,
    ) -> Result<MergeCounts, RecordEditError> {
        let begin = self
            .node(cursor.current())
            .ok_or(RecordEditError::NodeNotFound)?
            .ply();
        let mut edited = self.clone();
        let mut moved = cursor.clone();
        let mut counts = MergeCounts::default();
        let mut error_ply = None;
        for node in other.iter().skip(1) {
            let ply = begin + node.ply() - 1;
            if error_ply.is_some_and(|error_ply| ply > error_ply) {
                counts.skip_count += 1;
                continue;
            }
            moved.goto(&edited, ply);
            match edited.append(&mut moved, node.recorded_move().clone(), option) {
                Ok(()) => {}
                Err(RecordEditError::InvalidMove) => {
                    error_ply = Some(ply);
                    counts.skip_count += 1;
                    continue;
                }
                Err(error) => return Err(error),
            }
            error_ply = None;
            counts.success_count += 1;
            fill_empty_node_metadata(&mut edited, &moved, &node);
        }
        moved.goto(&edited, begin);
        *self = edited;
        *cursor = moved;
        Ok(counts)
    }
}

// 今のノードの空の欄を、`source` の値で埋める。空かどうかは JS の真偽で決める（tsshogi は `if (node.comment && !current.comment)`）。
fn fill_empty_node_metadata(record: &mut Record, cursor: &RecordCursor, source: &Node<'_>) {
    let Some(target) = record.node(cursor.current()) else {
        return;
    };
    let fill_elapsed =
        is_truthy_number(source.elapsed_ms()) && !is_truthy_number(target.elapsed_ms());
    let fill_comment = !source.comment().is_empty() && target.comment().is_empty();
    let fill_bookmark = !source.bookmark().is_empty() && target.bookmark().is_empty();
    let fill_custom_data =
        is_truthy_custom_data(source.custom_data()) && !is_truthy_custom_data(target.custom_data());
    let Some(mut target) = record.node_mut(cursor.current()) else {
        return;
    };
    if fill_elapsed {
        target.set_elapsed_ms(source.elapsed_ms());
    }
    if fill_comment {
        target.set_comment(source.comment());
    }
    if fill_bookmark {
        target.set_bookmark(source.bookmark());
    }
    if fill_custom_data {
        target.set_custom_data(source.custom_data().cloned());
    }
}

fn is_truthy_number(number: f64) -> bool {
    number != 0.0 && !number.is_nan()
}

fn is_truthy_custom_data(custom_data: Option<&Value>) -> bool {
    match custom_data {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(Value::Number(number)) => number.as_f64().is_some_and(is_truthy_number),
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(_) | Value::Object(_)) => true,
    }
}

impl RecordCursor {
    /// 今の手から先の部分木を、今の局面を開始局面とする新しい棋譜にする（tsshogi の `Record.getSubtree`）。
    ///
    /// 見出しは空でない値だけを写す。標準の見出しは [`super::RecordMetadataKey`] の並びの順に入れる。今のノードの
    /// コメント・しおり・利用者のデータ・消費時間を、新しい棋譜の開始局面のノードへ写す。今の手の子孫は、深さ優先で
    /// 確認せずに指して足し、ノードごとに同じ4つの値を写す。
    ///
    /// 返すカーソルは新しい棋譜の開始局面にいて、分岐点ごとに最後に足した分岐を選ぶ（tsshogi と同じ）。局面は
    /// カーソルの今の局面で、確認せずに指した手を戻したずれも持つ。`record` が今のノードを持たなければ `None`。
    pub fn subtree(&self, record: &Record) -> Option<(Record, RecordCursor)> {
        let current = record.node(self.current())?;
        let mut subtree = Record::new(self.position().clone());
        subtree.set_metadata(non_empty_metadata(record.metadata()));
        let mut cursor = RecordCursor::new(&subtree);
        copy_node_metadata(&current, &mut subtree, &cursor);
        let Some(mut p) = current.next() else {
            return Some((subtree, cursor));
        };
        loop {
            // tsshogi と同じく、足せなかった手の値は今のノードへ写す。
            let _ = subtree.append(&mut cursor, p.recorded_move().clone(), FORCED);
            copy_node_metadata(&p, &mut subtree, &cursor);
            if let Some(next) = p.next() {
                p = next;
                continue;
            }
            loop {
                if let Some(branch) = p.branch() {
                    cursor.go_back(&subtree);
                    p = branch;
                    break;
                }
                match p.prev() {
                    Some(prev) if prev.id() != current.id() => {
                        cursor.go_back(&subtree);
                        p = prev;
                    }
                    _ => {
                        cursor.goto(&subtree, 0);
                        return Some((subtree, cursor));
                    }
                }
            }
        }
    }
}

fn non_empty_metadata(source: &RecordMetadata) -> RecordMetadata {
    let mut metadata = RecordMetadata::new();
    let mut keys: Vec<_> = source.standard_metadata_keys().collect();
    // tsshogi は `Object.values(RecordMetadataKey)` の順に入れる。enum の値の並びは tsshogi と同じ。
    keys.sort_by_key(|key| *key as usize);
    for key in keys {
        if let Some(value) = source.standard_metadata(key) {
            metadata.set_standard_metadata(key, value);
        }
    }
    for key in source.custom_metadata_keys() {
        if let Some(value) = source.custom_metadata(key) {
            metadata.set_custom_metadata(key, value);
        }
    }
    metadata
}

fn copy_node_metadata(source: &Node<'_>, record: &mut Record, cursor: &RecordCursor) {
    let Some(mut target) = record.node_mut(cursor.current()) else {
        return;
    };
    target.set_comment(source.comment());
    target.set_bookmark(source.bookmark());
    target.set_custom_data(source.custom_data().cloned());
    target.set_elapsed_ms(source.elapsed_ms());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::position::{InitialPositionSfen, Position};
    use crate::record::RecordMetadataKey;

    fn play(record: &mut Record, cursor: &mut RecordCursor, usis: &[&str]) {
        for usi in usis {
            let played = cursor.position().create_move_by_usi(usi).unwrap();
            record.append(cursor, played, FORCED).unwrap();
        }
    }

    fn line(usis: &[&str]) -> Record {
        let mut record = Record::default();
        let mut cursor = RecordCursor::new(&record);
        play(&mut record, &mut cursor, usis);
        record
    }

    fn usis(record: &Record) -> Vec<String> {
        record
            .iter()
            .skip(1)
            .map(|node| match node.recorded_move() {
                crate::moves::MoveOrSpecialMove::Move(played) => played.usi(),
                crate::moves::MoveOrSpecialMove::Special(_) => "special".to_owned(),
            })
            .collect()
    }

    #[test]
    fn merging_leaves_the_previous_version_unchanged() {
        let mut record = line(&["7g7f", "3c3d"]);
        let mut cursor = RecordCursor::new(&record);
        cursor.goto(&record, 2);
        let previous = record.clone();
        let previous_usis = usis(&previous);
        let counts = record
            .merge(&mut cursor, &line(&["7g7f", "8c8d", "2g2f"]))
            .unwrap();
        assert_eq!(
            counts,
            MergeCounts {
                success_count: 3,
                skip_count: 0
            }
        );
        assert_eq!(usis(&record), ["7g7f", "3c3d", "8c8d", "2g2f"]);
        assert_eq!(usis(&previous), previous_usis);
        // 元の今の手（３四歩）へ戻る。
        let route: Vec<String> = cursor.moves_before(&record).unwrap()[1..]
            .iter()
            .map(|node| node.display_text())
            .collect();
        assert_eq!(route, ["☗７六歩", "☖３四歩"]);
    }

    #[test]
    fn a_record_from_another_initial_position_is_an_error_and_changes_nothing() {
        let mut record = line(&["7g7f"]);
        let mut cursor = RecordCursor::new(&record);
        cursor.goto(&record, 1);
        let before = (usis(&record), cursor.current());
        let handicap =
            Record::new(Position::from_sfen(InitialPositionSfen::HANDICAP_ROOK).unwrap());
        assert_eq!(
            record.merge(&mut cursor, &handicap),
            Err(RecordMergeError::InitialPositionMismatch)
        );
        assert_eq!((usis(&record), cursor.current()), before);
    }

    #[test]
    fn a_cursor_on_a_node_the_version_does_not_have_is_an_error_and_changes_nothing() {
        let mut record = line(&["7g7f"]);
        let mut cursor = RecordCursor::new(&line(&["2g2f", "8c8d"]));
        cursor.goto(&line(&["2g2f", "8c8d"]), 2);
        assert_eq!(
            record.merge_into_current_position(&mut cursor, &line(&["2g2f"]), FORCED),
            Err(RecordEditError::NodeNotFound)
        );
        assert_eq!(usis(&record), ["7g7f"]);
    }

    #[test]
    fn a_move_that_cannot_be_played_skips_the_moves_after_it_in_its_line() {
        // 今の手は２六歩の後（後手番）。７六歩は後手番で指せず、その先の３四歩も飛ばす。
        let mut other = Record::default();
        let mut other_cursor = RecordCursor::new(&other);
        play(&mut other, &mut other_cursor, &["7g7f", "3c3d"]);
        let mut record = Record::default();
        let mut cursor = RecordCursor::new(&record);
        play(&mut record, &mut cursor, &["2g2f"]);
        let counts = record
            .merge_into_current_position(&mut cursor, &other, DoMoveOption::default())
            .unwrap();
        assert_eq!(
            counts,
            MergeCounts {
                success_count: 0,
                skip_count: 2
            }
        );
        assert_eq!(usis(&record), ["2g2f"]);
    }

    #[test]
    fn only_empty_or_falsy_values_are_filled_from_the_merged_record() {
        let mut record = line(&["7g7f", "3c3d"]);
        let mut other = line(&["7g7f", "3c3d"]);
        let ids: Vec<_> = record.iter().map(|node| node.id()).collect();
        let other_ids: Vec<_> = other.iter().map(|node| node.id()).collect();
        {
            let mut kept = record.node_mut(ids[1]).unwrap();
            kept.set_comment("受ける側");
            kept.set_custom_data(Some(Value::from(0)));
        }
        {
            let mut incoming = other.node_mut(other_ids[1]).unwrap();
            incoming.set_comment("来た側");
            incoming.set_bookmark("しおり");
            incoming.set_elapsed_ms(f64::NAN);
            incoming.set_custom_data(Some(Value::from("来た側")));
        }
        other.node_mut(other_ids[2]).unwrap().set_elapsed_ms(1500.0);
        let mut cursor = RecordCursor::new(&record);
        record
            .merge_into_current_position(&mut cursor, &other, DoMoveOption::default())
            .unwrap();
        let first = record.node(ids[1]).unwrap();
        assert_eq!(first.comment(), "受ける側");
        assert_eq!(first.bookmark(), "しおり");
        assert_eq!(first.elapsed_ms(), 0.0);
        assert_eq!(first.custom_data(), Some(&Value::from("来た側")));
        assert_eq!(record.node(ids[2]).unwrap().elapsed_ms(), 1500.0);
    }

    #[test]
    fn a_subtree_starts_at_the_current_position_with_the_current_node_values() {
        let mut record = line(&["7g7f", "3c3d", "2g2f"]);
        let mut metadata = RecordMetadata::new();
        metadata.set_standard_metadata(RecordMetadataKey::WhiteName, "後手");
        metadata.set_standard_metadata(RecordMetadataKey::Title, "表題");
        record.set_metadata(metadata);
        let mut cursor = RecordCursor::new(&record);
        cursor.goto(&record, 1);
        let start = cursor.current();
        record.node_mut(start).unwrap().set_comment("ここから");
        cursor.goto(&record, 0);
        play(&mut record, &mut cursor, &["2g2f"]);
        cursor.goto_node(&record, start);
        let (subtree, subtree_cursor) = cursor.subtree(&record).unwrap();
        assert_eq!(subtree.initial_position().sfen(), cursor.position().sfen());
        assert_eq!(subtree.first().comment(), "ここから");
        assert_eq!(usis(&subtree), ["3c3d", "2g2f"]);
        let keys: Vec<_> = subtree.metadata().standard_metadata_keys().collect();
        assert_eq!(
            keys,
            [RecordMetadataKey::Title, RecordMetadataKey::WhiteName]
        );
        assert_eq!(subtree_cursor.current(), subtree.first().id());
        assert!(RecordCursor::new(&Record::default())
            .subtree(&record)
            .is_none());
    }

    #[test]
    fn a_subtree_selects_the_last_appended_branch_at_every_branch_point() {
        let mut record = line(&["7g7f", "3c3d"]);
        let mut cursor = RecordCursor::new(&record);
        cursor.goto(&record, 1);
        play(&mut record, &mut cursor, &["8c8d"]);
        cursor.goto(&record, 0);
        let (subtree, mut subtree_cursor) = cursor.subtree(&record).unwrap();
        subtree_cursor.goto(&subtree, 2);
        let reached = subtree.node(subtree_cursor.current()).unwrap();
        assert_eq!(reached.branch_index(), 1);
    }
}
