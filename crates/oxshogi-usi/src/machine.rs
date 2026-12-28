//! エンジン1本との USI のやりとりの状態機械。
//!
//! 状態と入力の全部の組み合わせは、`docs/state-transitions/usi-machine.md` の表にある。
//! obs-shogi の `src-tauri/src/engine/usi_machine.rs`（版 `62c800cd`）から移した。

mod declared;
mod info_strings;

pub use declared::{MAX_COMBO_VARS, MAX_DECLARED_BYTES, MAX_OPTIONS, MAX_OPTION_VALUE};
pub use info_strings::MAX_INFO_STRING_BYTES;

use crate::engine::{BestMove, Checkmate, EngineCommand, Id, InfoField};
use crate::gui::{GameResult, GoParams, GuiCommand, SetOption, UsiPosition};
use crate::option::OptionDefinition;
use declared::DeclaredOptions;
use info_strings::InfoStrings;
use std::error::Error;
use std::fmt;

/// 名前の問い合わせで得た、エンジンの情報。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineInfo {
    /// 名前。空にはならない。
    pub name: String,
    /// 作者。`id author` がなければ空になる。
    pub author: String,
    /// 設定の定義。宣言された順に並ぶ。読めなかった行と、[`MAX_OPTIONS`] などの上限を超えた分は含まない。
    pub options: Vec<OptionDefinition>,
}

/// エンジンとのやりとりが終わった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineEnd {
    /// 呼び出し側が [`UsiMachine::quit`] か [`UsiMachine::kill`] で終了させた
    Requested,
    /// 終了を求めていないのに、エンジンの出力が終わった
    Exited,
    /// エンジンが標準入力を読まなくなった。プロセスは残っている
    Stalled,
}

/// リクエストを受け付けない理由、またはリクエストが失敗した理由。`Display` の文は英語で、obs-shogi の文と同じにする。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsiMachineError {
    /// やりとりが終わっている
    Closed(EngineEnd),
    /// 名前の問い合わせで、`usiok` の前にエンジンの出力が終わった
    EndedBeforeUsiOk,
    /// 名前の問い合わせで、`usiok` の前に呼び出し側がエンジンを終了させた
    StoppedBeforeUsiOk,
    /// `usiok` の前に `id name` がないか、名前が空である
    NoIdName,
    /// 準備で、`readyok` の前にエンジンの出力が終わった
    EndedBeforeReady,
    /// 準備で、`readyok` の前に呼び出し側がエンジンを終了させた
    StoppedBeforeReady,
    /// 値の確認が終わる前に、エンジンの出力が終わった。設定の名前を持つ
    EndedWhileChecking(String),
    /// 値の確認が終わる前に、呼び出し側がエンジンを終了させた。設定の名前を持つ
    StoppedWhileChecking(String),
    /// 準備を始めたため、値の確認をやめた。設定の名前を持つ
    CheckGivenUp(String),
    /// 今の状態では受け付けないリクエストである。
    Refused {
        /// リクエストの内容。エラーの文に使う。
        request: &'static str,
        /// 今の状態。エラーの文に使う。
        state: &'static str,
    },
    /// 前の探索が終わっていない
    SearchNotEnded,
    /// 指定した探索が、先読みの最中ではない
    NotPondering,
}

impl fmt::Display for UsiMachineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Closed(EngineEnd::Requested) => write!(f, "engine process has been shut down"),
            Self::Closed(EngineEnd::Exited) => {
                write!(f, "engine output has ended; the process cannot be reached")
            }
            Self::Closed(EngineEnd::Stalled) => write!(
                f,
                "the engine stopped reading stdin; the process cannot be reached"
            ),
            Self::EndedBeforeUsiOk => write!(f, "engine output ended before `usiok`"),
            Self::StoppedBeforeUsiOk => write!(f, "the engine was stopped before it said usiok"),
            Self::NoIdName => write!(f, "the engine did not send `id name` before `usiok`"),
            Self::EndedBeforeReady => write!(f, "engine exited before it became ready"),
            Self::StoppedBeforeReady => {
                write!(f, "the engine was stopped before it became ready")
            }
            Self::EndedWhileChecking(name) => {
                write!(
                    f,
                    "engine output ended while checking the value of `{name}`"
                )
            }
            Self::StoppedWhileChecking(name) => {
                write!(
                    f,
                    "the engine was stopped while checking the value of `{name}`"
                )
            }
            Self::CheckGivenUp(name) => write!(
                f,
                "the check of `{name}` was given up for preparing the engine"
            ),
            Self::Refused { request, state } => write!(f, "refusing {request}: {state}"),
            Self::SearchNotEnded => {
                write!(f, "the previous search on this engine has not ended")
            }
            Self::NotPondering => write!(
                f,
                "ponderhit is only for a ponder search that has not answered"
            ),
        }
    }
}

