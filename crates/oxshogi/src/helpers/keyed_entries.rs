//! 入れた順に並ぶキーと値の組。キーから値を、組の数によらず一定の時間で引く。crate の中だけで使う。

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};

/// 入れた順に並ぶ、文字列のキーと値の組。見出しの利用者のキーと、JKF の見出しの名前のキーが使う。
///
/// 並びとは別に、キーから並びの位置を引く表を持つ。前から探すと、キーを1つずつ入れるだけで数の2乗になる。
/// 等しさ・ハッシュ・`Debug` の出力は並びだけで決まり、`Vec<(String, String)>` と同じ。
#[derive(Clone, Default)]
pub(crate) struct KeyedEntries {
    entries: Vec<(String, String)>,
    // キーから、そのキーの最初の組の位置。
    positions: HashMap<String, usize>,
}

impl KeyedEntries {
    pub(crate) fn get(&self, key: &str) -> Option<&str> {
        let at = *self.positions.get(key)?;
        self.entries.get(at).map(|(_, value)| value.as_str())
    }

    /// キー `key` の値を `value` にする。既にあるキーは、並ぶ位置を変えずに値だけを替え、無いキーは後ろに足す。
    pub(crate) fn insert(&mut self, key: String, value: String) {
        if let Some(entry) = self
            .positions
            .get(&key)
            .and_then(|&at| self.entries.get_mut(at))
        {
            entry.1 = value;
            return;
        }
        self.positions.insert(key.clone(), self.entries.len());
        self.entries.push((key, value));
    }

    /// キー `key` の組を消す。後ろの組は前へ詰め、並びは変えない。無いキーは何もしない。
    ///
    /// 後ろの組の位置を引き直すので、組の数に比例する時間がかかる。
    pub(crate) fn remove(&mut self, key: &str) {
        let Some(at) = self.positions.remove(key) else {
            return;
        };
        if at < self.entries.len() {
            self.entries.remove(at);
        }
        self.index_from(at);
    }

    /// 組を並びの順に返す。
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    // 位置 `from` から後ろの組の位置を引き直す。同じキーが2つあれば（直列化から読んだとき）、前の組を引く。
    fn index_from(&mut self, from: usize) {
        for (at, (key, _)) in self.entries.iter().enumerate().skip(from) {
            let first = self.positions.entry(key.clone()).or_insert(at);
            if *first >= from {
                *first = (*first).min(at);
            }
        }
    }
}

impl From<Vec<(String, String)>> for KeyedEntries {
    /// 並び `entries` をそのまま持つ。同じキーが2つあれば、前の組を引く。
    fn from(entries: Vec<(String, String)>) -> Self {
        let mut keyed = Self {
            entries,
            positions: HashMap::new(),
        };
        keyed.index_from(0);
        keyed
    }
}

impl PartialEq for KeyedEntries {
    fn eq(&self, other: &Self) -> bool {
        self.entries == other.entries
    }
}

impl Eq for KeyedEntries {}

impl Hash for KeyedEntries {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.entries.hash(state);
    }
}

impl fmt::Debug for KeyedEntries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.entries.fmt(f)
    }
}

#[cfg(feature = "tsify")]
impl serde::Serialize for KeyedEntries {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.entries.serialize(serializer)
    }
}

#[cfg(feature = "tsify")]
impl<'de> serde::Deserialize<'de> for KeyedEntries {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::<(String, String)>::deserialize(deserializer).map(Self::from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(keyed: &KeyedEntries) -> Vec<&str> {
        keyed.iter().map(|(key, _)| key).collect()
    }

    #[test]
    fn removing_a_key_moves_the_later_keys_forward_and_keeps_them_found() {
        let mut keyed = KeyedEntries::default();
        for key in ["a", "b", "c"] {
            keyed.insert(key.to_owned(), key.to_owned());
        }
        keyed.remove("a");
        keyed.insert("b".to_owned(), "B".to_owned());
        assert_eq!(keys(&keyed), ["b", "c"]);
        assert_eq!(keyed.get("b"), Some("B"));
        assert_eq!(keyed.get("c"), Some("c"));
        assert_eq!(keyed.get("a"), None);
    }

    #[test]
    fn a_key_held_twice_finds_the_earlier_entry_and_then_the_later_one() {
        let pair = |key: &str, value: &str| (key.to_owned(), value.to_owned());
        let mut keyed = KeyedEntries::from(vec![pair("a", "1"), pair("b", "2"), pair("a", "3")]);
        assert_eq!(keyed.get("a"), Some("1"));
        keyed.remove("a");
        assert_eq!(keys(&keyed), ["b", "a"]);
        assert_eq!(keyed.get("a"), Some("3"));
    }
}
