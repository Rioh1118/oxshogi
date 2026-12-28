//! 状態遷移表（`docs/state-transitions/usi-machine.md`）の全部のセルのテスト。
//!
//! 入力1種類につき1つのテストで、表の全部の状態に同じ入力を渡し、出た動作と次の状態を調べる。
//! 状態は、フィールドを直接書き換えず、入力を渡して作る。
//!
//! obs-shogi の `usi_machine.rs`（版 `62c800cd`）のテストから移した。

use super::*;
use crate::engine::Checkmate;
use crate::gui::MateLimit;
use std::time::Duration;

fn startpos() -> UsiPosition {
    UsiPosition::startpos(Vec::new())
}

fn go(ponder: bool, infinite: bool, mate: Option<MateLimit>) -> GoParams {
    GoParams {
        ponder,
        infinite,
        mate,
        ..GoParams::default()
    }
}

fn set(name: &str, value: &str) -> SetOption {
    SetOption::new(name, Some(value.to_string())).expect("書ける setoption")
}

/// 表の状態の記号。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Q0,
    Q1,
    Q2,
    Q2c,
    Q3,
    Q3p,
    Q4,
    Q5,
}

const ALL: [Row; 8] = [
    Row::Q0,
    Row::Q1,
    Row::Q2,
    Row::Q2c,
    Row::Q3,
    Row::Q3p,
    Row::Q4,
    Row::Q5,
];

fn q(m: &UsiMachine) -> Row {
    match &m.state {
        State::Unready { .. } if matches!(m.naming, Naming::Collecting { .. }) => Row::Q0,
        State::Unready { .. } => Row::Q1,
        State::Idle => Row::Q2,
        State::Checking { .. } => Row::Q2c,
        State::Searching { ponder: false, .. } => Row::Q3,
        State::Searching { ponder: true, .. } => Row::Q3p,
        State::Stopping { .. } => Row::Q4,
        State::Closed(_) => Row::Q5,
    }
}

struct At {
    m: UsiMachine,
    search: Option<SearchId>,
}

impl At {
    /// 走っている探索の番号を返す。なければ、どの探索とも異なる番号を返す。
    fn search_id(&self) -> SearchId {
        self.search.unwrap_or(SearchId(u64::MAX))
    }
}

fn feed(m: &mut UsiMachine, raw: &str) {
    m.on_line(raw);
}

/// 名前の問い合わせの答えを待つ状態を作る。
fn unnamed() -> UsiMachine {
    let mut m = UsiMachine::new();
    assert!(matches!(m.identify(), Ok(Asked::Waiting(_))));
    m.take_effects();
    m
}

/// 名前の問い合わせが終わり、準備を始めていない状態を作る。
fn named() -> UsiMachine {
    let mut m = unnamed();
    feed(&mut m, "id name E");
    feed(&mut m, "usiok");
    m
}

fn at(row: Row) -> At {
    let mut search = None;
    let m = match row {
        Row::Q0 => unnamed(),
        Row::Q1 => {
            let mut m = named();
            m.prepare(&[]).expect("Q1 で準備できる");
            m
        }
        Row::Q2 | Row::Q3 | Row::Q3p | Row::Q4 | Row::Q5 => {
            let mut m = named();
            m.prepare(&[]).expect("Q1 で準備できる");
            feed(&mut m, "readyok");
            match row {
                Row::Q3 | Row::Q4 => {
                    search = Some(
                        m.search(startpos(), go(false, true, None))
                            .expect("Q2 で探索できる"),
                    );
                }
                Row::Q3p => {
                    search = Some(
                        m.search(startpos(), go(true, true, None))
                            .expect("Q2 で先読みできる"),
                    );
                }
                Row::Q5 => m.on_output_end(),
                _ => {}
            }
            if row == Row::Q4 {
                let id = search.expect("探索がある");
                assert!(matches!(m.stop(id), Ok(Asked::Waiting(_))));
            }
            m
        }
        Row::Q2c => {
            let mut m = named();
            m.check_value(set("BookFile", "x"))
                .expect("Q1 で値の確認ができる");
            m
        }
    };
    let mut at = At { m, search };
    assert_eq!(q(&at.m), row, "作った状態が違う");
    at.m.take_effects();
    at
}

