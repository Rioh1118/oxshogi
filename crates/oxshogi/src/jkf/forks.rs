//! 分岐の入れ子（`forks`）を、入れ子の深さで再帰せずに辿り、組み、片付ける。
//!
//! JKF の手の並びは、分岐1段ごとに型が入れ子になる。derive した `Clone`・`PartialEq`・`Debug` と自動で付く片付けは
//! 入れ子の1段ごとに再帰し、深い分岐でスタックが溢れる。ここは明示のスタックで辿る。

use std::fmt;
use std::slice;

use super::{Jkf, JkfFork, JkfForks, JkfMoveWithForksAndInfo};

/// 手の並びを辿る順に返す1歩。要素の始まりの後に、分岐の手順が1つずつ来て、要素の終わりが来る。
pub(super) enum Step<'a> {
    /// 要素の始まり。
    Enter(&'a JkfMoveWithForksAndInfo),
    /// 分岐の1つの手順の始まり。
    EnterFork(&'a [JkfMoveWithForksAndInfo]),
    /// 分岐の1つの手順の終わり。
    LeaveFork(&'a [JkfMoveWithForksAndInfo]),
    /// 要素の終わり。
    Leave(&'a JkfMoveWithForksAndInfo),
}

/// 手の並びを、[`Step`] の順に返すイテレータ。
pub(super) struct Steps<'a> {
    stack: Vec<Frame<'a>>,
}

enum Frame<'a> {
    /// 手の並びの中。分岐の手順なら、その手順を持つ。
    Line {
        entries: slice::Iter<'a, JkfMoveWithForksAndInfo>,
        fork: Option<&'a [JkfMoveWithForksAndInfo]>,
    },
    /// 要素の分岐の中。
    Forks(slice::Iter<'a, JkfFork>),
    /// 分岐を返し終えた後に返す、要素の終わり。
    Leave(&'a JkfMoveWithForksAndInfo),
}

impl<'a> Steps<'a> {
    pub(super) fn new(entries: &'a [JkfMoveWithForksAndInfo]) -> Self {
        Self {
            stack: vec![Frame::Line {
                entries: entries.iter(),
                fork: None,
            }],
        }
    }
}

impl<'a> Iterator for Steps<'a> {
    type Item = Step<'a>;

    fn next(&mut self) -> Option<Step<'a>> {
        loop {
            match self.stack.last_mut()? {
                Frame::Line { entries, fork } => {
                    if let Some(entry) = entries.next() {
                        self.stack.push(Frame::Leave(entry));
                        if let Some(forks) = &entry.forks {
                            self.stack.push(Frame::Forks(forks.iter()));
                        }
                        return Some(Step::Enter(entry));
                    }
                    let fork = *fork;
                    self.stack.pop();
                    if let Some(fork) = fork {
                        return Some(Step::LeaveFork(fork));
                    }
                }
                Frame::Forks(forks) => {
                    if let Some(fork) = forks.next() {
                        let fork = fork.as_slice();
                        self.stack.push(Frame::Line {
                            entries: fork.iter(),
                            fork: Some(fork),
                        });
                        return Some(Step::EnterFork(fork));
                    }
                    self.stack.pop();
                }
                Frame::Leave(entry) => {
                    let entry = *entry;
                    self.stack.pop();
                    return Some(Step::Leave(entry));
                }
            }
        }
    }
}

/// 手の並びを、[`Step`] と同じ順に要素と分岐を受け取って組む。
pub(super) struct Builder {
    // 組んでいる途中の手の並び。先頭が一番外の並びで、末尾が今の分岐の手順。
    lines: Vec<Vec<JkfMoveWithForksAndInfo>>,
    // 始めて終えていない要素と、その要素の組み終えた分岐。
    open: Vec<(JkfMoveWithForksAndInfo, Option<JkfForks>)>,
}

impl Builder {
    pub(super) fn new() -> Self {
        Self {
            lines: vec![Vec::new()],
            open: Vec::new(),
        }
    }

    /// 要素 `entry` を始める。`entry` の分岐は、終えるときに、続けて組んだ分岐で置き換える。
    pub(super) fn enter(&mut self, entry: JkfMoveWithForksAndInfo) {
        self.open.push((entry, None));
    }

    /// 始めて終えていない一番内の要素。
    pub(super) fn entry_mut(&mut self) -> Option<&mut JkfMoveWithForksAndInfo> {
        self.open.last_mut().map(|(entry, _)| entry)
    }

    /// 一番内の要素に、空の分岐を持たせる。分岐の手順を1つも足さなくても、`forks` は `[]` になる。
    pub(super) fn begin_forks(&mut self) {
        if let Some((_, forks)) = self.open.last_mut() {
            *forks = Some(Vec::new());
        }
    }

    pub(super) fn enter_fork(&mut self) {
        self.lines.push(Vec::new());
    }

    pub(super) fn leave_fork(&mut self) {
        if let Some(fork) = self.lines.pop() {
            if let Some((_, Some(forks))) = self.open.last_mut() {
                forks.push(fork);
            }
        }
    }

    pub(super) fn leave(&mut self) {
        if let Some((mut entry, forks)) = self.open.pop() {
            entry.forks = forks;
            if let Some(line) = self.lines.last_mut() {
                line.push(entry);
            }
        }
    }

    /// 一番外の手の並び。
    pub(super) fn finish(mut self) -> Vec<JkfMoveWithForksAndInfo> {
        self.lines
            .first_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }
}

impl Drop for Builder {
    fn drop(&mut self) {
        let mut lines = std::mem::take(&mut self.lines);
        for (entry, forks) in std::mem::take(&mut self.open) {
            lines.push(vec![entry]);
            lines.extend(forks.into_iter().flatten());
        }
        dismantle(lines);
    }
}

/// 手の並び `lines` を、分岐を外してから1つずつ片付ける。
pub(super) fn dismantle(mut lines: Vec<Vec<JkfMoveWithForksAndInfo>>) {
    while let Some(line) = lines.pop() {
        for mut entry in line {
            lines.extend(entry.forks.take().into_iter().flatten());
        }
    }
}

impl Drop for Jkf {
    fn drop(&mut self) {
        dismantle(vec![std::mem::take(&mut self.moves)]);
    }
}

/// 分岐の外の欄だけを写した要素。
fn without_forks(entry: &JkfMoveWithForksAndInfo) -> JkfMoveWithForksAndInfo {
    JkfMoveWithForksAndInfo {
        time: entry.time,
        recorded_move: entry.recorded_move.clone(),
        special: entry.special.clone(),
        comments: entry.comments.clone(),
        forks: None,
    }
}

impl Clone for JkfMoveWithForksAndInfo {
    fn clone(&self) -> Self {
        let mut builder = Builder::new();
        for step in Steps::new(slice::from_ref(self)) {
            match step {
                Step::Enter(entry) => {
                    builder.enter(without_forks(entry));
                    if entry.forks.is_some() {
                        builder.begin_forks();
                    }
                }
                Step::EnterFork(_) => builder.enter_fork(),
                Step::LeaveFork(_) => builder.leave_fork(),
                Step::Leave(_) => builder.leave(),
            }
        }
        builder.finish().pop().unwrap_or_default()
    }
}

impl PartialEq for JkfMoveWithForksAndInfo {
    fn eq(&self, other: &Self) -> bool {
        let mut left = Steps::new(slice::from_ref(self));
        let mut right = Steps::new(slice::from_ref(other));
        loop {
            match (left.next(), right.next()) {
                (None, None) => return true,
                (Some(Step::Enter(left)), Some(Step::Enter(right))) => {
                    let same = left.time == right.time
                        && left.recorded_move == right.recorded_move
                        && left.special == right.special
                        && left.comments == right.comments
                        && left.forks.is_some() == right.forks.is_some();
                    if !same {
                        return false;
                    }
                }
                (Some(Step::EnterFork(_)), Some(Step::EnterFork(_)))
                | (Some(Step::LeaveFork(_)), Some(Step::LeaveFork(_)))
                | (Some(Step::Leave(_)), Some(Step::Leave(_))) => {}
                _ => return false,
            }
        }
    }
}

/// derive した `Debug` と同じ文字列を書く。`{:#?}` の字下げも同じ。
impl fmt::Debug for JkfMoveWithForksAndInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            write_pretty_debug(self, f)
        } else {
            write_debug(self, f)
        }
    }
}

