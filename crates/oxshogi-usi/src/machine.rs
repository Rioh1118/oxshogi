//! エンジン1本との USI のやりとりの状態と判定。**プロセス・標準入出力・時計・非同期の実行環境を持たない。**
//!
//! 入力は、受けた行（[`UsiMachine::on_line`]）、出力の終わり（[`UsiMachine::on_output_end`]）、書き込みの詰まり
//! （[`UsiMachine::on_write_stalled`]）と、手順のリクエスト（[`UsiMachine::identify`] から [`UsiMachine::kill`] まで）。
//! してほしいことは [`Effect`] として出た順に溜め、持ち主が [`UsiMachine::take_effects`] で取り出して順に行う。
//! 状態と入力の全部の組は `docs/state-transitions/usi-machine.md` の表で、記号（Q0〜Q5、L1〜L9、W1、R1〜R11）はそこに揃える。
//!
//! 待つ上限は持たない。待つ者が諦めても状態は変わらず、答えはチケット（[`Ticket`]）に宛てて出す。
//! 諦めた者のチケットに宛てた答えは、持ち主が黙って捨てる。
//!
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

/// エンジンが `usi` に返した名前と作者、宣言した設定の定義。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineInfo {
    /// `id name` の名前。空ではない。
    pub name: String,
    /// `id author` の作者。無ければ空。
    pub author: String,
    /// `option` の行の定義。行に並んだ順。上限（[`MAX_OPTIONS`] など）を超えた分と読めなかった行は含まない。
    pub options: Vec<OptionDefinition>,
}

/// プロセスとの繋がりがどう終わったか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineEnd {
    /// こちらが落とした（`quit` か kill）。
    Requested,
    /// こちらが落としていないのに出力が終わった。
    Exited,
    /// エンジンが標準入力を読まなくなった。**プロセスは残っている。**
    Stalled,
}

/// リクエストを断った理由と、待っている者への失敗の答え。`Display` の文は英語で、obs-shogi の文と同じ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsiMachineError {
    /// 閉じたエンジンには届かない。理由ごとに分ける（利用者に見せる説明も次の手も違う）。
    Closed(EngineEnd),
    /// 名前を問い合わせている間に、`usiok` の前に出力が終わった。
    EndedBeforeUsiOk,
    /// 名前を問い合わせている間に、こちらが落とした。
    StoppedBeforeUsiOk,
    /// `usiok` を返したが、その前に `id name` を返さなかった。
    NoIdName,
    /// 準備（`isready`）の答えの前に出力が終わった。
    EndedBeforeReady,
    /// 準備の答えの前に、こちらが落とした。
    StoppedBeforeReady,
    /// 値の確認の答えの前に出力が終わった。持つのは値を見ていた設定の名前。
    EndedWhileChecking(String),
    /// 値の確認の答えの前に、こちらが落とした。
    StoppedWhileChecking(String),
    /// 値の確認を、準備のために諦めた。
    CheckGivenUp(String),
    /// いまの状態では受けないリクエスト。持つのは、頼まれたことと、エンジンが何を待っているか。
    Refused {
        /// 頼まれたこと（`starting a search` など）。
        request: &'static str,
        /// いまの状態（`the engine is searching` など）。
        state: &'static str,
    },
    /// 前の探索が終わっていない（`bestmove` が来ていない）ので、次の探索を断った。
    SearchNotEnded,
    /// `ponderhit` を、走っている先読みでない探索に頼んだ。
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

/// 探索1本が受ける行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchLine {
    /// `info` の行の欄。
    Info(Vec<InfoField>),
    /// `checkmate` の行。詰み探索（`go mate`）では最後の行で、この後その探索には何も流さない。
    Checkmate(MateAnswer),
    /// 最後の行。この後その探索には何も流さない。
    BestMove(BestMove),
}

/// `checkmate` の行が言う結論。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MateAnswer {
    /// 読めた答え。
    Answer(Checkmate),
    /// どの答えとも読めない行（`checkmate none` など）。行を持つ（記録に残す）。
    Unreadable(String),
}

impl MateAnswer {
    /// `checkmate` で始まる行を読む。読めなければ [`MateAnswer::Unreadable`]。
    pub fn read(line: &str) -> Self {
        match line.parse::<EngineCommand>() {
            Ok(EngineCommand::Checkmate(answer)) => Self::Answer(answer),
            _ => Self::Unreadable(line.trim_end_matches(['\r', '\n']).to_string()),
        }
    }
}

/// 止めた探索に、エンジンが何を返したか。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReply {
    /// `bestmove` を返した。
    BestMove,
    /// 詰み探索の結論（`go mate` の探索だけ）。
    Checkmate(MateAnswer),
    /// 止める前に探索が終わっていた。状態機械は出さず、持ち主が [`Asked::Done`] を受けたときに使う。
    AlreadyAnswered,
}

