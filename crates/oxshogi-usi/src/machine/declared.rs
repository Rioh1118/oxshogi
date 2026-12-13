//! 名前を問い合わせている間に集める `option` の行の宣言（表の (Q0, L2)）。

use crate::option::{OptionDefinition, OptionKind};

/// 1本のエンジンから受け取る `option` の定義の数の上限。実機は数十（やねうら王 39）。
/// 取り違えたバイナリが `option` の行を吐き続けても、定義が際限なく伸びないように切る。
pub const MAX_OPTIONS: usize = 512;

/// 1本のエンジンから受け取る定義の行の合計の上限（バイト）。数（[`MAX_OPTIONS`]）と1つの値の長さだけでは、
/// 長い行を上限の数だけ吐かれると桁で大きくなる。
pub const MAX_DECLARED_BYTES: usize = 1024 * 1024;

/// 名前と、文字列の値1つの長さの上限（バイト）。これを超える定義は捨てる。
pub const MAX_OPTION_VALUE: usize = 4 * 1024;

/// 1つの `combo` が持てる選択肢の数。これを超えた分は捨て、数える。
pub const MAX_COMBO_VARS: usize = 256;

/// 読めなかった最初の行を記録に載せる長さ（文字）。
const MAX_REJECTED_CHARS: usize = 128;

/// 読めた `option` の行と、捨てた行の記録。
///
/// **開いている間だけ溜める**（`begin` から、`usiok` の行を見て閉じるか `finish` まで）。閉じた後の `option` の行
/// （`usiok` の後も吐き続けるエンジン）は誰も取り出さないので、溜めずに捨てる。
#[derive(Debug, Default)]
pub(super) struct DeclaredOptions {
    open: bool,
    pub(super) options: Vec<OptionDefinition>,
    /// 溜めた行の合計（バイト）。足すと `MAX_DECLARED_BYTES` を超える行は捨てる（その後の短い行は入りうる）。
    bytes: usize,
    /// 読めなかった行の数。上限なしで数える。
    rejected: usize,
    /// 読めなかった最初の行と理由。エンジンが返した文字列を含むので、理由ごと長さと制御文字を落として持つ。
    first_rejected: Option<String>,
    /// 定義の数か合計の大きさの上限を超えて捨てた行の数。
    beyond_limit: usize,
    /// `combo` の選択肢の上限を超えて捨てた数。
    dropped_vars: usize,
}

impl DeclaredOptions {
    pub(super) fn begin(&mut self) {
        *self = Self {
            open: true,
            ..Self::default()
        };
    }

    /// 1行を渡す。`option` の行を溜め、`usiok` の行で閉じる（後に続く `option` の行は `usi` への返事ではない）。
    pub(super) fn note(&mut self, line: &str) {
        match line.split_whitespace().next() {
            Some("option") => self.record(line),
            Some("usiok") => self.open = false,
            _ => {}
        }
    }

    /// 溜めたものを取り出して閉じる。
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

    /// 捨てたものがあれば、記録に残す1行を返す。**利用者には、捨てた定義が黙って欠ける**ので、
    /// 開発者が気付ける手掛かりはここしか無い。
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

/// 名前か、文字列の値のどれかが [`MAX_OPTION_VALUE`] を超えるか。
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

/// 記録に載せる形。長さを切り、制御文字を置き換え文字にする。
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

    // ここから obs-shogi の `usi_machine/declared.rs` のテスト 5 本を写したもの。

    /// 閉じた後の `option` 行は溜めない（`usiok` の後も吐き続けるエンジン）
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

    /// `usiok` の行で閉じた後は溜めない。溜めたものは `finish` まで残る。タブ区切りの `option` 行も拾う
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

    /// 予算に入らない長い行を捨てても、その後の短い行は入る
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

    /// 上限を超えた行も、読めなかった行も数える。読めなかった行は上限なしで数える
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
        // 上限に達した後は、読めない行も上限の側で数える
        assert_eq!(declared.beyond_limit, MAX_OPTIONS + 2);

        let mut unreadable = DeclaredOptions::default();
        unreadable.begin();
        for _ in 0..MAX_OPTIONS + 1 {
            unreadable.record("option name X type slider");
        }
        assert_eq!(unreadable.rejected, MAX_OPTIONS + 1);
    }

    /// 読めなかった理由は、エンジンが返した語ごと長さと制御文字を落として持つ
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

    // ここまで obs-shogi から写したもの。次の2本は、obs-shogi の `option_line.rs` の上限のテスト（選択肢の数の上限の1本と、
    // `broken_lines_are_rejected_with_the_reason` の長さの上限の4つの例）を、上限と一緒にここへ移したもの。

    /// 名前か値が上限を超える定義は、読めなかった行として数える。上限ちょうどの名前は溜める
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
