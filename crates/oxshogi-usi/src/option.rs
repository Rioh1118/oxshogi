//! エンジンが `option` の行で宣言する設定の定義。
//!
//! 読み方とテストは、obs-shogi の `option_line.rs`（版 `62c800cd`）から移した。

use crate::error::{shown_word, InvalidOptionLineError, InvalidUsiMessageError};
use crate::words::{join, one_line, text_after, words, Word};
use std::fmt;
use std::str::FromStr;

/// エンジンの設定の定義。`option` の行を読み書きする。
///
/// 書くときは、空の既定値を `<empty>` にする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionDefinition {
    /// 名前。空白を含むことがある。続いた空白は1つにする。
    pub name: String,
    /// 型、既定値、範囲。
    pub kind: OptionKind,
}

/// 設定の型、既定値、範囲。
///
/// 既定値と範囲は、行にない場合と、型に合わない場合に `None` になる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptionKind {
    /// 真偽値（`check`）。
    Check {
        /// 既定値。
        default: Option<bool>,
    },
    /// 整数（`spin`）。`i64` の範囲にない数は `None` になる。
    Spin {
        /// 既定値。
        default: Option<i64>,
        /// 最小値。
        min: Option<i64>,
        /// 最大値。
        max: Option<i64>,
    },
    /// 選択肢から選ぶ値（`combo`）。
    Combo {
        /// 既定値。
        default: Option<String>,
        /// 選択肢。行に書かれた順に並ぶ。`<empty>` も、そのままの文字列で持つ。
        vars: Vec<String>,
    },
    /// 値のないボタン（`button`）。
    Button {
        /// 既定値。USI には規定がないが、行に書かれていれば持つ。
        default: Option<String>,
    },
    /// 文字列（`string`）。
    String {
        /// 既定値。
        default: Option<String>,
    },
    /// ファイルのパス（`filename`）。
    Filename {
        /// 既定値。
        default: Option<String>,
    },
}

const TYPES: [&str; 6] = ["check", "spin", "combo", "button", "string", "filename"];

/// `string` と `filename` 以外の型で、値の区切りになる語。
const KEYWORDS: [&str; 4] = ["default", "min", "max", "var"];

/// USI で空の文字列を表す語。
const EMPTY: &str = "<empty>";

impl OptionDefinition {
    /// 既定値を文字列で返す。`check` は `true` か `false` にする。既定値がないか、型に合わなければ `None` を返す。
    pub fn default_value(&self) -> Option<String> {
        match &self.kind {
            OptionKind::Check { default } => default.map(|b| b.to_string()),
            OptionKind::Spin { default, .. } => default.map(|n| n.to_string()),
            OptionKind::Combo { default, .. }
            | OptionKind::Button { default }
            | OptionKind::String { default }
            | OptionKind::Filename { default } => default.clone(),
        }
    }
}

impl FromStr for OptionDefinition {
    type Err = InvalidUsiMessageError;

    /// `option` の行を読む。型の名前と真偽値は、大文字と小文字を区別しない。
    ///
    /// `string` と `filename` の既定値は、行末までをそのまま読み、行末の空白だけを除く。
    /// ほかの型の値は、次の `default`、`min`、`max`、`var` の前までを読み、続いた空白を1つにする。
    /// 値の区切りにならない語で始まる部分は、無視する。
    ///
    /// # Errors
    ///
    /// - 行が空か、途中に改行がある: [`InvalidUsiMessageError::Empty`]、[`InvalidUsiMessageError::LineBreak`]
    /// - 行が正しくない: [`InvalidUsiMessageError::Option`]
    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let line = one_line(line)?;
        Ok(read_option(line, &words(line))?)
    }
}

