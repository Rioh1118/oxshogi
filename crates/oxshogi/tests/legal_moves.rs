//! 合法手の一覧と詰みの判定を、`is_valid_move`、別の実装（shogi_legality_lite）、公開されている perft の値と比べる。
//!
//! 局面は `data/expected/calls/position.json` から取る。

// 局面をファイルから読む。
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use oxshogi::__private::{reverse_color, PIECE_TYPES};
use oxshogi::{
    Color, DoMoveOption, Move, MoveFrom, Piece, PieceType, Position, PowerDetectionOption, Square,
    HAND_PIECE_TYPES,
};
use serde_json::Value;
use shogi_core::{PartialPosition, PositionStatus};
use shogi_legality_lite::{all_legal_moves_partial, status_partial};

fn subject_positions() -> Vec<Position> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/expected/calls/position.json");
    let expected: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let sfens: BTreeSet<&str> = expected["calls"]["Position.sfen"]
        .as_array()
        .unwrap()
        .iter()
        .map(|call| call["this"].as_str().unwrap())
        .collect();
    assert!(sfens.len() > 1000, "題材の局面が {} しか無い", sfens.len());
    sfens
        .into_iter()
        .map(|sfen| Position::from_sfen(sfen).unwrap())
        .collect()
}

/// 局面から作れる全部の指し手を返す。手番でない側の手と、持っていない駒を打つ手も含む。
fn candidate_moves(position: &Position) -> Vec<Move> {
    let moving = position
        .board()
        .list_non_empty_squares()
        .into_iter()
        .flat_map(|from| {
            Square::ALL.into_iter().flat_map(move |to| {
                let unpromoted = position.create_move(MoveFrom::Square(from), to).unwrap();
                [unpromoted, unpromoted.with_promote()]
            })
        });
    let dropping = HAND_PIECE_TYPES.into_iter().flat_map(|kind| {
        Square::ALL
            .into_iter()
            .map(move |to| position.create_move(MoveFrom::Drop(kind), to).unwrap())
    });
    moving.chain(dropping).collect()
}

#[test]
fn every_legal_move_is_valid_and_every_other_candidate_is_not() {
    for position in subject_positions() {
        let legal = position.list_legal_moves();
        let unique: BTreeSet<_> = legal.iter().map(|played| format!("{played:?}")).collect();
        assert_eq!(
            unique.len(),
            legal.len(),
            "{}: 同じ手が2つある",
            position.sfen()
        );
        for candidate in candidate_moves(&position) {
            assert_eq!(
                legal.contains(&candidate),
                position.is_valid_move(candidate),
                "{}: {candidate:?}",
                position.sfen()
            );
        }
    }
}

/// shogi_legality_lite は、歩を打って相手の合法手がなくなる手を、王手でなくても打ち歩詰めとみなす。
/// その手だけは、結果が異なってもよい。
#[test]
fn the_list_of_legal_moves_is_the_same_as_shogi_legality_lite() {
    let mut compared = 0;
    let mut stalemating_pawn_drops = 0;
    for position in subject_positions() {
        let Some(lite) = lite_position(&position) else {
            continue;
        };
        let ours: BTreeMap<String, Move> = position
            .list_legal_moves()
            .into_iter()
            .map(|played| (move_key(played), played))
            .collect();
        let theirs: BTreeSet<String> = all_legal_moves_partial(&lite)
            .into_iter()
            .map(lite_move_key)
            .collect();
        let only_theirs: Vec<_> = theirs
            .iter()
            .filter(|key| !ours.contains_key(*key))
            .collect();
        assert!(
            only_theirs.is_empty(),
            "{}: {only_theirs:?}",
            position.sfen()
        );
        for (key, &played) in ours.iter().filter(|(key, _)| !theirs.contains(*key)) {
            assert!(
                is_stalemating_pawn_drop(&position, played),
                "{}: {key}",
                position.sfen()
            );
            stalemating_pawn_drops += 1;
        }
        compared += 1;
    }
    assert!(compared > 950, "比べた局面が {compared} しか無い");
    assert!(stalemating_pawn_drops > 0, "許した違いが題材に無い");
}