impl Error for UsiMachineError {}

/// 探索中にエンジンから届いた返事。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchLine {
    /// `info`
    Info(Vec<InfoField>),
    /// `checkmate`。詰み探索（`go mate`）では、これが最後の返事になる
    Checkmate(MateAnswer),
    /// `bestmove`。最後の返事になる
    BestMove(BestMove),
}

/// `checkmate` の行を読んだ結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MateAnswer {
    /// 読めた答え
    Answer(Checkmate),
    /// 読めない行（`checkmate none` など）。行末の改行を除いて持つ
    Unreadable(String),
}

impl MateAnswer {
    /// `checkmate` の行を読む。
    pub fn read(line: &str) -> Self {
        match line.parse::<EngineCommand>() {
            Ok(EngineCommand::Checkmate(answer)) => Self::Answer(answer),
            _ => Self::Unreadable(line.trim_end_matches(['\r', '\n']).to_string()),
        }
    }
}

/// 探索を止めた結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReply {
    /// `bestmove` が届いた
    BestMove,
    /// 詰み探索の `checkmate` が届いた
    Checkmate(MateAnswer),
    /// 止める前に探索が終わっていた。
    ///
    /// 状態機械は返さない。[`UsiMachine::stop`] が [`Asked::Done`] を返した場合に、呼び出し側が使う。
    AlreadyAnswered,
}

/// 答えを待つリクエストの番号。答えの [`Effect`] が、同じ番号を持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

/// 探索の番号。終わった探索の番号を渡しても、走っている別の探索には影響しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SearchId(u64);

/// リクエストの答え、または答えを待つための値。
///
/// 呼び出し側は、[`Ticket`] を、答えを受け取るための別の値 `W` に置き換えて使える。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked<T, W = Ticket> {
    /// 答えがすぐに決まった
    Done(T),
    /// 答えを待つ
    Waiting(W),
}

/// 状態機械が呼び出し側に求める動作。出た順に実行する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// 命令に改行を付けて、エンジンに書く
    Write(GuiCommand),
    /// [`UsiMachine::identify`] の答え
    Named(Ticket, Result<EngineInfo, UsiMachineError>),
    /// [`UsiMachine::prepare`] の答え。`readyok` までに届いた `info string` の文を、[`MAX_INFO_STRING_BYTES`] まで持つ
    Prepared(Ticket, Result<Vec<String>, UsiMachineError>),
    /// [`UsiMachine::check_value`] の答え。`usiok` までに届いた `info string` の文を、[`MAX_INFO_STRING_BYTES`] まで持つ
    Checked(Ticket, Result<Vec<String>, UsiMachineError>),
    /// [`UsiMachine::stop`] の答え
    Stopped(Ticket, Result<StopReply, UsiMachineError>),
    /// 探索に届いた返事
    ToSearch(SearchId, SearchLine),
    /// 探索が終わったか、止められた。この探索の [`Effect::ToSearch`] は、この後には出ない
    SearchEnded(SearchId),
    /// エンジンのプロセスを強制的に終了させる
    Kill,
    /// 捨てた行などを、ログに記録する
    Note(String),
}

/// `readyok` を待つリクエストと、待つ間に届いた文。
#[derive(Debug)]
struct Preparing {
    ticket: Ticket,
    texts: InfoStrings,
}

/// 値の確認が終わった後に戻る状態。
#[derive(Debug)]
enum Back {
    Unready(Vec<Preparing>),
    Idle,
}

/// 名前の問い合わせの進み具合。[`State`] とは独立に変わるため、問い合わせずに準備と探索ができる。
#[derive(Debug)]
enum Naming {
    /// `id` と `option` の行を集めている。
    Collecting {
        waiting: Vec<Ticket>,
        name: Option<String>,
        author: String,
        declared: DeclaredOptions,
    },
    /// 問い合わせが終わった。
    Named(EngineInfo),
}

