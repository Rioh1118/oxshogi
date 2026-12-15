//! 時間の表示。棋譜の消費時間（ミリ秒）を `H:MM:SS` などの文字列にする。
//!
//! 引数は JS の数と同じく `f64` で、秒より細かい値・負の値・有限でない値も受け、JS の数の文字列の書き方で書く。

use std::fmt::Write;

/// ミリ秒 `ms` を `HH:MM:SS` の形にする。秒より細かい値は切り捨てる（[`seconds_to_hhmmss`]）。
pub fn milliseconds_to_hhmmss(ms: f64) -> String {
    let mut text = String::new();
    push_milliseconds_as_hhmmss(&mut text, ms);
    text
}

/// ミリ秒 `ms` を `M:SS` の形にする。秒より細かい値は切り捨てる（[`seconds_to_mss`]）。
pub fn milliseconds_to_mss(ms: f64) -> String {
    let mut text = String::new();
    push_milliseconds_as_mss(&mut text, ms);
    text
}

/// [`milliseconds_to_hhmmss`] と同じ文字列を `text` の後ろに書く。
pub(crate) fn push_milliseconds_as_hhmmss(text: &mut String, ms: f64) {
    push_seconds_as_hhmmss(text, (ms / 1e3).floor());
}

/// [`milliseconds_to_mss`] と同じ文字列を `text` の後ろに書く。
pub(crate) fn push_milliseconds_as_mss(text: &mut String, ms: f64) {
    push_seconds_as_mss(text, (ms / 1e3).floor());
}

/// 秒 `seconds` を `HH:MM:SS` の形にする。時・分・秒は2桁に満たなければ前を `0` で埋める。
///
/// 時は 100 時間からは3桁になる。整数でない秒は、秒の欄に小数のまま書く（`61.5` は `00:01:1.5`）。
pub fn seconds_to_hhmmss(seconds: f64) -> String {
    let mut text = String::new();
    push_seconds_as_hhmmss(&mut text, seconds);
    text
}

/// 秒 `seconds` を `M:SS` の形にする。分は2桁に満たなければ前を空白で、秒は `0` で埋める。
pub fn seconds_to_mss(seconds: f64) -> String {
    let mut text = String::new();
    push_seconds_as_mss(&mut text, seconds);
    text
}

fn push_seconds_as_hhmmss(text: &mut String, seconds: f64) {
    let h = (seconds / 3600.0).floor();
    let m = ((seconds - h * 3600.0) / 60.0).floor();
    let s = seconds % 60.0;
    push_padded_number(text, h, '0');
    text.push(':');
    push_padded_number(text, m, '0');
    text.push(':');
    push_padded_number(text, s, '0');
}

fn push_seconds_as_mss(text: &mut String, seconds: f64) {
    let m = (seconds / 60.0).floor();
    let s = seconds % 60.0;
    push_padded_number(text, m, ' ');
    text.push(':');
    push_padded_number(text, s, '0');
}

// JS の `String(number).padStart(2, fill)` を `text` の後ろに書く。数の文字列は ASCII なので、字数で数える。
fn push_padded_number(text: &mut String, number: f64, fill: char) {
    let start = text.len();
    match small_integer(number) {
        Some(integer) => {
            let _ = write!(text, "{integer}");
        }
        None => text.push_str(&js_number_string(number)),
    }
    if text.len() - start < 2 {
        text.insert(start, fill);
    }
}

// JS の `String(number)`（ECMAScript の Number::toString）。時・分・秒をこれで文字列にする。
// 桁は `shortest_digits` で選び、JS の書き方（指数にする範囲）に並べ直す。
pub(crate) fn js_number_string(number: f64) -> String {
    if number.is_nan() {
        return "NaN".to_owned();
    }
    if number == 0.0 {
        // -0 も "0"。
        return "0".to_owned();
    }
    if number.is_infinite() {
        return if number > 0.0 {
            "Infinity"
        } else {
            "-Infinity"
        }
        .to_owned();
    }
    if number < 0.0 {
        return format!("-{}", js_number_string(-number));
    }
    if let Some(integer) = small_integer(number) {
        return integer.to_string();
    }
    positive_number_string(number)
}

