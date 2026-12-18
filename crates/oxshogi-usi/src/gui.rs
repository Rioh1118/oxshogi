//! GUI からエンジンへの命令（`usi`、`setoption`、`position`、`go` など）。

use crate::error::{shown_word, InvalidUsiMessageError};
use crate::words::{join, one_line, rest_after, words, Word};
use oxshogi::{import_usi, Move, MoveOrSpecialMove, Node, Position};
use std::fmt;
use std::str::FromStr;
use std::time::Duration;

/// GUI からエンジンへの命令1行。
///
/// 読むのは [`FromStr`]、書くのは [`fmt::Display`]。書いた行は行末の改行を持たないので、呼び出し側が `\n` を足して
/// エンジンへ渡す。文字列を持つ命令（[`SetOption`]、[`UsiPosition`]）は、作るときに改行を断るので、書いた行が2行に
/// 割れることは無い。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiCommand {
    /// `usi`。エンジンに名乗りと設定の定義を求める。
    Usi,
    /// `isready`。
    IsReady,
    /// `setoption name … [value …]`。
    SetOption(SetOption),
    /// `usinewgame`。
    UsiNewGame,
    /// `position startpos|sfen … [moves …]`。
    Position(UsiPosition),
    /// `go …`。
    Go(GoParams),
    /// `stop`。
    Stop,
    /// `ponderhit`。
    PonderHit,
    /// `gameover win|lose|draw`。
    GameOver(GameResult),
    /// `quit`。
    Quit,
}

/// `gameover` の結果。エンジンから見た勝ち負け。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameResult {
    /// `win`。
    Win,
    /// `lose`。
    Lose,
    /// `draw`。
    Draw,
}

impl GameResult {
    fn word(self) -> &'static str {
        match self {
            Self::Win => "win",
            Self::Lose => "lose",
            Self::Draw => "draw",
        }
    }
}

/// 行を壊す文字。`\r` と `\n` は行を割り、NUL を受け付けないエンジンがある。
fn breaks_a_line(text: &str) -> bool {
    text.contains(['\r', '\n', '\0'])
}

/// `setoption` の名前と値。
///
/// 値は行末までを1つの値として書き、空白を詰めない。Windows のパス（`C:\Users\…`）、日本語、空白、`\` もそのまま書く。
/// 値を文字列のまま持つので、UTF-8 でないパスを求めるエンジンへ渡すときのバイト列は、呼び出し側が決める。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetOption {
    name: String,
    value: Option<String>,
}

impl SetOption {
    /// 名前 `name` と値 `value` の `setoption` を作る。`button` の設定のように値を送らないなら `value` は `None`。
    ///
    /// # Errors
    ///
    /// 名前か値が `\r`・`\n`・NUL を含めば、書いた行が壊れるので [`InvalidUsiMessageError::LineBreak`]。
    /// 名前が空か、空白で始まるか終わるか、2つ以上続く空白を含むか、語 `value` を含めば、書いた行を読み直すと別の名前に
    /// なるので [`InvalidUsiMessageError::Malformed`]。
    pub fn new(
        name: impl Into<String>,
        value: Option<String>,
    ) -> Result<Self, InvalidUsiMessageError> {
        let name = name.into();
        if breaks_a_line(&name) || value.as_deref().is_some_and(breaks_a_line) {
            return Err(InvalidUsiMessageError::LineBreak);
        }
        let name_words = words(&name);
        if name_words.is_empty()
            || join(&name_words) != name
            || name_words.iter().any(|w| w.text == "value")
        {
            return Err(InvalidUsiMessageError::Malformed("setoption"));
        }
        Ok(Self { name, value })
    }