/// エンジンの状態。
#[derive(Debug)]
enum State {
    /// `readyok` が届いていない。`waiting` が空なら、`isready` を書いていない。
    Unready { waiting: Vec<Preparing> },
    /// 準備が終わり、探索していない。
    Idle,
    /// 値の確認のために書いた `usi` の、`usiok` を待っている。
    Checking {
        ticket: Ticket,
        name: String,
        texts: InfoStrings,
        back: Back,
        /// 確認より先に書いた `usi` のうち、`usiok` が届いていないものの数。
        ///
        /// エンジンは書いた順に答えるため、この数の `usiok` は確認の答えではない。
        earlier_usiok: u32,
    },
    /// 探索している。`mate` が真なら詰み探索で、`checkmate` でも終わる。
    Searching {
        search: SearchId,
        ponder: bool,
        mate: bool,
    },
    /// `stop` を書き、探索の最後の返事を待っている。答えを待つリクエストがなくても、返事が届くまで変わらない。
    Stopping {
        search: SearchId,
        waiting: Vec<Ticket>,
        mate: bool,
    },
    /// やりとりが終わった。別の状態には戻らない。
    Closed(EngineEnd),
}

/// エンジン1本との USI のやりとりの状態機械。
///
/// エンジンの出力とリクエストを受け取り、呼び出し側が行う動作を [`Effect`] にして溜める。
/// 入力を渡すたびに、[`UsiMachine::take_effects`] で取り出して実行する。
///
/// 待つ時間の上限は持たない。呼び出し側が待つのをやめても状態は変わらず、後から届いた答えは捨ててよい。
/// 待っているリクエストには、やりとりが終わった場合も必ず答える。
#[derive(Debug)]
pub struct UsiMachine {
    state: State,
    naming: Naming,
    quit_sent: bool,
    /// 書いた `usi` のうち、`usiok` が届いていないものの数。
    usi_in_flight: u32,
    /// 最後に使った [`Ticket`] または [`SearchId`] の番号。
    issued: u64,
    effects: Vec<Effect>,
}

impl Default for UsiMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl UsiMachine {
    /// 起動した直後のエンジンの状態機械を作る。[`UsiMachine::identify`] より前に届いた `option` の行も集める。
    pub fn new() -> Self {
        let mut declared = DeclaredOptions::default();
        declared.begin();
        Self {
            state: State::Unready {
                waiting: Vec::new(),
            },
            naming: Naming::Collecting {
                waiting: Vec::new(),
                name: None,
                author: String::new(),
                declared,
            },
            quit_sent: false,
            usi_in_flight: 0,
            issued: 0,
            effects: Vec::new(),
        }
    }

    /// 溜まった動作を、出た順に取り出す。
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// やりとりが終わった理由を返す。終わっていなければ `None` を返す。
    pub fn end(&self) -> Option<EngineEnd> {
        match self.state {
            State::Closed(end) => Some(end),
            _ => None,
        }
    }

    /// 探索しているか、止めた探索の最後の返事を待っているなら真を返す。
    pub fn is_searching(&self) -> bool {
        matches!(self.state, State::Searching { .. } | State::Stopping { .. })
    }

    /// エンジンとやりとりできないことを表すエラーを返す。理由は [`UsiMachine::unreachable_end`] で決める。
    pub fn cannot_reach(&self) -> UsiMachineError {
        UsiMachineError::Closed(self.unreachable_end())
    }

    /// エンジンとやりとりできない理由を返す。
    ///
    /// 状態機械がまだ終わっていなければ、`quit` を書いた後は [`EngineEnd::Requested`]、書く前は [`EngineEnd::Exited`] を返す。
    pub fn unreachable_end(&self) -> EngineEnd {
        match self.end() {
            Some(end) => end,
            None if self.quit_sent => EngineEnd::Requested,
            None => EngineEnd::Exited,
        }
    }

