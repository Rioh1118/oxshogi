//! CSA V3.0 の `'**` のコメントの評価値・読み筋・ノード数（R-CSA-010）を、手のコメントから読み、コメントへ書く。

// 題材をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::fs;
use std::path::Path;

use oxshogi::{
    export_csa, format_csa_evaluation, import_csa, parse_csa_evaluation, parse_csa_pv,
    CsaEvaluation, CsaExportOptions, Position, Record,
};

fn read_subject(name: &str) -> Record {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("data/tests/csa")
        .join(name);
    import_csa(&fs::read_to_string(path).unwrap())
        .unwrap()
        .record
}

/// 本譜の手のノードの、手数・局面・コメントの並び。
fn main_line(record: &Record) -> Vec<(usize, Position, String)> {
    let mut nodes = Vec::new();
    let mut node = record.first().next();
    while let Some(current) = node {
        nodes.push((
            current.ply(),
            current.position(),
            current.comment().to_owned(),
        ));
        node = current.next();
    }
    nodes
}

fn evaluation(score: i64, pv: &[&str], nodes: Option<u64>) -> CsaEvaluation {
    CsaEvaluation {
        score,
        pv: pv.iter().map(|entry| (*entry).to_owned()).collect(),
        nodes,
    }
}

/// `'**` の行のある題材と、その行の数。
const SUBJECTS_WITH_EVALUATIONS: [(&str, usize); 2] =
    [("floodgate.csa", 125), ("WCSC32_F7_NBS_DLS.csa", 176)];

#[test]
fn every_double_asterisk_comment_of_the_subjects_is_read_as_an_evaluation() {
    for (name, count) in SUBJECTS_WITH_EVALUATIONS {
        let nodes = main_line(&read_subject(name));
        let commented = nodes
            .iter()
            .filter(|(_, _, comment)| comment.starts_with("* "))
            .count();
        let evaluated = nodes
            .iter()
            .filter(|(_, _, comment)| parse_csa_evaluation(comment).is_some())
            .count();
        assert_eq!((commented, evaluated), (count, count), "{name}");
    }
}

#[test]
fn the_first_evaluation_of_the_floodgate_subject_has_its_score_and_pv() {
    let nodes = main_line(&read_subject("floodgate.csa"));
    let (ply, _, comment) = &nodes[0];
    let first = parse_csa_evaluation(comment).unwrap();
    assert_eq!(*ply, 1);
    assert_eq!(first.score, 113);
    assert_eq!(first.pv[..3], ["-3334FU", "+2625FU", "-2233KA"]);
    assert_eq!(first.pv.len(), 37);
    assert_eq!(first.nodes, None);
}

#[test]
fn the_pv_of_every_evaluation_of_the_subjects_is_played_from_the_position_after_its_move() {
    for (name, _) in SUBJECTS_WITH_EVALUATIONS {
        for (ply, position, comment) in main_line(&read_subject(name)) {
            let Some(evaluation) = parse_csa_evaluation(&comment) else {
                continue;
            };
            let (played, invalid) = parse_csa_pv(&position, &evaluation.pv);
            assert_eq!(invalid, None, "{name} {ply} 手目");
            assert_eq!(played.len(), evaluation.pv.len(), "{name} {ply} 手目");
        }
    }
}

#[test]
fn the_examples_of_csa_v3_are_read_and_formatted_back_to_the_same_line() {
    // CSA3 2.8 の例と、2.8 (3) の読み筋の終局の語、2.8 (4) の 3 つの形。
    let cases = [
        (
            "* 30 +7776FU -9394FU +7968GI #1234",
            evaluation(30, &["+7776FU", "-9394FU", "+7968GI"], Some(1234)),
        ),
        (
            "* 99 -8384FU +7776FU",
            evaluation(99, &["-8384FU", "+7776FU"], None),
        ),
        ("* -30000", evaluation(-30000, &[], None)),
        (
            "* 30000 +0052KI %TORYO",
            evaluation(30000, &["+0052KI", "%TORYO"], None),
        ),
        (
            "* 0 +PASS -PASS %SENNICHITE",
            evaluation(0, &["+PASS", "-PASS", "%SENNICHITE"], None),
        ),
    ];
    for (line, expected) in cases {
        assert_eq!(parse_csa_evaluation(line), Some(expected.clone()), "{line}");
        assert_eq!(format_csa_evaluation(&expected), line);
    }
}

#[test]
fn a_formatted_evaluation_is_written_as_a_double_asterisk_line_and_read_back() {
    let written = evaluation(-120, &["-3334FU", "+2625FU"], Some(56789));
    let mut record = import_csa("V3.0\nPI\n+\n+7776FU\n").unwrap().record;
    let first_move = record.first().next().unwrap().id();
    record
        .node_mut(first_move)
        .unwrap()
        .set_comment(format!("検討\n{}", format_csa_evaluation(&written)));

    let text = export_csa(&record, &CsaExportOptions::default());
    assert!(
        text.contains("\n'*検討\n'** -120 -3334FU +2625FU #56789\n"),
        "{text}"
    );

    let read_back = import_csa(&text).unwrap().record;
    let comment = read_back.first().next().unwrap().comment().to_owned();
    assert_eq!(comment, "検討\n* -120 -3334FU +2625FU #56789\n");
    assert_eq!(parse_csa_evaluation(&comment), Some(written));
}

#[test]
fn a_comment_without_a_well_formed_double_asterisk_line_has_no_evaluation() {
    let comments = [
        "",
        "コメント",
        "*",
        "* ",
        "*30",
        "** 30",
        "* abc",
        "* 3.5",
        "* +-3",
        "* 99999999999999999999",
        "* 30 7776FU",
        "* 30 +7776XX",
        "* 30 +776FU",
        "* 30 +77a6FU",
        "* 30 +7776FUx",
        "* 30 %",
        "* 30 #",
        "* 30 #-1",
        "* 30 #+1",
        "* 30 #12 +7776FU",
        "* 30 #12 #34",
        "* 30 ＋７７７６ＦＵ",
    ];
    for comment in comments {
        assert_eq!(parse_csa_evaluation(comment), None, "{comment:?}");
    }
}

#[test]
fn the_first_well_formed_line_of_a_comment_is_read() {
    let comment = "* 読めない行\n検討の結果\n* 15 +7776FU\n* 20 +2726FU\n";
    assert_eq!(
        parse_csa_evaluation(comment),
        Some(evaluation(15, &["+7776FU"], None))
    );
}

#[test]
fn spaces_between_and_after_the_fields_are_read_as_one_separator() {
    assert_eq!(
        parse_csa_evaluation("*  +30   +7776FU  #5 "),
        Some(evaluation(30, &["+7776FU"], Some(5)))
    );
}

#[test]
fn the_pv_is_played_up_to_the_first_entry_that_is_not_a_legal_csa_move() {
    let position = Position::default();
    let cases: [(&[&str], usize, &str); 4] = [
        (&["+7776FU", "-3334FU", "%TORYO"], 2, "%TORYO"),
        (&["+7776FU", "+PASS"], 1, "+PASS"),
        (&["+7776FUx"], 0, "+7776FUx"),
        // ３三の歩は２升先の３五へ動けない。
        (&["+7776FU", "-3335FU"], 1, "-3335FU"),
    ];
    for (pv, length, invalid) in cases {
        let (played, error) = parse_csa_pv(&position, pv);
        assert_eq!(played.len(), length, "{pv:?}");
        assert_eq!(error.map(|e| e.data().to_owned()), Some(invalid.to_owned()));
    }
}
