//! 表（`docs/state-transitions/usi-machine.md`）から作った小さなモデルと状態機械を、入力の列で突き合わせる。
//!
//! モデルは表のセルだけから組み、状態機械のコードを見ない。入力1つごとに、出たこと（`Effect`）の並びと
//! リクエストの答えを、モデルが予想したものと比べる。列は固定の種で作る（`oxshogi` の `tests/support/config.rs` を読む）。
//! 見つかった反例は、名前を付けたテストとして下に残す。

use super::*;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest_state_machine::{prop_state_machine, ReferenceStateMachine, StateMachineTest};

#[path = "../../../oxshogi/tests/support/config.rs"]
mod config;
use config::config;

/// エンジンから受ける行の種類（L1〜L7、L9）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    IdName,
    IdAuthor,
    Option,
    UsiOk,
    ReadyOk,
    InfoString,
    InfoDepth,
    Checkmate,
    BestMove,
    Unreadable,
}

impl Line {
    fn text(self) -> &'static str {
        match self {
            Self::IdName => "id name Model",
            Self::IdAuthor => "id author Someone",
            Self::Option => "option name USI_Hash type spin default 16 min 1 max 1024",
            Self::UsiOk => "usiok",
            Self::ReadyOk => "readyok",
            Self::InfoString => "info string loading",
            Self::InfoDepth => "info depth 3 score cp 10 pv 7g7f",
            Self::Checkmate => "checkmate nomate",
            Self::BestMove => "bestmove 7g7f",
            Self::Unreadable => "info score cp 99999999999999999999",
        }
    }
}

/// 入力1つ。探索の番号を添えるリクエストは、走っている（最後に始めた）探索か、それとは違う番号かを選ぶ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    Line(Line),
    OutputEnd,
    WriteStalled,
    Identify,
    Prepare,
    CheckValue,
    NewGame,
    Search { ponder: bool, mate: bool },
    PonderHit { current: bool },
    Stop { current: bool },
    Drop { current: bool },
    GameOver,
    Quit,
    Kill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Unready,
    Idle,
    Checking {
        back_unready: bool,
        earlier_usiok: u32,
    },
    Searching {
        ponder: bool,
        mate: bool,
    },
    Stopping {
        mate: bool,
        waiters: usize,
    },
    Closed(EngineEnd),
}

/// 表の行と、表が読む印（名前の問い合わせが済んだか、待っている者の数、`quit` を書いたか）。
#[derive(Debug, Clone)]
struct Model {
    mode: Mode,
    named: bool,
    name_seen: bool,
    naming_waiters: usize,
    prepare_waiters: usize,
    quit_sent: bool,
    /// 書いて、まだ `usiok` が来ていない `usi` の数。
    usi_in_flight: u32,
    /// 直前の入力で出るはずのこと。
    expected: Vec<String>,
    /// 直前の入力がリクエストなら、その答え。
    answer: Option<String>,
}

fn refused(mode: Mode) -> String {
    match mode {
        Mode::Closed(end) => format!("err Closed({end:?})"),
        _ => "err Refused".to_string(),
    }
}

fn unnamed_closed(end: EngineEnd) -> &'static str {
    match end {
        EngineEnd::Exited => "EndedBeforeUsiOk",
        EngineEnd::Requested => "StoppedBeforeUsiOk",
        EngineEnd::Stalled => "Closed(Stalled)",
    }
}

fn unready_closed(end: EngineEnd) -> &'static str {
    match end {
        EngineEnd::Exited => "EndedBeforeReady",
        EngineEnd::Requested => "StoppedBeforeReady",
        EngineEnd::Stalled => "Closed(Stalled)",
    }
}

fn checking_closed(end: EngineEnd) -> &'static str {
    match end {
        EngineEnd::Exited => "EndedWhileChecking",
        EngineEnd::Requested => "StoppedWhileChecking",
        EngineEnd::Stalled => "Closed(Stalled)",
    }
}

impl Model {
    fn say(&mut self, what: &str, times: usize) {
        for _ in 0..times {
            self.expected.push(what.to_string());
        }
    }

