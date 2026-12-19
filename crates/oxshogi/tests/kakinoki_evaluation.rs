//! ShogiHome（R-KIF-015）と ShogiGUI（R-KIF-016）が手のコメントに書く評価値と読み筋を、手のコメントから読み、
//! コメントへ書く。

use oxshogi::{
    export_csa, export_ki2, export_kif, format_pv, format_shogi_gui_evaluation,
    format_shogi_home_evaluation, import_csa, import_ki2, import_kif, parse_csa_evaluation,
    parse_moves, parse_shogi_gui_evaluations, parse_shogi_home_evaluations, CsaExportOptions,
    Ki2ExportOptions, KifExportOptions, Record, ShogiGuiEvaluation, ShogiHomeEvaluation,
    ShogiHomeEvaluationOrigin,
};

use ShogiHomeEvaluationOrigin::{Analysis, Game};

fn shogi_home(
    origin: ShogiHomeEvaluationOrigin,
    score: Option<i64>,
    pv: Option<&str>,
) -> ShogiHomeEvaluation {
    ShogiHomeEvaluation {
        origin,
        score,
        pv: pv.map(str::to_owned),
    }
}

fn shogi_gui(kind: &str, score: Option<i64>, pv: Option<&str>) -> ShogiGuiEvaluation {
    ShogiGuiEvaluation {
        kind: kind.to_owned(),
        score,
        pv: pv.map(str::to_owned),
    }
}

/// 本譜の最初の手のコメントを書き換えた棋譜。
fn record_with_first_move_comment(comment: &str) -> Record {
    let mut record = import_kif("手合割：平手\n1 ７六歩(77)\n").unwrap().record;
    let first_move = record.first().next().unwrap().id();
    record
        .node_mut(first_move)
        .unwrap()
        .set_comment(comment.to_owned());
    record
}

fn first_move_comment(record: &Record) -> String {
    record.first().next().unwrap().comment().to_owned()
}

#[test]
fn the_sample_of_the_shogi_home_specification_is_read_as_two_groups() {
    // ShogiHome の wiki「思考コメントの仕様」の「サンプル」の形（読み筋は短くした）。
    let comment = "互角\n\
                   #評価値=92\n\
                   #読み筋=△８五歩▲７八金△８六歩▲同　歩\n\
                   #深さ=15\n\
                   #エンジン=たぬきHao や王7.6.1（検討用1スレ）\n\
                   \n\
                   互角\n\
                   *評価値=101\n\
                   *読み筋=△８五歩▲７八金△３二金▲２四歩\n\
                   *深さ=23\n";
    assert_eq!(
        parse_shogi_home_evaluations(comment),
        [
            shogi_home(Analysis, Some(92), Some("△８五歩▲７八金△８六歩▲同　歩")),
            shogi_home(Game, Some(101), Some("△８五歩▲７八金△３二金▲２四歩")),
        ]
    );
}

#[test]
fn shogi_home_lines_in_a_kif_are_read_from_the_comment_of_the_move() {
    // KIF では、コメントの頭の `*` が付いて `**評価値=…`・`*#評価値=…` の行になる（R-KIF-015）。
    let kif = "手合割：平手\n\
               1 ７六歩(77)\n\
               *互角\n\
               *#評価値=-102\n\
               *#読み筋=△３四歩▲２六歩△８四歩\n\
               *#深さ=21\n\
               2 ３四歩(33)\n\
               **評価値=80\n\
               **読み筋=▲２六歩\n";
    let record = import_kif(kif).unwrap().record;
    let first = record.first().next().unwrap();
    let second = first.next().unwrap();
    assert_eq!(
        parse_shogi_home_evaluations(first.comment()),
        [shogi_home(
            Analysis,
            Some(-102),
            Some("△３四歩▲２六歩△８四歩")
        )]
    );
    assert_eq!(
        parse_shogi_home_evaluations(second.comment()),
        [shogi_home(Game, Some(80), Some("▲２六歩"))]
    );
}

#[test]
fn the_shogi_home_pv_is_played_from_the_position_after_its_move_and_formatted_back() {
    let record = import_kif("手合割：平手\n1 ７六歩(77)\n*#読み筋=△３四歩▲２二角成△同　銀\n")
        .unwrap()
        .record;
    let first = record.first().next().unwrap();
    let pv = parse_shogi_home_evaluations(first.comment())[0]
        .pv
        .clone()
        .unwrap();
    let (moves, invalid) = parse_moves(&first.position(), &pv, None);
    assert_eq!((moves.len(), invalid), (3, None));
    assert_eq!(format_pv(&first.position(), &moves), pv);
}

