//! 壊れた行で panic しないこと（要件 17）。エンジンの応答の見本と、命令・返事の種類ごとの行を乱数で崩し、行を読む入口の
//! 全部（[`GuiCommand`]・[`EngineCommand`]・[`OptionDefinition`]・[`UsiPosition`] の `FromStr`）に流す。読めた行は書いて、
//! 読み直す。崩した行は、手順のリクエストと混ぜて状態機械（[`UsiMachine`]）にも流す。
//!
//! 種は固定し、毎回同じ入力を流す（`oxshogi` の `tests/support/config.rs` を読む）。見つかった入力は、名前のある例の
//! テストとして足す。

use oxshogi_usi::{
    EngineCommand, GameResult, GoParams, GuiCommand, OptionDefinition, SetOption, UsiPosition,
};
use oxshogi_usi::{SearchId, UsiMachine};
use proptest::prelude::*;

#[path = "../../oxshogi/tests/support/config.rs"]
mod config;
use config::config;

const ENGINES: [&str; 3] = [
    include_str!("../data/engines/yaneuraou-v830.usi.txt"),
    include_str!("../data/engines/yaneuraou-v900.usi.txt"),
    include_str!("../data/engines/zermelo.usi.txt"),
];

/// 見本に無い種類の行。
const LINES: [&str; 23] = [
    "usi",
    "isready",
    "setoption name EvalDir value C:\\Users\\将棋 太郎\\eval",
    "setoption name Clear Hash",
    "usinewgame",
    "position startpos moves 7g7f 3c3d 8h2b+ 3a2b B*4e",
    "position sfen lnsgkgsn1/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL w - 1 moves 2b7g+ 8h7g",
    "go ponder btime 60000 wtime 50000 byoyomi 10000 binc 1 winc 2",
    "go mate infinite",
    "go depth 10 nodes 1000000 movetime 5000",
    "stop",
    "ponderhit",
    "gameover win",
    "quit",
    "readyok",
    "info depth 10 seldepth 14 score cp 52 lowerbound nodes 123456 nps 987654 hashfull 12 time 1141 multipv 1 currmove 7g7f pv 7g7f 3c3d",
    "info score mate - upperbound",
    "info string 7g7f (70%)",
    "bestmove 8h2b+ ponder 3a2b",
    "bestmove resign",
    "checkmate G*8f 9f9g 8f8g 9g9h 8g8h+",
    "checkmate notimplemented",
    "option name Style type combo default Normal var Solid var Normal var Risky",
];

/// 崩すときに差し込む語。USI の語と、行を割る文字と、置き換え文字。
const WORDS: [&str; 30] = [
    " ",
    "\t",
    "\r",
    "\n",
    "\r\n",
    "\0",
    "\u{fffd}",
    "\u{3000}",
    "name",
    "value",
    "type",
    "default",
    "min",
    "max",
    "var",
    "<empty>",
    "moves",
    "startpos",
    "sfen",
    "pv",
    "string",
    "score",
    "cp",
    "mate",
    "+",
    "-",
    "lowerbound",
    "ponder",
    "18446744073709551616",
    "-9223372036854775809",
];

fn subjects() -> Vec<String> {
    ENGINES
        .iter()
        .flat_map(|engine| engine.lines())
        .chain(LINES)
        .map(String::from)
        .collect()
}

/// 1回の崩し方。
#[derive(Debug, Clone)]
enum Edit {
    Delete(usize),
    Insert(usize, usize),
    Replace(usize, char),
    Truncate(usize),
    DuplicateWord(usize),
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        any::<usize>().prop_map(Edit::Delete),
        (any::<usize>(), 0..WORDS.len()).prop_map(|(at, word)| Edit::Insert(at, word)),
        (any::<usize>(), any::<char>()).prop_map(|(at, c)| Edit::Replace(at, c)),
        any::<usize>().prop_map(Edit::Truncate),
        any::<usize>().prop_map(Edit::DuplicateWord),
    ]
}

/// `at` を文字の境目に丸めた位置。
fn boundary(text: &str, at: usize) -> usize {
    let chars: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect();
    chars.get(at % chars.len()).copied().unwrap_or(0)
}

fn apply(text: &mut String, edit: &Edit) {
    match *edit {
        Edit::Delete(at) => {
            let at = boundary(text, at);
            if at < text.len() {
                text.remove(at);
            }
        }
        Edit::Insert(at, word) => {
            let at = boundary(text, at);
            text.insert_str(at, WORDS[word]);
        }
        Edit::Replace(at, c) => {
            let at = boundary(text, at);
            if at < text.len() {
                text.remove(at);
                text.insert(at, c);
            }
        }
        Edit::Truncate(at) => {
            let at = boundary(text, at);
            text.truncate(at);
        }
        Edit::DuplicateWord(at) => {
            let words: Vec<String> = text.split(' ').map(String::from).collect();
            let i = at % words.len();
            let mut out = words.clone();
            out.insert(i, words[i].clone());
            *text = out.join(" ");
        }
    }
}