    /// エンジンの出力した1行を渡す。
    ///
    /// 読めない行は無視する。ただし、読めない `option` の行は数えて [`Effect::Note`] で知らせ、
    /// 読めない `checkmate` の行は [`MateAnswer::Unreadable`] にする。
    /// 準備が終わり、探索していないときに届いた `bestmove` は、捨てて [`Effect::Note`] で知らせる。
    pub fn on_line(&mut self, line: &str) {
        // 終了させた後にも、読み残した行が届く。ここで問い合わせが終わると、`identify` のエラーが変わる。
        if matches!(self.state, State::Closed(_)) {
            return;
        }
        if let Naming::Collecting { declared, .. } = &mut self.naming {
            declared.note(line);
        }
        if line.split_whitespace().next() == Some("checkmate") {
            self.on_checkmate(MateAnswer::read(line));
            return;
        }
        let Ok(command) = line.parse::<EngineCommand>() else {
            return;
        };
        match command {
            EngineCommand::Id(id) => self.on_id(id),
            EngineCommand::UsiOk => self.on_usiok(),
            EngineCommand::ReadyOk => self.on_readyok(),
            EngineCommand::Info(fields) => self.on_info(fields),
            EngineCommand::BestMove(best) => self.on_bestmove(best),
            EngineCommand::Option(_) | EngineCommand::Checkmate(_) => {}
        }
    }

    /// エンジンの出力が終わったことを伝える。
    ///
    /// 理由は、`quit` を書いた後なら [`EngineEnd::Requested`]、書く前なら [`EngineEnd::Exited`] になる。
    pub fn on_output_end(&mut self) {
        let end = if self.quit_sent {
            EngineEnd::Requested
        } else {
            EngineEnd::Exited
        };
        self.close(end);
    }

    /// 呼び出し側が決めた時間内に、書き込みが終わらなかったことを伝える。この後は、エンジンに何も書かない。
    pub fn on_write_stalled(&mut self) {
        self.close(EngineEnd::Stalled);
    }

    fn on_id(&mut self, id: Id) {
        if let Naming::Collecting { name, author, .. } = &mut self.naming {
            match id {
                Id::Name(n) => *name = Some(n),
                Id::Author(a) => *author = a,
            }
        }
    }

    /// 名前の問い合わせと値の確認は、どちらも `usi` を書くので、1つの `usiok` で両方が終わることがある。
    fn on_usiok(&mut self) {
        self.finish_naming();
        self.usi_in_flight = self.usi_in_flight.saturating_sub(1);
        if let State::Checking { earlier_usiok, .. } = &mut self.state {
            if *earlier_usiok > 0 {
                *earlier_usiok -= 1;
                return;
            }
        }
        self.state = match std::mem::replace(&mut self.state, State::Idle) {
            State::Checking {
                ticket,
                texts,
                back,
                ..
            } => {
                self.answer_with_texts(texts, |texts| Effect::Checked(ticket, Ok(texts)));
                back.into_state()
            }
            other => other,
        };
    }

    /// 名前の問い合わせに答える。`id name` がなければエラーにして、最初から集め直す。
    fn finish_naming(&mut self) {
        let Naming::Collecting {
            waiting,
            name,
            author,
            declared,
        } = &mut self.naming
        else {
            return;
        };
        let waiting = std::mem::take(waiting);
        let Some(name) = name.take().filter(|n| !n.is_empty()) else {
            author.clear();
            declared.begin();
            for ticket in waiting {
                self.effects
                    .push(Effect::Named(ticket, Err(UsiMachineError::NoIdName)));
            }
            return;
        };
        let declared = declared.finish();
        if let Some(problems) = declared.problems() {
            self.effects.push(Effect::Note(problems));
        }
        let info = EngineInfo {
            name,
            author: std::mem::take(author),
            options: declared.options,
        };
        for ticket in waiting {
            self.effects.push(Effect::Named(ticket, Ok(info.clone())));
        }
        self.naming = Naming::Named(info);
    }

    /// 準備のリクエストに答える。`isready` を書いていなければ、状態を変えない。
    ///
    /// 準備の途中で値の確認を始めると、確認の `usiok` より先に `readyok` が届く。
    fn on_readyok(&mut self) {
        let waiting = match &mut self.state {
            State::Unready { waiting }
            | State::Checking {
                back: Back::Unready(waiting),
                ..
            } => waiting,
            _ => return,
        };
        if waiting.is_empty() {
            return;
        }
        for Preparing { ticket, texts } in std::mem::take(waiting) {
            self.answer_with_texts(texts, |texts| Effect::Prepared(ticket, Ok(texts)));
        }
        match &mut self.state {
            State::Checking { back, .. } => *back = Back::Idle,
            state => *state = State::Idle,
        }
    }