// 2^53 より小さい正の整数なら、その整数。この範囲の整数は、隣の値との間が 1 以下なので、値に戻せる最短の桁は
// その整数の桁と同じになり、JS もそのまま書く。時・分・秒の大半はここを通り、最短の桁を探さずに済む。
fn small_integer(number: f64) -> Option<u64> {
    const LIMIT: f64 = 9_007_199_254_740_992.0;
    (number.fract() == 0.0 && (0.0..LIMIT).contains(&number)).then_some(number as u64)
}

// 正の有限の `number` の JS の書き方。
fn positive_number_string(number: f64) -> String {
    let (digits, exponent) = shortest_digits(number);
    // 値は 0.digits × 10^point。
    let point = exponent + 1;
    let count = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    if count <= point && point <= 21 {
        format!("{digits}{}", "0".repeat((point - count) as usize))
    } else if 0 < point && point <= 21 {
        let (integer, fraction) = digits.split_at(point as usize);
        format!("{integer}.{fraction}")
    } else if -6 < point && point <= 0 {
        format!("0.{}{digits}", "0".repeat((-point) as usize))
    } else {
        let shown = point - 1;
        let sign = if shown < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at(1);
        if rest.is_empty() {
            format!("{first}e{sign}{}", shown.abs())
        } else {
            format!("{first}.{rest}e{sign}{}", shown.abs())
        }
    }
}

// 正の有限の `number` を、値に戻せる最短の桁 `d.ddd × 10^exponent` にし、桁と指数を返す。
//
// Rust の `{:e}` も最短の桁を返すが、同じ桁数の候補2つが値からちょうど同じ距離にあるとき、JS は桁の末尾が偶数の
// 候補を選び、Rust はそうとは限らない（`0.72162628173828125` を JS は `…812`、Rust は `…813` と書く）。
// そのときだけ、値をすべての桁で書いて2つの候補を作り、偶数の側を選び直す。
fn shortest_digits(number: f64) -> (String, i32) {
    let (digits, exponent) = split_scientific(&format!("{number:e}"));
    // f64 の値は、10 進で 767 桁あれば余さず書ける。
    let (exact, exact_exponent) = split_scientific(&format!("{number:.800e}"));
    let exact = exact.trim_end_matches('0');
    let is_tie = exact.len() == digits.len() + 1 && exact.ends_with('5');
    if !is_tie {
        return (digits, exponent);
    }
    let lower = &exact[..digits.len()];
    let Ok(lower_value) = lower.parse::<u64>() else {
        return (digits, exponent);
    };
    let upper = (lower_value + 1).to_string();
    // 999 の次の 1000 は、桁が1つ増え、指数も1つ上がる。
    let upper_exponent = exact_exponent + i32::from(upper.len() > lower.len());
    let lower = (lower.to_owned(), exact_exponent);
    let upper = (upper, upper_exponent);
    let (even, odd) = if lower_value % 2 == 0 {
        (lower, upper)
    } else {
        (upper, lower)
    };
    [even, odd]
        .into_iter()
        .map(|(candidate, exponent)| (candidate.trim_end_matches('0').to_owned(), exponent))
        .find(|(candidate, exponent)| reads_back_as(candidate, *exponent, number))
        .unwrap_or((digits, exponent))
}

// `1.234e5` を、桁 `1234` と指数 `5` に分ける。
fn split_scientific(scientific: &str) -> (String, i32) {
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((scientific, "0"));
    let digits = mantissa.chars().filter(char::is_ascii_digit).collect();
    (digits, exponent.parse().unwrap_or(0))
}

