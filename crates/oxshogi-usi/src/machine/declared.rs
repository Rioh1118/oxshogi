//! 名前の問い合わせで、`option` の行を集める。
//!
//! obs-shogi の `usi_machine/declared.rs`（版 `62c800cd`）から移した。

use crate::option::{OptionDefinition, OptionKind};

/// エンジン1本から受け取る設定の定義の数の上限。やねうら王 V9.00 は 39 個を宣言する。
///
/// エンジンでないプログラムが `option` の行を出力し続けても、使うメモリを増やし続けない。
pub const MAX_OPTIONS: usize = 512;

/// エンジン1本から受け取る `option` の行の、合計のバイト数の上限。超えることになる行は捨てる。
pub const MAX_DECLARED_BYTES: usize = 1024 * 1024;

/// 設定の名前と、文字列の値1つのバイト数の上限。超える定義は捨てる。
pub const MAX_OPTION_VALUE: usize = 4 * 1024;

/// 設定1つの選択肢の数の上限。超えた選択肢だけを捨てる。
pub const MAX_COMBO_VARS: usize = 256;

/// ログに記録する行の文字数の上限。
const MAX_REJECTED_CHARS: usize = 128;

/// 集めた設定の定義と、捨てた行の数。
///
/// `begin` から `usiok` の行までに届いた定義だけを集める。`usiok` の後にも `option` の行を出力するエンジンがある。
#[derive(Debug, Default)]
pub(super) struct DeclaredOptions {
    open: bool,
    pub(super) options: Vec<OptionDefinition>,
    /// 集めた行の合計のバイト数。
    bytes: usize,
    /// 読めないか、長すぎるために捨てた行の数。
    rejected: usize,
    /// 最初に捨てた行と、その理由。
    first_rejected: Option<String>,
    /// 数か合計のバイト数の上限を超えたために捨てた行の数。
    beyond_limit: usize,
    /// 捨てた選択肢の数。
    dropped_vars: usize,
}

impl DeclaredOptions {
    pub(super) fn begin(&mut self) {
        *self = Self {
            open: true,
            ..Self::default()
        };
    }

    pub(super) fn note(&mut self, line: &str) {
        match line.split_whitespace().next() {
            Some("option") => self.record(line),
            Some("usiok") => self.open = false,
            _ => {}
        }
    }

    pub(super) fn finish(&mut self) -> Self {
        std::mem::take(self)
    }

    fn record(&mut self, line: &str) {
        if !self.open {
            return;
        }
        if self.options.len() >= MAX_OPTIONS || self.bytes + line.len() > MAX_DECLARED_BYTES {
            self.beyond_limit += 1;
            return;
        }
        let read = line
            .parse::<OptionDefinition>()
            .map_err(|e| e.to_string())
            .and_then(|option| {
                if is_too_long(&option) {
                    Err(format!(
                        "a name or value is longer than {MAX_OPTION_VALUE} bytes"
                    ))
                } else {
                    Ok(option)
                }
            });
        match read {
            Ok(mut option) => {
                self.bytes += line.len();
                if let OptionKind::Combo { vars, .. } = &mut option.kind {
                    if vars.len() > MAX_COMBO_VARS {
                        self.dropped_vars += vars.len() - MAX_COMBO_VARS;
                        vars.truncate(MAX_COMBO_VARS);
                    }
                }
                self.options.push(option);
            }
            Err(reason) => {
                if self.first_rejected.is_none() {
                    self.first_rejected = Some(shown(&format!("{reason}: {line}")));
                }
                self.rejected += 1;
            }
        }
    }

    /// 捨てたものがあれば、ログに記録する文を返す。集めた定義からは、捨てたことが分からない。
    pub(super) fn problems(&self) -> Option<String> {
        if self.rejected == 0 && self.beyond_limit == 0 && self.dropped_vars == 0 {
            return None;
        }
        Some(format!(
            "usi: dropped option lines: {} unreadable, {} beyond the limits, {} combo values; first: {}",
            self.rejected,
            self.beyond_limit,
            self.dropped_vars,
            self.first_rejected.as_deref().unwrap_or("")
        ))
    }
}

fn is_too_long(option: &OptionDefinition) -> bool {
    let long = |text: &str| text.len() > MAX_OPTION_VALUE;
    let long_default = |default: &Option<String>| default.as_deref().is_some_and(long);
    long(&option.name)
        || match &option.kind {
            OptionKind::Check { .. } | OptionKind::Spin { .. } => false,
            OptionKind::Combo { default, vars } => {
                long_default(default) || vars.iter().any(|v| long(v))
            }
            OptionKind::Button { default }
            | OptionKind::String { default }
            | OptionKind::Filename { default } => long_default(default),
        }
}