    /// 列 L1〜L7、L9。Q5 はどの行でも何もしない。
    fn line(&mut self, line: Line) {
        if matches!(self.mode, Mode::Closed(_)) {
            return;
        }
        match line {
            Line::IdName => {
                if !self.named {
                    self.name_seen = true;
                }
            }
            Line::IdAuthor | Line::Option | Line::Unreadable => {}
            Line::UsiOk => {
                if !self.named {
                    let waiters = std::mem::take(&mut self.naming_waiters);
                    if self.name_seen {
                        self.say("named ok", waiters);
                        self.named = true;
                    } else {
                        self.say("named err NoIdName", waiters);
                    }
                }
                self.usi_in_flight = self.usi_in_flight.saturating_sub(1);
                // Q2c/L3: 確認より先に書いた `usi` への `usiok` は、確認の答えではない。
                if let Mode::Checking {
                    back_unready,
                    earlier_usiok,
                } = self.mode
                {
                    if earlier_usiok > 0 {
                        self.mode = Mode::Checking {
                            back_unready,
                            earlier_usiok: earlier_usiok - 1,
                        };
                    } else {
                        self.say("checked ok", 1);
                        self.mode = if back_unready {
                            Mode::Unready
                        } else {
                            Mode::Idle
                        };
                    }
                }
            }
            Line::ReadyOk => {
                // Q1/L4 と Q2c/L4: 準備の待ちに答え、待機へ（確認中なら、返る先を待機へ）。
                if self.prepare_waiters > 0 {
                    match self.mode {
                        Mode::Unready => {
                            self.say("prepared ok", self.prepare_waiters);
                            self.prepare_waiters = 0;
                            self.mode = Mode::Idle;
                        }
                        Mode::Checking {
                            back_unready: true,
                            earlier_usiok,
                        } => {
                            self.say("prepared ok", self.prepare_waiters);
                            self.prepare_waiters = 0;
                            self.mode = Mode::Checking {
                                back_unready: false,
                                earlier_usiok,
                            };
                        }
                        _ => {}
                    }
                }
            }
            Line::InfoString | Line::InfoDepth => {
                if let Mode::Searching { .. } = self.mode {
                    self.say("to-search info", 1);
                }
            }
            Line::Checkmate => match self.mode {
                Mode::Searching { mate, .. } => {
                    self.say("to-search checkmate", 1);
                    if mate {
                        self.say("ended", 1);
                        self.mode = Mode::Idle;
                    }
                }
                Mode::Stopping {
                    mate: true,
                    waiters,
                } => {
                    self.say("stopped ok", waiters);
                    self.mode = Mode::Idle;
                }
                _ => {}
            },
            Line::BestMove => match self.mode {
                Mode::Searching { .. } => {
                    self.say("to-search bestmove", 1);
                    self.say("ended", 1);
                    self.mode = Mode::Idle;
                }
                Mode::Stopping { waiters, .. } => {
                    self.say("stopped ok", waiters);
                    self.mode = Mode::Idle;
                }
                Mode::Idle => self.say("note", 1),
                _ => {}
            },
        }
    }

    /// Q5 へ入る（L8、W1、R11）。
    fn close(&mut self, end: EngineEnd) {
        if !self.named {
            let waiters = std::mem::take(&mut self.naming_waiters);
            self.say(&format!("named err {}", unnamed_closed(end)), waiters);
        }
        match self.mode {
            Mode::Closed(_) => {
                if end == EngineEnd::Requested {
                    self.mode = Mode::Closed(end);
                }
                return;
            }
            Mode::Unready => {
                let waiters = std::mem::take(&mut self.prepare_waiters);
                self.say(&format!("prepared err {}", unready_closed(end)), waiters);
            }
            Mode::Idle => {}
            Mode::Checking { back_unready, .. } => {
                self.say(&format!("checked err {}", checking_closed(end)), 1);
                if back_unready {
                    let waiters = std::mem::take(&mut self.prepare_waiters);
                    self.say(&format!("prepared err {}", unready_closed(end)), waiters);
                }
            }
            Mode::Searching { .. } => self.say("ended", 1),
            Mode::Stopping { waiters, .. } => {
                self.say(&format!("stopped err Closed({end:?})"), waiters);
            }
        }
        self.mode = Mode::Closed(end);
    }

