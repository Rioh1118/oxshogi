//! 分岐の深さに応じた再帰をせずに、JKF の JSON を読み書きする処理。
//!
//! `serde_json` は JSON の入れ子の深さを 128 段に制限する。分岐1つで3段使うため、約 40 段の分岐しか読めない。
//! `unbounded_depth` で制限を外すと、深い JSON でスタックを使い切る。
//! そこで、指し手と分岐だけを独自に読み書きし、残りの値は `serde_json` に任せる。
//! 受け付ける JSON は、`derive` した `Deserialize` と同じにする。

use serde::de::{DeserializeOwned, IgnoredAny};
use serde::Serialize;

use super::forks::{Builder, Step, Steps};
use super::{InvalidJkfError, Jkf, JkfHeader, JkfInitial, JkfMoveWithForksAndInfo};

/// JKF の JSON を読む。`serde_json::from_str` と異なり、分岐の深さに制限がない。
pub(super) fn parse_jkf(text: &str) -> Result<Jkf, InvalidJkfError> {
    let mut reader = Reader { text, at: 0 };
    let jkf = reader.jkf()?;
    match reader.peek() {
        None => Ok(jkf),
        Some(_) => Err(reader.error("trailing characters")),
    }
}

/// `serde_json::to_string` と同じ文字列にする。
pub(super) fn jkf_to_string(jkf: &Jkf) -> serde_json::Result<String> {
    let mut out = Vec::new();
    out.extend_from_slice(br#"{"header":"#);
    serde_json::to_writer(&mut out, &jkf.header)?;
    if let Some(initial) = &jkf.initial {
        out.extend_from_slice(br#","initial":"#);
        serde_json::to_writer(&mut out, initial)?;
    }
    out.extend_from_slice(br#","moves":["#);
    let mut empty = vec![true];
    for step in Steps::new(&jkf.moves) {
        match step {
            Step::Enter(entry) => {
                separate(&mut out, &mut empty);
                out.push(b'{');
                let mut has_field = false;
                write_field(&mut out, &mut has_field, "time", &entry.time)?;
                write_field(&mut out, &mut has_field, "move", &entry.recorded_move)?;
                write_field(&mut out, &mut has_field, "special", &entry.special)?;
                write_field(&mut out, &mut has_field, "comments", &entry.comments)?;
                if entry.forks.is_some() {
                    write_key(&mut out, &mut has_field, "forks");
                    out.push(b'[');
                    empty.push(true);
                }
            }
            Step::EnterFork(_) => {
                separate(&mut out, &mut empty);
                out.push(b'[');
                empty.push(true);
            }
            Step::LeaveFork(_) => {
                empty.pop();
                out.push(b']');
            }
            Step::Leave(entry) => {
                if entry.forks.is_some() {
                    empty.pop();
                    out.push(b']');
                }
                out.push(b'}');
            }
        }
    }
    out.extend_from_slice(b"]}");
    String::from_utf8(out).map_err(serde::ser::Error::custom)
}

fn separate(out: &mut Vec<u8>, empty: &mut [bool]) {
    if let Some(empty) = empty.last_mut() {
        if !*empty {
            out.push(b',');
        }
        *empty = false;
    }
}

fn write_field<T: Serialize>(
    out: &mut Vec<u8>,
    has_field: &mut bool,
    name: &str,
    value: &Option<T>,
) -> serde_json::Result<()> {
    if let Some(value) = value {
        write_key(out, has_field, name);
        serde_json::to_writer(&mut *out, value)?;
    }
    Ok(())
}

/// キーを書く。`name` には、エスケープの要る文字を渡さない。
fn write_key(out: &mut Vec<u8>, has_field: &mut bool, name: &str) {
    if *has_field {
        out.push(b',');
    }
    *has_field = true;
    out.push(b'"');
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(b"\":");
}

#[derive(Clone, Copy)]
enum Field {
    Time,
    Move,
    Special,
    Comments,
    Forks,
}

/// 1手を配列で書いた JSON での、フィールドの順。
const FIELDS: [Field; 5] = [
    Field::Time,
    Field::Move,
    Field::Special,
    Field::Comments,
    Field::Forks,
];

impl Field {
    fn of(key: &str) -> Option<Self> {
        match key {
            "time" => Some(Self::Time),
            "move" => Some(Self::Move),
            "special" => Some(Self::Special),
            "comments" => Some(Self::Comments),
            "forks" => Some(Self::Forks),
            _ => None,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Time => "time",
            Self::Move => "move",
            Self::Special => "special",
            Self::Comments => "comments",
            Self::Forks => "forks",
        }
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// 読んでいる途中の配列かオブジェクト。
enum Frame {
    /// 手順の配列。
    Line { first: bool },
    /// 1手のオブジェクト。`seen` は、読んだフィールドの [`Field::bit`] の和。
    Fields { first: bool, seen: u8 },
    /// 1手を表す配列。`index` は、次に読むフィールドの番号。
    Elements { index: usize },
    /// `forks` の配列。
    Forks { first: bool },
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    /// 空白を飛ばし、次の文字を返す。次の文字は読み終えない。
    fn peek(&mut self) -> Option<u8> {
        let bytes = self.text.as_bytes();
        while let Some(b' ' | b'\n' | b'\t' | b'\r') = bytes.get(self.at) {
            self.at += 1;
        }
        bytes.get(self.at).copied()
    }

    fn bump(&mut self) {
        self.at += 1;
    }

    /// 値を1つ、`serde_json` で読む。
    fn value<T: DeserializeOwned>(&mut self) -> Result<T, InvalidJkfError> {
        let rest = self.text.get(self.at..).unwrap_or_default();
        let mut values = serde_json::Deserializer::from_str(rest).into_iter::<T>();
        match values.next() {
            Some(Ok(value)) => {
                self.at += values.byte_offset();
                Ok(value)
            }
            Some(Err(error)) => Err(self.relocated(&error)),
            None => Err(self.error("EOF while parsing a value")),
        }
    }

    /// 配列の次の要素に進む。配列が終わっていれば `]` を読み、偽を返す。
    fn next_element(&mut self, first: &mut bool) -> Result<bool, InvalidJkfError> {
        match self.peek() {
            Some(b']') => {
                self.bump();
                return Ok(false);
            }
            Some(b',') if !*first => {
                self.bump();
                if self.peek() == Some(b']') {
                    return Err(self.error("trailing comma"));
                }
            }
            Some(_) if *first => {}
            Some(_) => return Err(self.error("expected `,` or `]`")),
            None => return Err(self.error("EOF while parsing a list")),
        }
        *first = false;
        Ok(true)
    }

    /// オブジェクトの次のキーと `:` を読む。オブジェクトが終わっていれば `}` を読み、`None` を返す。
    fn next_key(&mut self, first: &mut bool) -> Result<Option<String>, InvalidJkfError> {
        match self.peek() {
            Some(b'}') => {
                self.bump();
                return Ok(None);
            }
            Some(b',') if !*first => {
                self.bump();
                match self.peek() {
                    Some(b'"') => {}
                    Some(b'}') => return Err(self.error("trailing comma")),
                    Some(_) => return Err(self.error("key must be a string")),
                    None => return Err(self.error("EOF while parsing an object")),
                }
            }
            Some(b'"') if *first => {}
            Some(_) if *first => return Err(self.error("key must be a string")),
            Some(_) => return Err(self.error("expected `,` or `}`")),
            None => return Err(self.error("EOF while parsing an object")),
        }
        *first = false;
        let key = self.value::<String>()?;
        match self.peek() {
            Some(b':') => self.bump(),
            Some(_) => return Err(self.error("expected `:`")),
            None => return Err(self.error("EOF while parsing an object")),
        }
        Ok(Some(key))
    }

    /// `[` を読む。別の文字なら、`expected` を含むエラーを返す。
    fn open_array(&mut self, expected: &str) -> Result<(), InvalidJkfError> {
        match self.peek() {
            Some(b'[') => {
                self.bump();
                Ok(())
            }
            Some(_) => Err(self.error(&format!("invalid type, expected {expected}"))),
            None => Err(self.error("EOF while parsing a value")),
        }
    }

    fn jkf(&mut self) -> Result<Jkf, InvalidJkfError> {
        let mut jkf = Jkf {
            header: JkfHeader::new(),
            initial: None,
            moves: Vec::new(),
        };
        match self.peek() {
            Some(b'{') => {
                self.bump();
                self.jkf_fields(&mut jkf)?;
            }
            Some(b'[') => {
                self.bump();
                self.jkf_elements(&mut jkf)?;
            }
            Some(_) => return Err(self.error("invalid type, expected struct Jkf")),
            None => return Err(self.error("EOF while parsing a value")),
        }
        Ok(jkf)
    }

    fn jkf_fields(&mut self, jkf: &mut Jkf) -> Result<(), InvalidJkfError> {
        let (mut has_header, mut has_initial, mut has_moves) = (false, false, false);
        let mut first = true;
        while let Some(key) = self.next_key(&mut first)? {
            let seen = match key.as_str() {
                "header" => &mut has_header,
                "initial" => &mut has_initial,
                "moves" => &mut has_moves,
                _ => {
                    self.value::<IgnoredAny>()?;
                    continue;
                }
            };
            if std::mem::replace(seen, true) {
                return Err(self.error(&format!("duplicate field `{key}`")));
            }
            match key.as_str() {
                "header" => jkf.header = self.value()?,
                "initial" => jkf.initial = self.value::<Option<JkfInitial>>()?,
                _ => jkf.moves = self.entries()?,
            }
        }
        if !has_header {
            return Err(self.error("missing field `header`"));
        }
        if !has_moves {
            return Err(self.error("missing field `moves`"));
        }
        Ok(())
    }

    /// `Jkf` を表す配列を読む。
    fn jkf_elements(&mut self, jkf: &mut Jkf) -> Result<(), InvalidJkfError> {
        let mut first = true;
        let too_short = "invalid length, expected struct Jkf with 3 elements";
        if !self.next_element(&mut first)? {
            return Err(self.error(too_short));
        }
        jkf.header = self.value()?;
        if !self.next_element(&mut first)? {
            return Err(self.error(too_short));
        }
        jkf.initial = self.value::<Option<JkfInitial>>()?;
        if !self.next_element(&mut first)? {
            return Err(self.error(too_short));
        }
        jkf.moves = self.entries()?;
        if self.next_element(&mut first)? {
            return Err(self.error("trailing characters"));
        }
        Ok(())
    }

    /// 指し手の配列を読む。分岐が深くても再帰しない。
    fn entries(&mut self) -> Result<Vec<JkfMoveWithForksAndInfo>, InvalidJkfError> {
        self.open_array("a sequence")?;
        let mut builder = Builder::new();
        let mut stack = vec![Frame::Line { first: true }];
        while let Some(frame) = stack.last_mut() {
            match frame {
                Frame::Line { first } => {
                    if !self.next_element(first)? {
                        stack.pop();
                        if !stack.is_empty() {
                            builder.leave_fork();
                        }
                        continue;
                    }
                    let entry = match self.peek() {
                        Some(b'{') => Frame::Fields {
                            first: true,
                            seen: 0,
                        },
                        Some(b'[') => Frame::Elements { index: 0 },
                        Some(_) => {
                            return Err(
                                self.error("invalid type, expected struct JkfMoveWithForksAndInfo")
                            )
                        }
                        None => return Err(self.error("EOF while parsing a value")),
                    };
                    self.bump();
                    stack.push(entry);
                    builder.enter(JkfMoveWithForksAndInfo::default());
                }
                Frame::Fields { first, seen } => {
                    let Some(key) = self.next_key(first)? else {
                        stack.pop();
                        builder.leave();
                        continue;
                    };
                    let Some(field) = Field::of(&key) else {
                        self.value::<IgnoredAny>()?;
                        continue;
                    };
                    if *seen & field.bit() != 0 {
                        return Err(self.error(&format!("duplicate field `{}`", field.name())));
                    }
                    *seen |= field.bit();
                    if self.field(field, &mut builder)? {
                        stack.push(Frame::Forks { first: true });
                    }
                }
                Frame::Elements { index } => {
                    let mut first = *index == 0;
                    if !self.next_element(&mut first)? {
                        stack.pop();
                        builder.leave();
                        continue;
                    }
                    let Some(&field) = FIELDS.get(*index) else {
                        return Err(self.error(
                            "invalid length, expected struct JkfMoveWithForksAndInfo with 5 elements",
                        ));
                    };
                    *index += 1;
                    if self.field(field, &mut builder)? {
                        stack.push(Frame::Forks { first: true });
                    }
                }
                Frame::Forks { first } => {
                    if !self.next_element(first)? {
                        stack.pop();
                        continue;
                    }
                    self.open_array("a sequence")?;
                    builder.enter_fork();
                    stack.push(Frame::Line { first: true });
                }
            }
        }
        Ok(builder.finish())
    }

    /// `forks` の配列を開いたら真を返す。その要素は、呼び出し側が読む。
    fn field(&mut self, field: Field, builder: &mut Builder) -> Result<bool, InvalidJkfError> {
        if let Field::Forks = field {
            if self.peek() == Some(b'n') {
                self.value::<()>()?;
                return Ok(false);
            }
            self.open_array("a sequence")?;
            builder.begin_forks();
            return Ok(true);
        }
        let Some(entry) = builder.entry_mut() else {
            return Ok(false);
        };
        match field {
            Field::Time => entry.time = self.value()?,
            Field::Move => entry.recorded_move = self.value()?,
            Field::Special => entry.special = self.value()?,
            Field::Comments => entry.comments = self.value()?,
            Field::Forks => {}
        }
        Ok(false)
    }

    fn line_and_column(&self) -> (usize, usize) {
        let before = self.text.get(..self.at).unwrap_or_default();
        let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
        let column = before.len() - before.rfind('\n').map_or(0, |newline| newline + 1);
        (line, column)
    }

    fn error(&self, reason: &str) -> InvalidJkfError {
        let (line, column) = self.line_and_column();
        InvalidJkfError::Json(format!("{reason} at line {line} column {}", column + 1))
    }

    fn relocated(&self, error: &serde_json::Error) -> InvalidJkfError {
        let message = error.to_string();
        let position = format!(" at line {} column {}", error.line(), error.column());
        let reason = message.strip_suffix(&position).unwrap_or(&message);
        let (line, column) = self.line_and_column();
        let (line, column) = if error.line() <= 1 {
            (line, column + error.column())
        } else {
            (line + error.line() - 1, error.column())
        };
        InvalidJkfError::Json(format!("{reason} at line {line} column {column}"))
    }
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
                RngSeed::Fixed(0x6f78_7368_6f67_6937)
            },
            failure_persistence: None,
            ..from_env
        }
    }

    /// `derive` した `Deserialize` と結果が一致し、書き戻した文字列も `serde_json` と一致することを検査する。
    fn assert_read_like_serde(text: &str) -> Result<(), TestCaseError> {
        match (parse_jkf(text), serde_json::from_str::<Jkf>(text)) {
            (Ok(read), Ok(expected)) => {
                prop_assert_eq!(&read, &expected, "{}", text);
                prop_assert_eq!(
                    jkf_to_string(&read).ok(),
                    serde_json::to_string(&expected).ok()
                );
            }
            (Err(_), Err(_)) => {}
            (read, expected) => {
                prop_assert!(
                    false,
                    "{text}\n手で読む段: {read:?}\nserde_json: {expected:?}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn the_same_texts_are_read_and_rejected_as_by_serde() {
        let pawn = r#"{"color":0,"piece":"FU","from":{"x":7,"y":7},"to":{"x":7,"y":6}}"#;
        let texts = [
            String::new(),
            " ".to_owned(),
            "null".to_owned(),
            "{}".to_owned(),
            "[]".to_owned(),
            "1".to_owned(),
            r#"{"header":{}}"#.to_owned(),
            r#"{"moves":[]}"#.to_owned(),
            r#"{"header":{},"moves":[]}"#.to_owned(),
            " \t\r\n{ \"header\" : { } , \"moves\" : [ { } , { } ] } \n".to_owned(),
            "\u{feff}{\"header\":{},\"moves\":[]}".to_owned(),
            "{\"header\":{},\"moves\":[]}\u{3000}".to_owned(),
            r#"{"header":{},"moves":[]}x"#.to_owned(),
            r#"{"header":{},"moves":[]} {}"#.to_owned(),
            r#"{"header":{},"moves":[],}"#.to_owned(),
            r#"{"header":{},"moves":[{},]}"#.to_owned(),
            r#"{"header":{},"moves":[{,}]}"#.to_owned(),
            r#"{"header":{},"moves":[{}{}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"a":1,}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"a" 1}]}"#.to_owned(),
            r#"{"header":{},"moves":[{1:1}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"a":}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"#.to_owned(),
            r#"{"header":{},"moves":["#.to_owned(),
            r#"{"header":{},"moves":"#.to_owned(),
            r#"{"header":{},"moves""#.to_owned(),
            r#"{"header":{},"moves":null}"#.to_owned(),
            r#"{"header":{},"moves":{}}"#.to_owned(),
            r#"{"header":{},"moves":[null]}"#.to_owned(),
            r#"{"header":{},"moves":[1]}"#.to_owned(),
            r#"{"header":{},"moves":["a"]}"#.to_owned(),
            r#"{"header":{},"initial":null,"moves":[]}"#.to_owned(),
            r#"{"header":{},"initial":{"preset":"HIRATE"},"moves":[]}"#.to_owned(),
            r#"{"header":{},"initial":1,"moves":[]}"#.to_owned(),
            r#"{"header":{},"header":{},"moves":[]}"#.to_owned(),
            r#"{"header":{},"moves":[],"moves":[]}"#.to_owned(),
            r#"{"header":{},"initial":null,"initial":null,"moves":[]}"#.to_owned(),
            r#"{"header":{},"moves":[],"x":[[[{"forks":1}]]],"y":null}"#.to_owned(),
            r#"{"header":{"a":"b","c":"d"},"moves":[{"comments":["x","y"]}]}"#.to_owned(),
            r#"{"header":{"a":1},"moves":[]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":[[{}]]}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":null}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":nul}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":nullx}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":[]}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":[[]]}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":[[],[{}]]}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":[null]}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":[{}]}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":{}}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":1}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":[[]],"forks":null}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"forks":null,"forks":[[]]}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"move":null,"move":null}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"comments":null,"time":null,"special":null}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"special":"TORYO"},{"special":""},{"special":1}]}"#
                .to_owned(),
            format!(
                r#"{{"header":{{}},"moves":[{{}},{{"move":{pawn},"forks":[[{{"move":{pawn},"forks":[[{{"special":"CHUDAN"}}]]}}],[]]}}]}}"#
            ),
            r#"{"header":{},"moves":[{},{"move":{"color":2,"piece":"FU"}}]}"#.to_owned(),
            r#"{"header":{},"moves":[{"time":{"now":{"m":0,"s":1.5},"total":{"m":0,"s":1.5}}}]}"#
                .to_owned(),
            r#"{"header":{},"moves":[{"time":{"now":{"m":0,"s":1}}}]}"#.to_owned(),
            // オブジェクトの代わりに、フィールドの値を順に並べた配列。
            r#"[{},null,[]]"#.to_owned(),
            r#"[{},null,[[]]]"#.to_owned(),
            r#"[{},null,[[null,null,"TORYO",["c"],[[[]]]]]]"#.to_owned(),
            r#"[{},null,[[null,null,null,null,null,null]]]"#.to_owned(),
            r#"[{},null,[[null,null,null,null,null]]]"#.to_owned(),
            r#"[{},null,[[null]]]"#.to_owned(),
            r#"[{},null,[[1]]]"#.to_owned(),
            r#"[{},null,[[null,null,null,null,[]]]]"#.to_owned(),
            r#"[{},null,[[null,null,null,null,1]]]"#.to_owned(),
            r#"[{},null,[],1]"#.to_owned(),
            r#"[{},null]"#.to_owned(),
            r#"[{}]"#.to_owned(),
            r#"[]"#.to_owned(),
            r#"[{},null,[],]"#.to_owned(),
            r#"[{},{"preset":"KY"},[{"forks":[[[null,null,"CHUDAN"]]]}]]"#.to_owned(),
        ];
        for text in &texts {
            assert_read_like_serde(text).unwrap();
        }
    }

    /// 型を問わない値。
    fn any_value() -> impl Strategy<Value = String> {
        prop::sample::select(&["null", "1", "true", r#""TORYO""#, r#"["a"]"#, "{}", "[[]]"][..])
            .prop_map(str::to_owned)
    }

    /// `key` の値。10 回に 9 回は、正しい型にする。
    fn field(key: &'static str) -> impl Strategy<Value = String> {
        let valid: &'static [&'static str] = match key {
            "time" | "\\u0074ime" => &[
                r#"{"now":{"m":1,"s":2},"total":{"h":0,"m":1,"s":2.5}}"#,
                "null",
            ],
            "move" => &[
                r#"{"color":0,"piece":"FU","from":{"x":7,"y":7},"to":{"x":7,"y":6}}"#,
                r#"{"color":1,"piece":"HI","to":{"x":5,"y":5},"relative":"H","same":true}"#,
            ],
            "special" => &[r#""TORYO""#, r#""""#, r#""封じ手""#],
            "comments" => &[r#"["a","\n"]"#, "[]"],
            _ => &["null", "{}"],
        };
        prop_oneof![
            9 => prop::sample::select(valid).prop_map(move |value| format!(r#""{key}":{value}"#)),
            1 => any_value().prop_map(move |value| format!(r#""{key}":{value}"#)),
        ]
    }

    /// `\u0074ime` は `time` と同じキーになる。
    const ENTRY_KEYS: [&str; 6] = ["move", "time", "special", "comments", "x", "\\u0074ime"];

    fn fields() -> impl Strategy<Value = Vec<String>> {
        prop::sample::subsequence(&ENTRY_KEYS[..], 0..4)
            .prop_flat_map(|keys| keys.into_iter().map(field).collect::<Vec<_>>())
    }

    /// 1手を表すオブジェクトか配列。
    fn entry() -> impl Strategy<Value = String> {
        let flat = prop_oneof![
            12 => fields().prop_map(|fields| format!("{{{}}}", fields.join(","))),
            1 => proptest::collection::vec(any_value(), 0..6)
                .prop_map(|elements| format!("[{}]", elements.join(","))),
            1 => any_value(),
        ];
        flat.prop_recursive(6, 96, 4, |inner| {
            (
                proptest::collection::vec(proptest::collection::vec(inner, 0..4), 0..3),
                fields(),
                prop::bool::weighted(0.2),
            )
                .prop_map(|(forks, mut fields, as_array)| {
                    let forks: Vec<String> = forks
                        .into_iter()
                        .map(|fork| format!("[{}]", fork.join(",")))
                        .collect();
                    let forks = format!("[{}]", forks.join(","));
                    if as_array {
                        return format!("[null,null,null,null,{forks}]");
                    }
                    fields.push(format!(r#""forks":{forks}"#));
                    format!("{{{}}}", fields.join(","))
                })
        })
    }

    /// JKF に近い文字列と、その1文字を変えたもの。
    fn jkf_text() -> impl Strategy<Value = String> {
        let whole = (
            proptest::collection::vec(entry(), 0..4),
            prop_oneof![
                Just(String::new()),
                Just(r#","initial":null"#.to_owned()),
                Just(r#","initial":{"preset":"HIRATE"}"#.to_owned())
            ],
            any::<bool>(),
        )
            .prop_map(|(entries, initial, as_array)| {
                if as_array {
                    format!("[{{}},null,[{}]]", entries.join(","))
                } else {
                    format!(
                        r#"{{"header":{{}}{initial},"moves":[{}]}}"#,
                        entries.join(",")
                    )
                }
            });
        (
            whole,
            proptest::option::weighted(0.3, (any::<prop::sample::Index>(), "[ ,:\\[\\]{}\"n1]?")),
        )
            .prop_map(|(text, broken)| match broken {
                None => text,
                Some((at, replacement)) => {
                    let mut chars: Vec<char> = text.chars().collect();
                    let at = at.index(chars.len() + 1);
                    if at < chars.len() {
                        chars.remove(at);
                    }
                    chars.splice(at..at, replacement.chars());
                    chars.into_iter().collect()
                }
            })
    }

    proptest! {
        #![proptest_config(config(2048))]

        #[test]
        fn a_random_text_is_read_and_rejected_as_by_serde(text in jkf_text()) {
            assert_read_like_serde(&text)?;
        }
    }

    #[test]
    fn a_reason_from_serde_json_is_positioned_in_the_whole_text() {
        for text in [
            "{\"header\":{},\n\"moves\":[{},\n  {\"move\":1}]}",
            "{\"header\":{},\"moves\":[{},{\"time\":{\"now\":{\"m\":0,\"s\":1}}}]}",
            "{\"header\":{\"a\":\n1},\"moves\":[]}",
        ] {
            let Err(InvalidJkfError::Json(reason)) = parse_jkf(text) else {
                panic!("読めない: {text}");
            };
            let expected = serde_json::from_str::<Jkf>(text).unwrap_err().to_string();
            assert_eq!(reason, expected);
        }
    }
}