    fn on_info(&mut self, fields: Vec<InfoField>) {
        match &mut self.state {
            State::Unready { waiting } => {
                let texts: Vec<String> = info_strings(fields).collect();
                for preparing in waiting {
                    for text in &texts {
                        preparing.texts.push(text.clone());
                    }
                }
            }
            State::Checking { texts, .. } => {
                for text in info_strings(fields) {
                    texts.push(text);
                }
            }
            State::Searching { search, .. } => {
                let search = *search;
                self.effects
                    .push(Effect::ToSearch(search, SearchLine::Info(fields)));
            }
            _ => {}
        }
    }

    /// 通常の探索は `checkmate` では終わらない。
    ///
    /// 詰み探索に `bestmove` を返すエンジンもあるため、詰み探索は [`UsiMachine::on_bestmove`] でも終わる。
    fn on_checkmate(&mut self, answer: MateAnswer) {
        match &mut self.state {
            State::Searching { search, mate, .. } => {
                let (search, mate) = (*search, *mate);
                self.effects
                    .push(Effect::ToSearch(search, SearchLine::Checkmate(answer)));
                if mate {
                    self.effects.push(Effect::SearchEnded(search));
                    self.state = State::Idle;
                }
            }
            State::Stopping {
                waiting,
                mate: true,
                ..
            } => {
                for ticket in std::mem::take(waiting) {
                    self.effects.push(Effect::Stopped(
                        ticket,
                        Ok(StopReply::Checkmate(answer.clone())),
                    ));
                }
                self.state = State::Idle;
            }
            _ => {}
        }
    }

    fn on_bestmove(&mut self, best: BestMove) {
        match &mut self.state {
            State::Searching { search, .. } => {
                let search = *search;
                self.effects
                    .push(Effect::ToSearch(search, SearchLine::BestMove(best)));
                self.effects.push(Effect::SearchEnded(search));
                self.state = State::Idle;
            }
            State::Stopping { waiting, .. } => {
                for ticket in std::mem::take(waiting) {
                    self.effects
                        .push(Effect::Stopped(ticket, Ok(StopReply::BestMove)));
                }
                self.state = State::Idle;
            }
            State::Idle => self.effects.push(Effect::Note(
                "usi: dropped a bestmove that no search asked for".to_string(),
            )),
            _ => {}
        }
    }

    /// エンジンの名前と設定の定義を問い合わせる。
    ///
    /// 問い合わせが終わっていれば、覚えている答えをすぐに返す。答えを待っている `usi` があれば、新しく書かずにその答えを待つ。
    /// 準備の前でも後でもよく、問い合わせなくても準備と探索はできる。
    ///
    /// # Errors
    ///
    /// - `usi` を書く必要があるが、探索が終わっていない: [`UsiMachineError::Refused`]
    /// - 問い合わせが終わる前に、エンジンの出力が終わった: [`UsiMachineError::EndedBeforeUsiOk`]
    /// - 問い合わせが終わる前に、呼び出し側が終了させた: [`UsiMachineError::StoppedBeforeUsiOk`]。
    ///   出力が終わった後に [`UsiMachine::kill`] を呼んだ場合も含む
    /// - それ以外の理由で、やりとりが終わっている: [`UsiMachineError::Closed`]
    pub fn identify(&mut self) -> Result<Asked<EngineInfo>, UsiMachineError> {
        if let State::Closed(end) = self.state {
            return Err(match &self.naming {
                Naming::Collecting { .. } => unnamed_closed(end),
                Naming::Named(_) => UsiMachineError::Closed(end),
            });
        }
        let writable = matches!(self.state, State::Unready { .. } | State::Idle);
        let asked = matches!(self.state, State::Checking { .. });
        let ticket = Ticket(self.issued + 1);
        match &mut self.naming {
            Naming::Named(info) => return Ok(Asked::Done(info.clone())),
            Naming::Collecting { waiting, .. } => {
                if waiting.is_empty() && !asked {
                    if !writable {
                        return Err(refuse("asking the engine its name", &self.state));
                    }
                    self.effects.push(Effect::Write(GuiCommand::Usi));
                    self.usi_in_flight = self.usi_in_flight.saturating_add(1);
                }
                waiting.push(ticket);
            }
        }
        self.issued += 1;
        Ok(Asked::Waiting(ticket))
    }

