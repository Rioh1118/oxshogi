//! 性質のテスト。乱数で作った局面と棋譜の木で、どの入力でも成り立つ性質をテストする。期待値を要らない性質だけを
//! 置く。決まった入力の結果は、回帰のテスト（`tests/subjects.rs`、`tests/calls/`）が期待値と比べる。
//!
//! 種は固定し、毎回同じ入力を流す（`support/config.rs`）。
//! 反例が見つかったら、名前のある例のテストとしてこのファイルに足す。

use oxshogi::__private::{
    any_special_move, color_to_sfen, csa_special_move_name, number_to_kanji, parse_sfen_color,
    piece_type_to_sfen, piece_type_to_string_for_move, reverse_color, special_move,
    special_move_by_name, string_to_number, string_to_piece_type, PIECE_TYPES,
};
use oxshogi::{
    export_jkf_string, import_jkf_string, kakinoki_to_metadata_key, metadata_key_to_kakinoki,
    piece_type_to_string_for_board, Color, DoMoveOption, ElapsedTotals, InitialPositionType,
    JkfSpecial, Move, MoveFrom, MoveOrSpecialMove, Node, NodeId, Piece, Position, Record,
    RecordCursor, RecordEditError, RecordMetadataKey, SpecialMove, SpecialMoveType, Square,
    HAND_PIECE_TYPES,
};
use proptest::prelude::*;

#[path = "support/config.rs"]
mod config;
use config::config;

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
    // 移動元にした手は `is_valid_move` が合法とするので、ここでは作らない。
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

/// 木に足す特殊な手の種類。JKF に語の無いもの（開始・トライ）は除く。JKF の書き手は
/// そこで書くのをやめ、分岐の先頭にあると空の分岐（`[]`）を書く。読み直すと空の分岐は消え、2回目には書かれない。
const WRITABLE_SPECIAL_MOVE_TYPES: [SpecialMoveType; 14] = [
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
];

fn special() -> impl Strategy<Value = SpecialMove> {
    prop_oneof![
        4 => proptest::sample::select(&WRITABLE_SPECIAL_MOVE_TYPES[..]).prop_map(|kind| special_move(kind).into()),
        1 => "[A-Z_+\\-]{1,12}|封じ手|\\PC{1,6}".prop_map(|name| any_special_move(name).into()),
        // KI2 の `まで` だけの行から作られる。
        1 => Just(any_special_move("").into()),
    ]
}