/// 出た動作を、番号を除いた短い文にする。
fn shapes(m: &mut UsiMachine) -> Vec<String> {
    m.take_effects()
        .iter()
        .map(|effect| match effect {
            Effect::Write(command) => format!("write {command}"),
            Effect::Named(_, Ok(info)) => format!("named {}", info.name),
            Effect::Named(_, Err(e)) => format!("named {}", kind(e)),
            Effect::Prepared(_, Ok(texts)) => format!("prepared {texts:?}"),
            Effect::Prepared(_, Err(e)) => format!("prepared {}", kind(e)),
            Effect::Checked(_, Ok(texts)) => format!("checked {texts:?}"),
            Effect::Checked(_, Err(e)) => format!("checked {}", kind(e)),
            Effect::Stopped(_, Ok(_)) => "stopped".to_string(),
            Effect::Stopped(_, Err(e)) => format!("stopped {}", kind(e)),
            Effect::ToSearch(_, SearchLine::Info(_)) => "search info".to_string(),
            Effect::ToSearch(_, SearchLine::Checkmate(_)) => "search checkmate".to_string(),
            Effect::ToSearch(_, SearchLine::BestMove(_)) => "search bestmove".to_string(),
            Effect::SearchEnded(_) => "search ended".to_string(),
            Effect::Kill => "kill".to_string(),
            Effect::Note(_) => "note".to_string(),
        })
        .collect()
}

fn kind(e: &UsiMachineError) -> String {
    match e {
        UsiMachineError::Closed(EngineEnd::Requested) => "gone",
        UsiMachineError::Closed(EngineEnd::Exited) => "closed",
        UsiMachineError::Closed(EngineEnd::Stalled) => "stalled",
        UsiMachineError::EndedBeforeUsiOk
        | UsiMachineError::EndedBeforeReady
        | UsiMachineError::EndedWhileChecking(_) => "communication",
        UsiMachineError::NoIdName => "no-id-name",
        UsiMachineError::Refused { .. }
        | UsiMachineError::SearchNotEnded
        | UsiMachineError::NotPondering => "invalid",
        UsiMachineError::StoppedBeforeUsiOk
        | UsiMachineError::StoppedBeforeReady
        | UsiMachineError::StoppedWhileChecking(_)
        | UsiMachineError::CheckGivenUp(_) => "cancelled",
    }
    .to_string()
}

fn err_kind<T>(result: Result<T, UsiMachineError>) -> String {
    match result {
        Ok(_) => "ok".to_string(),
        Err(e) => kind(&e),
    }
}

fn after_line(row: Row, raw: &str) -> (Vec<String>, Row) {
    let mut at = at(row);
    feed(&mut at.m, raw);
    (shapes(&mut at.m), q(&at.m))
}

fn none() -> Vec<String> {
    Vec::new()
}

