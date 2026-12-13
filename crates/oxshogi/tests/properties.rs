//! 性質のテスト。乱数で作った局面と棋譜の木で、どの入力でも成り立つ性質をテストする。正解の値を要らない性質だけを
//! 置くので、tsshogi と同じ結果かは見ない（それは差分テスト）。
//!
//! 種は固定し、毎回同じ入力を流す。種を変えて長く回すのは手元で、`PROPTEST_RNG_SEED` と `PROPTEST_CASES` を渡す。
//! 反例が見つかったら、名前のある例のテストとしてこのファイルに足す。

use oxshogi::{
    any_special_move, color_to_sfen, csa_special_move_name, export_jkf_string, import_jkf_string,
    kakinoki_to_metadata_key, metadata_key_to_kakinoki, number_to_kanji, parse_sfen_color,
    piece_type_to_sfen, piece_type_to_string_for_board, piece_type_to_string_for_move,
    special_move, special_move_by_name, string_to_number, string_to_piece_type, Color,
    DoMoveOption, InitialPositionType, JkfSpecial, Move, MoveFrom, MoveOrSpecialMove, NodeId,
    Piece, Position, Record, RecordMetadataKey, SpecialMove, SpecialMoveType, Square,
    HAND_PIECE_TYPES, PIECE_TYPES,
};
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

/// 必須の検査で使う種。変えると入力が全部変わる。
const SEED: u64 = 0x6f78_7368_6f67_6931;

/// 種と件数を固定し、反例をファイルに残さない設定。環境変数で種か件数を渡したときは、それを使う。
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
            RngSeed::Fixed(SEED)
        },
        failure_persistence: None,
        ..from_env
    }
}

/// 乱数で進める開始局面。平手と駒落ちの全部と、双玉の詰将棋。駒の無い盤と、先手が駒を持たない詰将棋は、合法手が無いので除く。
const STARTS: [InitialPositionType; 12] = [
    InitialPositionType::Standard,
    InitialPositionType::HandicapLance,
    InitialPositionType::HandicapRightLance,
    InitialPositionType::HandicapBishop,
    InitialPositionType::HandicapRook,
    InitialPositionType::HandicapRookLance,
    InitialPositionType::Handicap2Pieces,
    InitialPositionType::Handicap4Pieces,
    InitialPositionType::Handicap6Pieces,
    InitialPositionType::Handicap8Pieces,
    InitialPositionType::Handicap10Pieces,
    InitialPositionType::TsumeShogi2Kings,
];

fn start() -> impl Strategy<Value = Position> {
    proptest::sample::select(&STARTS[..]).prop_map(|kind| {
        let mut position = Position::new();
        position.reset(kind);
        position
    })
}

/// 合法手の一覧を USI の文字列で並べ替える。一覧の順を変える変更で、同じ種から別の局面が作られないようにする。
fn sorted_legal_moves(position: &Position) -> Vec<Move> {
    let mut legal = position.list_legal_moves();
    legal.sort_by_cached_key(|played| played.usi());
    legal
}

/// `picks` の数で合法手を選んで、`position` を進める。指した手を順に返す。手が無くなったら止める。
fn walk(position: &mut Position, picks: &[u16]) -> Vec<Move> {
    let mut played = Vec::new();
    for &pick in picks {
        let legal = sorted_legal_moves(position);
        let Some(&chosen) = legal.get(usize::from(pick) % legal.len().max(1)) else {
            break;
        };
        assert!(position.do_move(chosen, DoMoveOption::default()));
        played.push(chosen);
    }
    played
}

/// 盤の中の升から動かす手と、持ち駒を盤の中の升へ打つ手の、移動元と移動先と成るかの全部。
fn every_candidate() -> impl Iterator<Item = (MoveFrom, Square, bool)> {
    let froms = Square::ALL
        .into_iter()
        .map(MoveFrom::Square)
        .chain(HAND_PIECE_TYPES.into_iter().map(MoveFrom::Drop));
    froms.flat_map(|from| {
        Square::ALL
            .into_iter()
            .flat_map(move |to| [false, true].map(|promote| (from, to, promote)))
    })
}