fn append() -> impl Strategy<Value = Append> {
    (
        any::<u16>(),
        any::<u16>(),
        proptest::option::weighted(0.15, special()),
        // 空白だけのコメントは、`[""]` と書き、読み直すと空のコメントになって2回目には書かれない。
        proptest::option::weighted(
            0.3,
            "[あい*#&\n\r\t 　a-z]{0,12}|\\PC{0,8}"
                .prop_filter("空白だけのコメント", |comment| {
                    !comment.trim().is_empty()
                }),
        ),
        // JKF の時間は秒まで。秒の端数があると、1回目に書く合計（端数ごと足してから切り捨てる）と、読み直した後の
        // 合計（切り捨てた秒を足す）が違う。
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
    append_steps(&mut record, appends);
    record
}

/// 分岐の中に分岐を `fork_depth` 段まで入れてから、`appends` を足した木と、入れた段の数。
///
/// 各手数で、1つ目の子は合法手の一覧の先頭の手で終わり、2つ目の子（分岐）が `picks` で選んだ手で続く。JKF では、分岐の手順の
/// 2つ目の要素が次の分岐を持ち、分岐1段が入れ子1段になる。合法手が2つ無くなったら、そこで止める。
fn build_nested_tree(
    initial: Position,
    fork_depth: usize,
    picks: &[u16],
    appends: &[Append],
) -> (Record, usize) {
    let mut position = initial.clone();
    let mut record = Record::new(initial);
    let mut at = record.iter().next().expect("ルートのノード").id();
    let mut nested = 0;
    for &pick in picks.iter().cycle().take(fork_depth) {
        let legal = sorted_legal_moves(&position);
        let Some((&ending, continuing)) = legal.split_first().filter(|(_, rest)| !rest.is_empty())
        else {
            break;
        };
        let continuing = continuing[usize::from(pick) % continuing.len()];
        record
            .append_after(at, ending, DoMoveOption::default())
            .expect("合法手は足せる");
        at = record
            .append_after(at, continuing, DoMoveOption::default())
            .expect("合法手は分岐に足せる");
        assert!(position.do_move(continuing, DoMoveOption::default()));
        nested += 1;
    }
    append_steps(&mut record, appends);
    (record, nested)
}

fn append_steps(record: &mut Record, appends: &[Append]) {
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

    // 要件 17: 分岐の入れ子が serde_json の上限（分岐 40 段）より深い木も、JKF に書いて読み、もう一度書くと同じ文字列になる。
    #[test]
    fn a_random_tree_with_deep_forks_writes_the_same_jkf_after_a_round_trip(
        initial in start(),
        fork_depth in 41usize..=80,
        picks in proptest::collection::vec(any::<u16>(), 1..16),
        appends in proptest::collection::vec(append(), 0..40),
    ) {
        let (record, nested) = build_nested_tree(initial, fork_depth, &picks, &appends);
        prop_assume!(nested == fork_depth, "合法手が尽きて {} 段で止まった", nested);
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

/// 合計の消費時間を、ノードごとに2つ前ずつ開始局面まで遡り、ルートに近い方から足して求める。テストの中の写しで、
/// `ElapsedTotals` と `Node::total_elapsed_ms` が足す順を変えていないことを見る。
fn summed_from_the_start(node: Node<'_>) -> f64 {
    let mut same_side = vec![node.elapsed_ms()];
    let mut at = node;
    while let Some(before) = at.prev().and_then(|parent| parent.prev()) {
        same_side.push(before.elapsed_ms());
        at = before;
    }
    same_side
        .into_iter()
        .rev()
        .reduce(|total, elapsed_ms| elapsed_ms + total)
        .unwrap_or_default()
}

/// 足す順で和が変わる値（大きさの違う数、-0、無限、NaN）を混ぜた消費時間。
fn any_elapsed_ms() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(-0.0),
        Just(0.0),
        Just(f64::INFINITY),
        Just(f64::NAN),
        (0u32..10_000_000).prop_map(|seconds| f64::from(seconds) * 1000.0),
        any::<f64>(),
        (-1e3f64..1e3),
        (1e15f64..1e17),
    ]
}

fn shuffled(ids: &[NodeId], seed: u64) -> Vec<NodeId> {
    let mut shuffled = ids.to_vec();
    let mut state = seed;
    for i in (1..shuffled.len()).rev() {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        shuffled.swap(i, (state >> 33) as usize % (i + 1));
    }
    shuffled
}

proptest! {
    #![proptest_config(config(64))]

    // 合計の消費時間は、どの順で引いても、開始局面から足した値とビットで同じ。木の順（親が先）、逆の順（子が先）、
    // 乱数の順で、`ElapsedTotals` と `Node::total_elapsed_ms`・`Node::time_text` を比べる。
    #[test]
    fn elapsed_totals_are_the_sums_from_the_start_in_any_order(
        initial in start(),
        appends in proptest::collection::vec(append(), 1..120),
        elapsed in proptest::collection::vec(any_elapsed_ms(), 1..200),
        seed in any::<u64>(),
    ) {
        let mut record = build_tree(initial, &appends);
        let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
        for (id, elapsed_ms) in ids.iter().zip(elapsed.iter().cycle()) {
            record.node_mut(*id).expect("いま並べたノード").set_elapsed_ms(*elapsed_ms);
        }
        let reversed: Vec<NodeId> = ids.iter().rev().copied().collect();
        for order in [ids.clone(), reversed, shuffled(&ids, seed)] {
            let mut totals = ElapsedTotals::new(&record);
            for id in order {
                let node = record.node(id).expect("いま並べたノード");
                let expected = summed_from_the_start(node);
                prop_assert_eq!(totals.total_elapsed_ms(node).to_bits(), expected.to_bits());
                prop_assert_eq!(node.total_elapsed_ms().to_bits(), expected.to_bits());
                prop_assert_eq!(totals.time_text(node), node.time_text());
            }
        }
    }

    // 消費時間を書き換えた別の版のノードを渡しても、覚えた合計を使わず、その版の合計を返す。
    #[test]
    fn elapsed_totals_do_not_reuse_totals_of_another_version(
        initial in start(),
        appends in proptest::collection::vec(append(), 1..60),
        elapsed in proptest::collection::vec(any_elapsed_ms(), 1..60),
    ) {
        let record = build_tree(initial, &appends);
        let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
        let mut edited = record.clone();
        for (id, elapsed_ms) in ids.iter().zip(elapsed.iter().cycle()) {
            edited.node_mut(*id).expect("複製した版のノード").set_elapsed_ms(*elapsed_ms);
        }
        let mut totals = ElapsedTotals::new(&record);
        for id in &ids {
            totals.total_elapsed_ms(record.node(*id).expect("元の版のノード"));
        }
        // 深いノードから引き、遡る先がどれも元の版の合計を覚えている状態で比べる。
        for id in ids.iter().rev() {
            let node = edited.node(*id).expect("複製した版のノード");
            prop_assert_eq!(totals.total_elapsed_ms(node).to_bits(), summed_from_the_start(node).to_bits());
        }
    }
}

proptest! {
    #![proptest_config(config(64))]

    // 手を足す所が直前に足したノードの子孫でも、別の分岐でも、複製した版でも、足したノードの王手と次の手番は、
    // 開始局面から指し直した局面と同じ。
    #[test]
    fn an_appended_node_has_the_check_and_turn_of_the_position_replayed_from_the_start(
        initial in start(),
        appends in proptest::collection::vec(append(), 1..120),
        chunk in 1usize..8,
    ) {
        let mut record = Record::new(initial);
        for steps in appends.chunks(chunk) {
            let mut next = record.clone();
            append_steps(&mut next, steps);
            record = next;
        }
        for node in record.iter() {
            let position = node.position();
            let is_move = matches!(node.recorded_move(), MoveOrSpecialMove::Move(_));
            prop_assert_eq!(node.is_check(), is_move && position.is_checked());
            prop_assert_eq!(node.next_color(), position.color());
        }
    }
}

/// 木の形。ノードごとに (ノード, 前のノード, 手) を、木の順に並べる。
fn tree_shape(record: &Record) -> Vec<(NodeId, Option<NodeId>, MoveOrSpecialMove)> {
    record
        .iter()
        .map(|node| {
            (
                node.id(),
                node.prev().map(|prev| prev.id()),
                node.recorded_move().clone(),
            )
        })
        .collect()
}

proptest! {
    #![proptest_config(config(64))]

    // どのノードでも、分岐の行は兄弟の全部で、行の局面と表示の文字列はノードごとに開始局面から指し直した値と同じ。
    #[test]
    fn the_branches_at_any_node_match_each_sibling_replayed_from_the_start(
        initial in start(),
        appends in proptest::collection::vec(append(), 0..80),
    ) {
        let record = build_tree(initial, &appends);
        for node in record.iter() {
            let siblings: Vec<Node<'_>> = match node.prev() {
                Some(parent) => std::iter::successors(parent.next(), Node::branch).collect(),
                None => vec![node],
            };
            let rows: Vec<_> = record.branches_at(node.id()).expect("版にあるノード").collect();
            prop_assert_eq!(rows.len(), siblings.len());
            for (row, sibling) in rows.iter().zip(&siblings) {
                prop_assert_eq!(row.node().id(), sibling.id());
                prop_assert_eq!(row.position(), &sibling.position());
                prop_assert_eq!(row.display_text(), sibling.display_text());
            }
        }
    }

    // どのノードを消しても、そのノードと後ろの手だけが消え、残りのノードは前のノードと手と木の順を変えない。消えた手の数は
    // 数えた数と同じ。開始局面のノードを消すと開始局面だけが残り、手が無ければ消せない。
    #[test]
    fn removing_any_node_removes_exactly_that_node_and_the_moves_after_it(
        initial in start(),
        appends in proptest::collection::vec(append(), 0..80),
    ) {
        let record = build_tree(initial, &appends);
        let shape = tree_shape(&record);
        for node in record.iter() {
            let kept: Vec<_> = record
                .iter()
                .zip(&shape)
                .filter(|(kept, _)| {
                    kept.prev().is_none()
                        || !std::iter::successors(Some(*kept), Node::prev).any(|at| at.id() == node.id())
                })
                .map(|(_, row)| row.clone())
                .collect();
            let mut edited = record.clone();
            match edited.remove_node(node.id()) {
                Ok(()) => prop_assert_eq!(tree_shape(&edited), kept.clone()),
                Err(error) => {
                    prop_assert_eq!(error, RecordEditError::NoNextMove);
                    prop_assert_eq!(shape.len(), 1);
                }
            }
            prop_assert_eq!(record.count_subtree(node.id()), Some(shape.len() - kept.len()));
        }
    }
}