/// 歩を打つ手で、王手ではないが、相手の合法手がなくなるなら真を返す。
fn is_stalemating_pawn_drop(position: &Position, played: Move) -> bool {
    let mut after = position.clone();
    played.from() == MoveFrom::Drop(PieceType::Pawn)
        && after.do_move(played, DoMoveOption::default())
        && !after.is_checked()
        && after.list_legal_moves().is_empty()
}

#[test]
fn checkmate_is_the_same_as_shogi_legality_lite() {
    let mut mates = 0;
    for position in subject_positions() {
        let Some(lite) = lite_position(&position) else {
            continue;
        };
        let lite_mate = matches!(
            status_partial(&lite),
            PositionStatus::BlackWins | PositionStatus::WhiteWins
        );
        assert_eq!(
            position.is_checkmate(),
            lite_mate && position.is_checked(),
            "{}",
            position.sfen()
        );
        mates += usize::from(position.is_checkmate());
    }
    assert!(mates > 0, "題材に詰みの局面が無い");
}

/// shogi_legality_lite の局面に変換する。結果を比べられない局面なら `None` を返す。
///
/// 手番でない側の玉に王手がかかっていると、玉を取る手の判定が `is_valid_move` と異なる。
fn lite_position(position: &Position) -> Option<PartialPosition> {
    let board = position.board();
    if board.find_king(Color::Black).is_none()
        || board.find_king(Color::White).is_none()
        || board.is_checked(
            reverse_color(position.color()),
            PowerDetectionOption::default(),
        )
    {
        return None;
    }
    let mut lite = PartialPosition::empty();
    for square in board.list_non_empty_squares() {
        let piece = board.at(square).unwrap();
        lite.piece_set(lite_square(square), Some(lite_piece(piece)));
    }
    for color in [Color::Black, Color::White] {
        for (kind, count) in position.hand(color).iter() {
            for _ in 0..count {
                let hand = lite.hand_of_a_player_mut(lite_color(color));
                *hand = hand.added(lite_kind(kind)).unwrap();
            }
        }
    }
    lite.side_to_move_set(lite_color(position.color()));
    (status_partial(&lite) != PositionStatus::Invalid).then_some(lite)
}

fn lite_color(color: Color) -> shogi_core::Color {
    match color {
        Color::Black => shogi_core::Color::Black,
        Color::White => shogi_core::Color::White,
    }
}

fn lite_kind(kind: PieceType) -> shogi_core::PieceKind {
    let index = PIECE_TYPES.iter().position(|&each| each == kind).unwrap();
    shogi_core::PieceKind::all()[index]
}

fn lite_piece(piece: Piece) -> shogi_core::Piece {
    shogi_core::Piece::new(lite_kind(piece.kind()), lite_color(piece.color()))
}

fn lite_square(square: Square) -> shogi_core::Square {
    shogi_core::Square::new(square.file() as u8, square.rank() as u8).unwrap()
}

fn move_key(played: Move) -> String {
    match played.from() {
        MoveFrom::Square(from) => format!(
            "{}{}{}{}{}",
            from.file(),
            from.rank(),
            played.to().file(),
            played.to().rank(),
            if played.promote() { "+" } else { "" }
        ),
        MoveFrom::Drop(kind) => format!(
            "{}*{}{}",
            lite_kind(kind) as u8,
            played.to().file(),
            played.to().rank()
        ),
    }
}

fn lite_move_key(played: shogi_core::Move) -> String {
    match played {
        shogi_core::Move::Normal { from, to, promote } => format!(
            "{}{}{}{}{}",
            from.file(),
            from.rank(),
            to.file(),
            to.rank(),
            if promote { "+" } else { "" }
        ),
        shogi_core::Move::Drop { piece, to } => {
            format!("{}*{}{}", piece.piece_kind() as u8, to.file(), to.rank())
        }
    }
}

/// `depth` 手先までの合法手の手順の数（perft）を返す。
fn count_leaves(position: &mut Position, depth: u32) -> u64 {
    if depth == 0 {
        return 1;
    }
    let mut leaves = 0;
    for played in position.list_legal_moves() {
        assert!(position.do_move(played, DoMoveOption::default()));
        leaves += count_leaves(position, depth - 1);
        position.undo_move(played);
    }
    leaves
}