#[test]
fn a_formatted_shogi_home_group_is_written_to_a_kif_a_ki2_and_a_csa_and_read_back() {
    let analysis = shogi_home(Analysis, Some(-60), Some("△３四歩▲２六歩"));
    let game = shogi_home(Game, Some(80), None);
    let comment = format!(
        "{}\n\n{}",
        format_shogi_home_evaluation(&game),
        format_shogi_home_evaluation(&analysis)
    );
    let record = record_with_first_move_comment(&comment);

    let kif = export_kif(&record, &KifExportOptions::default());
    assert!(
        kif.contains("\n**評価値=80\n*\n*#評価値=-60\n*#読み筋=△３四歩▲２六歩\n"),
        "{kif}"
    );
    let ki2 = export_ki2(&record, &Ki2ExportOptions::default());
    let csa = export_csa(&record, &CsaExportOptions::default());
    assert!(csa.contains("\n'*#評価値=-60\n"), "{csa}");
    for read_back in [
        import_kif(&kif).unwrap().record,
        import_ki2(&ki2).unwrap().record,
        import_csa(&csa).unwrap().record,
    ] {
        assert_eq!(
            parse_shogi_home_evaluations(&first_move_comment(&read_back)),
            [game.clone(), analysis.clone()]
        );
    }
}

#[test]
fn a_shogi_home_group_is_formatted_as_its_score_line_and_then_its_pv_line() {
    let cases = [
        (
            shogi_home(Analysis, Some(92), Some("△８五歩▲７八金")),
            "#評価値=92\n#読み筋=△８五歩▲７八金",
        ),
        (shogi_home(Game, Some(-30), None), "*評価値=-30"),
        (shogi_home(Game, None, Some("▲２六歩")), "*読み筋=▲２六歩"),
        (shogi_home(Game, None, None), ""),
    ];
    for (evaluation, text) in cases {
        assert_eq!(format_shogi_home_evaluation(&evaluation), text);
    }
}

#[test]
fn shogi_home_lines_with_different_marks_or_a_line_between_them_are_separate_groups() {
    let comment = "*評価値=1\n#評価値=2\n#評価値=3\n#読み筋=▲７六歩\n\n#評価値=4\nメモ\n#評価値=5";
    let scores: Vec<_> = parse_shogi_home_evaluations(comment)
        .into_iter()
        .map(|group| (group.origin, group.score, group.pv))
        .collect();
    assert_eq!(
        scores,
        [
            (Game, Some(1), None),
            (Analysis, Some(2), Some("▲７六歩".to_owned())),
            (Analysis, Some(4), None),
            (Analysis, Some(5), None),
        ]
    );
}

#[test]
fn a_shogi_home_line_whose_key_is_not_well_formed_separates_groups() {
    for separator in ["#=x", "# 深さ=3", "#深 さ=3", "##深さ=3", "#*深さ=3"] {
        let comment = format!("#評価値=1\n{separator}\n#読み筋=▲７六歩");
        assert_eq!(
            parse_shogi_home_evaluations(&comment),
            [
                shogi_home(Analysis, Some(1), None),
                shogi_home(Analysis, None, Some("▲７六歩")),
            ],
            "{separator}"
        );
    }
}

#[test]
fn a_shogi_home_line_that_is_not_well_formed_is_not_read() {
    let comments = [
        "",
        "互角",
        "評価値=5",
        "#評価値",
        "# 評価値=5",
        "#評価 値=5",
        "##評価値=5",
        "*#評価値=5",
        "#=5",
        "#評価値=",
        "#評価値=abc",
        "#評価値= 5",
        "#評価値=5 ",
        "#評価値=12.5",
        "#評価値=1e3",
        "#評価値=99999999999999999999",
        "#読み筋=",
        "#読み筋= △３四歩",
        "#読み筋=３四歩",
        "#読み筋=☖３四歩",
        "#深さ=21\n#エンジン=Engine",
        "#詰み=先手勝ち:15手",
        "*対局 評価値 34",
        "* 30 +7776FU",
    ];
    for comment in comments {
        assert_eq!(parse_shogi_home_evaluations(comment), [], "{comment:?}");
    }
}

#[test]
fn the_first_readable_shogi_home_value_of_a_key_in_a_group_is_read() {
    assert_eq!(
        parse_shogi_home_evaluations(
            "#評価値=abc\n#評価値=5\n#評価値=6\n#読み筋=３四歩\n#読み筋=▲７六歩\n#読み筋=△３四歩"
        ),
        [shogi_home(Analysis, Some(5), Some("▲７六歩"))]
    );
}

