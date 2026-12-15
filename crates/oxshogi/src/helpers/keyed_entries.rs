//! 入れた順に並ぶキーと値の組。キーから値を、組の数によらず一定の時間で引く。crate の中だけで使う。

use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};

/// 入れた順に並ぶ、文字列のキーと値の組。見出しの利用者のキーと、JKF の見出しの名前のキーが使う。
///
/// 並びとは別に、キーから並びの位置を引く表を持つ。前から探すと、キーを1つずつ入れるだけで数の2乗になる。
/// 消した組は並びに空きとして残し、空きが組より多くなったら詰める。消すたびに後ろを詰めると、消すのも数の2乗になる。
/// 等しさ・ハッシュ・`Debug` の出力は、空きを除いた並びだけで決まる。
#[derive(Clone, Default)]
pub(crate) struct KeyedEntries {
    // 消した組は `None`。
    slots: Vec<Option<(String, String)>>,
    // キーから、そのキーの最初の組の位置。
    positions: HashMap<String, usize>,
    // 空きを除いた組の数。
    entry_count: usize,
    // 同じキーを2つ以上持つことがあるか（直列化から読んだとき）。あれば、消した後に後ろの組を探す。
    has_repeated_keys: bool,
}

impl KeyedEntries {
    pub(crate) fn get(&self, key: &str) -> Option<&str> {
        let at = *self.positions.get(key)?;
        let (_, value) = self.slots.get(at)?.as_ref()?;
        Some(value)
    }

    /// キー `key` の値を `value` にする。既にあるキーは、並ぶ位置を変えずに値だけを替え、無いキーは後ろに足す。
    pub(crate) fn insert(&mut self, key: String, value: String) {
        if let Some((_, held)) = self
            .positions
            .get(&key)
            .and_then(|&at| self.slots.get_mut(at))
            .and_then(Option::as_mut)
        {
            *held = value;
            return;
        }
        self.positions.insert(key.clone(), self.slots.len());
        self.slots.push(Some((key, value)));
        self.entry_count += 1;
    }

    /// キー `key` の組を消す。並びは変えない。無いキーは何もしない。
    pub(crate) fn remove(&mut self, key: &str) {
        let Some(at) = self.positions.remove(key) else {
            return;
        };
        let Some(removed) = self.slots.get_mut(at).and_then(Option::take) else {
            return;
        };
        self.entry_count -= 1;
        if self.has_repeated_keys {
            let later = self
                .slots
                .iter()
                .enumerate()
                .skip(at + 1)
                .find(|(_, slot)| slot.as_ref().is_some_and(|(held, _)| *held == removed.0));
            if let Some((later_at, _)) = later {
                self.positions.insert(removed.0, later_at);
            }
        }
        if self.slots.len() > 2 * self.len() {
            *self = Self::from(self.entries().cloned().collect::<Vec<_>>());
        }
    }

    /// 組を並びの順に返す。
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries()
            .map(|(key, value)| (key.as_str(), value.as_str()))
    }

    pub(crate) fn len(&self) -> usize {
        self.entry_count
    }

    fn entries(&self) -> impl Iterator<Item = &(String, String)> {
        self.slots.iter().flatten()
    }
}

impl From<Vec<(String, String)>> for KeyedEntries {
    /// 並び `entries` をそのまま持つ。同じキーが2つあれば、前の組を引く。
    fn from(entries: Vec<(String, String)>) -> Self {
        let mut positions = HashMap::with_capacity(entries.len());
        let mut has_repeated_keys = false;
        for (at, (key, _)) in entries.iter().enumerate() {
            if positions.contains_key(key) {
                has_repeated_keys = true;
            } else {
                positions.insert(key.clone(), at);
            }
        }
        Self {
            entry_count: entries.len(),
            slots: entries.into_iter().map(Some).collect(),
            positions,
            has_repeated_keys,
        }
    }
}

impl PartialEq for KeyedEntries {
    fn eq(&self, other: &Self) -> bool {
        self.entries().eq(other.entries())
    }
}

impl Eq for KeyedEntries {}

impl Hash for KeyedEntries {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let entries: Vec<&(String, String)> = self.entries().collect();
        entries.hash(state);
    }
}

impl fmt::Debug for KeyedEntries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.entries()).finish()
    }
}

#[cfg(feature = "tsify")]
impl serde::Serialize for KeyedEntries {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.entries())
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
                    RngSeed::Fixed(0x6f78_7368_6f67_693a)
                },
                failure_persistence: None,
                ..from_env
            }
        }

        const KEYS: [&str; 4] = ["", "a", "b", "c"];

        fn hash_of(value: &impl Hash) -> u64 {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            value.hash(&mut hasher);
            hasher.finish()
        }

        proptest! {
            #![proptest_config(config(512))]

            // 同じキーを2つ以上持つ並びから始め、前から探す `Vec` と同じ結果になる。
            #[test]
            fn keyed_entries_find_insert_and_remove_as_a_scan_from_the_front_does(
                start in proptest::collection::vec((0..KEYS.len(), 0..4u8), 0..8),
                steps in proptest::collection::vec((0..KEYS.len(), proptest::option::of(0..4u8)), 0..48),
            ) {
                let mut scanned: Vec<(String, String)> = start
                    .iter()
                    .map(|&(key, value)| (KEYS[key].to_owned(), value.to_string()))
                    .collect();
                let mut keyed = KeyedEntries::from(scanned.clone());
                for (key, value) in steps {
                    let key = KEYS[key];
                    let held = scanned.iter().position(|(held, _)| held == key);
                    match value {
                        Some(value) => {
                            keyed.insert(key.to_owned(), value.to_string());
                            match held {
                                Some(at) => scanned[at].1 = value.to_string(),
                                None => scanned.push((key.to_owned(), value.to_string())),
                            }
                        }
                        None => {
                            keyed.remove(key);
                            if let Some(at) = held {
                                scanned.remove(at);
                            }
                        }
                    }
                    let entries: Vec<(&str, &str)> = keyed.iter().collect();
                    let scanned_entries: Vec<(&str, &str)> =
                        scanned.iter().map(|(key, value)| (key.as_str(), value.as_str())).collect();
                    prop_assert_eq!(entries, scanned_entries);
                    prop_assert_eq!(keyed.len(), scanned.len());
                    prop_assert_eq!(format!("{keyed:?}"), format!("{scanned:?}"));
                    prop_assert_eq!(&keyed, &KeyedEntries::from(scanned.clone()));
                    prop_assert_eq!(hash_of(&keyed), hash_of(&scanned));
                    for key in KEYS {
                        let scanned_value =
                            scanned.iter().find(|(held, _)| held == key).map(|(_, value)| value.as_str());
                        prop_assert_eq!(keyed.get(key), scanned_value);
                    }
                }
            }
        }
    }
}