fn write_debug(entry: &JkfMoveWithForksAndInfo, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    // 並びの中で、まだ要素を書いていなければ真。一番外は要素1つなので、区切りを書かない。
    let mut empty = vec![true];
    for step in Steps::new(slice::from_ref(entry)) {
        match step {
            Step::Enter(entry) => {
                separate(&mut empty, f)?;
                write!(
                    f,
                    "JkfMoveWithForksAndInfo {{ time: {:?}, recorded_move: {:?}, special: {:?}, comments: {:?}, forks: ",
                    entry.time, entry.recorded_move, entry.special, entry.comments
                )?;
                if entry.forks.is_some() {
                    f.write_str("Some([")?;
                    empty.push(true);
                } else {
                    f.write_str("None")?;
                }
            }
            Step::EnterFork(_) => {
                separate(&mut empty, f)?;
                f.write_str("[")?;
                empty.push(true);
            }
            Step::LeaveFork(_) => {
                empty.pop();
                f.write_str("]")?;
            }
            Step::Leave(entry) => {
                if entry.forks.is_some() {
                    empty.pop();
                    f.write_str("])")?;
                }
                f.write_str(" }")?;
            }
        }
    }
    Ok(())
}

fn separate(empty: &mut [bool], f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if let Some(empty) = empty.last_mut() {
        if !*empty {
            f.write_str(", ")?;
        }
        *empty = false;
    }
    Ok(())
}