    /// 名前。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 値。値を送らない `setoption` なら `None`。
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }

    /// `setoption` の行の、`setoption` の後ろの語 `rest` を読む。値は `value` の語の後ろの空白を1つだけ落とし、行末まで。
    fn read(line: &str, rest: &[Word<'_>]) -> Result<Self, InvalidUsiMessageError> {
        let malformed = InvalidUsiMessageError::Malformed("setoption");
        if rest.first().map(|w| w.text) != Some("name") {
            return Err(malformed);
        }
        let value_at = rest.iter().position(|w| w.text == "value");
        let name_end = value_at.unwrap_or(rest.len());
        let name = join(rest.get(1..name_end).unwrap_or_default());
        let value = value_at
            .and_then(|i| rest.get(i))
            .map(|w| rest_after(line, w).to_string());
        Self::new(name, value)
    }
}

impl fmt::Display for SetOption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "setoption name {}", self.name)?;
        if let Some(value) = &self.value {
            write!(f, " value {value}")?;
        }
        Ok(())
    }
}

/// `position` の局面。開始局面（`startpos` か SFEN）と、そこから指した手の並び。
///
/// SFEN は渡された文字列のまま持ち、書き直さない（要件 16）。指し手と SFEN を読むのは `oxshogi` の
/// [`import_usi`] で、ここに別の読み手を持たない。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UsiPosition {
    sfen: Option<String>,
    moves: Vec<Move>,
}

impl UsiPosition {
    /// 平手の開始局面（`startpos`）から `moves` を指した局面。
    pub fn startpos(moves: Vec<Move>) -> Self {
        Self { sfen: None, moves }
    }

    /// SFEN `sfen` の局面から `moves` を指した局面。`sfen` を [`Position::from_sfen`] で読めないか、前に `sfen` の語が
    /// あるか、改行か NUL を含めば `None`。
    pub fn from_sfen(sfen: impl Into<String>, moves: Vec<Move>) -> Option<Self> {
        let sfen = sfen.into();
        let readable = !breaks_a_line(&sfen)
            && !sfen.starts_with("sfen")
            && Position::from_sfen(&sfen).is_some();
        readable.then_some(Self {
            sfen: Some(sfen),
            moves,
        })
    }

    /// 開始局面の SFEN。`startpos` なら `None`。
    pub fn sfen(&self) -> Option<&str> {
        self.sfen.as_deref()
    }

    /// 開始局面から指した手。
    pub fn moves(&self) -> &[Move] {
        &self.moves
    }
}

impl FromStr for UsiPosition {
    type Err = InvalidUsiMessageError;

    /// `position` の後ろの文字列（`startpos moves 7g7f`、`sfen … moves …`）を読む。語の間の空白の連なりは1つと読む。
    ///
    /// # Errors
    ///
    /// 前置きが `startpos` でも `sfen` でもない、SFEN を読めない、`moves` の後ろに USI の指し手と読めない語か、移動元に
    /// 駒の無い手がある（`oxshogi` の [`import_usi`] が断るか、読み飛ばした行を返す）なら
    /// [`InvalidUsiMessageError::Malformed`]。指し手が合法かは見ない（反則の手を含む棋譜も局面として送れる）。
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let malformed = InvalidUsiMessageError::Malformed("position");
        let text = one_line(text)?;
        let all = words(text);
        let moves_at = all.iter().position(|w| w.text == "moves");
        let (head, tail) = match moves_at {
            Some(at) => (
                all.get(..at).unwrap_or_default(),
                all.get(at + 1..).unwrap_or_default(),
            ),
            None => (all.as_slice(), &[][..]),
        };
        let sfen = match head.split_first() {
            Some((first, [])) if first.text == "startpos" => None,
            Some((first, sfen)) if first.text == "sfen" => Some(join(sfen)),
            _ => return Err(malformed),
        };
        if let Some(sfen) = &sfen {
            if Self::from_sfen(sfen.as_str(), Vec::new()).is_none() {
                return Err(malformed);
            }
        }
        let start = match &sfen {
            Some(sfen) => format!("position sfen {sfen}"),
            None => "position startpos".to_string(),
        };
        let line = if tail.is_empty() {
            start
        } else {
            format!("{start} moves {}", join(tail))
        };
        let imported = import_usi(&line).map_err(|_| malformed.clone())?;
        if !imported.skipped_lines.is_empty() {
            return Err(malformed);
        }
        let mut moves = Vec::with_capacity(tail.len());
        for node in std::iter::successors(imported.record.first().next(), Node::next) {
            match node.recorded_move() {
                MoveOrSpecialMove::Move(played) => moves.push(*played),
                // `resign` などの特殊な指し手の語は、棋譜の USI では読めるが局面の手ではない。
                MoveOrSpecialMove::Special(_) => return Err(malformed),
            }
        }
        Ok(Self { sfen, moves })
    }
}