/// ログに記録できるように、長さを切り、制御文字を置き換える。
fn shown(text: &str) -> String {
    let mut out: String = text
        .chars()
        .take(MAX_REJECTED_CHARS)
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    if text.chars().nth(MAX_REJECTED_CHARS).is_some() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_options_are_kept_only_while_open() {
        let mut declared = DeclaredOptions::default();
        declared.record("option name Before type check default true");
        declared.begin();
        declared.record("option name During type check default true");
        let taken = declared.finish();
        declared.record("option name After type check default true");

        let names: Vec<_> = taken.options.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["During"]);
        assert!(declared.options.is_empty(), "閉じた後も溜めている");
    }

    #[test]
    fn declared_options_stop_at_usiok() {
        let mut declared = DeclaredOptions::default();
        declared.begin();
        declared.note("id name X");
        declared.note("option\tname During type check default true");
        declared.note("usiok");
        declared.note("option name After type check default true");
        let names: Vec<_> = declared
            .finish()
            .options
            .into_iter()
            .map(|o| o.name)
            .collect();
        assert_eq!(names, ["During"]);
    }

    #[test]
    fn a_line_beyond_the_byte_budget_is_dropped_but_later_short_ones_are_kept() {
        let mut declared = DeclaredOptions::default();
        declared.begin();
        declared.bytes = MAX_DECLARED_BYTES - 100;
        declared.record(&format!(
            "option name Long type string default {}",
            "a".repeat(200)
        ));
        declared.record("option name Short type check default true");
        assert_eq!(declared.beyond_limit, 1);
        let names: Vec<_> = declared.options.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["Short"]);
    }

    #[test]
    fn declared_options_count_what_they_drop() {
        let mut declared = DeclaredOptions::default();
        declared.begin();
        for i in 0..MAX_OPTIONS + 1 {
            declared.record(&format!("option name O{i} type check default true"));
        }
        for _ in 0..MAX_OPTIONS + 1 {
            declared.record("option name X type slider");
        }
        assert_eq!(declared.options.len(), MAX_OPTIONS);
        // 数の上限に達した後は、読めない行も `beyond_limit` に数える。
        assert_eq!(declared.beyond_limit, MAX_OPTIONS + 2);

        let mut unreadable = DeclaredOptions::default();
        unreadable.begin();
        for _ in 0..MAX_OPTIONS + 1 {
            unreadable.record("option name X type slider");
        }
        assert_eq!(unreadable.rejected, MAX_OPTIONS + 1);
    }

    #[test]
    fn a_rejected_line_is_kept_short_and_without_control_characters() {
        let mut declared = DeclaredOptions::default();
        declared.begin();
        declared.record(&format!(
            "option name X type \u{1b}]{}",
            "z".repeat(100_000)
        ));
        let first = declared.first_rejected.expect("理由が残っていない");
        assert!(
            first.chars().count() <= MAX_REJECTED_CHARS + 1,
            "{}",
            first.len()
        );
        assert!(!first.chars().any(char::is_control), "{first:?}");
    }

    #[test]
    fn a_name_or_value_beyond_the_limit_is_rejected() {
        let long = "a".repeat(MAX_OPTION_VALUE + 1);
        let mut declared = DeclaredOptions::default();
        declared.begin();
        for line in [
            format!("option name X type string default {long}"),
            format!("option name {long} type check"),
            format!("option name X type combo default {long} var a"),
            format!("option name X type combo default a var {long}"),
        ] {
            declared.record(&line);
        }
        assert_eq!(declared.rejected, 4);
        assert!(declared.options.is_empty());
        let name = "a".repeat(MAX_OPTION_VALUE);
        declared.record(&format!("option name {name} type check"));
        assert_eq!(declared.options.len(), 1);
    }

    #[test]
    fn combo_vars_are_capped_and_the_dropped_ones_counted() {
        let line = format!(
            "option name X type combo default a {}",
            (0..MAX_COMBO_VARS + 10)
                .map(|i| format!("var v{i}"))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let mut declared = DeclaredOptions::default();
        declared.begin();
        declared.record(&line);
        let Some(OptionKind::Combo { vars, .. }) = declared.options.first().map(|o| &o.kind) else {
            panic!("combo として読めていない");
        };
        assert_eq!(vars.len(), MAX_COMBO_VARS);
        assert_eq!(declared.dropped_vars, 10);
        assert!(declared
            .problems()
            .is_some_and(|p| p.contains("10 combo values")));
    }
}