    /// `setoption` を順に書き、必ず `isready` を書いて、`readyok` を待つ。
    ///
    /// 値の確認の途中なら、確認をやめて [`UsiMachineError::CheckGivenUp`] を答える。
    /// 前の準備が終わっていなければ、次に届いた `readyok` で両方に答える。
    ///
    /// # Errors
    ///
    /// - 探索が終わっていない: [`UsiMachineError::Refused`]。USI は探索中の `setoption` と `isready` を認めない
    /// - やりとりが終わっている: [`UsiMachineError::Closed`]
    pub fn prepare(&mut self, options: &[SetOption]) -> Result<Ticket, UsiMachineError> {
        let mut waiting = match std::mem::replace(&mut self.state, State::Idle) {
            State::Unready { waiting } => waiting,
            State::Idle => Vec::new(),
            State::Checking {
                ticket, name, back, ..
            } => {
                self.effects.push(Effect::Checked(
                    ticket,
                    Err(UsiMachineError::CheckGivenUp(name)),
                ));
                match back {
                    Back::Unready(waiting) => waiting,
                    Back::Idle => Vec::new(),
                }
            }
            other => {
                let refused = refuse("preparing the engine", &other);
                self.state = other;
                return Err(refused);
            }
        };
        for option in options {
            self.effects
                .push(Effect::Write(GuiCommand::SetOption(option.clone())));
        }
        self.effects.push(Effect::Write(GuiCommand::IsReady));
        let ticket = self.issue_ticket();
        waiting.push(Preparing {
            ticket,
            texts: InfoStrings::default(),
        });
        self.state = State::Unready { waiting };
        Ok(ticket)
    }

    /// エンジンが設定の値を受け付けるかどうかを調べる。`setoption` と `usi` を書き、`usiok` を待つ。
    ///
    /// 答えの `info string` を見て、呼び出し側が判断する。設定の定義は集め直さない。
    ///
    /// # Errors
    ///
    /// - 別の値の確認か探索が終わっていない: [`UsiMachineError::Refused`]
    /// - やりとりが終わっている: [`UsiMachineError::Closed`]
    pub fn check_value(&mut self, option: SetOption) -> Result<Ticket, UsiMachineError> {
        let back = match std::mem::replace(&mut self.state, State::Idle) {
            State::Unready { waiting } => Back::Unready(waiting),
            State::Idle => Back::Idle,
            other => {
                let refused = refuse("checking a value", &other);
                self.state = other;
                return Err(refused);
            }
        };
        let name = option.name().to_string();
        self.effects
            .push(Effect::Write(GuiCommand::SetOption(option)));
        self.effects.push(Effect::Write(GuiCommand::Usi));
        let earlier_usiok = self.usi_in_flight;
        self.usi_in_flight = self.usi_in_flight.saturating_add(1);
        let ticket = self.issue_ticket();
        self.state = State::Checking {
            ticket,
            name,
            texts: InfoStrings::default(),
            back,
            earlier_usiok,
        };
        Ok(ticket)
    }

    /// `usinewgame` を書く。
    ///
    /// # Errors
    ///
    /// - 準備が終わっていないか、値の確認か探索の途中である: [`UsiMachineError::Refused`]
    /// - やりとりが終わっている: [`UsiMachineError::Closed`]
    pub fn new_game(&mut self) -> Result<(), UsiMachineError> {
        self.write_when_idle(GuiCommand::UsiNewGame, "starting a new game")
    }

    /// `gameover` を書く。
    ///
    /// # Errors
    ///
    /// - 準備が終わっていないか、値の確認か探索の途中である: [`UsiMachineError::Refused`]。
    ///   USI は探索中の `gameover` を認めない
    /// - やりとりが終わっている: [`UsiMachineError::Closed`]
    pub fn game_over(&mut self, result: GameResult) -> Result<(), UsiMachineError> {
        self.write_when_idle(GuiCommand::GameOver(result), "ending the game")
    }

