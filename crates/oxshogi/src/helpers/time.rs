//! 時間の表示。棋譜の消費時間（ミリ秒）を `H:MM:SS` などの文字列にする。
//!
//! 引数は JS の数と同じく `f64` で、秒より細かい値・負の値・有限でない値も受け、JS の数の文字列の書き方で書く。

/// ミリ秒 `ms` を `HH:MM:SS` の形にする。秒より細かい値は切り捨てる（[`seconds_to_hhmmss`]）。
pub fn milliseconds_to_hhmmss(ms: f64) -> String {
    seconds_to_hhmmss((ms / 1e3).floor())
}

/// ミリ秒 `ms` を `M:SS` の形にする。秒より細かい値は切り捨てる（[`seconds_to_mss`]）。
pub fn milliseconds_to_mss(ms: f64) -> String {
    seconds_to_mss((ms / 1e3).floor())
}

/// 秒 `seconds` を `HH:MM:SS` の形にする。時・分・秒は2桁に満たなければ前を `0` で埋める。
///
/// 時は 100 時間からは3桁になる。整数でない秒は、秒の欄に小数のまま書く（`61.5` は `00:01:1.5`）。
pub fn seconds_to_hhmmss(seconds: f64) -> String {
    let h = (seconds / 3600.0).floor();
    let m = ((seconds - h * 3600.0) / 60.0).floor();
    let s = seconds % 60.0;
    format!(
        "{}:{}:{}",
        pad_start(&js_number_string(h), '0'),
        pad_start(&js_number_string(m), '0'),
        pad_start(&js_number_string(s), '0')
    )
}

/// 秒 `seconds` を `M:SS` の形にする。分は2桁に満たなければ前を空白で、秒は `0` で埋める。
pub fn seconds_to_mss(seconds: f64) -> String {
    let m = (seconds / 60.0).floor();
    let s = seconds % 60.0;
    format!(
        "{}:{}",
        pad_start(&js_number_string(m), ' '),
        pad_start(&js_number_string(s), '0')
    )
}

// JS の `padStart(2, fill)`。数の文字列は ASCII なので、字数で数える。
fn pad_start(text: &str, fill: char) -> String {
    if text.len() >= 2 {
        text.to_owned()
    } else {
        format!("{fill}{text}")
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
