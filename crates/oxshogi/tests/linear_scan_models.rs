//! 見出しとしおりの処理を、毎回先頭から探す単純な実装と比べる。
//!
//! 入力は乱数で作り、乱数の種は固定する（`support/config.rs`）。

use oxshogi::{DoMoveOption, JkfHeader, Position, Record, RecordMetadata};
use proptest::prelude::*;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

#[path = "support/config.rs"]
mod config;
use config::config;

/// 同じキーが何度も現れるように、種類を少なくする。
const KEYS: [&str; 6] = ["", "a", "b", "棋戦", "toString", "__proto__"];
const VALUES: [&str; 4] = ["", "x", "y", "値"];

fn hash_of(value: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

fn set_by_scan(entries: &mut Vec<(String, String)>, key: &str, value: &str) {
    let held = entries.iter().position(|(held, _)| held == key);
    match (held, value.is_empty()) {
        (Some(at), true) => {
            entries.remove(at);
        }
        (Some(at), false) => entries[at].1 = value.to_owned(),
        (None, true) => {}
        (None, false) => entries.push((key.to_owned(), value.to_owned())),
    }
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn custom_metadata_is_kept_as_a_scan_from_the_front_keeps_it(
        steps in proptest::collection::vec((0..KEYS.len(), 0..VALUES.len()), 0..64),
    ) {
        let mut metadata = RecordMetadata::new();
        let mut scanned = Vec::new();
        for (key, value) in steps {
            metadata.set_custom_metadata(KEYS[key], VALUES[value]);
            set_by_scan(&mut scanned, KEYS[key], VALUES[value]);
        }
        let keys: Vec<&str> = metadata.custom_metadata_keys().collect();
        let scanned_keys: Vec<&str> = scanned.iter().map(|(key, _)| key.as_str()).collect();
        prop_assert_eq!(keys, scanned_keys);
        for key in KEYS {
            let scanned_value = scanned.iter().find(|(held, _)| held == key).map(|(_, value)| value.as_str());
            prop_assert_eq!(metadata.custom_metadata(key), scanned_value);
        }
        prop_assert_eq!(
            format!("{metadata:?}"),
            format!("RecordMetadata {{ standard: [], custom: {scanned:?} }}")
        );
        let mut fresh = RecordMetadata::new();
        for (key, value) in &scanned {
            fresh.set_custom_metadata(key.as_str(), value.as_str());
        }
        prop_assert_eq!(&metadata, &fresh);
        prop_assert_eq!(hash_of(&metadata), hash_of(&fresh));
    }
}

/// 配列の添字になるキー（`0`、`7`、`10`）と、ならないキー（`01`、`4294967295`）を含む。
const JKF_KEYS: [&str; 9] = [
    "b",
    "",
    "0",
    "7",
    "10",
    "01",
    "4294967295",
    "4294967294",
    "a",
];

fn array_index_by_rule(key: &str) -> Option<u32> {
    let canonical = !key.is_empty()
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'));
    if !canonical {
        return None;
    }
    key.parse::<u32>().ok().filter(|index| *index != u32::MAX)
}

/// 配列の添字になるキーを小さい順に先に置き、残りは加えた順に置く。
fn insert_by_scan(entries: &mut Vec<(String, String)>, key: &str, value: &str) {
    if let Some(entry) = entries.iter_mut().find(|(held, _)| held == key) {
        entry.1 = value.to_owned();
        return;
    }
    let at = match array_index_by_rule(key) {
        Some(index) => entries
            .iter()
            .position(|(held, _)| array_index_by_rule(held).is_none_or(|other| other > index))
            .unwrap_or(entries.len()),
        None => entries.len(),
    };
    entries.insert(at, (key.to_owned(), value.to_owned()));
}

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn a_jkf_header_is_kept_as_a_scan_from_the_front_keeps_it(
        steps in proptest::collection::vec((0..JKF_KEYS.len(), 0..VALUES.len()), 0..48),
    ) {
        let mut header = JkfHeader::new();
        let mut scanned = Vec::new();
        for (key, value) in &steps {
            header.insert(JKF_KEYS[*key], VALUES[*value]);
            insert_by_scan(&mut scanned, JKF_KEYS[*key], VALUES[*value]);
        }
        let entries: Vec<(&str, &str)> = header.iter().collect();
        let scanned_entries: Vec<(&str, &str)> =
            scanned.iter().map(|(key, value)| (key.as_str(), value.as_str())).collect();
        prop_assert_eq!(&entries, &scanned_entries);
        prop_assert_eq!(header.len(), scanned.len());
        for key in JKF_KEYS {
            let scanned_value = scanned.iter().find(|(held, _)| held == key).map(|(_, value)| value.as_str());
            prop_assert_eq!(header.get(key), scanned_value);
        }
        prop_assert_eq!(format!("{header:?}"), format!("JkfHeader {{ entries: {scanned:?} }}"));

        let mut written = String::from("{");
        for (at, (key, value)) in steps.iter().enumerate() {
            if at > 0 {
                written.push(',');
            }
            written.push_str(&format!("{:?}:{:?}", JKF_KEYS[*key], VALUES[*value]));
        }
        written.push('}');
        let mut keys: Vec<usize> = steps.iter().map(|(key, _)| *key).collect();
        keys.sort_unstable();
        let has_twice = keys.windows(2).any(|pair| pair[0] == pair[1]);
        match serde_json::from_str::<JkfHeader>(&written) {
            Ok(read) => {
                prop_assert!(!has_twice);
                prop_assert_eq!(read, header);
            }
            Err(_) => prop_assert!(has_twice),
        }
    }
}

const BOOKMARKS: [&str; 5] = ["", "a", "b", "しおり", "c"];

proptest! {
    #![proptest_config(config(256))]

    #[test]
    fn bookmarks_are_listed_as_a_scan_from_the_front_lists_them(
        picks in proptest::collection::vec(0..BOOKMARKS.len(), 0..48),
    ) {
        let mut record = Record::default();
        let mut position = Position::new();
        let mut last = record.first().id();
        let unchecked = DoMoveOption { ignore_validation: true };
        for (usi, pick) in ["5i4h", "5a4b", "4h5i", "4b5a"].iter().cycle().zip(&picks) {
            let played = position.create_move_by_usi(usi).unwrap();
            position.do_move(played, unchecked);
            last = record.append_after(last, played, unchecked).unwrap();
            record.node_mut(last).unwrap().set_bookmark(BOOKMARKS[*pick]);
        }
        let mut scanned: Vec<&str> = Vec::new();
        for node in record.iter() {
            let bookmark = node.bookmark();
            if !bookmark.is_empty() && !scanned.contains(&bookmark) {
                scanned.push(bookmark);
            }
        }
        prop_assert_eq!(record.bookmarks(), scanned);
    }
}