proptest! {
    #![proptest_config(config(64))]

    // 要件 16: 進めた局面のどれも、SFEN に書いて読むと同じ局面になる。指した手を逆に戻すと開始局面に戻る。
    #[test]
    fn walked_positions_survive_sfen_and_undo_back_to_the_start(
        initial in start(),
        picks in proptest::collection::vec(any::<u16>(), 0..160),
    ) {
        let mut position = initial.clone();
        let mut played = Vec::new();
        for pick in picks {
            prop_assert_eq!(Position::from_sfen(&position.sfen()), Some(position.clone()));
            played.extend(walk(&mut position, &[pick]));
        }
        prop_assert_eq!(Position::from_sfen(&position.sfen()), Some(position.clone()));
        for undone in played.iter().rev() {
            position.undo_move(*undone);
        }
        prop_assert_eq!(position, initial);
    }

    // 一覧の手は全部合法で、盤の中の升の組と持ち駒から作れる手の全部で「一覧にある」と「合法」が一致する。盤の外の升を
    // 移動元にした手は tsshogi も合法とするので、ここでは作らない。
    #[test]
    fn a_move_is_listed_exactly_when_it_is_valid(
        initial in start(),
        picks in proptest::collection::vec(any::<u16>(), 0..80),
    ) {
        let mut position = initial;
        walk(&mut position, &picks);
        let legal = position.list_legal_moves();
        for listed in &legal {
            prop_assert!(position.is_valid_move(*listed), "{} {}", listed.usi(), position.sfen());
        }
        for (from, to, promote) in every_candidate() {
            let Some(created) = position.create_move(from, to) else { continue };
            let created = if promote { created.with_promote() } else { created };
            prop_assert_eq!(
                position.is_valid_move(created),
                legal.contains(&created),
                "{} {}", created.usi(), position.sfen()
            );
        }
    }
}

/// 木に足す1つの操作。どのノードの後に、何を足し、足したノードに何を付けるか。
#[derive(Debug, Clone)]
struct Append {
    node_pick: u16,
    move_pick: u16,
    special: Option<SpecialMove>,
    comment: Option<String>,
    elapsed_ms: Option<f64>,
}

const SPECIAL_MOVE_TYPES: [SpecialMoveType; 16] = [
    SpecialMoveType::Start,
    SpecialMoveType::Interrupt,
    SpecialMoveType::Resign,
    SpecialMoveType::MaxMoves,
    SpecialMoveType::Impass,
    SpecialMoveType::Draw,
    SpecialMoveType::RepetitionDraw,
    SpecialMoveType::Mate,
    SpecialMoveType::NoMate,
    SpecialMoveType::Timeout,
    SpecialMoveType::FoulWin,
    SpecialMoveType::FoulLose,
    SpecialMoveType::EnteringOfKing,
    SpecialMoveType::WinByDefault,
    SpecialMoveType::LoseByDefault,
    SpecialMoveType::Try,
];

/// 木に足す特殊な手の種類。CSA の語の無いもの（開始・不戦勝・不戦敗・トライ）は除く。JKF の書き手は tsshogi と同じく
/// そこで書くのをやめ、分岐の先頭にあると空の分岐（`[]`）を書く。読み直すと空の分岐は消え、2回目には書かれない。
const WRITABLE_SPECIAL_MOVE_TYPES: [SpecialMoveType; 12] = [
    SpecialMoveType::Interrupt,
    SpecialMoveType::Resign,
    SpecialMoveType::MaxMoves,
    SpecialMoveType::Impass,
    SpecialMoveType::Draw,
    SpecialMoveType::RepetitionDraw,
    SpecialMoveType::Mate,
    SpecialMoveType::NoMate,
    SpecialMoveType::Timeout,
    SpecialMoveType::FoulWin,
    SpecialMoveType::FoulLose,
    SpecialMoveType::EnteringOfKing,
];

fn special() -> impl Strategy<Value = SpecialMove> {
    prop_oneof![
        4 => proptest::sample::select(&WRITABLE_SPECIAL_MOVE_TYPES[..]).prop_map(|kind| special_move(kind).into()),
        // 名前が空の特殊な手は除く。書き手は `"special": ""` と書き、読み手は tsshogi と同じく空の語を読まないので、
        // そのコメントと時間が1つ前のノードに付く。
        1 => "[A-Z_+\\-]{1,12}|封じ手|\\PC{1,6}".prop_map(|name| any_special_move(name).into()),
    ]
}

fn append() -> impl Strategy<Value = Append> {
    (
        any::<u16>(),
        any::<u16>(),
        proptest::option::weighted(0.15, special()),
        // 空白だけのコメントは、tsshogi と同じく `[""]` と書き、読み直すと空のコメントになって2回目には書かれない。
        proptest::option::weighted(
            0.3,
            "[あい*#&\n\r\t 　a-z]{0,12}|\\PC{0,8}"
                .prop_filter("空白だけのコメント", |comment| {
                    !comment.trim().is_empty()
                }),
        ),
        // JKF の時間は秒まで。秒の端数があると、1回目に書く合計（端数ごと足してから切り捨てる）と、読み直した後の
        // 合計（切り捨てた秒を足す）が違う。tsshogi も同じ書き方をする。
        proptest::option::weighted(
            0.3,
            (0u32..10_000_000).prop_map(|seconds| f64::from(seconds) * 1000.0),
        ),
    )
        .prop_map(
            |(node_pick, move_pick, special, comment, elapsed_ms)| Append {
                node_pick,
                move_pick,
                special,
                comment,
                elapsed_ms,
            },
        )
}