/// 答えを待つ者のチケット。待つリクエスト1つごとに1枚出す。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

/// 探索1本の番号。止める・先読みを本番にする・捨てるのリクエストに添える。走っている探索と番号が違えば、その探索は
/// 既に終わっている。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SearchId(u64);

/// リクエストへの答えが、その場で決まったか、チケットで待つか。持ち主はチケットを、答えを受け取る手段（`W`）に
/// 替えて持ってよい。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked<T, W = Ticket> {
    /// その場で決まった答え。
    Done(T),
    /// 答えを待つ。
    Waiting(W),
}

/// 状態機械がしてほしいこと。**出た順に行う**（不変条件1）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// エンジンへ書く。行末の改行は持ち主が足す。
    Write(GuiCommand),
    /// 名前の問い合わせのチケットへの答え。
    Named(Ticket, Result<EngineInfo, UsiMachineError>),
    /// 準備のチケットへの答え。`readyok` までの `info string` の文（合計 [`MAX_INFO_STRING_BYTES`] まで）。
    Prepared(Ticket, Result<Vec<String>, UsiMachineError>),
    /// 値の確認のチケットへの答え。`usiok` までの `info string` の文（合計 [`MAX_INFO_STRING_BYTES`] まで）。
    Checked(Ticket, Result<Vec<String>, UsiMachineError>),
    /// 止めのチケットへの答え。
    Stopped(Ticket, Result<StopReply, UsiMachineError>),
    /// 探索へ流す行。
    ToSearch(SearchId, SearchLine),
    /// その探索にはもう何も流さない。
    SearchEnded(SearchId),
    /// プロセスを落とす。
    Kill,
    /// 記録に残す1行（捨てた行など）。
    Note(String),
}

/// `readyok` を待つ準備1つと、その間に受けた `info string` の文。
#[derive(Debug)]
struct Preparing {
    ticket: Ticket,
    texts: InfoStrings,
}

/// 値の確認が済んだら戻る先。
#[derive(Debug)]
enum Back {
    Unready(Vec<Preparing>),
    Idle,
}

/// 名前の問い合わせ。**準備や探索の状態とは別に進む。** 名前を返さずに準備するエンジンも準備でき、名前を頼まれた
/// ときに `usi` を書く。
#[derive(Debug)]
enum Naming {
    /// `usiok` の前。`id` と `option` の行を集める。
    Collecting {
        waiting: Vec<Ticket>,
        name: Option<String>,
        author: String,
        declared: DeclaredOptions,
    },
    /// 答え。2回目からの問い合わせはこれを返す。
    Named(EngineInfo),
}

/// 状態。記号は `docs/state-transitions/usi-machine.md` の表。Q0 と Q1 は、準備前（`Unready`）のうち名前の
/// 問い合わせが済んでいないか（`Naming::Collecting`）で分ける。
#[derive(Debug)]
enum State {
    /// Q0 と Q1。`readyok` がまだ。
    Unready { waiting: Vec<Preparing> },
    /// Q2 待機。
    Idle,
    /// Q2c 値の確認中（`usiok` を待つ）。
    Checking {
        ticket: Ticket,
        name: String,
        texts: InfoStrings,
        back: Back,
        /// 確認の `usi` より先に書いて、まだ `usiok` が来ていない `usi` の数。その数だけの `usiok` は確認の答えではない。
        earlier_usiok: u32,
    },
    /// Q3（`ponder` が偽）と Q3p（真）。探索1本が走っている。`mate` は詰み探索で、`checkmate` でも終わる。
    Searching {
        search: SearchId,
        ponder: bool,
        mate: bool,
    },
    /// Q4 止め待ち。`stop` を書いたが最後の行がまだ。止めを待つ者が居なくてもこの状態のまま。
    Stopping {
        search: SearchId,
        waiting: Vec<Ticket>,
        mate: bool,
    },
    /// Q5 閉じた。吸収状態。
    Closed(EngineEnd),
}

/// エンジン1本との USI の状態機械。
#[derive(Debug)]
pub struct UsiMachine {
    state: State,
    naming: Naming,
    /// こちらが `quit` を書いた。以後の出力の終わりは `EngineEnd::Requested`。
    quit_sent: bool,
    /// 書いて、まだ `usiok` が来ていない `usi` の数。
    usi_in_flight: u32,
    /// チケットと探索の番号の元。
    issued: u64,
    effects: Vec<Effect>,
}

impl Default for UsiMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl UsiMachine {
    /// 起こした直後（Q0: 準備前で、名前の問い合わせの前）。`usi` を書く前の出力の `option` の行も拾う。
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