    fn input(&mut self, input: Input) {
        self.expected.clear();
        self.answer = None;
        match input {
            Input::Line(line) => self.line(line),
            Input::OutputEnd => self.close(if self.quit_sent {
                EngineEnd::Requested
            } else {
                EngineEnd::Exited
            }),
            Input::WriteStalled => self.close(EngineEnd::Stalled),
            Input::Kill => {
                self.close(EngineEnd::Requested);
                self.say("kill", 1);
            }
            Input::Quit => {
                if !matches!(self.mode, Mode::Closed(_)) {
                    self.quit_sent = true;
                    self.say("write quit", 1);
                }
            }
            request => self.answer = Some(self.request(request)),
        }
    }

    /// 表「頼まれたこと」の R1〜R9。返すのはリクエストの答え。
    fn request(&mut self, request: Input) -> String {
        let mode = self.mode;
        match request {
            Input::Identify => {
                if let Mode::Closed(end) = mode {
                    return if self.named {
                        format!("err Closed({end:?})")
                    } else {
                        format!("err {}", unnamed_closed(end))
                    };
                }
                if self.named {
                    return "done".to_string();
                }
                let checking = matches!(mode, Mode::Checking { .. });
                if self.naming_waiters == 0 && !checking {
                    if !matches!(mode, Mode::Unready | Mode::Idle) {
                        return refused(mode);
                    }
                    self.say("write usi", 1);
                    self.usi_in_flight += 1;
                }
                self.naming_waiters += 1;
                "waiting".to_string()
            }
            Input::Prepare => match mode {
                Mode::Unready | Mode::Idle | Mode::Checking { .. } => {
                    if let Mode::Checking { back_unready, .. } = mode {
                        self.say("checked err CheckGivenUp", 1);
                        if !back_unready {
                            self.prepare_waiters = 0;
                        }
                    }
                    if mode == Mode::Idle {
                        self.prepare_waiters = 0;
                    }
                    self.say("write setoption", 1);
                    self.say("write isready", 1);
                    self.prepare_waiters += 1;
                    self.mode = Mode::Unready;
                    "ok".to_string()
                }
                _ => refused(mode),
            },
            Input::CheckValue => match mode {
                Mode::Unready | Mode::Idle => {
                    self.say("write setoption", 1);
                    self.say("write usi", 1);
                    self.mode = Mode::Checking {
                        back_unready: mode == Mode::Unready,
                        earlier_usiok: self.usi_in_flight,
                    };
                    self.usi_in_flight += 1;
                    "ok".to_string()
                }
                _ => refused(mode),
            },
            Input::NewGame | Input::GameOver => {
                if mode != Mode::Idle {
                    return refused(mode);
                }
                let word = if request == Input::NewGame {
                    "usinewgame"
                } else {
                    "gameover"
                };
                self.say(&format!("write {word}"), 1);
                "ok".to_string()
            }
            Input::Search { ponder, mate } => match mode {
                Mode::Idle => {
                    self.say("write position", 1);
                    self.say("write go", 1);
                    self.mode = Mode::Searching { ponder, mate };
                    "ok".to_string()
                }
                Mode::Searching { .. } | Mode::Stopping { .. } => "err SearchNotEnded".to_string(),
                _ => refused(mode),
            },
            Input::PonderHit { current } => match mode {
                Mode::Searching { ponder: true, mate } if current => {
                    self.say("write ponderhit", 1);
                    self.mode = Mode::Searching {
                        ponder: false,
                        mate,
                    };
                    "ok".to_string()
                }
                Mode::Closed(end) => format!("err Closed({end:?})"),
                _ => "err NotPondering".to_string(),
            },
            Input::Stop { current } => match mode {
                Mode::Searching { mate, .. } if current => {
                    self.say("write stop", 1);
                    self.say("ended", 1);
                    self.mode = Mode::Stopping { mate, waiters: 1 };
                    "waiting".to_string()
                }
                Mode::Stopping { mate, waiters } if current => {
                    self.mode = Mode::Stopping {
                        mate,
                        waiters: waiters + 1,
                    };
                    "waiting".to_string()
                }
                Mode::Closed(end) => format!("err Closed({end:?})"),
                _ => "done".to_string(),
            },
            Input::Drop { current } => {
                if let Mode::Searching { mate, .. } = mode {
                    if current {
                        self.say("write stop", 1);
                        self.say("ended", 1);
                        self.mode = Mode::Stopping { mate, waiters: 0 };
                    }
                }
                "none".to_string()
            }
            Input::Line(_) | Input::OutputEnd | Input::WriteStalled | Input::Quit | Input::Kill => {
                unreachable!("リクエストでない入力")
            }
        }
    }
}

