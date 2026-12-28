//! 消費時間の表記。
//!
//! 負の数、小数、有限でない数も受け取る。数は、JavaScript の数を文字列にした結果と同じ形で書く。

use std::fmt::Write;

/// ミリ秒を `HH:MM:SS` にする。1秒未満は切り捨てる。
pub fn milliseconds_to_hhmmss(ms: f64) -> String {
    let mut text = String::new();
    push_milliseconds_as_hhmmss(&mut text, ms);
    text
}

/// ミリ秒を `M:SS` にする。1秒未満は切り捨てる。分が1桁なら、前に空白を1つ置く。
pub fn milliseconds_to_mss(ms: f64) -> String {
    let mut text = String::new();
    push_milliseconds_as_mss(&mut text, ms);
    text
}

pub(crate) fn push_milliseconds_as_hhmmss(text: &mut String, ms: f64) {
    push_seconds_as_hhmmss(text, (ms / 1e3).floor());
}

pub(crate) fn push_milliseconds_as_mss(text: &mut String, ms: f64) {
    push_seconds_as_mss(text, (ms / 1e3).floor());
}

/// 秒を `HH:MM:SS` にする。小数は秒の欄に残る（`61.5` は `00:01:1.5`）。
pub fn seconds_to_hhmmss(seconds: f64) -> String {
    let mut text = String::new();
    push_seconds_as_hhmmss(&mut text, seconds);
    text
}

/// 秒を `M:SS` にする。小数は秒の欄に残る。分が1桁なら、前に空白を1つ置く。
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

/// JavaScript の `String(number)` と同じ文字列を返す（ECMAScript の Number::toString）。
pub(crate) fn js_number_string(number: f64) -> String {
    if number.is_nan() {
        return "NaN".to_owned();
    }
    if number == 0.0 {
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

fn small_integer(number: f64) -> Option<u64> {
    // 2^53。これより小さい整数は、`f64` で誤差なく表せる。
    const LIMIT: f64 = 9_007_199_254_740_992.0;
    (number.fract() == 0.0 && (0.0..LIMIT).contains(&number)).then_some(number as u64)
}

/// 0 より大きい有限の数を、ECMAScript の Number::toString の書式で書く。
fn positive_number_string(number: f64) -> String {
    let (digits, exponent) = shortest_digits(number);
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

/// 読み戻すと `number` になる最短の桁と、先頭の桁の指数を返す。
fn shortest_digits(number: f64) -> (String, i32) {
    let (digits, exponent) = split_scientific(&format!("{number:e}"));
    // 最短の桁の候補が2つあって `number` から等距離の場合、JavaScript は偶数の方を選ぶ。Rust の `{:e}` は奇数の方を選ぶことがある。
    // `f64` の 10 進の桁は最大 767 桁なので、800 桁で誤差なく書ける。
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

fn split_scientific(scientific: &str) -> (String, i32) {
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((scientific, "0"));
    let digits = mantissa.chars().filter(char::is_ascii_digit).collect();
    (digits, exponent.parse().unwrap_or(0))
}

fn reads_back_as(digits: &str, exponent: i32, number: f64) -> bool {
    let (first, rest) = digits.split_at(digits.len().min(1));
    format!("{first}.{rest}0e{exponent}").parse::<f64>() == Ok(number)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use proptest::test_runner::RngSeed;

    /// `tests/support/config.rs` の設定に合わせる。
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
            // 2^53 以上では、整数の桁と最短の桁が一致しない。JavaScript は 2^60 を `1152921504606847000` と書く。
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