// `{:#?}` は入れ子の1段ごとに 4 字下げる。分岐の中の要素は、要素の `forks: Some(`・分岐の並び `[`・分岐の手順 `[` の
// 3段の下にある。
const INDENT: usize = 4;
const ENTRY_INDENT: usize = 4 * INDENT;

fn write_pretty_debug(entry: &JkfMoveWithForksAndInfo, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    // 外の値の字下げは、`f` が書いた改行の後に足す。ここで足すのは、この要素から数えた字下げ。
    let mut base = 0;
    for step in Steps::new(slice::from_ref(entry)) {
        match step {
            Step::Enter(entry) => {
                pad(f, base)?;
                f.write_str("JkfMoveWithForksAndInfo {\n")?;
                let field_indent = base + INDENT;
                write_pretty_field(f, field_indent, "time", &entry.time)?;
                write_pretty_field(f, field_indent, "recorded_move", &entry.recorded_move)?;
                write_pretty_field(f, field_indent, "special", &entry.special)?;
                write_pretty_field(f, field_indent, "comments", &entry.comments)?;
                pad(f, field_indent)?;
                match &entry.forks {
                    None => f.write_str("forks: None,\n")?,
                    Some(forks) => {
                        f.write_str("forks: Some(\n")?;
                        pad(f, field_indent + INDENT)?;
                        f.write_str(if forks.is_empty() { "[],\n" } else { "[\n" })?;
                        base += ENTRY_INDENT;
                    }
                }
            }
            Step::EnterFork(fork) => {
                pad(f, base - INDENT)?;
                f.write_str(if fork.is_empty() { "[],\n" } else { "[\n" })?;
            }
            Step::LeaveFork(fork) => {
                if !fork.is_empty() {
                    pad(f, base - INDENT)?;
                    f.write_str("],\n")?;
                }
            }
            Step::Leave(entry) => {
                if let Some(forks) = &entry.forks {
                    base -= ENTRY_INDENT;
                    if !forks.is_empty() {
                        pad(f, base + 2 * INDENT)?;
                        f.write_str("],\n")?;
                    }
                    pad(f, base + INDENT)?;
                    f.write_str("),\n")?;
                }
                pad(f, base)?;
                f.write_str(if base == 0 { "}" } else { "},\n" })?;
            }
        }
    }
    Ok(())
}