struct Table;

impl ReferenceStateMachine for Table {
    type State = Model;
    type Transition = Input;

    fn init_state() -> BoxedStrategy<Model> {
        Just(Model {
            mode: Mode::Unready,
            named: false,
            name_seen: false,
            naming_waiters: 0,
            prepare_waiters: 0,
            quit_sent: false,
            usi_in_flight: 0,
            expected: Vec::new(),
            answer: None,
        })
        .boxed()
    }

    fn transitions(_: &Model) -> BoxedStrategy<Input> {
        let line = prop_oneof![
            Just(Line::IdName),
            Just(Line::IdAuthor),
            Just(Line::Option),
            Just(Line::UsiOk),
            Just(Line::ReadyOk),
            Just(Line::InfoString),
            Just(Line::InfoDepth),
            Just(Line::Checkmate),
            Just(Line::BestMove),
            Just(Line::Unreadable),
        ];
        // 終わり（L8、W1、R10、R11）は列を早く閉じるので、ほかより少なく選ぶ。
        prop_oneof![
            12 => line.prop_map(Input::Line),
            1 => Just(Input::OutputEnd),
            1 => Just(Input::WriteStalled),
            4 => Just(Input::Identify),
            4 => Just(Input::Prepare),
            2 => Just(Input::CheckValue),
            2 => Just(Input::NewGame),
            6 => (any::<bool>(), any::<bool>())
                .prop_map(|(ponder, mate)| Input::Search { ponder, mate }),
            2 => any::<bool>().prop_map(|current| Input::PonderHit { current }),
            3 => any::<bool>().prop_map(|current| Input::Stop { current }),
            2 => any::<bool>().prop_map(|current| Input::Drop { current }),
            2 => Just(Input::GameOver),
            1 => Just(Input::Quit),
            1 => Just(Input::Kill),
        ]
        .boxed()
    }

    fn apply(mut state: Model, input: &Input) -> Model {
        state.input(*input);
        state
    }
}

/// 状態機械と、最後に始めた探索の番号。
struct Driven {
    m: UsiMachine,
    search: Option<SearchId>,
    /// 出したが、まだ答えの出ていないチケット。
    waiting: std::collections::HashSet<Ticket>,
}

/// 答えを待つリクエストが返したチケット。
fn ticket_of<T>(result: &Result<Asked<T>, UsiMachineError>) -> Option<Ticket> {
    match result {
        Ok(Asked::Waiting(ticket)) => Some(*ticket),
        _ => None,
    }
}

/// 答えの宛先のチケット。
fn answered(effect: &Effect) -> Option<Ticket> {
    match effect {
        Effect::Named(ticket, _)
        | Effect::Prepared(ticket, _)
        | Effect::Checked(ticket, _)
        | Effect::Stopped(ticket, _) => Some(*ticket),
        _ => None,
    }
}

fn shown_error(e: &UsiMachineError) -> String {
    match e {
        UsiMachineError::Refused { .. } => "Refused".to_string(),
        UsiMachineError::EndedWhileChecking(_) => "EndedWhileChecking".to_string(),
        UsiMachineError::StoppedWhileChecking(_) => "StoppedWhileChecking".to_string(),
        UsiMachineError::CheckGivenUp(_) => "CheckGivenUp".to_string(),
        other => format!("{other:?}"),
    }
}

fn shown_answer<T, E: std::borrow::Borrow<UsiMachineError>>(
    what: &str,
    answer: &Result<T, E>,
) -> String {
    match answer {
        Ok(_) => format!("{what} ok"),
        Err(e) => format!("{what} err {}", shown_error(e.borrow())),
    }
}

/// 出たことを、モデルが予想する粒度の語にする。
fn shown_effect(effect: &Effect) -> String {
    match effect {
        Effect::Write(command) => {
            let line = command.to_string();
            let word = line.split(' ').next().unwrap_or_default();
            format!("write {word}")
        }
        Effect::Named(_, answer) => shown_answer("named", answer),
        Effect::Prepared(_, answer) => shown_answer("prepared", answer),
        Effect::Checked(_, answer) => shown_answer("checked", answer),
        Effect::Stopped(_, answer) => shown_answer("stopped", answer),
        Effect::ToSearch(_, SearchLine::Info(_)) => "to-search info".to_string(),
        Effect::ToSearch(_, SearchLine::Checkmate(_)) => "to-search checkmate".to_string(),
        Effect::ToSearch(_, SearchLine::BestMove(_)) => "to-search bestmove".to_string(),
        Effect::SearchEnded(_) => "ended".to_string(),
        Effect::Kill => "kill".to_string(),
        Effect::Note(_) => "note".to_string(),
    }
}