/// カーソルの操作1つ。添字は、その時の木のノードやしおりの数で割って選ぶ。
#[derive(Debug, Clone)]
enum CursorStep {
    Back,
    Forward,
    Goto(u16),
    GotoNode(u16),
    SwitchBranch(u8),
    Reset,
    JumpToBookmark(u8),
}

fn cursor_step() -> impl Strategy<Value = CursorStep> {
    prop_oneof![
        3 => Just(CursorStep::Back),
        4 => Just(CursorStep::Forward),
        2 => (0u16..200).prop_map(CursorStep::Goto),
        2 => any::<u16>().prop_map(CursorStep::GotoNode),
        3 => (0u8..5).prop_map(CursorStep::SwitchBranch),
        1 => Just(CursorStep::Reset),
        1 => any::<u8>().prop_map(CursorStep::JumpToBookmark),
    ]
}

proptest! {
    #![proptest_config(config(64))]

    // 乱数の木で乱数の操作を流しても、今のノードは版の中にあり、今の手順は開始局面から今のノードを通り、
    // 選んでいる分岐を末端まで辿る。確認を通る手だけの木なので、今の局面は今のノードの局面と同じ。
    #[test]
    fn a_cursor_stays_on_a_line_through_its_current_node(
        initial in start(),
        appends in proptest::collection::vec(append(), 0..80),
        bookmarks in proptest::collection::vec(any::<u16>(), 0..4),
        steps in proptest::collection::vec(cursor_step(), 0..120),
    ) {
        let mut record = build_tree(initial, &appends);
        let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
        for (at, pick) in bookmarks.iter().enumerate() {
            let id = ids[usize::from(*pick) % ids.len()];
            record.node_mut(id).expect("いま並べたノード").set_bookmark(format!("しおり{at}"));
        }
        let mut cursor = RecordCursor::new(&record);
        for step in &steps {
            match step {
                CursorStep::Back => { cursor.go_back(&record); }
                CursorStep::Forward => { cursor.go_forward(&record); }
                CursorStep::Goto(ply) => { cursor.goto(&record, usize::from(*ply)); }
                CursorStep::GotoNode(pick) => {
                    prop_assert!(cursor.goto_node(&record, ids[usize::from(*pick) % ids.len()]));
                }
                CursorStep::SwitchBranch(index) => { cursor.switch_branch_by_index(&record, usize::from(*index)); }
                CursorStep::Reset => prop_assert!(cursor.reset_all_branch_selection(&record)),
                CursorStep::JumpToBookmark(pick) => {
                    cursor.jump_to_bookmark(&record, &format!("しおり{}", pick % 5));
                }
            }
            let current = record.node(cursor.current());
            prop_assert!(current.is_some(), "今のノードが版に無い: {:?}", step);
            let current = current.expect("いま確かめた");
            let moves = cursor.moves(&record).expect("今のノードは版にある");
            prop_assert_eq!(moves.first().map(|node| node.id()), Some(record.first().id()));
            prop_assert_eq!(moves.get(current.ply()).map(|node| node.id()), Some(current.id()));
            for pair in moves.windows(2) {
                prop_assert_eq!(pair[1].prev().map(|node| node.id()), Some(pair[0].id()));
                prop_assert!(cursor.is_active_branch(pair[1]));
            }
            let last = moves.last().expect("開始局面のノードがある");
            prop_assert!(last.next().is_none());
            prop_assert_eq!(cursor.length(&record), Some(last.ply()));
            let before: Vec<NodeId> = cursor.moves_before(&record).expect("今のノードは版にある").iter().map(|node| node.id()).collect();
            let head: Vec<NodeId> = moves[..=current.ply()].iter().map(|node| node.id()).collect();
            prop_assert_eq!(before, head);
            prop_assert_eq!(cursor.position(), &current.position());
        }
    }
}