impl fmt::Display for UsiPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.sfen {
            Some(sfen) => write!(f, "sfen {sfen}")?,
            None => write!(f, "startpos")?,
        }
        if !self.moves.is_empty() {
            write!(f, " moves")?;
            for played in &self.moves {
                f.write_str(" ")?;
                played.write_usi(f)?;
            }
        }
        Ok(())
    }
}

/// 書くミリ秒。`u64` に入らない時間（`Duration::MAX` など）は `u64::MAX` にする。読み手が読めるのは `u64` のミリ秒まで。
fn millis(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
}

/// `go` の欄。時間はミリ秒で書き、ミリ秒より細かい所は捨てる。`u64` のミリ秒を超える時間は `u64::MAX` ミリ秒で書く。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct GoParams {
    /// `ponder`。先読みの探索。
    pub ponder: bool,
    /// `btime`。先手の残り時間。
    pub btime: Option<Duration>,
    /// `wtime`。後手の残り時間。
    pub wtime: Option<Duration>,
    /// `byoyomi`。秒読み。
    pub byoyomi: Option<Duration>,
    /// `binc`。先手の1手ごとの加算。
    pub binc: Option<Duration>,
    /// `winc`。後手の1手ごとの加算。
    pub winc: Option<Duration>,
    /// `infinite`。`stop` まで探索する。
    pub infinite: bool,
    /// `mate`。詰み探索。
    pub mate: Option<MateLimit>,
    /// `depth`。この深さまで探索する。
    pub depth: Option<u64>,
    /// `nodes`。この局面数まで探索する。
    pub nodes: Option<u64>,
    /// `movetime`。この時間だけ探索する。
    pub movetime: Option<Duration>,
}

/// `go mate` の時間。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MateLimit {
    /// `mate <ミリ秒>`。
    Time(Duration),
    /// `mate infinite`。
    Infinite,
}

impl GoParams {
    fn read(rest: &[Word<'_>]) -> Result<Self, InvalidUsiMessageError> {
        let malformed = InvalidUsiMessageError::Malformed("go");
        let mut params = Self::default();
        let mut iter = rest.iter().map(|w| w.text);
        while let Some(key) = iter.next() {
            let mut count = || -> Result<Option<u64>, InvalidUsiMessageError> {
                let n = iter.next().and_then(|n| n.parse::<u64>().ok());
                n.map(Some).ok_or(malformed.clone())
            };
            let mut time = || count().map(|ms| ms.map(Duration::from_millis));
            match key {
                "ponder" => params.ponder = true,
                "btime" => params.btime = time()?,
                "wtime" => params.wtime = time()?,
                "byoyomi" => params.byoyomi = time()?,
                "binc" => params.binc = time()?,
                "winc" => params.winc = time()?,
                "infinite" => params.infinite = true,
                "depth" => params.depth = count()?,
                "nodes" => params.nodes = count()?,
                "movetime" => params.movetime = time()?,
                "mate" => {
                    params.mate = Some(match iter.next() {
                        Some("infinite") => MateLimit::Infinite,
                        Some(ms) => MateLimit::Time(Duration::from_millis(
                            ms.parse::<u64>().map_err(|_| malformed.clone())?,
                        )),
                        None => return Err(malformed),
                    })
                }
                _ => return Err(malformed),
            }
        }
        Ok(params)
    }
}

impl fmt::Display for GoParams {
    /// 欄を `ponder`・`btime`・`wtime`・`byoyomi`・`binc`・`winc`・`infinite`・`mate`・`depth`・`nodes`・`movetime` の
    /// 順に、それぞれ前に空白を置いて書く（`go` の後ろにそのまま繋ぐ）。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ponder {
            write!(f, " ponder")?;
        }
        for (key, time) in [
            ("btime", self.btime),
            ("wtime", self.wtime),
            ("byoyomi", self.byoyomi),
            ("binc", self.binc),
            ("winc", self.winc),
        ] {
            if let Some(time) = time {
                write!(f, " {key} {}", millis(time))?;
            }
        }
        if self.infinite {
            write!(f, " infinite")?;
        }
        match self.mate {
            Some(MateLimit::Time(time)) => write!(f, " mate {}", millis(time))?,
            Some(MateLimit::Infinite) => write!(f, " mate infinite")?,
            None => {}
        }
        for (key, count) in [("depth", self.depth), ("nodes", self.nodes)] {
            if let Some(count) = count {
                write!(f, " {key} {count}")?;
            }
        }
        if let Some(time) = self.movetime {
            write!(f, " movetime {}", millis(time))?;
        }
        Ok(())
    }
}