/// 欄 `name` を `{:#?}` で書く。値の中の改行の後には、欄の字下げ `indent` を足す。
fn write_pretty_field(
    f: &mut fmt::Formatter<'_>,
    indent: usize,
    name: &str,
    value: &dyn fmt::Debug,
) -> fmt::Result {
    pad(f, indent)?;
    write!(f, "{name}: ")?;
    let text = format!("{value:#?}");
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            f.write_str("\n")?;
            pad(f, indent)?;
        }
        f.write_str(line)?;
    }
    f.write_str(",\n")
}

// 書式の幅（`{:width$}`）は 65,535 までで、越えると panic する。深い分岐の字下げはそれを越えるので、空白を区切って書く。
fn pad(f: &mut fmt::Formatter<'_>, width: usize) -> fmt::Result {
    const SPACES: &str = "                                                                ";
    let mut rest = width;
    while rest > 0 {
        let chunk = rest.min(SPACES.len());
        f.write_str(&SPACES[..chunk])?;
        rest -= chunk;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jkf::{JkfConsumption, JkfMove, JkfSpecial};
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
                RngSeed::Fixed(0x6f78_7368_6f67_6938)
            },
            failure_persistence: None,
            ..from_env
        }
    }

    /// 正解の型。同じ名前と欄を持ち、`Debug`・`Clone`・`PartialEq` を derive する。
    mod derived {
        use crate::jkf::{JkfConsumption, JkfMove, JkfSpecial};

        #[derive(Debug, Clone, PartialEq)]
        pub(super) struct JkfMoveWithForksAndInfo {
            pub(super) time: Option<JkfConsumption>,
            pub(super) recorded_move: Option<JkfMove>,
            pub(super) special: Option<JkfSpecial>,
            pub(super) comments: Option<Vec<String>>,
            pub(super) forks: Option<Vec<Vec<JkfMoveWithForksAndInfo>>>,
        }
    }

    // 正解の型は浅い値でだけ使うので、再帰してよい。
    fn derived_of(entry: &JkfMoveWithForksAndInfo) -> derived::JkfMoveWithForksAndInfo {
        derived::JkfMoveWithForksAndInfo {
            time: entry.time,
            recorded_move: entry.recorded_move.clone(),
            special: entry.special.clone(),
            comments: entry.comments.clone(),
            forks: entry.forks.as_ref().map(|forks| {
                forks
                    .iter()
                    .map(|fork| fork.iter().map(derived_of).collect())
                    .collect()
            }),
        }
    }

    fn leaf_entry() -> impl Strategy<Value = JkfMoveWithForksAndInfo> {
        let time = prop_oneof![Just(61_000.0), Just(f64::NAN)].prop_map(|ms| JkfConsumption {
            now: crate::jkf::minutes_and_seconds_of(ms),
            total: crate::jkf::hours_minutes_and_seconds_of(ms),
        });
        let pawn = JkfMove {
            color: crate::jkf::JkfColor::Black,
            piece: crate::jkf::JkfKind::Fu,
            to: Some(crate::jkf::JkfPlaceFormat { x: 7, y: 6 }),
            from: None,
            same: Some(true),
            promote: None,
            capture: None,
            relative: Some("H".to_owned()),
        };
        (
            proptest::option::of(time),
            proptest::option::of(Just(pawn)),
            proptest::option::of(prop_oneof![
                Just(JkfSpecial::Toryo),
                Just(JkfSpecial::Other("x".to_owned()))
            ]),
            proptest::option::of(proptest::collection::vec("[a\n]{0,3}", 0..3)),
        )
            .prop_map(
                |(time, recorded_move, special, comments)| JkfMoveWithForksAndInfo {
                    time,
                    recorded_move,
                    special,
                    comments,
                    forks: None,
                },
            )
    }

    fn entry() -> impl Strategy<Value = JkfMoveWithForksAndInfo> {
        leaf_entry().prop_recursive(4, 32, 3, |inner| {
            (
                leaf_entry(),
                proptest::option::of(proptest::collection::vec(
                    proptest::collection::vec(inner, 0..3),
                    0..3,
                )),
            )
                .prop_map(|(mut entry, forks)| {
                    entry.forks = forks;
                    entry
                })
        })
    }

    proptest! {
        #![proptest_config(config(256))]

        // `{:#?}` は、一番外の値でも、並びの中の値（外の値が字下げを足す）でも、derive したものと同じ。
        #[test]
        fn debug_writes_what_derive_writes(entry in entry()) {
            let derived = derived_of(&entry);
            prop_assert_eq!(format!("{entry:?}"), format!("{derived:?}"));
            prop_assert_eq!(format!("{entry:#?}"), format!("{derived:#?}"));
            prop_assert_eq!(format!("{:#?}", [&entry]), format!("{:#?}", [&derived]));
        }

        // NaN の時間は自分とも等しくない（derive と同じ）。写したものは `Debug` の文字列で比べる。
        #[test]
        fn clone_and_eq_return_what_derive_returns(left in entry(), right in entry()) {
            prop_assert_eq!(
                format!("{:?}", derived_of(&left.clone())),
                format!("{:?}", derived_of(&left).clone())
            );
            prop_assert_eq!(left == right, derived_of(&left) == derived_of(&right));
            prop_assert_eq!(left == left.clone(), derived_of(&left) == derived_of(&left));
        }
    }

    // 分岐の無いことと空の分岐、空の手順の数の違いは、等しくない。
    #[test]
    fn entries_differing_only_in_the_shape_of_forks_are_not_equal() {
        let with = |forks| JkfMoveWithForksAndInfo {
            forks,
            ..Default::default()
        };
        let shapes = [
            with(None),
            with(Some(vec![])),
            with(Some(vec![vec![]])),
            with(Some(vec![vec![], vec![]])),
            with(Some(vec![vec![with(None)]])),
            with(Some(vec![vec![with(Some(vec![]))]])),
        ];
        for (i, left) in shapes.iter().enumerate() {
            for (j, right) in shapes.iter().enumerate() {
                assert_eq!(left == right, i == j, "{left:?} {right:?}");
            }
        }
    }

    // `{:#?}` の字下げは分岐1段で 16 字増え、4,096 段で書式の幅の上限（65,535）を超える。
    #[test]
    fn pretty_debug_writes_forks_deeper_than_the_width_limit_of_format() {
        struct ByteCount(usize);
        impl fmt::Write for ByteCount {
            fn write_str(&mut self, text: &str) -> fmt::Result {
                self.0 += text.len();
                Ok(())
            }
        }
        let mut entry = JkfMoveWithForksAndInfo::default();
        for _ in 0..4_200 {
            entry = JkfMoveWithForksAndInfo {
                forks: Some(vec![vec![entry]]),
                ..Default::default()
            };
        }
        let jkf = Jkf {
            header: Default::default(),
            initial: None,
            moves: vec![entry],
        };
        let mut count = ByteCount(0);
        fmt::Write::write_fmt(&mut count, format_args!("{jkf:#?}")).unwrap();
        assert!(count.0 > 16 * 4_200 * 4_200);
    }
}