/// 同じ局面に戻りやすい開始局面。玉だけ、玉と飛（先手が王手をかけられる）、平手。
const REPEATING_STARTS: [&str; 3] = [
    "4k4/9/9/9/9/9/9/9/4K4 b - 1",
    "8k/6R2/9/9/9/9/9/9/K8 b - 1",
    "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1",
];

/// 千日手の回数を動かす操作1つ。手を足す操作は、合法手を USI で並べた一覧から選ぶか、王手になる合法手から選ぶか、
/// 2手前に動かした駒を戻す。
#[derive(Debug, Clone)]
enum RepetitionStep {
    Cursor(CursorStep),
    Append(u16),
    Check(u16),
    Return,
    Special,
    RemoveCurrent,
    RemoveNext,
    Bookmark(u8),
}

fn repetition_step() -> impl Strategy<Value = RepetitionStep> {
    prop_oneof![
        6 => cursor_step().prop_map(RepetitionStep::Cursor),
        4 => any::<u16>().prop_map(RepetitionStep::Append),
        3 => any::<u16>().prop_map(RepetitionStep::Check),
        8 => Just(RepetitionStep::Return),
        1 => Just(RepetitionStep::Special),
        1 => Just(RepetitionStep::RemoveCurrent),
        1 => Just(RepetitionStep::RemoveNext),
        1 => any::<u8>().prop_map(RepetitionStep::Bookmark),
    ]
}