// 桁 `d.ddd × 10^exponent` を読むと `number` に戻るなら真。
fn reads_back_as(digits: &str, exponent: i32, number: f64) -> bool {
    let (first, rest) = digits.split_at(digits.len().min(1));
    format!("{first}.{rest}0e{exponent}").parse::<f64>() == Ok(number)
}

#[cfg(test)]
mod tests {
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
                RngSeed::Fixed(0x6f78_7368_6f67_693b)
            },
            failure_persistence: None,
            ..from_env
        }
    }

    // 時・分・秒ごとに文字列を作って繋ぐ形。1つの文字列へ書く形と、同じ文字列になることを見る。
    fn padded(number: f64, fill: char) -> String {
        let text = js_number_string(number);
        if text.len() >= 2 {
            text
        } else {
            format!("{fill}{text}")
        }
    }

    fn hhmmss_by_parts(seconds: f64) -> String {
        let h = (seconds / 3600.0).floor();
        let m = ((seconds - h * 3600.0) / 60.0).floor();
        let s = seconds % 60.0;
        format!("{}:{}:{}", padded(h, '0'), padded(m, '0'), padded(s, '0'))
    }

    fn mss_by_parts(seconds: f64) -> String {
        let m = (seconds / 60.0).floor();
        let s = seconds % 60.0;
        format!("{}:{}", padded(m, ' '), padded(s, '0'))
    }

    fn seconds() -> impl Strategy<Value = f64> {
        prop_oneof![
            (0u64..400_000).prop_map(|s| s as f64),
            -400_000.0..400_000.0f64,
            any::<f64>(),
            Just(-0.0),
            Just(f64::NAN),
            Just(f64::INFINITY),
            Just(f64::NEG_INFINITY),
        ]
    }

    proptest! {
        #![proptest_config(config(256))]

        #[test]
        fn time_text_written_at_once_is_the_text_joined_from_its_parts(seconds in seconds()) {
            prop_assert_eq!(seconds_to_hhmmss(seconds), hhmmss_by_parts(seconds));
            prop_assert_eq!(seconds_to_mss(seconds), mss_by_parts(seconds));
            let ms = seconds * 1e3;
            prop_assert_eq!(milliseconds_to_hhmmss(ms), hhmmss_by_parts((ms / 1e3).floor()));
            prop_assert_eq!(milliseconds_to_mss(ms), mss_by_parts((ms / 1e3).floor()));
        }
    }

    #[test]
    fn small_integers_are_written_as_the_shortest_digits_are() {
        let around_the_limit = (0..4).flat_map(|step| {
            let limit = 9_007_199_254_740_992.0_f64;
            [limit - f64::from(step), limit + f64::from(step) * 2.0]
        });
        let numbers = (1..100_000)
            .map(f64::from)
            .chain([1e15, 1e16, 123_456_789_012_345.0, 4_503_599_627_370_496.0])
            .chain(around_the_limit)
            // 2^53 からは、整数の桁と最短の桁が違う（2^60 を JS は `1152921504606847000` と書く）。
            .chain((53..70).map(|power| 2f64.powi(power)));
        for number in numbers {
            assert_eq!(
                js_number_string(number),
                positive_number_string(number),
                "{number}"
            );
        }
    }

    #[test]
    fn numbers_are_written_as_js_writes_them() {
        for (number, written) in [
            (0.0, "0"),
            (-0.0, "0"),
            (1.0, "1"),
            (-1.5, "-1.5"),
            (100.0, "100"),
            (0.1, "0.1"),
            (0.000001, "0.000001"),
            (0.0000001, "1e-7"),
            (1.25e-7, "1.25e-7"),
            (1e20, "100000000000000000000"),
            (1e21, "1e+21"),
            (1.5e300, "1.5e+300"),
            (123456789.125, "123456789.125"),
            (0.7216262817382812, "0.7216262817382812"),
            (24.837112426757812, "24.837112426757812"),
            (f64::MAX, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(js_number_string(number), written, "{number}");
        }
    }
}