fn read_option(line: &str, words: &[Word<'_>]) -> Result<OptionDefinition, InvalidOptionLineError> {
    let word = |i: usize| words.get(i).map(|w| w.text);
    if word(0) != Some("option") {
        return Err(InvalidOptionLineError::NotAnOptionLine);
    }
    if word(1) != Some("name") {
        return Err(InvalidOptionLineError::MissingName);
    }
    let is_kind =
        |i: usize| word(i).is_some_and(|k| TYPES.contains(&k.to_ascii_lowercase().as_str()));
    // 名前が `type` を含むことがあるため、次の語が型の名前である `type` を探す。
    let Some(type_at) = (3..words.len()).find(|&i| word(i) == Some("type") && is_kind(i + 1))
    else {
        // `option name type spin` は、型は正しく、名前がない。
        if word(2) == Some("type") && is_kind(3) {
            return Err(InvalidOptionLineError::MissingName);
        }
        return Err(match (2..words.len()).find(|&i| word(i) == Some("type")) {
            Some(i) => match word(i + 1) {
                Some(kind) => InvalidOptionLineError::UnknownType(shown_word(kind)),
                None => InvalidOptionLineError::MissingType,
            },
            None if words.len() > 2 => InvalidOptionLineError::MissingType,
            None => InvalidOptionLineError::MissingName,
        });
    };
    let name = join(words.get(2..type_at).unwrap_or_default());
    let kind = word(type_at + 1)
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let rest = words.get(type_at + 2..).unwrap_or_default();
    let kind = match kind.as_str() {
        "string" => OptionKind::String {
            default: raw_default(line, rest),
        },
        "filename" => OptionKind::Filename {
            default: raw_default(line, rest),
        },
        _ => {
            let fields = Fields::read(rest);
            match kind.as_str() {
                "check" => OptionKind::Check {
                    default: fields.default.as_deref().and_then(parse_bool),
                },
                "spin" => OptionKind::Spin {
                    default: fields.default.as_deref().and_then(parse_number),
                    min: fields.min.as_deref().and_then(parse_number),
                    max: fields.max.as_deref().and_then(parse_number),
                },
                "combo" => OptionKind::Combo {
                    default: fields.default,
                    vars: fields.vars,
                },
                // `is_kind` を満たす型のうち、残りは `button` だけである。
                _ => OptionKind::Button {
                    default: fields.default,
                },
            }
        }
    };
    Ok(OptionDefinition { name, kind })
}

fn raw_default(line: &str, rest: &[Word<'_>]) -> Option<String> {
    let default = rest.iter().find(|w| w.text == "default")?;
    Some(unescape_empty(text_after(line, default).to_string()))
}

#[derive(Default)]
struct Fields {
    default: Option<String>,
    min: Option<String>,
    max: Option<String>,
    vars: Vec<String>,
}

impl Fields {
    fn read(words: &[Word<'_>]) -> Self {
        let mut fields = Fields::default();
        let mut i = 0;
        while let Some(key) = words.get(i) {
            let start = i + 1;
            let end = (start..words.len())
                .find(|&j| words.get(j).is_some_and(|w| KEYWORDS.contains(&w.text)))
                .unwrap_or(words.len());
            let value = join(words.get(start..end).unwrap_or_default());
            match key.text {
                "default" => fields.default = Some(unescape_empty(value)),
                "min" => fields.min = Some(value),
                "max" => fields.max = Some(value),
                // obs-shogi に合わせて、選択肢の `<empty>` は空の文字列に直さない。
                "var" => fields.vars.push(value),
                _ => {}
            }
            i = end;
        }
        fields
    }
}

fn unescape_empty(value: String) -> String {
    if value == EMPTY {
        String::new()
    } else {
        value
    }
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_number(value: &str) -> Option<i64> {
    value.parse::<i64>().ok()
}

fn escaped(value: &str) -> &str {
    if value.is_empty() {
        EMPTY
    } else {
        value
    }
}

impl fmt::Display for OptionDefinition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "option name {} type ", self.name)?;
        match &self.kind {
            OptionKind::Check { default } => {
                write!(f, "check")?;
                if let Some(default) = default {
                    write!(f, " default {default}")?;
                }
            }
            OptionKind::Spin { default, min, max } => {
                write!(f, "spin")?;
                for (key, value) in [("default", default), ("min", min), ("max", max)] {
                    if let Some(value) = value {
                        write!(f, " {key} {value}")?;
                    }
                }
            }
            OptionKind::Combo { default, vars } => {
                write!(f, "combo")?;
                if let Some(default) = default {
                    write!(f, " default {}", escaped(default))?;
                }
                for var in vars {
                    write!(f, " var {var}")?;
                }
            }
            OptionKind::Button { default } => write_text(f, "button", default.as_deref())?,
            OptionKind::String { default } => write_text(f, "string", default.as_deref())?,
            OptionKind::Filename { default } => write_text(f, "filename", default.as_deref())?,
        }
        Ok(())
    }
}

fn write_text(f: &mut fmt::Formatter<'_>, kind: &str, default: Option<&str>) -> fmt::Result {
    write!(f, "{kind}")?;
    if let Some(default) = default {
        write!(f, " default {}", escaped(default))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const V830: &str = include_str!("../data/engines/yaneuraou-v830.usi.txt");
    const V900: &str = include_str!("../data/engines/yaneuraou-v900.usi.txt");
    const ZERMELO: &str = include_str!("../data/engines/zermelo.usi.txt");

    fn parse(line: &str) -> OptionDefinition {
        line.parse().unwrap_or_else(|e| panic!("{e}: {line}"))
    }

    fn error(line: &str) -> InvalidUsiMessageError {
        line.parse::<OptionDefinition>().unwrap_err()
    }

    fn options(usi: &str) -> Vec<OptionDefinition> {
        usi.lines()
            .filter(|line| line.starts_with("option"))
            .map(parse)
            .collect()
    }

    fn find<'a>(options: &'a [OptionDefinition], name: &str) -> &'a OptionDefinition {
        options
            .iter()
            .find(|o| o.name == name)
            .unwrap_or_else(|| panic!("{name} が無い"))
    }

    #[test]
    fn every_option_line_of_real_engines_parses() {
        assert_eq!(options(V830).len(), 38);
        assert_eq!(options(V900).len(), 39);
        assert_eq!(options(ZERMELO).len(), 15);
    }

    #[test]
    fn combo_vars_are_the_values_between_var_words() {
        let options = options(V900);
        let OptionKind::Combo { default, vars } = &find(&options, "BookFile").kind else {
            panic!("combo として読めていない");
        };
        assert_eq!(default.as_deref(), Some("standard_book.db"));
        assert_eq!(vars.len(), 10);
        assert_eq!(vars.first().map(String::as_str), Some("no_book"));
        assert!(vars.iter().all(|v| v != "var"), "{vars:?}");
    }

    #[test]
    fn an_empty_default_is_an_empty_string_and_a_missing_one_is_none() {
        let zermelo = options(ZERMELO);
        assert_eq!(
            find(&zermelo, "EvalFile").default_value().as_deref(),
            Some("")
        );
        let v830 = options(V830);
        assert_eq!(
            find(&v830, "WriteDebugLog").default_value().as_deref(),
            Some("")
        );
        let v900 = options(V900);
        assert_eq!(
            find(&v900, "DebugLogFile").default_value().as_deref(),
            Some("")
        );
        assert_eq!(parse("option name X type string").default_value(), None);
        assert_eq!(parse("option name X type filename").default_value(), None);
    }

    #[test]
    fn a_number_up_to_i64_is_kept_and_one_beyond_is_none() {
        let options = options(V900);
        let OptionKind::Spin { default, min, max } = find(&options, "NodesLimit").kind else {
            panic!("spin として読めていない");
        };
        assert_eq!((default, min, max), (Some(0), Some(0), Some(i64::MAX)));
        let OptionKind::Spin { max, .. } =
            parse("option name X type spin default 0 max 9223372036854775808").kind
        else {
            panic!("spin として読めていない");
        };
        assert_eq!(max, None);
    }

    #[test]
    fn string_defaults_are_taken_verbatim() {
        assert_eq!(
            parse("option name X type string default a min b")
                .default_value()
                .as_deref(),
            Some("a min b")
        );
        assert_eq!(
            parse("option name EvalDir type filename default C:\\a  b\tc")
                .default_value()
                .as_deref(),
            Some("C:\\a  b\tc")
        );
    }

    #[test]
    fn names_keep_their_spaces_and_may_contain_type() {
        assert_eq!(
            parse("option name Book Path type string default a").name,
            "Book Path"
        );
        assert_eq!(parse("option name type type string").name, "type");
        assert_eq!(
            parse("option name My type Setting type spin default 1").name,
            "My type Setting"
        );
        let tabbed = parse("option\tname Tab\ttype check default true");
        assert_eq!(tabbed.name, "Tab");
        assert_eq!(tabbed.default_value().as_deref(), Some("true"));
    }

    #[test]
    fn check_and_type_spelling() {
        let option = parse("option name USI_Ponder type Check default TRUE");
        assert_eq!(
            option.kind,
            OptionKind::Check {
                default: Some(true)
            }
        );
        let button = parse("option name Clear type button");
        assert_eq!(button.kind, OptionKind::Button { default: None });
    }

    #[test]
    fn broken_lines_are_rejected_with_the_reason() {
        use InvalidOptionLineError::*;
        let reason = |line: &str| match error(line) {
            InvalidUsiMessageError::Option(reason) => reason,
            other => panic!("{line}: {other}"),
        };
        assert_eq!(reason("id name X"), NotAnOptionLine);
        assert_eq!(reason("option type spin"), MissingName);
        assert_eq!(reason("option name"), MissingName);
        assert_eq!(reason("option name type spin default 1"), MissingName);
        assert_eq!(reason("option name Threads spin"), MissingType);
        assert_eq!(reason("option name X"), MissingType);
        assert_eq!(reason("option name X type"), MissingType);
        assert_eq!(
            reason("option name X type slider default 1"),
            UnknownType("slider".to_string())
        );
    }

    #[test]
    fn default_values_are_spelled_as_text() {
        assert_eq!(
            parse("option name Threads type spin default 4 min 1 max 512")
                .default_value()
                .as_deref(),
            Some("4")
        );
        assert_eq!(
            parse("option name Book type combo default <empty> var <empty> var a")
                .default_value()
                .as_deref(),
            Some("")
        );
        let OptionKind::Combo { vars, .. } =
            parse("option name Book type combo default <empty> var <empty> var a  b").kind
        else {
            panic!("combo として読めていない");
        };
        assert_eq!(vars, ["<empty>", "a b"]);
        assert_eq!(
            parse("option name Clear type button default x").kind,
            OptionKind::Button {
                default: Some("x".to_string())
            }
        );
    }

    #[test]
    fn a_string_default_starts_at_the_first_default_and_drops_trailing_space() {
        assert_eq!(
            parse("option name X type string default a default b")
                .default_value()
                .as_deref(),
            Some("a default b")
        );
        assert_eq!(
            parse("option name X type string default a \r")
                .default_value()
                .as_deref(),
            Some("a")
        );
    }

    #[test]
    fn an_unknown_type_word_is_cut() {
        let line = format!("option name X type {}", "z".repeat(10_000));
        let InvalidUsiMessageError::Option(InvalidOptionLineError::UnknownType(kind)) =
            error(&line)
        else {
            panic!("知らない型として断っていない");
        };
        assert_eq!(kind.chars().count(), crate::error::MAX_SHOWN_WORD_CHARS);
    }

    #[test]
    fn every_option_line_of_real_engines_is_written_back_as_it_was() {
        for usi in [V830, V900, ZERMELO] {
            for line in usi.lines().filter(|line| line.starts_with("option")) {
                // エンジンが空のまま書いた既定値は、`<empty>` に書き直される。
                let expected = if line.ends_with(" default ") || line.ends_with(" default") {
                    format!("{} {EMPTY}", line.trim_end())
                } else {
                    line.to_string()
                };
                assert_eq!(parse(line).to_string(), expected);
            }
        }
    }

    #[test]
    fn each_kind_is_written_back_as_it_was() {
        for line in [
            "option name USI_Ponder type check default false",
            "option name Flag type check",
            "option name Threads type spin default 4 min 1 max 1024",
            "option name Contempt type spin default -2 min -30000 max 30000",
            "option name Style type combo default Normal var Solid var Normal var Risky",
            "option name Book type combo default <empty> var <empty> var a b",
            "option name Clear Hash type button",
            "option name BookFile type string default public.bin",
            "option name LearningFile type filename default <empty>",
            "option name EvalDir type filename default C:\\Users\\将棋 太郎\\eval  dir",
        ] {
            assert_eq!(parse(line).to_string(), line);
        }
    }

    #[test]
    fn a_line_from_a_windows_engine_reads_the_same() {
        assert_eq!(
            parse("option name EvalDir type string default eval\r\n"),
            parse("option name EvalDir type string default eval")
        );
    }

    #[test]
    fn a_line_with_replacement_characters_reads_without_panicking() {
        let option = parse("option name \u{fffd}\u{fffd} type string default \u{fffd}");
        assert_eq!(option.name, "\u{fffd}\u{fffd}");
        assert_eq!(option.default_value().as_deref(), Some("\u{fffd}"));
    }
}