/// 今の手順の2手前の手（手番の側が最後に動かした手）を逆に動かす手。作れなければ `None`。
fn returning_move(cursor: &RecordCursor, record: &Record) -> Option<Move> {
    let before = cursor.moves_before(record)?;
    let own = before.iter().rev().nth(1)?;
    let MoveOrSpecialMove::Move(played) = own.recorded_move() else {
        return None;
    };
    let MoveFrom::Square(from) = played.from() else {
        return None;
    };
    let back = cursor
        .position()
        .create_move(MoveFrom::Square(played.to()), from)?;
    cursor.position().is_valid_move(back).then_some(back)
}

/// 開始局面から今のノードまでを指し直して、局面ごとの回数と、今の局面が最初に現れた手数を数える。カーソルの持つ回数を
/// 使わない。
fn recount(
    cursor: &RecordCursor,
    record: &Record,
) -> (std::collections::HashMap<String, usize>, Option<usize>) {
    let mut counts = std::collections::HashMap::new();
    let mut first_ply = std::collections::HashMap::new();
    let mut position = record.initial_position().clone();
    for node in cursor.moves_before(record).expect("今のノードは版にある") {
        if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
            position.do_move(
                *played,
                DoMoveOption {
                    ignore_validation: true,
                },
            );
        } else if node.prev().is_some() {
            continue;
        }
        *counts.entry(position.sfen()).or_insert(0) += 1;
        first_ply.entry(position.sfen()).or_insert(node.ply());
    }
    let first = first_ply.get(&cursor.position().sfen()).copied();
    (counts, first)
}