    /// 溜まったしてほしいことを、出た順に取り出す。
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// 閉じていれば、その理由。開いていれば `None`。
    pub fn end(&self) -> Option<EngineEnd> {
        match self.state {
            State::Closed(end) => Some(end),
            _ => None,
        }
    }

    /// 探索が走っているか、止めた探索の最後の行を待っているか（Q3、Q3p、Q4）。
    pub fn is_searching(&self) -> bool {
        matches!(self.state, State::Searching { .. } | State::Stopping { .. })
    }

    /// 届かない理由。閉じる前に呼ばれたら、`quit` を書いたかで選ぶ。
    pub fn cannot_reach(&self) -> UsiMachineError {
        UsiMachineError::Closed(self.unreachable_end())
    }

    /// 届かない理由を選ぶ終わり方。閉じていればその理由で、閉じる前なら `quit` を書いたかで選ぶ。
    pub fn unreachable_end(&self) -> EngineEnd {
        match self.end() {
            Some(end) => end,
            None if self.quit_sent => EngineEnd::Requested,
            None => EngineEnd::Exited,
        }
    }

    // --- 読み取り（L1〜L9）と書き込み（W1） ---

    /// エンジンから受けた1行。行末の `\r` と `\n` は落として読む。読めない行（L9）では何もしない（数えて間引いて
    /// 記録するのは持ち主。時計が要る）。`option` の行（L2）と `checkmate` の行（L6）は、読めたかに関わらず受ける。
    ///
    /// 閉じた後（Q5）の行は全部捨てる。kill の後にも読み残しの行は届くが、それで名前の問い合わせが済むと、
    /// 問い合わせの断りが閉じた理由から変わる（不変条件5）。
    pub fn on_line(&mut self, line: &str) {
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

    /// L8 出力の終わり。こちらが `quit` を書いた後なら `Requested`、そうでなければ `Exited`。
    pub fn on_output_end(&mut self) {
        let end = if self.quit_sent {
            EngineEnd::Requested
        } else {
            EngineEnd::Exited
        };
        self.close(end);
    }

    /// W1 書き込みが上限まで終わらなかった。以後このプロセスへは書かない。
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

    /// `usiok` は、名前の問い合わせと値の確認の両方を終える（どちらも `usi` に返る行）。ただし値の確認は、確認より
    /// 先に書いた `usi` への `usiok` では終えない（エンジンは書いた順に返すので、先の `usiok` が先に届く）。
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

    /// 集めた名前と宣言で問い合わせを済ませ、待つ者に答える。名前が無ければ `NoIdName` で断り、集め直す。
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

    /// `isready` を書いていなければ（準備のチケットが無ければ）、待機へは移らない。
    /// 値の確認中（Q2c）でも、返る先が準備前なら準備の待ちに答え、返る先を待機にする。準備の `isready` を書いた後に
    /// 値の確認を頼むと、`readyok` は確認の `usiok` より先に届く。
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

    /// 探索中ならその探索へ流す。**詰み探索なら最後の行として閉じる**（詰み探索に `bestmove` を返すエンジンもある
    /// ので、そちらでも閉じる）。詰み探索の止め待ちなら、`stop` に返る行は `checkmate`（結論を返して待機へ戻る）。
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
            // 頼んでいない `bestmove`。捨てて記録する（前の探索のものを次の探索へ流さない。不変条件2）。
            State::Idle => self.effects.push(Effect::Note(
                "usi: dropped a bestmove that no search asked for".to_string(),
            )),
            _ => {}
        }
    }

    // --- 頼まれたこと（R1〜R11） ---

    /// R1 名前の問い合わせ。済んでいれば覚えた答えを返す。待ちが既にあれば `usi` を書き直さず、同じ答えを待つ。
    ///
    /// # Errors
    ///
    /// 探索中・止め待ちで、まだ `usi` を書いていなければ、`usi` を書けない（不変条件3）ので
    /// [`UsiMachineError::Refused`]（書いた `usi` の答えを待っているなら、同じ答えを待つ）。閉じていれば、問い合わせの
    /// 前に閉じたなら閉じた理由ごとの断り（出力が終わったなら [`UsiMachineError::EndedBeforeUsiOk`]、こちらが落としたなら
    /// [`UsiMachineError::StoppedBeforeUsiOk`]。出力が終わった後に落とすと、理由は落としたほうに上がる）、済んだ後なら
    /// [`UsiMachineError::Closed`]。値の確認中は、確認の `usi` に返る `usiok` を待つ。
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

    /// R2 準備。`setoption` を並べた順に書き、`isready` を**必ず**書いて `readyok` を待つ（→ Q1）。
    ///
    /// 値の確認の答えを待っている（Q2c）ときは、その確認を諦めたものとして断りを返してから進む。
    ///
    /// # Errors
    ///
    /// 探索中・止め待ちは [`UsiMachineError::Refused`]、閉じていれば [`UsiMachineError::Closed`]。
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

    /// R3 値の確認。`setoption` と `usi` を書いて `usiok` を待つ（→ Q2c）。設定の宣言は作り直さない。
    ///
    /// # Errors
    ///
    /// 準備前と待機のほかは [`UsiMachineError::Refused`]、閉じていれば [`UsiMachineError::Closed`]。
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

    /// R4 新しい対局。待機（Q2）でだけ `usinewgame` を書く。
    ///
    /// # Errors
    ///
    /// 待機のほかは [`UsiMachineError::Refused`]（`readyok` の前は積まない）、閉じていれば [`UsiMachineError::Closed`]。
    pub fn new_game(&mut self) -> Result<(), UsiMachineError> {
        self.write_when_idle(GuiCommand::UsiNewGame, "starting a new game")
    }

    /// R9 終局。待機（Q2）でだけ `gameover` を書く。
    ///
    /// # Errors
    ///
    /// 待機のほかは [`UsiMachineError::Refused`]（探索中の `gameover` は USI が認めない。不変条件3）、閉じていれば
    /// [`UsiMachineError::Closed`]。
    pub fn game_over(&mut self, result: GameResult) -> Result<(), UsiMachineError> {
        self.write_when_idle(GuiCommand::GameOver(result), "ending the game")
    }

    /// R5 探索。待機（Q2）でだけ `position` と `go` を書く（→ `ponder` なら Q3p、そうでなければ Q3）。
    ///
    /// # Errors
    ///
    /// 探索中と止め待ちは [`UsiMachineError::SearchNotEnded`]（持ち主は前の探索の終わりを待ってから頼む）、ほかの
    /// 待機でない状態は [`UsiMachineError::Refused`]、閉じていれば [`UsiMachineError::Closed`]。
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

    /// R6 先読みを本番にする。その探索が先読み中（Q3p）のときだけ `ponderhit` を書く（→ Q3）。
    ///
    /// # Errors
    ///
    /// 閉じていれば [`UsiMachineError::Closed`]、ほかは [`UsiMachineError::NotPondering`]。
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

    /// R7 止める。走っている探索なら `stop` を書いて答えを待つ（→ Q4）。止め待ちなら同じ答えを待つ。
    ///
    /// **走っていない探索を止めると、その場で「答えた」（[`Asked::Done`]）を返す。** 探索は最後の行（`bestmove`、
    /// 詰み探索なら `checkmate` も）か閉じることでしか終わらないので、閉じていなければ、その探索は最後の行を受けて
    /// 終わっている。
    ///
    /// # Errors
    ///
    /// 閉じていれば [`UsiMachineError::Closed`]。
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

    /// R8 探索を止めずに捨てた。走っていれば `stop` だけを書く（→ Q4）。待つ者は居ない。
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

    /// R10 `quit`。印を立ててから書く。以後の出力の終わりは `Requested`。状態は変えない。
    pub fn quit(&mut self) {
        if matches!(self.state, State::Closed(_)) {
            return;
        }
        self.quit_sent = true;
        self.effects.push(Effect::Write(GuiCommand::Quit));
    }

    /// R11 kill。閉じて（理由は `Requested`）、待っているチケットに全部答えてから、落とす指示を出す。
    /// 閉じた後も落とす指示は出す（2回目は空振りする）。
    pub fn kill(&mut self) {
        self.close(EngineEnd::Requested);
        self.effects.push(Effect::Kill);
    }

    // --- 閉じる ---

    /// Q5 へ入る。待っているチケットに全部答え、走っている探索を閉じる。
    ///
    /// **`Requested` は他の理由より強い。** 閉じた後でも、こちらが落とせば理由は `Requested` へ上がる。
    /// 詰まったプロセスを利用者が後から終了させたとき、見せるべきは自分の操作の結果のほう。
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

    /// 溜めた `info string` の文で答える。上限を超えて捨てた文があれば、答えの前に記録に残す。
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

/// 名前の問い合わせの待ちが閉じたときの断り。**`usiok` の前に終わったことと、こちらが止めたことを分ける**
/// （前者は起動の失敗で、後者は取り消し）。
fn unnamed_closed(end: EngineEnd) -> UsiMachineError {
    match end {
        EngineEnd::Exited => UsiMachineError::EndedBeforeUsiOk,
        EngineEnd::Requested => UsiMachineError::StoppedBeforeUsiOk,
        EngineEnd::Stalled => UsiMachineError::Closed(end),
    }
}

/// いまの状態では受けないリクエストを断る。閉じていれば届かない理由で、そうでなければ何を待っているかで。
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