    /// `position` と `go` を書き、探索を始める。
    ///
    /// # Errors
    ///
    /// - 前の探索が終わっていない: [`UsiMachineError::SearchNotEnded`]。止めた探索も、最後の返事が届くまで終わらない
    /// - 準備が終わっていないか、値の確認の途中である: [`UsiMachineError::Refused`]
    /// - やりとりが終わっている: [`UsiMachineError::Closed`]
    pub fn search(
        &mut self,
        position: UsiPosition,
        params: GoParams,
    ) -> Result<SearchId, UsiMachineError> {
        if !matches!(self.state, State::Idle) {
            return Err(match &self.state {
                State::Searching { .. } | State::Stopping { .. } => UsiMachineError::SearchNotEnded,
                other => refuse("starting a search", other),
            });
        }
        self.effects
            .push(Effect::Write(GuiCommand::Position(position)));
        self.effects.push(Effect::Write(GuiCommand::Go(params)));
        let search = SearchId(self.issue());
        self.state = State::Searching {
            search,
            ponder: params.ponder,
            mate: params.mate.is_some(),
        };
        Ok(search)
    }

    /// `ponderhit` を書き、先読みを本番の探索にする。
    ///
    /// # Errors
    ///
    /// - `id` の探索が、先読みの最中ではない: [`UsiMachineError::NotPondering`]
    /// - やりとりが終わっている: [`UsiMachineError::Closed`]
    pub fn ponderhit(&mut self, id: SearchId) -> Result<(), UsiMachineError> {
        match &mut self.state {
            State::Searching { search, ponder, .. } if *search == id && *ponder => {
                *ponder = false;
                self.effects.push(Effect::Write(GuiCommand::PonderHit));
                Ok(())
            }
            State::Closed(end) => Err(UsiMachineError::Closed(*end)),
            _ => Err(UsiMachineError::NotPondering),
        }
    }

    /// `stop` を書き、探索の最後の返事を待つ。すでに止めていれば、書かずに同じ返事を待つ。
    ///
    /// `id` の探索が終わっていれば、[`Asked::Done`] を返す。
    ///
    /// # Errors
    ///
    /// やりとりが終わっていれば、[`UsiMachineError::Closed`] を返す。
    pub fn stop(&mut self, id: SearchId) -> Result<Asked<()>, UsiMachineError> {
        match self.state {
            State::Searching { search, mate, .. } if search == id => {
                let ticket = self.issue_ticket();
                self.effects.push(Effect::Write(GuiCommand::Stop));
                self.effects.push(Effect::SearchEnded(id));
                self.state = State::Stopping {
                    search: id,
                    waiting: vec![ticket],
                    mate,
                };
                Ok(Asked::Waiting(ticket))
            }
            State::Stopping { search, .. } if search == id => {
                let ticket = self.issue_ticket();
                if let State::Stopping { waiting, .. } = &mut self.state {
                    waiting.push(ticket);
                }
                Ok(Asked::Waiting(ticket))
            }
            State::Closed(end) => Err(UsiMachineError::Closed(end)),
            _ => Ok(Asked::Done(())),
        }
    }

    /// `stop` を書き、答えを待たずに探索をやめる。`id` の探索が走っていなければ、何もしない。
    ///
    /// 次の探索は、やめた探索の最後の返事が届くまで始められない。
    pub fn drop_search(&mut self, id: SearchId) {
        if let State::Searching { search, mate, .. } = self.state {
            if search == id {
                self.effects.push(Effect::Write(GuiCommand::Stop));
                self.effects.push(Effect::SearchEnded(id));
                self.state = State::Stopping {
                    search: id,
                    waiting: Vec::new(),
                    mate,
                };
            }
        }
    }

    /// `quit` を書く。やりとりは、エンジンの出力が終わるまで続く。
    pub fn quit(&mut self) {
        if matches!(self.state, State::Closed(_)) {
            return;
        }
        self.quit_sent = true;
        self.effects.push(Effect::Write(GuiCommand::Quit));
    }

    /// やりとりを終え、待っているリクエストに答えてから [`Effect::Kill`] を出す。
    ///
    /// すでに終わっていても [`Effect::Kill`] を出し、理由を [`EngineEnd::Requested`] に変える。
    pub fn kill(&mut self) {
        self.close(EngineEnd::Requested);
        self.effects.push(Effect::Kill);
    }