#[test]
fn the_example_of_the_shogi_gui_manual_is_read_and_its_values_are_formatted() {
    // ShogiGUI のマニュアル「コメント（思考）ウインドウ」の例の頭の部分。
    let line = "*対局 候補1 時間 00:01.0 深さ 10/17 ノード数 49691 評価値 34 読み筋 △３四歩(33) ▲６八飛(28)";
    let expected = shogi_gui("対局", Some(34), Some("△３四歩(33) ▲６八飛(28)"));
    assert_eq!(
        parse_shogi_gui_evaluations(line),
        std::slice::from_ref(&expected)
    );
    assert_eq!(
        format_shogi_gui_evaluation(&expected),
        "*対局 評価値 34 読み筋 △３四歩(33) ▲６八飛(28)"
    );
}

#[test]
fn shogi_gui_lines_seen_in_other_software_are_read_in_order() {
    // ShogiHome のテストが持つ ShogiGUI と棋神アナリティクスの行の形。
    let comment = "*解析 0 △ 候補1 時間 00:00.0 深さ 32 ノード数 1 評価値 0 読み筋 △３三角(22) \n\
                   *解析 0  候補2 時間 00:00.0 深さ 32 ノード数 1 評価値 -5 読み筋 ▲２四歩打  △同　歩(23) \n\
                   *対局 読み筋 △３八飛成(78) ▲３七歩打\n\
                   *対局 深さ 15 評価値 30000\n\
                   * Engine suisho Version Suisho5/YaneuraOu-V7.50 候補1 深さ 13/19 ノード数 596119 評価値 -47 読み筋 △７四金(63) ▲５五歩(56)";
    assert_eq!(
        parse_shogi_gui_evaluations(comment),
        [
            shogi_gui("解析", Some(0), Some("△３三角(22)")),
            shogi_gui("解析", Some(-5), Some("▲２四歩打 △同　歩(23)")),
            shogi_gui("対局", None, Some("△３八飛成(78) ▲３七歩打")),
            shogi_gui("対局", Some(30000), None),
            shogi_gui("", Some(-47), Some("△７四金(63) ▲５五歩(56)")),
        ]
    );
}

#[test]
fn a_formatted_shogi_gui_line_is_written_to_a_kif_and_a_ki2_and_read_back() {
    let written = [
        shogi_gui("解析", Some(-120), Some("△３四歩(33) ▲２六歩(27)")),
        shogi_gui("対局", None, Some("△８四歩(83)")),
        shogi_gui("対局", Some(15), None),
    ];
    let comment: Vec<String> = written.iter().map(format_shogi_gui_evaluation).collect();
    let record = record_with_first_move_comment(&comment.join("\n"));

    let kif = export_kif(&record, &KifExportOptions::default());
    assert!(
        kif.contains("\n**解析 評価値 -120 読み筋 △３四歩(33) ▲２六歩(27)\n"),
        "{kif}"
    );
    let ki2 = export_ki2(&record, &Ki2ExportOptions::default());
    for read_back in [
        import_kif(&kif).unwrap().record,
        import_ki2(&ki2).unwrap().record,
    ] {
        assert_eq!(
            parse_shogi_gui_evaluations(&first_move_comment(&read_back)),
            written
        );
    }
}

#[test]
fn a_shogi_gui_line_that_is_not_well_formed_is_not_read() {
    let comments = [
        "",
        "対局 評価値 34",
        "*対局",
        "*対局評価値 34",
        "*対局 深さ 10 ノード数 100",
        "*対局 評価値",
        "*対局 評価値 abc",
        "*対局 評価値 abc 読み筋 △３四歩(33)",
        "*対局 評価値 12.5",
        "*対局 評価値 1 評価値 2",
        "*対局 評価値 3 読み筋",
        "*対局 読み筋 ",
        "*対局 読み筋 ７六歩(77)",
        "*対局 評価値 3 読み筋 △３四歩(33) 時間",
        "*評価値=80",
        "#評価値=80",
        "* 30 +7776FU -3334FU",
    ];
    for comment in comments {
        assert_eq!(parse_shogi_gui_evaluations(comment), [], "{comment:?}");
    }
}

#[test]
fn the_three_readers_read_only_their_own_lines() {
    let comment = "* 30 +7776FU\n#評価値=92\n*対局 評価値 34";
    assert_eq!(parse_csa_evaluation(comment).map(|e| e.score), Some(30));
    assert_eq!(
        parse_shogi_home_evaluations(comment),
        [shogi_home(Analysis, Some(92), None)]
    );
    assert_eq!(
        parse_shogi_gui_evaluations(comment),
        [shogi_gui("対局", Some(34), None)]
    );
}