proptest! {
    #![proptest_config(config(64))]

    // 要件 10: 乱数の操作と編集の列の後の回数は、開始局面から今の手順を指し直して数えた回数と同じ。連続王手の千日手は、
    // 今の局面が最初に現れたノードから今のノードまでの、ノードの王手の印で決まる。
    #[test]
    fn repetition_counts_match_a_recount_along_the_current_line(
        start in proptest::sample::select(&REPEATING_STARTS[..]),
        steps in proptest::collection::vec(repetition_step(), 0..160),
    ) {
        let mut record = Record::new(Position::from_sfen(start).expect("読める SFEN"));
        let mut cursor = RecordCursor::new(&record);
        for step in &steps {
            match step {
                RepetitionStep::Cursor(CursorStep::Back) => { cursor.go_back(&record); }
                RepetitionStep::Cursor(CursorStep::Forward) => { cursor.go_forward(&record); }
                RepetitionStep::Cursor(CursorStep::Goto(ply)) => { cursor.goto(&record, usize::from(*ply)); }
                RepetitionStep::Cursor(CursorStep::GotoNode(pick)) => {
                    let ids: Vec<NodeId> = record.iter().map(|node| node.id()).collect();
                    cursor.goto_node(&record, ids[usize::from(*pick) % ids.len()]);
                }
                RepetitionStep::Cursor(CursorStep::SwitchBranch(index)) => {
                    cursor.switch_branch_by_index(&record, usize::from(*index));
                }
                RepetitionStep::Cursor(CursorStep::Reset) => { cursor.reset_all_branch_selection(&record); }
                RepetitionStep::Cursor(CursorStep::JumpToBookmark(pick)) => {
                    cursor.jump_to_bookmark(&record, &format!("しおり{}", pick % 3));
                }
                RepetitionStep::Append(pick) => {
                    let legal = sorted_legal_moves(cursor.position());
                    if let Some(&chosen) = legal.get(usize::from(*pick) % legal.len().max(1)) {
                        record.append(&mut cursor, chosen, DoMoveOption::default()).expect("合法手を足せる");
                    }
                }
                RepetitionStep::Check(pick) => {
                    let checks: Vec<Move> = sorted_legal_moves(cursor.position())
                        .into_iter()
                        .filter(|&played| {
                            let mut after = cursor.position().clone();
                            after.do_move(played, DoMoveOption::default()) && after.is_checked()
                        })
                        .collect();
                    if let Some(&chosen) = checks.get(usize::from(*pick) % checks.len().max(1)) {
                        record.append(&mut cursor, chosen, DoMoveOption::default()).expect("合法手を足せる");
                    }
                }
                RepetitionStep::Return => {
                    if let Some(back) = returning_move(&cursor, &record) {
                        record.append(&mut cursor, back, DoMoveOption::default()).expect("合法手を足せる");
                    }
                }
                RepetitionStep::Special => {
                    let special = SpecialMove::from(special_move(SpecialMoveType::RepetitionDraw));
                    record.append(&mut cursor, special, DoMoveOption::default()).expect("特殊な指し手を足せる");
                }
                RepetitionStep::RemoveCurrent => { let _ = record.remove_current_move(&mut cursor); }
                RepetitionStep::RemoveNext => { let _ = record.remove_next_move(cursor.current()); }
                RepetitionStep::Bookmark(pick) => {
                    record.node_mut(cursor.current()).expect("今のノードは版にある").set_bookmark(format!("しおり{}", pick % 3));
                }
            }
            let (counts, first_ply) = recount(&cursor, &record);
            let mut position = record.initial_position().clone();
            for node in cursor.moves_before(&record).expect("今のノードは版にある") {
                if let MoveOrSpecialMove::Move(played) = node.recorded_move() {
                    position.do_move(*played, DoMoveOption { ignore_validation: true });
                }
                prop_assert_eq!(cursor.repetition_count(&position), counts[&position.sfen()]);
            }
            let current = counts.get(&cursor.position().sfen()).copied().unwrap_or(0);
            prop_assert_eq!(cursor.repetition_count(cursor.position()), current);
            prop_assert_eq!(cursor.is_repetition(), current >= 4);

            let expected_check = first_ply.filter(|_| current >= 4).and_then(|first_ply| {
                let before = cursor.moves_before(&record).expect("今のノードは版にある");
                let mut color = cursor.position().color();
                let (mut black, mut white) = (true, true);
                for node in before.iter().rev().take_while(|node| node.ply() >= first_ply) {
                    color = reverse_color(color);
                    if !node.is_check() {
                        match color {
                            Color::Black => black = false,
                            Color::White => white = false,
                        }
                    }
                }
                if black { Some(Color::Black) } else if white { Some(Color::White) } else { None }
            });
            prop_assert_eq!(cursor.perpetual_check(), expected_check);
        }
    }
}

// 木の性質の反例。読み手は空の語を特殊な手と読まないので、名前が空の特殊な指し手を `"special": ""` と
// 書くと、そのコメントが1つ前の手に付く。KI2 の `まで` だけの行からも作られる。
#[test]
fn a_tree_ending_in_an_empty_named_special_move_writes_the_same_jkf_after_a_round_trip() {
    let mut position = Position::new();
    position.reset(InitialPositionType::Standard);
    let first = position.create_move_by_usi("7g7f").expect("7六歩は作れる");
    let mut record = Record::new(position);
    let root = record.iter().next().expect("ルートのノード").id();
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