/// 平手の値は、TalkChess の "Shogi Perft numbers"（2019-08-15、p=808600）による。
#[test]
fn the_numbers_of_move_sequences_from_the_standard_position_are_the_known_ones() {
    let mut position = Position::new();
    assert_eq!(position.list_legal_moves().len(), 30);
    assert_eq!(count_leaves(&mut position, 2), 900);
    assert_eq!(count_leaves(&mut position, 3), 25_470);
    assert_eq!(count_leaves(&mut position, 4), 719_731);
    assert_eq!(position, Position::new());
}

#[test]
fn a_king_with_no_escape_from_a_check_is_checkmated() {
    // ５二の金を取ると、５三の歩に取られる。
    let position = Position::from_sfen("4k4/4G4/4P4/9/9/9/9/9/4K4 w - 1").unwrap();
    assert!(position.is_checked());
    assert!(position.list_legal_moves().is_empty());
    assert!(position.is_checkmate());
}

#[test]
fn a_check_that_can_be_answered_is_not_checkmate() {
    // ５二の金を支える駒がなく、玉で取れる。
    let position = Position::from_sfen("4k4/4G4/9/9/9/9/9/9/4K4 w - 1").unwrap();
    assert!(position.is_checked());
    assert!(!position.is_checkmate());
    // １五の飛車が王手をかけている。玉は動けず、１二から１四に駒を打つ手だけが残る。
    let position = Position::from_sfen("8k/6G2/9/9/8R/9/9/9/4K4 w g 1").unwrap();
    assert!(position.is_checked());
    let interpositions: Vec<_> = (2..=4)
        .map(|rank| {
            position
                .create_move(MoveFrom::Drop(PieceType::Gold), Square::new(1, rank))
                .unwrap()
        })
        .collect();
    assert_eq!(position.list_legal_moves(), interpositions);
    assert!(!position.is_checkmate());
}

#[test]
fn legal_moves_are_listed_by_source_and_destination_with_drops_last() {
    let position = Position::from_sfen("4k4/9/9/4P4/9/9/9/9/4K4 b G 1").unwrap();
    let moving = |from: (i32, i32), to: (i32, i32)| {
        position
            .create_move(
                MoveFrom::Square(Square::new(from.0, from.1)),
                Square::new(to.0, to.1),
            )
            .unwrap()
    };
    let pawn = moving((5, 4), (5, 3));
    let expected_head = [
        pawn,
        pawn.with_promote(),
        moving((5, 9), (6, 8)),
        moving((5, 9), (5, 8)),
        moving((5, 9), (4, 8)),
        moving((5, 9), (6, 9)),
        moving((5, 9), (4, 9)),
        position
            .create_move(MoveFrom::Drop(PieceType::Gold), Square::new(9, 1))
            .unwrap(),
    ];
    let legal = position.list_legal_moves();
    assert_eq!(legal[..expected_head.len()], expected_head);
    // 金は、空いている 78 個のマス目の全部に打てる。
    assert_eq!(legal.len(), 7 + 78);
}

#[test]
fn a_position_without_check_is_not_checkmate_even_with_no_legal_moves() {
    // 玉は動けないが、王手はかかっていない。
    let stalemated = Position::from_sfen("8k/7P1/8G/9/9/9/9/9/4K4 w - 1").unwrap();
    assert!(!stalemated.is_checked());
    assert!(stalemated.list_legal_moves().is_empty());
    assert!(!stalemated.is_checkmate());
    // 先手の玉がない。
    let kingless = Position::from_sfen("4k4/9/9/9/9/9/9/9/9 b - 1").unwrap();
    assert!(!kingless.is_checkmate());
    assert!(!Position::new().is_checkmate());
}

#[test]
fn kings_and_promoted_pieces_are_not_dropped() {
    let position = Position::from_sfen("4k4/9/9/9/9/9/9/9/9 b - 1").unwrap();
    let king_drop = position
        .create_move(MoveFrom::Drop(PieceType::King), Square::new(5, 9))
        .unwrap();
    assert!(position.is_valid_move(king_drop));
    assert!(position.list_legal_moves().is_empty());
}