fn shown_result<T>(result: Result<T, UsiMachineError>, ok: impl FnOnce(T) -> String) -> String {
    match result {
        Ok(value) => ok(value),
        Err(e) => format!("err {}", shown_error(&e)),
    }
}

fn shown_asked<T>(asked: Asked<T>) -> String {
    match asked {
        Asked::Done(_) => "done".to_string(),
        Asked::Waiting(_) => "waiting".to_string(),
    }
}

impl Driven {
    fn id(&self, current: bool) -> SearchId {
        match self.search {
            Some(id) if current => id,
            _ => SearchId(u64::MAX),
        }
    }

    fn input(&mut self, input: Input) -> Option<String> {
        let m = &mut self.m;
        match input {
            Input::Line(line) => {
                m.on_line(line.text());
                None
            }
            Input::OutputEnd => {
                m.on_output_end();
                None
            }
            Input::WriteStalled => {
                m.on_write_stalled();
                None
            }
            Input::Quit => {
                m.quit();
                None
            }
            Input::Kill => {
                m.kill();
                None
            }
            Input::Identify => {
                let result = m.identify();
                self.waiting.extend(ticket_of(&result));
                Some(shown_result(result, shown_asked))
            }
            Input::Prepare => {
                let result = m
                    .prepare(&[SetOption::new("USI_Hash", Some("16".to_string()))
                        .expect("書ける setoption")]);
                self.waiting.extend(result.as_ref().ok().copied());
                Some(shown_result(result, |_| "ok".to_string()))
            }
            Input::CheckValue => {
                let result = m.check_value(
                    SetOption::new("BookFile", Some("book.db".to_string()))
                        .expect("書ける setoption"),
                );
                self.waiting.extend(result.as_ref().ok().copied());
                Some(shown_result(result, |_| "ok".to_string()))
            }
            Input::NewGame => Some(shown_result(m.new_game(), |()| "ok".to_string())),
            Input::GameOver => Some(shown_result(m.game_over(GameResult::Win), |()| {
                "ok".to_string()
            })),
            Input::Search { ponder, mate } => {
                let params = GoParams {
                    ponder,
                    infinite: !mate,
                    mate: mate.then_some(crate::gui::MateLimit::Infinite),
                    ..GoParams::default()
                };
                let result = m.search(UsiPosition::startpos(Vec::new()), params);
                if let Ok(id) = result {
                    self.search = Some(id);
                }
                Some(shown_result(result, |_| "ok".to_string()))
            }
            Input::PonderHit { current } => {
                let id = self.id(current);
                Some(shown_result(self.m.ponderhit(id), |()| "ok".to_string()))
            }
            Input::Stop { current } => {
                let id = self.id(current);
                let result = self.m.stop(id);
                self.waiting.extend(ticket_of(&result));
                Some(shown_result(result, shown_asked))
            }
            Input::Drop { current } => {
                let id = self.id(current);
                self.m.drop_search(id);
                Some("none".to_string())
            }
        }
    }
}

struct Machine;

impl StateMachineTest for Machine {
    type SystemUnderTest = Driven;
    type Reference = Table;

    fn init_test(_: &Model) -> Driven {
        Driven {
            m: UsiMachine::new(),
            search: None,
            waiting: std::collections::HashSet::new(),
        }
    }

    fn apply(mut driven: Driven, model: &Model, input: Input) -> Driven {
        let answer = driven.input(input);
        let effects = driven.m.take_effects();
        for ticket in effects.iter().filter_map(answered) {
            // 不変条件4: 答えは、出したチケットに1回だけ
            assert!(
                driven.waiting.remove(&ticket),
                "{input:?} で、待っていないチケット {ticket:?} に答えた"
            );
        }
        let effects: Vec<String> = effects.iter().map(shown_effect).collect();
        assert_eq!(
            effects, model.expected,
            "{input:?} の後に出たこと（表: {model:?}）"
        );
        assert_eq!(answer, model.answer, "{input:?} の答え（表: {model:?}）");
        driven
    }