fn build_tree(initial: Position, appends: &[Append]) -> Record {
    let mut record = Record::new(initial);
    for step in appends {
        let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
        let id = ids[usize::from(step.node_pick) % ids.len()];
        let path = record.node(id).expect("いま並べたノード").path();
        let position = record.position_at(&path).expect("いま引いた位置");
        let legal = sorted_legal_moves(&position);
        let recorded: MoveOrSpecialMove = match (&step.special, legal.is_empty()) {
            (Some(special), _) => special.clone().into(),
            (None, true) => SpecialMove::from(special_move(SpecialMoveType::Resign)).into(),
            (None, false) => legal[usize::from(step.move_pick) % legal.len()].into(),
        };
        let Some(added) = record.append_after(id, recorded, DoMoveOption::default()) else {
            continue;
        };
        let mut node = record.node_mut(added).expect("いま足したノード");
        if let Some(comment) = &step.comment {
            node.set_comment(comment.clone());
        }
        if let Some(elapsed_ms) = step.elapsed_ms {
            node.set_elapsed_ms(elapsed_ms);
        }
    }
    record
}

proptest! {
    #![proptest_config(config(64))]

    // 要件 4: 乱数で分岐・特殊な手・コメント・消費時間を付けた木を JKF に書いて読み、もう一度書くと同じ文字列になる。
    #[test]
    fn a_random_tree_writes_the_same_jkf_after_a_round_trip(
        initial in start(),
        appends in proptest::collection::vec(append(), 0..120),
    ) {
        let record = build_tree(initial, &appends);
        let once = export_jkf_string(&record);
        let back = import_jkf_string(&once).map_err(|e| TestCaseError::fail(format!("{e}: {once}")))?;
        prop_assert_eq!(&once, &export_jkf_string(&back));
    }

    // 表に無い語は、その語を名前にして持ち、同じ語に書く。
    #[test]
    fn an_unknown_jkf_special_name_reads_back_as_itself(name in "\\PC{0,16}") {
        let special = JkfSpecial::from_name(&name);
        prop_assert_eq!(special.name(), name.as_str());
    }
}

// 木の性質の反例。書き手は名前が空の特殊な手を `"special": ""` と書き、読み手は tsshogi と同じく空の語を読まないので、
// 読み直すとそのコメントが1つ前の手に付く。KI2 の `まで` だけの行からも作られる。tsshogi は名前だけの特殊な手を書かない。
#[test]
#[ignore = "名前が空の特殊な手を JKF に書く不具合（#96）が直るまで落ちる"]
fn an_empty_named_special_move_keeps_its_comment_after_a_jkf_round_trip() {
    let mut position = Position::new();
    position.reset(InitialPositionType::Standard);
    let first = position.create_move_by_usi("7g7f").expect("7六歩は作れる");
    let mut record = Record::new(position);
    let root = record.iter().next().expect("根のノード").id();
    let played = record
        .append_after(
            root,
            MoveOrSpecialMove::from(first),
            DoMoveOption::default(),
        )
        .expect("7六歩は指せる");
    let ended = record
        .append_after(
            played,
            SpecialMove::from(any_special_move("")),
            DoMoveOption::default(),
        )
        .expect("特殊な手は足せる");
    record
        .node_mut(ended)
        .expect("いま足したノード")
        .set_comment("終局のコメント".to_string());
    let once = export_jkf_string(&record);
    let back = import_jkf_string(&once).expect("書いた JKF は読める");
    assert_eq!(export_jkf_string(&back), once);
}

// 語の表: 値から語にして戻すと同じ値になる。値の種類が少ないので、乱数ではなく全部の値で見る。

const JKF_SPECIALS: [JkfSpecial; 16] = [
    JkfSpecial::Toryo,
    JkfSpecial::Chudan,
    JkfSpecial::Sennichite,
    JkfSpecial::TimeUp,
    JkfSpecial::IllegalMove,
    JkfSpecial::BlackIllegalAction,
    JkfSpecial::WhiteIllegalAction,
    JkfSpecial::Jishogi,
    JkfSpecial::Kachi,
    JkfSpecial::Hikiwake,
    JkfSpecial::MaxMoves,
    JkfSpecial::Matta,
    JkfSpecial::Tsumi,
    JkfSpecial::Fuzumi,
    JkfSpecial::Error,
    JkfSpecial::Fuujite,
];