/// 入口の全部に流す。読めた行は書いて読み直す。GUI からの命令は、読み直すと同じ命令になる。
fn read_everywhere(line: &str) {
    if let Ok(command) = line.parse::<GuiCommand>() {
        let written = command.to_string();
        assert_eq!(
            written.parse::<GuiCommand>().as_ref(),
            Ok(&command),
            "{line:?} を書いた {written:?} を読み直すと違う"
        );
        assert!(!written.contains(['\r', '\n']), "{written:?}");
    }
    if let Ok(reply) = line.parse::<EngineCommand>() {
        let _ = reply.to_string().parse::<EngineCommand>();
    }
    if let Ok(option) = line.parse::<OptionDefinition>() {
        let _ = option.to_string().parse::<OptionDefinition>();
    }
    if let Ok(position) = line.parse::<UsiPosition>() {
        assert_eq!(position.to_string().parse::<UsiPosition>(), Ok(position));
    }
}

/// 状態機械への入力1つ。行は崩した見本の行。
#[derive(Debug, Clone)]
enum Step {
    Line(usize, Vec<Edit>),
    OutputEnd,
    WriteStalled,
    Identify,
    Prepare,
    CheckValue,
    NewGame,
    Search(bool),
    PonderHit,
    Stop,
    Drop,
    GameOver,
    Quit,
    Kill,
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        8 => (0usize..1024, prop::collection::vec(edit(), 0..3))
            .prop_map(|(subject, edits)| Step::Line(subject, edits)),
        1 => Just(Step::OutputEnd),
        1 => Just(Step::WriteStalled),
        2 => Just(Step::Identify),
        2 => Just(Step::Prepare),
        1 => Just(Step::CheckValue),
        1 => Just(Step::NewGame),
        2 => any::<bool>().prop_map(Step::Search),
        1 => Just(Step::PonderHit),
        1 => Just(Step::Stop),
        1 => Just(Step::Drop),
        1 => Just(Step::GameOver),
        1 => Just(Step::Quit),
        1 => Just(Step::Kill),
    ]
}

fn drive(steps: &[Step]) {
    let subjects = subjects();
    let mut m = UsiMachine::new();
    let mut search: Option<SearchId> = None;
    let option = SetOption::new("USI_Hash", Some("16".to_string())).expect("書ける setoption");
    for step in steps {
        match step {
            Step::Line(subject, edits) => {
                let mut line = subjects[subject % subjects.len()].clone();
                for edit in edits {
                    apply(&mut line, edit);
                }
                m.on_line(&line);
            }
            Step::OutputEnd => m.on_output_end(),
            Step::WriteStalled => m.on_write_stalled(),
            Step::Identify => drop(m.identify()),
            Step::Prepare => drop(m.prepare(std::slice::from_ref(&option))),
            Step::CheckValue => drop(m.check_value(option.clone())),
            Step::NewGame => drop(m.new_game()),
            Step::Search(ponder) => {
                let params = GoParams {
                    ponder: *ponder,
                    infinite: true,
                    ..GoParams::default()
                };
                if let Ok(id) = m.search(UsiPosition::startpos(Vec::new()), params) {
                    search = Some(id);
                }
            }
            Step::PonderHit => {
                if let Some(id) = search {
                    drop(m.ponderhit(id));
                }
            }
            Step::Stop => {
                if let Some(id) = search {
                    drop(m.stop(id));
                }
            }
            Step::Drop => {
                if let Some(id) = search {
                    m.drop_search(id);
                }
            }
            Step::GameOver => drop(m.game_over(GameResult::Draw)),
            Step::Quit => m.quit(),
            Step::Kill => m.kill(),
        }
        for effect in m.take_effects() {
            let _ = format!("{effect:?}");
        }
    }
}

proptest! {
    #![proptest_config(config(512))]

    #[test]
    fn a_machine_fed_broken_lines_and_requests_does_not_panic(
        steps in prop::collection::vec(step(), 1..64),
    ) {
        drive(&steps);
    }

    #[test]
    fn broken_lines_do_not_panic(
        subject in 0usize..1024,
        edits in prop::collection::vec(edit(), 1..5),
    ) {
        let subjects = subjects();
        let mut line = subjects[subject % subjects.len()].clone();
        for edit in &edits {
            apply(&mut line, edit);
        }
        read_everywhere(&line);
    }

    #[test]
    fn arbitrary_strings_do_not_panic(line in "\\PC{0,64}") {
        read_everywhere(&line);
    }
}

#[test]
fn every_subject_reads_without_panicking() {
    for line in subjects() {
        read_everywhere(&line);
    }
}