impl FromStr for GuiCommand {
    type Err = InvalidUsiMessageError;

    /// GUI からの命令1行を読む。行末の `\r` と `\n` は落とす。引数を取らない命令（`usi` など）の後ろの語は読まない。
    ///
    /// # Errors
    ///
    /// 空白だけの行は [`InvalidUsiMessageError::Empty`]、行の途中に改行があれば [`InvalidUsiMessageError::LineBreak`]、
    /// 最初の語が命令の語でなければ [`InvalidUsiMessageError::UnknownCommand`]、後ろの語の並びが崩れていれば
    /// [`InvalidUsiMessageError::Malformed`]。
    fn from_str(line: &str) -> Result<Self, Self::Err> {
        let line = one_line(line)?;
        let all = words(line);
        let Some((command, rest)) = all.split_first() else {
            return Err(InvalidUsiMessageError::Empty);
        };
        Ok(match command.text {
            "usi" => Self::Usi,
            "isready" => Self::IsReady,
            "setoption" => Self::SetOption(SetOption::read(line, rest)?),
            "usinewgame" => Self::UsiNewGame,
            // `position` だけの行は、後ろの文字列が空で `Empty` になるが、命令の形が崩れているものとして返す。
            "position" => Self::Position(
                rest_after(line, command)
                    .parse()
                    .map_err(|_| InvalidUsiMessageError::Malformed("position"))?,
            ),
            "go" => Self::Go(GoParams::read(rest)?),
            "stop" => Self::Stop,
            "ponderhit" => Self::PonderHit,
            "gameover" => Self::GameOver(match rest {
                [result] if result.text == "win" => GameResult::Win,
                [result] if result.text == "lose" => GameResult::Lose,
                [result] if result.text == "draw" => GameResult::Draw,
                _ => return Err(InvalidUsiMessageError::Malformed("gameover")),
            }),
            "quit" => Self::Quit,
            other => return Err(InvalidUsiMessageError::UnknownCommand(shown_word(other))),
        })
    }
}