    /// 待っているリクエスト全部に答え、やりとりを終える。
    ///
    /// すでに終わっていれば、[`EngineEnd::Requested`] の場合だけ理由を変える。応答しないエンジンを
    /// 利用者が終了させた場合に、利用者の操作を理由として見せるため。
    fn close(&mut self, end: EngineEnd) {
        if let Naming::Collecting { waiting, .. } = &mut self.naming {
            for ticket in std::mem::take(waiting) {
                self.effects
                    .push(Effect::Named(ticket, Err(unnamed_closed(end))));
            }
        }
        let previous = std::mem::replace(&mut self.state, State::Closed(end));
        match previous {
            State::Closed(was) => {
                if end != EngineEnd::Requested {
                    self.state = State::Closed(was);
                }
            }
            State::Unready { waiting } => self.answer_unready(waiting, end),
            State::Idle => {}
            State::Checking {
                ticket, name, back, ..
            } => {
                let refused = match end {
                    EngineEnd::Exited => UsiMachineError::EndedWhileChecking(name),
                    EngineEnd::Requested => UsiMachineError::StoppedWhileChecking(name),
                    EngineEnd::Stalled => UsiMachineError::Closed(end),
                };
                self.effects.push(Effect::Checked(ticket, Err(refused)));
                if let Back::Unready(waiting) = back {
                    self.answer_unready(waiting, end);
                }
            }
            State::Searching { search, .. } => self.effects.push(Effect::SearchEnded(search)),
            State::Stopping { waiting, .. } => {
                for ticket in waiting {
                    self.effects
                        .push(Effect::Stopped(ticket, Err(UsiMachineError::Closed(end))));
                }
            }
        }
    }

    fn answer_with_texts(
        &mut self,
        texts: InfoStrings,
        answer: impl FnOnce(Vec<String>) -> Effect,
    ) {
        let (texts, problems) = texts.finish();
        if let Some(problems) = problems {
            self.effects.push(Effect::Note(problems));
        }
        self.effects.push(answer(texts));
    }

    fn answer_unready(&mut self, waiting: Vec<Preparing>, end: EngineEnd) {
        for Preparing { ticket, .. } in waiting {
            let refused = match end {
                EngineEnd::Exited => UsiMachineError::EndedBeforeReady,
                EngineEnd::Requested => UsiMachineError::StoppedBeforeReady,
                EngineEnd::Stalled => UsiMachineError::Closed(end),
            };
            self.effects.push(Effect::Prepared(ticket, Err(refused)));
        }
    }

    fn write_when_idle(
        &mut self,
        command: GuiCommand,
        request: &'static str,
    ) -> Result<(), UsiMachineError> {
        if !matches!(self.state, State::Idle) {
            return Err(refuse(request, &self.state));
        }
        self.effects.push(Effect::Write(command));
        Ok(())
    }

    fn issue(&mut self) -> u64 {
        self.issued += 1;
        self.issued
    }

    fn issue_ticket(&mut self) -> Ticket {
        Ticket(self.issue())
    }
}

impl Back {
    fn into_state(self) -> State {
        match self {
            Back::Unready(waiting) => State::Unready { waiting },
            Back::Idle => State::Idle,
        }
    }
}

/// 問い合わせが終わる前に、やりとりが終わった場合のエラー。起動の失敗と、呼び出し側による取り消しを区別する。
fn unnamed_closed(end: EngineEnd) -> UsiMachineError {
    match end {
        EngineEnd::Exited => UsiMachineError::EndedBeforeUsiOk,
        EngineEnd::Requested => UsiMachineError::StoppedBeforeUsiOk,
        EngineEnd::Stalled => UsiMachineError::Closed(end),
    }
}

fn refuse(request: &'static str, state: &State) -> UsiMachineError {
    let state = match state {
        State::Closed(end) => return UsiMachineError::Closed(*end),
        State::Unready { .. } => "the engine has not returned readyok",
        State::Idle => "the engine is idle",
        State::Checking { .. } => "the engine is checking a value",
        State::Searching { .. } => "the engine is searching",
        State::Stopping { .. } => "the engine has not answered stop",
    };
    UsiMachineError::Refused { request, state }
}

fn info_strings(fields: Vec<InfoField>) -> impl Iterator<Item = String> {
    fields.into_iter().filter_map(|field| match field {
        InfoField::String(text) => Some(text),
        _ => None,
    })
}

#[cfg(test)]
mod model;
#[cfg(test)]
mod tests;
