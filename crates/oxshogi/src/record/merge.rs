//! 棋譜の合流と、部分木の取り出し。

use super::{Node, Record, RecordCursor, RecordEditError, RecordMetadata};
use crate::position::DoMoveOption;
use serde_json::Value;
use std::error::Error;
use std::fmt;

/// 棋譜を合流できない理由。この値を返すときは、棋譜とカーソルを変えない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordMergeError {
    /// 開始局面が異なる。
    InitialPositionMismatch,
    /// 今の手が棋譜にない。
    NodeNotFound,
    /// ノードの数が上限を超える。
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

/// 合流した手の数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MergeCounts {
    /// 棋譜に加えた手と、既に同じ手があった手の数。
    pub success_count: usize,
    /// 指せないために加えなかった手と、その後の手の数。
    pub skip_count: usize,
}

const FORCED: DoMoveOption = DoMoveOption {
    ignore_validation: true,
};

impl Record {
    /// 開始局面が同じ棋譜の手を、この棋譜に加える。今の手は変わらない。
    ///
    /// 同じ手があれば、消費時間、コメント、しおり、利用者のデータのうち、この棋譜にないものだけを写す。
    /// 指せない手は、その後の手とともに飛ばす。
    ///
    /// # Errors
    ///
    /// 開始局面が異なる場合、今の手が棋譜にない場合、ノードの数が上限を超える場合に返す。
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
            match edited.append(&mut moved, recorded_move, FORCED) {
                Ok(()) | Err(RecordEditError::InvalidMove) => {}
                Err(error) => return Err(error.into()),
            }
        }
        *self = edited;
        *cursor = moved;
        Ok(counts)
    }

    /// 別の棋譜の手を、今の手の後に加える。今の手は変わらない。
    ///
    /// 開始局面が同じかどうかは検査しない。指せる手かどうかは `option` に従って判定する。
    /// 同じ手と、指せない手の扱いは [`Record::merge`] と同じ。
    ///
    /// # Errors
    ///
    /// 今の手が棋譜にない場合と、ノードの数が上限を超える場合に返す。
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

/// JavaScript の条件式で真になる数なら真を返す。
fn is_truthy_number(number: f64) -> bool {
    number != 0.0 && !number.is_nan()
}

/// JavaScript の条件式で真になる値なら真を返す。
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
    /// 今の局面を開始局面とし、今の手の後の手を全部持つ棋譜を取り出す。
    ///
    /// 見出しと、今の手に付く情報も写す。返すカーソルは、取り出した棋譜の開始局面を指し、どの分岐点でも最後の分岐を選んでいる。
    /// 今の手が棋譜になければ `None` を返す。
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

/// 見出しを写す。名前が決まっているキーは、`RecordMetadataKey` の宣言の順に並べ直す。
fn non_empty_metadata(source: &RecordMetadata) -> RecordMetadata {
    let mut metadata = RecordMetadata::new();
    let mut keys: Vec<_> = source.standard_metadata_keys().collect();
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