impl fmt::Display for GuiCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usi => write!(f, "usi"),
            Self::IsReady => write!(f, "isready"),
            Self::SetOption(option) => write!(f, "{option}"),
            Self::UsiNewGame => write!(f, "usinewgame"),
            Self::Position(position) => write!(f, "position {position}"),
            Self::Go(params) => write!(f, "go{params}"),
            Self::Stop => write!(f, "stop"),
            Self::PonderHit => write!(f, "ponderhit"),
            Self::GameOver(result) => write!(f, "gameover {}", result.word()),
            Self::Quit => write!(f, "quit"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> GuiCommand {
        line.parse().unwrap_or_else(|e| panic!("{e}: {line}"))
    }

    fn error(line: &str) -> InvalidUsiMessageError {
        line.parse::<GuiCommand>().unwrap_err()
    }

    const HANDICAP_LANCE: &str = "lnsgkgsn1/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1";

    /// 命令の種類ごとに、読んで書くと同じ行に戻る
    #[test]
    fn every_kind_of_command_is_written_back_as_it_was() {
        for line in [
            "usi",
            "isready",
            "setoption name USI_Hash value 256",
            "setoption name Clear Hash",
            "setoption name Book Path value ",
            "usinewgame",
            "position startpos",
            "position startpos moves 7g7f 3c3d 8h2b+ 3a2b B*4e",
            &format!("position sfen {HANDICAP_LANCE}"),
            &format!("position sfen {HANDICAP_LANCE} moves 2b7g+ 8h7g"),
            "go",
            "go ponder btime 60000 wtime 50000 byoyomi 10000",
            "go btime 300000 wtime 300000 binc 10000 winc 10000",
            "go infinite",
            "go mate 30000",
            "go mate infinite",
            "go depth 10",
            "go nodes 1000000",
            "go movetime 5000",
            "go ponder btime 60000 wtime 50000 byoyomi 10000 depth 10 nodes 1000000 movetime 5000",
            "go infinite mate 30000 depth 10",
            "stop",
            "ponderhit",
            "gameover win",
            "gameover lose",
            "gameover draw",
            "quit",
        ] {
            assert_eq!(parse(line).to_string(), line);
        }
    }

    /// 値は行末までの1つの値で、空白を詰めない。Windows のパス、日本語と空白を含むパスも、読んで書くと同じ行に戻る
    #[test]
    fn a_setoption_value_is_the_rest_of_the_line_as_it_is() {
        for (line, value) in [
            (
                "setoption name EvalDir value C:\\Users\\shogi\\eval",
                "C:\\Users\\shogi\\eval",
            ),
            (
                "setoption name BookDir value C:\\Users\\将棋 太郎\\My Books\\定跡",
                "C:\\Users\\将棋 太郎\\My Books\\定跡",
            ),
            (
                "setoption name EvalDir value /Users/将棋 太郎/評価  関数/",
                "/Users/将棋 太郎/評価  関数/",
            ),
            ("setoption name X value a\tb  c ", "a\tb  c "),
        ] {
            let GuiCommand::SetOption(option) = parse(line) else {
                panic!("setoption として読めていない: {line}");
            };
            assert_eq!(option.value(), Some(value), "{line}");
            assert_eq!(GuiCommand::SetOption(option).to_string(), line);
        }
    }

    #[test]
    fn a_setoption_name_may_have_spaces() {
        let GuiCommand::SetOption(option) = parse("setoption name Book  File value a") else {
            panic!("setoption として読めていない");
        };
        assert_eq!((option.name(), option.value()), ("Book File", Some("a")));
    }

    /// 書くと2行に割れる値と、読み直すと別の名前になる名前は、作るときに断る
    #[test]
    fn a_setoption_that_would_break_the_line_is_refused() {
        for (name, value) in [
            ("X", Some("a\nquit")),
            ("X", Some("a\r")),
            ("X", Some("a\0")),
            ("X\nY", None),
        ] {
            assert_eq!(
                SetOption::new(name, value.map(String::from)),
                Err(InvalidUsiMessageError::LineBreak),
                "{name:?} {value:?}"
            );
        }
        for name in ["", " X", "X ", "A  B", "A value B", "value"] {
            assert_eq!(
                SetOption::new(name, None),
                Err(InvalidUsiMessageError::Malformed("setoption")),
                "{name:?}"
            );
        }
    }

    /// Windows のエンジンへ書いた行を読む側（エンジン）が `\r` を残しても、同じ命令に読む
    #[test]
    fn a_line_ending_in_cr_reads_the_same() {
        for line in [
            "usi",
            "setoption name EvalDir value C:\\eval",
            "position startpos moves 7g7f",
            "go btime 1000 wtime 1000",
        ] {
            assert_eq!(parse(&format!("{line}\r")), parse(line));
            assert_eq!(parse(&format!("{line}\r\n")), parse(line));
        }
    }

    /// `\r\n` で連ねた命令を、行に切ってから1行ずつ読む。`\n` で切って `\r` が残っても同じに読む
    #[test]
    fn commands_joined_by_cr_lf_read_line_by_line() {
        let joined = "usi\r\nsetoption name A value b c\r\nisready\r\n";
        let by_lines: Vec<GuiCommand> = joined.lines().map(parse).collect();
        let by_lf: Vec<GuiCommand> = joined
            .split('\n')
            .filter(|line| !line.is_empty())
            .map(parse)
            .collect();
        assert_eq!(by_lines, by_lf);
        assert_eq!(by_lines.len(), 3);
        assert_eq!(error(joined.trim_end()), InvalidUsiMessageError::LineBreak);
    }

    #[test]
    fn the_position_keeps_the_sfen_as_it_was_given() {
        // 手数の欄の無い SFEN も受け、書き直さない
        let line = "position sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - moves 7g7f";
        let GuiCommand::Position(position) = parse(line) else {
            panic!("position として読めていない");
        };
        assert_eq!(
            position.sfen(),
            Some("lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b -")
        );
        assert_eq!(position.moves().len(), 1);
        assert_eq!(GuiCommand::Position(position).to_string(), line);
    }

    #[test]
    fn a_position_that_cannot_be_read_is_refused() {
        for line in [
            "position",
            "position foo",
            "position startpos 7g7f",
            "position sfen",
            "position sfen x b - 1",
            "position sfen sfen lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
            // 読めない手、移動元に駒の無い手、余計な字のある手、特殊な指し手の語
            "position startpos moves 7g7x",
            "position startpos moves 5e5d",
            "position startpos moves 7g7fx",
            "position startpos moves 7g7f resign",
        ] {
            assert_eq!(
                error(line),
                InvalidUsiMessageError::Malformed("position"),
                "{line}"
            );
        }
    }

    /// 反則の手（王手の放置）でも、移動元に駒があれば局面として読む
    #[test]
    fn a_position_with_an_illegal_move_is_read() {
        let GuiCommand::Position(position) = parse("position startpos moves 5i5h 5h5g 5g5f") else {
            panic!("position として読めていない");
        };
        assert_eq!(position.moves().len(), 3);
    }

    #[test]
    fn a_position_from_an_sfen_refuses_what_it_cannot_read() {
        assert!(UsiPosition::from_sfen(HANDICAP_LANCE, Vec::new()).is_some());
        for sfen in [
            "x",
            "",
            &format!("sfen {HANDICAP_LANCE}"),
            &format!("{HANDICAP_LANCE}\n"),
        ] {
            assert_eq!(UsiPosition::from_sfen(sfen, Vec::new()), None, "{sfen:?}");
        }
    }

    #[test]
    fn go_params_are_read_in_any_order_and_written_in_one() {
        let GuiCommand::Go(params) = parse("go byoyomi 1000 ponder wtime 2 btime 1") else {
            panic!("go として読めていない");
        };
        assert_eq!(
            params,
            GoParams {
                ponder: true,
                btime: Some(Duration::from_millis(1)),
                wtime: Some(Duration::from_millis(2)),
                byoyomi: Some(Duration::from_millis(1000)),
                ..GoParams::default()
            }
        );
        assert_eq!(
            GuiCommand::Go(params).to_string(),
            "go ponder btime 1 wtime 2 byoyomi 1000"
        );
    }

    #[test]
    fn search_limits_are_read_in_any_order_and_written_after_the_others() {
        let GuiCommand::Go(params) = parse("go movetime 5000 nodes 1000000 byoyomi 1000 depth 10")
        else {
            panic!("go として読めていない");
        };
        assert_eq!(
            params,
            GoParams {
                byoyomi: Some(Duration::from_millis(1000)),
                depth: Some(10),
                nodes: Some(1_000_000),
                movetime: Some(Duration::from_millis(5000)),
                ..GoParams::default()
            }
        );
        assert_eq!(
            GuiCommand::Go(params).to_string(),
            "go byoyomi 1000 depth 10 nodes 1000000 movetime 5000"
        );
    }

    #[test]
    fn search_limits_up_to_u64_max_are_read_back() {
        let line = "go depth 18446744073709551615 nodes 18446744073709551615 movetime 18446744073709551615";
        let GuiCommand::Go(params) = parse(line) else {
            panic!("go として読めていない");
        };
        assert_eq!(params.depth, Some(u64::MAX));
        assert_eq!(params.nodes, Some(u64::MAX));
        assert_eq!(params.movetime, Some(Duration::from_millis(u64::MAX)));
        assert_eq!(GuiCommand::Go(params).to_string(), line);
        let beyond = GoParams {
            movetime: Some(Duration::MAX),
            ..GoParams::default()
        };
        assert_eq!(
            GuiCommand::Go(beyond).to_string(),
            "go movetime 18446744073709551615"
        );
    }

    #[test]
    fn a_time_beyond_u64_millis_is_written_as_the_largest_readable_one() {
        let params = GoParams {
            btime: Some(Duration::MAX),
            mate: Some(MateLimit::Time(Duration::from_secs(u64::MAX))),
            ..GoParams::default()
        };
        let written = GuiCommand::Go(params).to_string();
        assert_eq!(
            written,
            "go btime 18446744073709551615 mate 18446744073709551615"
        );
        let GuiCommand::Go(read) = parse(&written) else {
            panic!("書いた go を読めない");
        };
        assert_eq!(read.btime, Some(Duration::from_millis(u64::MAX)));
    }

    #[test]
    fn broken_commands_are_errors() {
        for (line, expected) in [
            ("", InvalidUsiMessageError::Empty),
            ("  \r\n", InvalidUsiMessageError::Empty),
            (
                "hello",
                InvalidUsiMessageError::UnknownCommand("hello".to_string()),
            ),
            ("setoption", InvalidUsiMessageError::Malformed("setoption")),
            (
                "setoption value 1",
                InvalidUsiMessageError::Malformed("setoption"),
            ),
            (
                "setoption name value 1",
                InvalidUsiMessageError::Malformed("setoption"),
            ),
            ("go btime", InvalidUsiMessageError::Malformed("go")),
            ("go btime -1", InvalidUsiMessageError::Malformed("go")),
            ("go mate", InvalidUsiMessageError::Malformed("go")),
            ("go mate soon", InvalidUsiMessageError::Malformed("go")),
            ("go depth", InvalidUsiMessageError::Malformed("go")),
            ("go depth abc", InvalidUsiMessageError::Malformed("go")),
            ("go depth -1", InvalidUsiMessageError::Malformed("go")),
            (
                "go depth 18446744073709551616",
                InvalidUsiMessageError::Malformed("go"),
            ),
            ("go nodes", InvalidUsiMessageError::Malformed("go")),
            ("go nodes 1e6", InvalidUsiMessageError::Malformed("go")),
            ("go movetime", InvalidUsiMessageError::Malformed("go")),
            ("go movetime 1.5", InvalidUsiMessageError::Malformed("go")),
            (
                "go depth 10 movetime",
                InvalidUsiMessageError::Malformed("go"),
            ),
            ("go movestogo 10", InvalidUsiMessageError::Malformed("go")),
            ("gameover", InvalidUsiMessageError::Malformed("gameover")),
            (
                "gameover win lose",
                InvalidUsiMessageError::Malformed("gameover"),
            ),
        ] {
            assert_eq!(error(line), expected, "{line:?}");
        }
    }

    #[test]
    fn an_unknown_command_word_is_cut() {
        let InvalidUsiMessageError::UnknownCommand(word) = error(&"z".repeat(10_000)) else {
            panic!("知らない命令として断っていない");
        };
        assert_eq!(word.chars().count(), crate::error::MAX_SHOWN_WORD_CHARS);
    }

    #[test]
    fn a_command_with_replacement_characters_reads_without_panicking() {
        assert_eq!(
            error("\u{fffd}\u{fffd}"),
            InvalidUsiMessageError::UnknownCommand("\u{fffd}\u{fffd}".to_string())
        );
        let GuiCommand::SetOption(option) = parse("setoption name X value \u{fffd}") else {
            panic!("setoption として読めていない");
        };
        assert_eq!(option.value(), Some("\u{fffd}"));
        assert_eq!(
            error("position startpos moves \u{fffd}"),
            InvalidUsiMessageError::Malformed("position")
        );
    }
}
