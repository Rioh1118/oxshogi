//! 棋譜。見出し（[`RecordMetadata`]）と、対局者名の取り出し。

/// 見出しの標準のキー。各値の説明は tsshogi の型定義のコメント。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecordMetadataKey {
    /// 表題
    Title,
    /// 先手
    BlackName,
    /// 後手
    WhiteName,
    /// 下手
    ShitateName,
    /// 上手
    UwateName,
    /// 先手省略名
    BlackShortName,
    /// 後手省略名
    WhiteShortName,
    /// 開始日時
    StartDatetime,
    /// 終了日時
    EndDatetime,
    /// 対局日
    Date,
    /// 棋戦
    Tournament,
    /// 戦型
    Strategy,
    /// 持ち時間
    TimeLimit,
    /// 先手の持ち時間（CSA V3）
    BlackTimeLimit,
    /// 後手の持ち時間（CSA V3）
    WhiteTimeLimit,
    /// 秒読み
    Byoyomi,
    /// 消費時間
    TimeSpent,
    /// 最大手数（CSA V3）
    MaxMoves,
    /// 持将棋規定（CSA V3）
    Jishogi,
    /// 場所
    Place,
    /// 掲載
    PostedOn,
    /// 備考
    Note,
    /// 記録係
    Scorekeeper,
    /// 作品番号（詰将棋）
    OpusNo,
    /// 作品名（詰将棋）
    OpusName,
    /// 作者（詰将棋）
    Author,
    /// 発表誌（詰将棋）
    PublishedBy,
    /// 発表年月（詰将棋）
    PublishedAt,
    /// 出典（詰将棋）
    Source,
    /// 手数（詰将棋）
    Length,
    /// 完全性（詰将棋）
    Integrity,
    /// 分類（詰将棋）
    Category,
    /// 受賞（詰将棋）
    Award,
}

/// 棋譜の見出し。標準のキーの欄と、利用者が名付けたキーの欄を持つ。
///
/// キーを並べる順は、初めて値を入れた順（tsshogi の `Map` と同じ）。空の値は持たない。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct RecordMetadata {
    standard: Vec<(RecordMetadataKey, String)>,
    custom: Vec<(String, String)>,
}

impl RecordMetadata {
    /// 空の見出しを作る。
    pub fn new() -> Self {
        Self::default()
    }

    /// 値のある標準のキーを、初めて値を入れた順に返す。
    pub fn standard_metadata_keys(&self) -> impl Iterator<Item = RecordMetadataKey> + '_ {
        self.standard.iter().map(|(key, _)| *key)
    }

    /// 標準のキー `key` の値。無ければ `None`。
    pub fn standard_metadata(&self, key: RecordMetadataKey) -> Option<&str> {
        self.standard
            .iter()
            .find(|(held, _)| *held == key)
            .map(|(_, value)| value.as_str())
    }

    /// 標準のキー `key` の値を `value` にする。`value` が空なら、そのキーを消す。
    ///
    /// 既にあるキーは、並ぶ順を変えずに値だけを替える。
    pub fn set_standard_metadata(&mut self, key: RecordMetadataKey, value: impl Into<String>) {
        set_entry(&mut self.standard, key, value.into());
    }

    /// 値のある利用者のキーを、初めて値を入れた順に返す。
    pub fn custom_metadata_keys(&self) -> impl Iterator<Item = &str> + '_ {
        self.custom.iter().map(|(key, _)| key.as_str())
    }

    /// 利用者のキー `key` の値。無ければ `None`。
    pub fn custom_metadata(&self, key: &str) -> Option<&str> {
        self.custom
            .iter()
            .find(|(held, _)| held == key)
            .map(|(_, value)| value.as_str())
    }

    /// 利用者のキー `key` の値を `value` にする。`value` が空なら、そのキーを消す。
    ///
    /// 既にあるキーは、並ぶ順を変えずに値だけを替える。空のキーも1つのキーとして持つ。
    pub fn set_custom_metadata(&mut self, key: impl Into<String>, value: impl Into<String>) {
        set_entry(&mut self.custom, key.into(), value.into());
    }
}

fn set_entry<K: PartialEq>(entries: &mut Vec<(K, String)>, key: K, value: String) {
    let held = entries.iter().position(|(held, _)| *held == key);
    match (held, value.is_empty()) {
        (Some(at), true) => {
            entries.remove(at);
        }
        (Some(at), false) => {
            if let Some(entry) = entries.get_mut(at) {
                entry.1 = value;
            }
        }
        (None, true) => {}
        (None, false) => entries.push((key, value)),
    }
}

/// 先手の対局者名。先手・先手省略名・下手の順に、値のある最初のものを返す。
pub fn black_player_name(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::BlackName,
            RecordMetadataKey::BlackShortName,
            RecordMetadataKey::ShitateName,
        ],
    )
}

/// 後手の対局者名。後手・後手省略名・上手の順に、値のある最初のものを返す。
pub fn white_player_name(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::WhiteName,
            RecordMetadataKey::WhiteShortName,
            RecordMetadataKey::UwateName,
        ],
    )
}

/// 先手の対局者名を省略名から探す。先手省略名・先手・下手の順に、値のある最初のものを返す。
pub fn black_player_name_prefer_short(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::BlackShortName,
            RecordMetadataKey::BlackName,
            RecordMetadataKey::ShitateName,
        ],
    )
}

/// 後手の対局者名を省略名から探す。後手省略名・後手・上手の順に、値のある最初のものを返す。
pub fn white_player_name_prefer_short(metadata: &RecordMetadata) -> Option<&str> {
    first_named(
        metadata,
        [
            RecordMetadataKey::WhiteShortName,
            RecordMetadataKey::WhiteName,
            RecordMetadataKey::UwateName,
        ],
    )
}

fn first_named(metadata: &RecordMetadata, keys: [RecordMetadataKey; 3]) -> Option<&str> {
    keys.into_iter()
        .find_map(|key| metadata.standard_metadata(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setting_an_existing_key_keeps_its_place_and_an_empty_value_removes_it() {
        let mut metadata = RecordMetadata::new();
        metadata.set_standard_metadata(RecordMetadataKey::Title, "a");
        metadata.set_standard_metadata(RecordMetadataKey::Date, "b");
        metadata.set_standard_metadata(RecordMetadataKey::Title, "c");
        assert_eq!(
            metadata.standard_metadata_keys().collect::<Vec<_>>(),
            [RecordMetadataKey::Title, RecordMetadataKey::Date]
        );
        assert_eq!(
            metadata.standard_metadata(RecordMetadataKey::Title),
            Some("c")
        );
        metadata.set_standard_metadata(RecordMetadataKey::Title, "");
        assert_eq!(metadata.standard_metadata(RecordMetadataKey::Title), None);
        assert_eq!(metadata.standard_metadata_keys().count(), 1);
    }
}
