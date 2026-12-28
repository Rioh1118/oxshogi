//! 準備と値の確認の答えを待つ間に届いた、`info string` の文を集める。

/// 1つのリクエストの答えに入れる、`info string` の文の合計のバイト数の上限。
///
/// 文1つにつき 24 バイトを加えて数える。超えた文は捨て、捨てた数を [`Effect::Note`](super::Effect::Note) で知らせる。
pub const MAX_INFO_STRING_BYTES: usize = 1024 * 1024;

/// 文1つに加えて数えるバイト数。空の文が届き続けても、上限に達するようにする。
const TEXT_OVERHEAD: usize = 24;

/// 集めた文と、捨てた文の数。
#[derive(Debug, Default)]
pub(super) struct InfoStrings {
    texts: Vec<String>,
    bytes: usize,
    dropped: usize,
}

impl InfoStrings {
    pub(super) fn push(&mut self, text: String) {
        let size = text.len().saturating_add(TEXT_OVERHEAD);
        match self.bytes.checked_add(size) {
            Some(bytes) if bytes <= MAX_INFO_STRING_BYTES => {
                self.bytes = bytes;
                self.texts.push(text);
            }
            _ => self.dropped = self.dropped.saturating_add(1),
        }
    }

    /// 集めた文と、捨てた文がある場合にログに記録する文を返す。
    pub(super) fn finish(self) -> (Vec<String>, Option<String>) {
        let problems = (self.dropped > 0).then(|| {
            format!(
                "usi: dropped {} info string lines beyond {MAX_INFO_STRING_BYTES} bytes",
                self.dropped
            )
        });
        (self.texts, problems)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts_beyond_the_limit_are_dropped_and_counted() {
        let mut heard = InfoStrings::default();
        let text = "x".repeat(1000);
        let fits = MAX_INFO_STRING_BYTES / (text.len() + TEXT_OVERHEAD);
        for _ in 0..fits + 5 {
            heard.push(text.clone());
        }
        assert!(heard.bytes <= MAX_INFO_STRING_BYTES);
        let (texts, problems) = heard.finish();
        assert_eq!(texts.len(), fits);
        assert_eq!(
            problems.as_deref(),
            Some("usi: dropped 5 info string lines beyond 1048576 bytes")
        );
    }

    #[test]
    fn empty_texts_are_counted_too() {
        let mut heard = InfoStrings::default();
        for _ in 0..MAX_INFO_STRING_BYTES {
            heard.push(String::new());
        }
        let (texts, problems) = heard.finish();
        assert_eq!(texts.len(), MAX_INFO_STRING_BYTES / TEXT_OVERHEAD);
        assert!(problems.is_some());
    }

    #[test]
    fn a_short_text_after_a_dropped_long_one_is_kept() {
        let mut heard = InfoStrings::default();
        heard.push("a".repeat(MAX_INFO_STRING_BYTES - TEXT_OVERHEAD - 40));
        heard.push("b".repeat(20));
        heard.push("c".repeat(5));
        let (texts, problems) = heard.finish();
        assert_eq!(texts.len(), 2);
        assert_eq!(texts.get(1).map(String::as_str), Some("ccccc"));
        assert_eq!(
            problems.as_deref(),
            Some("usi: dropped 1 info string lines beyond 1048576 bytes")
        );
    }

    #[test]
    fn texts_under_the_limit_are_kept_as_they_came() {
        let mut heard = InfoStrings::default();
        let sent = ["loading eval", "", "評価関数を読み込みました  (70%)"];
        for text in sent {
            heard.push(text.to_string());
        }
        let (texts, problems) = heard.finish();
        assert_eq!(texts, sent);
        assert_eq!(problems, None);
    }
}