    fn check_invariants(driven: &Driven, model: &Model) {
        // 不変条件4: 閉じたら、待っていた者は全部答えを受けている
        if let Mode::Closed(_) = model.mode {
            assert!(
                driven.waiting.is_empty(),
                "答えの無いチケット: {:?}",
                driven.waiting
            );
        }
        assert_eq!(
            driven.m.end(),
            match model.mode {
                Mode::Closed(end) => Some(end),
                _ => None,
            }
        );
        assert_eq!(
            driven.m.is_searching(),
            matches!(model.mode, Mode::Searching { .. } | Mode::Stopping { .. })
        );
    }
}

prop_state_machine! {
    #![proptest_config(config(2048))]

    #[test]
    fn the_machine_follows_the_table(sequential 1..48 => Machine);
}

/// 入力の列を、モデルと状態機械の両方に当てる。反例を名前付きのテストに残すときに使う。
fn replay(inputs: &[Input]) {
    let mut model = Table::init_state()
        .new_tree(&mut proptest::test_runner::TestRunner::deterministic())
        .expect("初めの状態")
        .current();
    let mut driven = Machine::init_test(&model);
    for &input in inputs {
        model = Table::apply(model, &input);
        driven = Machine::apply(driven, &model, input);
        Machine::check_invariants(&driven, &model);
    }
}

#[test]
fn replay_runs_a_short_game() {
    replay(&[
        Input::Identify,
        Input::Line(Line::IdName),
        Input::Line(Line::Option),
        Input::Line(Line::UsiOk),
        Input::Prepare,
        Input::Line(Line::InfoString),
        Input::Line(Line::ReadyOk),
        Input::NewGame,
        Input::Search {
            ponder: false,
            mate: false,
        },
        Input::Line(Line::InfoDepth),
        Input::Line(Line::BestMove),
        Input::GameOver,
        Input::Quit,
        Input::Line(Line::Unreadable),
        Input::OutputEnd,
    ]);
}

// ここから、性質のテストが見つけた反例。

/// 閉じた後に届いた `id name` と `usiok` で名前の問い合わせを済ませない。済ませると、問い合わせの前に閉じたときの
/// 断り（`EndedBeforeUsiOk`）が `Closed(Exited)` に変わる
#[test]
fn lines_after_the_end_do_not_finish_the_naming() {
    replay(&[
        Input::OutputEnd,
        Input::Line(Line::IdName),
        Input::Line(Line::UsiOk),
        Input::Identify,
    ]);
}

// ここから、最終レビューが見つけた経路。

/// 準備の `isready` の後に値の確認を頼むと、`readyok` は確認の `usiok` より先に届く。それで準備に答える
#[test]
fn a_readyok_during_a_check_answers_the_preparation() {
    replay(&[
        Input::Identify,
        Input::Line(Line::IdName),
        Input::Line(Line::UsiOk),
        Input::Prepare,
        Input::CheckValue,
        Input::Line(Line::ReadyOk),
        Input::Line(Line::UsiOk),
        Input::Search {
            ponder: false,
            mate: false,
        },
    ]);
}

/// 名前の問い合わせの `usi` に返る `usiok` は、後から頼んだ値の確認の答えにしない
#[test]
fn an_earlier_usiok_does_not_answer_a_check() {
    replay(&[
        Input::Identify,
        Input::CheckValue,
        Input::Line(Line::IdName),
        Input::Line(Line::UsiOk),
        Input::Line(Line::InfoString),
        Input::Line(Line::UsiOk),
    ]);
}

/// 出力が終わった後に落とすと、後から頼んだ名前の問い合わせの断りは、落としたほう（`StoppedBeforeUsiOk`）になる
#[test]
fn a_kill_after_the_end_turns_the_naming_refusal_into_ours() {
    replay(&[
        Input::Identify,
        Input::OutputEnd,
        Input::Kill,
        Input::Identify,
    ]);
    let mut m = UsiMachine::new();
    m.on_output_end();
    m.kill();
    assert_eq!(m.identify(), Err(UsiMachineError::StoppedBeforeUsiOk));
}