// 値を足すとこの `match` がコンパイルで落ち、上の表に足す所を知らせる。表と `match` は結び付いていないので、表に足すのは手で。
#[allow(dead_code)]
fn every_jkf_special_is_listed(special: &JkfSpecial) {
    use JkfSpecial::*;
    match special {
        Toryo | Chudan | Sennichite | TimeUp | IllegalMove | BlackIllegalAction
        | WhiteIllegalAction | Jishogi | Kachi | Hikiwake | MaxMoves | Matta | Tsumi | Fuzumi
        | Error | Fuujite | Other(_) => {}
    }
}

#[test]
fn jkf_special_names_read_back_as_the_same_special() {
    for special in JKF_SPECIALS {
        assert_eq!(JkfSpecial::from_name(special.name()), special);
    }
}

const METADATA_KEYS: [RecordMetadataKey; 33] = {
    use RecordMetadataKey::*;
    [
        Title,
        BlackName,
        WhiteName,
        ShitateName,
        UwateName,
        BlackShortName,
        WhiteShortName,
        StartDatetime,
        EndDatetime,
        Date,
        Tournament,
        Strategy,
        TimeLimit,
        BlackTimeLimit,
        WhiteTimeLimit,
        Byoyomi,
        TimeSpent,
        MaxMoves,
        Jishogi,
        Place,
        PostedOn,
        Note,
        Scorekeeper,
        OpusNo,
        OpusName,
        Author,
        PublishedBy,
        PublishedAt,
        Source,
        Length,
        Integrity,
        Category,
        Award,
    ]
};

#[allow(dead_code)]
fn every_metadata_key_is_listed(key: RecordMetadataKey) {
    use RecordMetadataKey::*;
    match key {
        Title | BlackName | WhiteName | ShitateName | UwateName | BlackShortName
        | WhiteShortName | StartDatetime | EndDatetime | Date | Tournament | Strategy
        | TimeLimit | BlackTimeLimit | WhiteTimeLimit | Byoyomi | TimeSpent | MaxMoves
        | Jishogi | Place | PostedOn | Note | Scorekeeper | OpusNo | OpusName | Author
        | PublishedBy | PublishedAt | Source | Length | Integrity | Category | Award => {}
    }
}

#[test]
fn kakinoki_metadata_words_read_back_as_the_same_key() {
    for key in METADATA_KEYS {
        assert_eq!(
            kakinoki_to_metadata_key(metadata_key_to_kakinoki(key)),
            Some(key)
        );
    }
}

#[allow(dead_code)]
fn every_special_move_type_is_listed(kind: SpecialMoveType) {
    use SpecialMoveType::*;
    match kind {
        Start | Interrupt | Resign | MaxMoves | Impass | Draw | RepetitionDraw | Mate | NoMate
        | Timeout | FoulWin | FoulLose | EnteringOfKing | WinByDefault | LoseByDefault | Try => {}
    }
}

#[test]
fn csa_special_move_words_read_back_as_the_same_special_move() {
    for kind in SPECIAL_MOVE_TYPES {
        for color in [Color::Black, Color::White] {
            let special: SpecialMove = special_move(kind).into();
            if let Some(name) = csa_special_move_name(&special, color) {
                assert_eq!(
                    special_move_by_name(name, color),
                    special,
                    "{name} {color:?}"
                );
            }
        }
    }
}

#[test]
fn sfen_letters_read_back_as_the_same_color_and_piece() {
    for color in [Color::Black, Color::White] {
        assert_eq!(parse_sfen_color(color_to_sfen(color)), color);
        for kind in PIECE_TYPES {
            let piece = Piece::new(color, kind);
            assert_eq!(Piece::from_sfen(piece.sfen()), Some(piece));
        }
    }
    for kind in PIECE_TYPES {
        assert_eq!(
            Piece::from_sfen(piece_type_to_sfen(kind)),
            Some(Piece::new(Color::Black, kind))
        );
    }
}

#[test]
fn notation_words_read_back_as_the_same_number_and_piece_type() {
    for n in 1..=18 {
        assert_eq!(number_to_kanji(n).and_then(string_to_number), Some(n));
    }
    for kind in PIECE_TYPES {
        assert_eq!(
            string_to_piece_type(piece_type_to_string_for_move(kind)),
            Some(kind)
        );
        assert_eq!(
            string_to_piece_type(piece_type_to_string_for_board(kind)),
            Some(kind)
        );
    }
}

#[test]
fn usi_squares_read_back_as_the_same_square() {
    for square in Square::ALL {
        assert_eq!(Square::from_usi(&square.usi()), Some(square));
    }
}
