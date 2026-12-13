//! 時間の表示。棋譜の消費時間（ミリ秒）を `H:MM:SS` などの文字列にする。
//!
//! 引数は tsshogi と同じく JS の数（`f64`）で、秒より細かい値・負の値・有限でない値も受け、tsshogi と同じ文字列を返す。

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

// JS の `String(number)`（ECMAScript の Number::toString）。tsshogi は時・分・秒をこれで文字列にする。
// Rust の `{:e}` は JS と同じく、値に戻せる最短の桁を返すので、桁と指数を取り出して JS の書き方に並べ直す。
fn js_number_string(number: f64) -> String {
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
    let scientific = format!("{number:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    // 値は 0.digits × 10^point。
    let point = exponent.parse::<i32>().unwrap_or(0) + 1;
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

#[cfg(test)]
mod tests {
    use super::*;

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
            (f64::NAN, "NaN"),
            (f64::NEG_INFINITY, "-Infinity"),
        ] {
            assert_eq!(js_number_string(number), written, "{number}");
        }
    }
}