fn says(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn an_id_line_is_collected_only_before_usiok() {
    for row in ALL {
        assert_eq!(after_line(row, "id name Other"), (none(), row), "{row:?}");
    }
    let mut m = unnamed();
    feed(&mut m, "id name Named");
    feed(&mut m, "id author Someone");
    feed(&mut m, "usiok");
    let Some(Effect::Named(_, Ok(info))) = m.take_effects().into_iter().next() else {
        panic!("名前の問い合わせの答えが出ていない");
    };
    assert_eq!(
        (info.name.as_str(), info.author.as_str()),
        ("Named", "Someone")
    );
}

#[test]
fn an_option_line_is_declared_only_before_usiok() {
    let option = "option name Late type check default true";
    for row in ALL {
        assert_eq!(after_line(row, option), (none(), row), "{row:?}");
    }
    let mut before = unnamed();
    feed(&mut before, "option name Early type check default true");
    feed(
        &mut before,
        "option name Spaced Name type string default a b",
    );
    feed(&mut before, "id name E");
    feed(&mut before, "usiok");
    let Some(Effect::Named(_, Ok(info))) = before.take_effects().into_iter().next() else {
        panic!("名前の問い合わせの答えが出ていない");
    };
    let names: Vec<_> = info.options.iter().map(|o| o.name.as_str()).collect();
    assert_eq!(names, ["Early", "Spaced Name"]);

    let mut checking = at(Row::Q2c);
    feed(&mut checking.m, option);
    feed(&mut checking.m, "usiok");
    let Ok(Asked::Done(info)) = checking.m.identify() else {
        panic!("名前の問い合わせを終えたのに覚えた答えを返さない");
    };
    assert!(info.options.is_empty(), "確認の答えで宣言を作り直している");
}

#[test]
fn usiok_answers_the_one_who_asked() {
    for row in ALL {
        let expected = match row {
            // `at` で作った Q0 には、`id name` が届いていない。
            Row::Q0 => (says(&["named no-id-name"]), Row::Q0),
            Row::Q2c => (says(&["checked []"]), Row::Q1),
            _ => (none(), row),
        };
        assert_eq!(after_line(row, "usiok"), expected, "{row:?}");
    }
    let mut m = unnamed();
    feed(&mut m, "id name E");
    feed(&mut m, "usiok");
    assert_eq!((shapes(&mut m), q(&m)), (says(&["named E"]), Row::Q1));

    let mut idle = at(Row::Q2);
    idle.m
        .check_value(set("BookFile", "x"))
        .expect("Q2 で値の確認ができる");
    idle.m.take_effects();
    feed(&mut idle.m, "usiok");
    assert_eq!(
        (shapes(&mut idle.m), q(&idle.m)),
        (says(&["checked []"]), Row::Q2)
    );
}

#[test]
fn readyok_answers_only_a_prepare() {
    for row in ALL {
        let expected = match row {
            Row::Q1 => (says(&["prepared []"]), Row::Q2),
            _ => (none(), row),
        };
        assert_eq!(after_line(row, "readyok"), expected, "{row:?}");
    }
}

#[test]
fn an_info_line_goes_to_whoever_is_waiting_for_it() {
    let info = "info string hello";
    for row in ALL {
        let expected = match row {
            Row::Q3 | Row::Q3p => (says(&["search info"]), row),
            _ => (none(), row),
        };
        assert_eq!(after_line(row, info), expected, "{row:?}");
    }
    let mut preparing = at(Row::Q1);
    feed(&mut preparing.m, info);
    feed(&mut preparing.m, "readyok");
    assert_eq!(shapes(&mut preparing.m), says(&["prepared [\"hello\"]"]));

    let mut checking = at(Row::Q2c);
    feed(&mut checking.m, info);
    feed(&mut checking.m, "usiok");
    assert_eq!(shapes(&mut checking.m), says(&["checked [\"hello\"]"]));
}

#[test]
fn info_strings_while_waiting_stop_at_the_limit() {
    let text = "x".repeat(1000);
    let line = format!("info string {text}");
    let lines = MAX_INFO_STRING_BYTES / text.len() + 100;
    for (row, done) in [(Row::Q1, "readyok"), (Row::Q2c, "usiok")] {
        let mut waiting = at(row);
        for _ in 0..lines {
            feed(&mut waiting.m, &line);
        }
        feed(&mut waiting.m, done);
        let effects = waiting.m.take_effects();
        let (note, texts) = match effects.as_slice() {
            [Effect::Note(note), Effect::Prepared(_, Ok(texts)) | Effect::Checked(_, Ok(texts))] => {
                (note, texts)
            }
            other => panic!("{row:?}: {other:?}"),
        };
        let bytes: usize = texts.iter().map(String::len).sum();
        assert!(bytes <= MAX_INFO_STRING_BYTES, "{row:?}: {bytes}");
        assert!(texts.iter().all(|t| *t == text), "{row:?}");
        assert!(lines - texts.len() > 100, "{row:?}");
        assert_eq!(
            note,
            &format!(
                "usi: dropped {} info string lines beyond {MAX_INFO_STRING_BYTES} bytes",
                lines - texts.len()
            ),
            "{row:?}"
        );
    }
}

fn mate_search() -> At {
    let mut at = at(Row::Q2);
    let id =
        at.m.search(
            startpos(),
            go(false, false, Some(MateLimit::Time(Duration::from_secs(30)))),
        )
        .expect("Q2 で探索できる");
    at.search = Some(id);
    assert_eq!(
        shapes(&mut at.m),
        says(&["write position startpos", "write go mate 30000"])
    );
    at
}

#[test]
fn a_checkmate_line_ends_a_mate_search() {
    for line in [
        "checkmate nomate",
        "checkmate 7g7f",
        "checkmate none",
        "checkmate",
    ] {
        let mut at = mate_search();
        feed(&mut at.m, line);
        assert_eq!(
            shapes(&mut at.m),
            says(&["search checkmate", "search ended"]),
            "{line}"
        );
        assert_eq!(q(&at.m), Row::Q2, "{line}");
    }
}

#[test]
fn a_bestmove_also_ends_a_mate_search() {
    let mut at = mate_search();
    feed(&mut at.m, "bestmove 7g7f");
    assert_eq!(
        shapes(&mut at.m),
        says(&["search bestmove", "search ended"])
    );
    assert_eq!(q(&at.m), Row::Q2);
}

#[test]
fn a_checkmate_answers_the_stop_of_a_mate_search_only() {
    let mut mate = mate_search();
    let id = mate.search_id();
    assert!(matches!(mate.m.stop(id), Ok(Asked::Waiting(_))));
    mate.m.take_effects();
    feed(&mut mate.m, "checkmate timeout");
    assert_eq!(shapes(&mut mate.m), says(&["stopped"]));
    assert_eq!(q(&mate.m), Row::Q2);

    let mut normal = at(Row::Q4);
    feed(&mut normal.m, "checkmate timeout");
    assert_eq!(shapes(&mut normal.m), none());
    assert_eq!(q(&normal.m), Row::Q4);
}

#[test]
fn a_checkmate_ends_a_dropped_mate_search() {
    let mut mate = mate_search();
    let id = mate.search_id();
    mate.m.drop_search(id);
    assert_eq!(q(&mate.m), Row::Q4);
    feed(&mut mate.m, "checkmate timeout");
    assert_eq!(q(&mate.m), Row::Q2);
}

#[test]
fn a_checkmate_line_is_read_into_one_of_five_answers() {
    assert_eq!(
        MateAnswer::read("checkmate nomate"),
        MateAnswer::Answer(Checkmate::NoMate)
    );
    assert_eq!(
        MateAnswer::read("checkmate timeout"),
        MateAnswer::Answer(Checkmate::Timeout)
    );
    assert_eq!(
        MateAnswer::read("checkmate notimplemented"),
        MateAnswer::Answer(Checkmate::NotImplemented)
    );
    assert_eq!(
        MateAnswer::read("checkmate G*8f 9f9g 8f8g 9g9h 8g8h+"),
        MateAnswer::Answer(Checkmate::Mate(
            ["G*8f", "9f9g", "8f8g", "9g9h", "8g8h+"]
                .map(String::from)
                .to_vec()
        ))
    );
    for unreadable in [
        "checkmate none",
        "checkmate",
        "checkmate nomate extra",
        "checkmate 7g7f none",
        "checkmate K*5e",
        "checkmate 0a1b",
    ] {
        assert_eq!(
            MateAnswer::read(unreadable),
            MateAnswer::Unreadable(unreadable.to_string()),
            "{unreadable}"
        );
    }
}

#[test]
fn a_mate_search_is_told_by_the_mate_field() {
    for (mate, ends) in [
        (Some(MateLimit::Infinite), true),
        (Some(MateLimit::Time(Duration::from_millis(500))), true),
        (None, false),
    ] {
        for ponder in [false, true] {
            let mut at = at(Row::Q2);
            at.m.search(startpos(), go(ponder, mate.is_none(), mate))
                .expect("Q2 で探索できる");
            feed(&mut at.m, "checkmate nomate");
            assert_eq!(q(&at.m) == Row::Q2, ends, "{mate:?} {ponder}");
        }
    }
}

#[test]
fn a_checkmate_line_goes_only_to_a_running_search() {
    for row in ALL {
        let expected = match row {
            Row::Q3 | Row::Q3p => (says(&["search checkmate"]), row),
            _ => (none(), row),
        };
        assert_eq!(after_line(row, "checkmate nomate"), expected, "{row:?}");
    }
}

#[test]
fn a_bestmove_ends_only_the_search_it_belongs_to() {
    for row in ALL {
        let expected = match row {
            Row::Q2 => (says(&["note"]), Row::Q2),
            Row::Q3 | Row::Q3p => (says(&["search bestmove", "search ended"]), Row::Q2),
            Row::Q4 => (says(&["stopped"]), Row::Q2),
            _ => (none(), row),
        };
        assert_eq!(after_line(row, "bestmove 7g7f"), expected, "{row:?}");
    }
}

#[test]
fn the_end_of_the_output_answers_everyone_waiting() {
    for row in ALL {
        let mut at = at(row);
        at.m.on_output_end();
        let expected = match row {
            Row::Q0 => says(&["named communication"]),
            Row::Q1 => says(&["prepared communication"]),
            Row::Q2 | Row::Q5 => none(),
            Row::Q2c => says(&["checked communication"]),
            Row::Q3 | Row::Q3p => says(&["search ended"]),
            Row::Q4 => says(&["stopped closed"]),
        };
        assert_eq!(shapes(&mut at.m), expected, "{row:?}");
        assert_eq!(at.m.end(), Some(EngineEnd::Exited), "{row:?}");
    }
}

#[test]
fn an_unreadable_line_changes_nothing() {
    for row in ALL {
        let mut at = at(row);
        at.m.on_line("info score cp 99999999999999999999");
        assert_eq!((shapes(&mut at.m), q(&at.m)), (none(), row), "{row:?}");
    }
}

#[test]
fn a_stalled_write_closes_with_its_own_reason() {
    for row in ALL {
        let mut at = at(row);
        at.m.on_write_stalled();
        let expected = match row {
            Row::Q0 => says(&["named stalled"]),
            Row::Q1 => says(&["prepared stalled"]),
            Row::Q2 | Row::Q5 => none(),
            Row::Q2c => says(&["checked stalled"]),
            Row::Q3 | Row::Q3p => says(&["search ended"]),
            Row::Q4 => says(&["stopped stalled"]),
        };
        assert_eq!(shapes(&mut at.m), expected, "{row:?}");
        let end = if row == Row::Q5 {
            EngineEnd::Exited
        } else {
            EngineEnd::Stalled
        };
        assert_eq!(at.m.end(), Some(end), "{row:?}");
    }
}

#[test]
fn identify_writes_usi_once_and_then_remembers() {
    for row in ALL {
        let mut at = at(row);
        let asked = at.m.identify();
        let answer = match asked {
            Ok(Asked::Done(info)) => format!("done {}", info.name),
            Ok(Asked::Waiting(_)) => "waiting".to_string(),
            Err(e) => kind(&e),
        };
        let expected = match row {
            // `at` で作った Q0 は、すでに `usi` を書いている。
            Row::Q0 => ("waiting".to_string(), none()),
            Row::Q5 => ("closed".to_string(), none()),
            _ => ("done E".to_string(), none()),
        };
        assert_eq!((answer, shapes(&mut at.m)), expected, "{row:?}");
        assert_eq!(q(&at.m), row, "{row:?}");
    }

    let mut m = UsiMachine::new();
    let Ok(Asked::Waiting(first)) = m.identify() else {
        panic!("待たない");
    };
    assert_eq!(shapes(&mut m), says(&["write usi"]));
    let Ok(Asked::Waiting(second)) = m.identify() else {
        panic!("待たない");
    };
    assert_ne!(first, second);
    feed(&mut m, "id name E");
    feed(&mut m, "usiok");
    let answered: Vec<Ticket> = m
        .take_effects()
        .into_iter()
        .filter_map(|e| match e {
            Effect::Named(ticket, Ok(_)) => Some(ticket),
            _ => None,
        })
        .collect();
    assert_eq!(
        answered,
        [first, second],
        "待っていた2つに同じ答えが行かない"
    );
}

#[test]
fn identify_after_an_early_exit_says_it_ended_before_usiok() {
    let inputs: [fn(&mut UsiMachine); 3] = [
        UsiMachine::on_output_end,
        UsiMachine::on_write_stalled,
        UsiMachine::kill,
    ];
    for close in inputs {
        let mut m = UsiMachine::new();
        m.identify().expect("待てる");
        m.take_effects();
        close(&mut m);
        let waited = m
            .take_effects()
            .into_iter()
            .find_map(|effect| match effect {
                Effect::Named(_, answer) => Some(err_kind(answer)),
                _ => None,
            })
            .expect("待っていた名前の問い合わせに答えていない");
        let later = err_kind(m.identify());
        assert_eq!(later, waited, "{:?} の後", m.end());
    }

    let mut m = UsiMachine::new();
    m.on_output_end();
    let Err(refused) = m.identify() else {
        panic!("断らない");
    };
    assert_eq!(refused.to_string(), "engine output ended before `usiok`");
}

#[test]
fn prepare_always_writes_isready() {
    let options = [set("USI_Hash", "256")];
    let writes = ["write setoption name USI_Hash value 256", "write isready"];
    for row in ALL {
        let mut at = at(row);
        let asked = err_kind(at.m.prepare(&options));
        let expected = match row {
            Row::Q0 => ("ok".to_string(), says(&writes), Row::Q0),
            Row::Q1 | Row::Q2 => ("ok".to_string(), says(&writes), Row::Q1),
            Row::Q2c => (
                "ok".to_string(),
                says(&["checked cancelled", writes[0], writes[1]]),
                Row::Q1,
            ),
            Row::Q5 => ("closed".to_string(), none(), Row::Q5),
            _ => ("invalid".to_string(), none(), row),
        };
        assert_eq!((asked, shapes(&mut at.m), q(&at.m)), expected, "{row:?}");
    }
    let mut twice = at(Row::Q1);
    twice.m.prepare(&[]).expect("準備できる");
    feed(&mut twice.m, "readyok");
    assert_eq!(
        shapes(&mut twice.m),
        says(&["write isready", "prepared []", "prepared []"])
    );
}

#[test]
fn check_value_is_asked_only_before_a_search() {
    let writes = ["write setoption name BookFile value x", "write usi"];
    for row in ALL {
        let mut at = at(row);
        let asked = err_kind(at.m.check_value(set("BookFile", "x")));
        let expected = match row {
            Row::Q0 | Row::Q1 | Row::Q2 => ("ok".to_string(), says(&writes), Row::Q2c),
            Row::Q5 => ("closed".to_string(), none(), Row::Q5),
            _ => ("invalid".to_string(), none(), row),
        };
        assert_eq!((asked, shapes(&mut at.m), q(&at.m)), expected, "{row:?}");
    }
}

#[test]
fn new_game_is_written_only_when_idle() {
    for row in ALL {
        let mut at = at(row);
        let asked = err_kind(at.m.new_game());
        let expected = match row {
            Row::Q2 => ("ok".to_string(), says(&["write usinewgame"])),
            Row::Q5 => ("closed".to_string(), none()),
            _ => ("invalid".to_string(), none()),
        };
        assert_eq!((asked, shapes(&mut at.m)), expected, "{row:?}");
        assert_eq!(q(&at.m), row, "{row:?}");
    }
}

#[test]
fn a_search_starts_only_when_idle() {
    for row in ALL {
        let mut at = at(row);
        let asked = at.m.search(startpos(), go(false, true, None));
        let refused = match &asked {
            Err(UsiMachineError::SearchNotEnded) => "not-ended".to_string(),
            _ => err_kind(asked),
        };
        let expected = match row {
            Row::Q2 => (
                "ok".to_string(),
                says(&["write position startpos", "write go infinite"]),
                Row::Q3,
            ),
            Row::Q3 | Row::Q3p | Row::Q4 => ("not-ended".to_string(), none(), row),
            Row::Q5 => ("closed".to_string(), none(), Row::Q5),
            _ => ("invalid".to_string(), none(), row),
        };
        assert_eq!((refused, shapes(&mut at.m), q(&at.m)), expected, "{row:?}");
    }
    let mut idle = at(Row::Q2);
    idle.m
        .search(startpos(), go(true, true, None))
        .expect("探索できる");
    assert_eq!(q(&idle.m), Row::Q3p);
}

#[test]
fn ponderhit_is_only_for_the_ponder_search_that_is_running() {
    for row in ALL {
        let mut at = at(row);
        let id = at.search_id();
        let asked = err_kind(at.m.ponderhit(id));
        let expected = match row {
            Row::Q3p => ("ok".to_string(), says(&["write ponderhit"]), Row::Q3),
            Row::Q5 => ("closed".to_string(), none(), Row::Q5),
            _ => ("invalid".to_string(), none(), row),
        };
        assert_eq!((asked, shapes(&mut at.m), q(&at.m)), expected, "{row:?}");
    }
    let mut stale = at(Row::Q3p);
    assert!(
        stale.m.ponderhit(SearchId(u64::MAX)).is_err(),
        "別の探索の番号で書いている"
    );
}

#[test]
fn a_stop_waits_only_for_the_search_it_names() {
    for row in ALL {
        let mut at = at(row);
        let id = at.search_id();
        let asked = match at.m.stop(id) {
            Ok(Asked::Done(())) => "answered".to_string(),
            Ok(Asked::Waiting(_)) => "waiting".to_string(),
            Err(e) => kind(&e),
        };
        let expected = match row {
            Row::Q3 | Row::Q3p => (
                "waiting".to_string(),
                says(&["write stop", "search ended"]),
                Row::Q4,
            ),
            Row::Q4 => ("waiting".to_string(), none(), Row::Q4),
            Row::Q5 => ("closed".to_string(), none(), Row::Q5),
            _ => ("answered".to_string(), none(), row),
        };
        assert_eq!((asked, shapes(&mut at.m), q(&at.m)), expected, "{row:?}");
    }
    let mut stopping = at(Row::Q4);
    let id = stopping.search_id();
    assert!(matches!(stopping.m.stop(id), Ok(Asked::Waiting(_))));
    feed(&mut stopping.m, "bestmove 7g7f");
    assert_eq!(shapes(&mut stopping.m), says(&["stopped", "stopped"]));

    let mut next = at(Row::Q3);
    assert!(matches!(
        next.m.stop(SearchId(u64::MAX)),
        Ok(Asked::Done(()))
    ));
    assert_eq!((shapes(&mut next.m), q(&next.m)), (none(), Row::Q3));
}

#[test]
fn a_dropped_search_writes_stop_and_waits_for_nobody() {
    for row in ALL {
        let mut at = at(row);
        let id = at.search_id();
        at.m.drop_search(id);
        let expected = match row {
            Row::Q3 | Row::Q3p => (says(&["write stop", "search ended"]), Row::Q4),
            _ => (none(), row),
        };
        assert_eq!((shapes(&mut at.m), q(&at.m)), expected, "{row:?}");
    }
    let mut dropped = at(Row::Q3);
    let id = dropped.search_id();
    dropped.m.drop_search(id);
    dropped.m.take_effects();
    assert!(dropped.m.search(startpos(), GoParams::default()).is_err());
    feed(&mut dropped.m, "bestmove 7g7f");
    assert_eq!((shapes(&mut dropped.m), q(&dropped.m)), (none(), Row::Q2));
}

#[test]
fn game_over_is_written_only_when_idle() {
    for row in ALL {
        let mut at = at(row);
        let asked = err_kind(at.m.game_over(GameResult::Win));
        let expected = match row {
            Row::Q2 => ("ok".to_string(), says(&["write gameover win"])),
            Row::Q5 => ("closed".to_string(), none()),
            _ => ("invalid".to_string(), none()),
        };
        assert_eq!((asked, shapes(&mut at.m)), expected, "{row:?}");
        assert_eq!(q(&at.m), row, "{row:?}");
    }
}

#[test]
fn quit_marks_the_end_as_ours() {
    for row in ALL {
        let mut at = at(row);
        at.m.quit();
        let expected = match row {
            Row::Q5 => none(),
            _ => says(&["write quit"]),
        };
        assert_eq!((shapes(&mut at.m), q(&at.m)), (expected, row), "{row:?}");
        at.m.on_output_end();
        let end = if row == Row::Q5 {
            EngineEnd::Exited
        } else {
            EngineEnd::Requested
        };
        assert_eq!(at.m.end(), Some(end), "{row:?}");
    }
}

#[test]
fn a_kill_answers_everyone_and_then_kills() {
    for row in ALL {
        let mut at = at(row);
        at.m.kill();
        let expected = match row {
            Row::Q0 => says(&["named cancelled", "kill"]),
            Row::Q1 => says(&["prepared cancelled", "kill"]),
            Row::Q2 | Row::Q5 => says(&["kill"]),
            Row::Q2c => says(&["checked cancelled", "kill"]),
            Row::Q3 | Row::Q3p => says(&["search ended", "kill"]),
            Row::Q4 => says(&["stopped gone", "kill"]),
        };
        assert_eq!(shapes(&mut at.m), expected, "{row:?}");
        assert_eq!(at.m.end(), Some(EngineEnd::Requested), "{row:?}");
    }
}

#[test]
fn naming_runs_beside_the_preparation() {
    let mut m = UsiMachine::new();
    m.prepare(&[]).expect("名前を問い合わせずに準備できる");
    feed(&mut m, "readyok");
    assert_eq!(q(&m), Row::Q2);
    m.take_effects();

    let Ok(Asked::Waiting(_)) = m.identify() else {
        panic!("待機中の名前の問い合わせが `usi` を書かない");
    };
    assert_eq!(shapes(&mut m), says(&["write usi"]));
    feed(&mut m, "id name Late");
    feed(&mut m, "usiok");
    assert_eq!(shapes(&mut m), says(&["named Late"]));
    assert_eq!(q(&m), Row::Q2, "名前の問い合わせで準備の状態が動いた");

    let mut searching = UsiMachine::new();
    searching.prepare(&[]).expect("準備できる");
    feed(&mut searching, "readyok");
    searching
        .search(startpos(), go(false, true, None))
        .expect("探索できる");
    searching.take_effects();
    assert_eq!(err_kind(searching.identify()), "invalid");
    assert_eq!(shapes(&mut searching), none(), "探索中に `usi` を書いた");

    let mut checking = UsiMachine::new();
    checking
        .check_value(set("BookFile", "x"))
        .expect("値の確認ができる");
    checking.take_effects();
    let Ok(Asked::Waiting(_)) = checking.identify() else {
        panic!("確認中の名前の問い合わせが待たない");
    };
    assert_eq!(shapes(&mut checking), none(), "確認の `usi` に重ねて書いた");
    feed(&mut checking, "id name E");
    feed(&mut checking, "usiok");
    assert_eq!(shapes(&mut checking), says(&["named E", "checked []"]));
}

#[test]
fn a_readyok_nobody_asked_for_changes_nothing() {
    let mut m = named();
    m.take_effects();
    feed(&mut m, "readyok");
    assert_eq!((shapes(&mut m), q(&m)), (none(), Row::Q1));
}

type Input = (&'static str, fn(&mut UsiMachine));

#[test]
fn closed_absorbs_every_later_input() {
    for end in [EngineEnd::Exited, EngineEnd::Stalled, EngineEnd::Requested] {
        let inputs: [Input; 18] = [
            ("id", |m| feed(m, "id name X")),
            ("usiok", |m| feed(m, "usiok")),
            ("readyok", |m| feed(m, "readyok")),
            ("info", |m| feed(m, "info depth 1")),
            ("bestmove", |m| feed(m, "bestmove 7g7f")),
            ("end", UsiMachine::on_output_end),
            ("stalled", UsiMachine::on_write_stalled),
            ("identify", |m| drop(m.identify())),
            ("prepare", |m| drop(m.prepare(&[]))),
            ("check", |m| drop(m.check_value(set("a", "b")))),
            ("new game", |m| drop(m.new_game())),
            ("search", |m| {
                drop(m.search(startpos(), GoParams::default()))
            }),
            ("ponderhit", |m| drop(m.ponderhit(SearchId(1)))),
            ("stop", |m| drop(m.stop(SearchId(1)))),
            ("drop", |m| m.drop_search(SearchId(1))),
            ("game over", |m| drop(m.game_over(GameResult::Draw))),
            ("quit", UsiMachine::quit),
            ("kill", UsiMachine::kill),
        ];
        for (name, input) in inputs {
            let mut m = UsiMachine::new();
            m.close(end);
            m.take_effects();
            input(&mut m);
            let writes: Vec<String> = shapes(&mut m)
                .into_iter()
                .filter(|s| s.starts_with("write"))
                .collect();
            assert!(
                writes.is_empty(),
                "{end:?} の後に {name} で書いた: {writes:?}"
            );
            let expected = if name == "kill" {
                EngineEnd::Requested
            } else {
                end
            };
            assert_eq!(m.end(), Some(expected), "{end:?} の後の {name}");
        }
    }
}

#[test]
fn nothing_but_stop_ponderhit_and_quit_is_written_during_a_search() {
    let requests: [fn(&mut At); 9] = [
        |at| drop(at.m.identify()),
        |at| drop(at.m.prepare(&[])),
        |at| drop(at.m.check_value(set("a", "b"))),
        |at| drop(at.m.new_game()),
        |at| drop(at.m.search(startpos(), GoParams::default())),
        |at| drop(at.m.ponderhit(at.search_id())),
        |at| drop(at.m.stop(at.search_id())),
        |at| at.m.drop_search(at.search_id()),
        |at| drop(at.m.game_over(GameResult::Lose)),
    ];
    for row in [Row::Q3, Row::Q3p, Row::Q4] {
        for request in requests {
            let mut at = at(row);
            request(&mut at);
            for shape in shapes(&mut at.m) {
                assert!(
                    !shape.starts_with("write")
                        || ["write stop", "write ponderhit", "write quit"]
                            .contains(&shape.as_str()),
                    "{row:?} で {shape} を書いた"
                );
            }
        }
    }
}

#[test]
fn who_stopped_the_engine_is_not_flattened_into_one_message() {
    assert_eq!(kind(&UsiMachineError::Closed(EngineEnd::Requested)), "gone");
    assert_eq!(kind(&UsiMachineError::Closed(EngineEnd::Exited)), "closed");
    assert_eq!(
        kind(&UsiMachineError::Closed(EngineEnd::Stalled)),
        "stalled"
    );

    let mut m = UsiMachine::new();
    m.on_write_stalled();
    m.kill();
    assert_eq!(kind(&m.cannot_reach()), "gone");
    m.on_output_end();
    assert_eq!(m.end(), Some(EngineEnd::Requested));
}

#[test]
fn ponder_is_told_by_the_ponder_field() {
    let second = Some(Duration::from_secs(1));
    let ponder = [
        go(true, false, None),
        go(true, true, None),
        GoParams {
            ponder: true,
            btime: second,
            wtime: second,
            byoyomi: second,
            ..GoParams::default()
        },
    ];
    let plain = [
        GoParams::default(),
        go(false, true, None),
        GoParams {
            byoyomi: second,
            ..GoParams::default()
        },
        go(false, false, Some(MateLimit::Infinite)),
    ];
    for (params, row) in ponder
        .into_iter()
        .map(|p| (p, Row::Q3p))
        .chain(plain.into_iter().map(|p| (p, Row::Q3)))
    {
        let mut at = at(Row::Q2);
        at.m.search(startpos(), params).expect("Q2 で探索できる");
        assert_eq!(q(&at.m), row, "{params}");
        assert_eq!(
            GuiCommand::Go(params).to_string().starts_with("go ponder"),
            row == Row::Q3p,
            "{params}"
        );
    }
}
