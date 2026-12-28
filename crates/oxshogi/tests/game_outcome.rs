//! 終局を判定する順序と最大手数の扱いを、obs-shogi の例で検査する。
//!
//! 局面と手は、obs-shogi の `src/entities/game/lib/__tests__/gameOutcome.test.ts` と同じ。

use oxshogi::{Color, DoMoveOption, GameOutcome, GameRules, Position, Record, RecordCursor};
use std::num::NonZeroUsize;

const NO_LIMIT: GameRules = GameRules {
    try_rule: false,
    max_moves: None,
};

const HIRATE: &str = "lnsgkgsnl/1r5b1/ppppppppp/9/9/9/PPPPPPPPP/1B5R1/LNSGKGSNL b - 1";
/// ６三の金を５二に動かすと詰みになる。
const BEFORE_CHECKMATE: &str = "4k4/9/3GP4/9/9/9/9/9/4K4 b - 1";
/// ８四の銀を８三に動かすと、王手ではないが、後手の合法手がなくなる。
const BEFORE_STALEMATE: &str = "k8/2G6/9/1S7/9/9/9/9/4K4 b - 1";
/// 玉だけの局面。4手で元の局面に戻る。
const TWO_KINGS: &str = "4k4/9/9/9/9/9/9/9/4K4 b - 1";
const KING_SHUFFLE: [&str; 4] = ["5i4i", "5a4a", "4i5i", "4a5a"];
/// 飛車が９一と９二を往復すると、先手の手が全部王手になる。
const ROOK_AND_KING: &str = "8k/9/R8/9/9/9/9/9/4K4 b - 1";
const PERPETUAL_CHECK_CYCLE: [&str; 4] = ["1a1b", "9a9b", "1b1a", "9b9a"];
/// 先手の手の半分だけが王手になる手順。
const HALF_CHECK_CYCLE: [&str; 4] = ["9c9a", "1a1b", "9a9c", "1b1a"];
/// ５二の玉を５一に動かすとトライになる。
const BEFORE_TRY: &str = "9/4K4/9/9/9/9/9/9/k8 b - 1";
/// 先手の玉が最初から５一にいる。
const KING_ALREADY_ON_TRY_SQUARE: &str = "4K4/9/9/9/9/9/4P4/9/k8 b - 1";

fn play(start: &str, moves: &[&str]) -> RecordCursor {
    let mut record = Record::new(Position::from_sfen(start).expect("読める SFEN"));
    let mut cursor = RecordCursor::new(&record);
    for usi in moves {
        let played = cursor
            .position()
            .create_move_by_usi(usi)
            .unwrap_or_else(|| panic!("指し手を作れない: {usi}"));
        record
            .append(&mut cursor, played, DoMoveOption::default())
            .unwrap_or_else(|error| panic!("{usi}: {error}"));
    }
    cursor
}

fn judge(start: &str, moves: &[&str], rules: GameRules) -> Option<GameOutcome> {
    play(start, moves).judge_game_outcome(&rules)
}

fn repeat(cycle: &[&'static str], times: usize) -> Vec<&'static str> {
    cycle
        .iter()
        .copied()
        .cycle()
        .take(cycle.len() * times)
        .collect()
}

fn max_moves(n: usize) -> Option<NonZeroUsize> {
    NonZeroUsize::new(n)
}

#[test]
fn the_standard_start_has_not_ended() {
    assert_eq!(judge(HIRATE, &[], NO_LIMIT), None);
}

#[test]
fn no_legal_move_in_check_is_checkmate_won_by_the_last_mover() {
    assert_eq!(
        judge(BEFORE_CHECKMATE, &["6c5b"], NO_LIMIT),
        Some(GameOutcome::Checkmate {
            winner: Color::Black
        })
    );
}

#[test]
fn no_legal_move_out_of_check_is_stalemate_won_by_the_last_mover() {
    assert_eq!(
        judge(BEFORE_STALEMATE, &["8d8c"], NO_LIMIT),
        Some(GameOutcome::Stalemate {
            winner: Color::Black
        })
    );
}

/// obs-shogi のテストにはない例。
#[test]
fn the_last_mover_wins_also_when_white_mates_or_tries() {
    assert_eq!(
        judge("4k4/9/9/9/9/9/4pg3/9/4K4 w - 1", &["4g5h"], NO_LIMIT),
        Some(GameOutcome::Checkmate {
            winner: Color::White
        })
    );
    let rules = GameRules {
        try_rule: true,
        ..NO_LIMIT
    };
    assert_eq!(
        judge("8K/9/9/9/9/9/9/4k4/9 w - 1", &["5h5i"], rules),
        Some(GameOutcome::Try {
            winner: Color::White
        })
    );
}

#[test]
fn the_fourth_same_position_is_a_repetition_draw() {
    assert_eq!(
        judge(TWO_KINGS, &repeat(&KING_SHUFFLE, 3), NO_LIMIT),
        Some(GameOutcome::RepetitionDraw)
    );
}

#[test]
fn the_third_same_position_has_not_ended() {
    assert_eq!(judge(TWO_KINGS, &repeat(&KING_SHUFFLE, 2), NO_LIMIT), None);
}

#[test]
fn perpetual_check_is_lost_by_the_checking_side() {
    let mut moves = vec!["9c9a"];
    moves.extend(repeat(&PERPETUAL_CHECK_CYCLE, 3));
    assert_eq!(
        judge(ROOK_AND_KING, &moves, NO_LIMIT),
        Some(GameOutcome::PerpetualCheck {
            winner: Color::White
        })
    );
}

#[test]
fn a_repetition_with_a_break_in_the_checks_is_a_draw() {
    assert_eq!(
        judge(ROOK_AND_KING, &repeat(&HALF_CHECK_CYCLE, 3), NO_LIMIT),
        Some(GameOutcome::RepetitionDraw)
    );
}

#[test]
fn a_repetition_comes_before_the_max_moves() {
    let rules = GameRules {
        max_moves: max_moves(12),
        ..NO_LIMIT
    };
    assert_eq!(
        judge(TWO_KINGS, &repeat(&KING_SHUFFLE, 3), rules),
        Some(GameOutcome::RepetitionDraw)
    );
}

#[test]
fn a_king_reaching_the_try_square_wins_under_the_try_rule() {
    let rules = GameRules {
        try_rule: true,
        ..NO_LIMIT
    };
    assert_eq!(
        judge(BEFORE_TRY, &["5b5a"], rules),
        Some(GameOutcome::Try {
            winner: Color::Black
        })
    );
}

#[test]
fn the_same_move_has_not_ended_without_the_try_rule() {
    assert_eq!(judge(BEFORE_TRY, &["5b5a"], NO_LIMIT), None);
}

#[test]
fn a_king_already_on_the_try_square_is_not_a_try() {
    let rules = GameRules {
        try_rule: true,
        ..NO_LIMIT
    };
    assert_eq!(judge(KING_ALREADY_ON_TRY_SQUARE, &["5g5f"], rules), None);
    assert_eq!(judge(KING_ALREADY_ON_TRY_SQUARE, &[], rules), None);
}

#[test]
fn a_piece_other_than_the_king_on_the_try_square_is_not_a_try() {
    let rules = GameRules {
        try_rule: true,
        ..NO_LIMIT
    };
    assert_eq!(judge("9/9/9/9/9/9/9/9/4K3k b G 1", &["G*5a"], rules), None);
}

/// obs-shogi のテストにはない例。
#[test]
fn a_try_comes_before_a_repetition() {
    let moves = repeat(&["5b5a", "9i9h", "5a5b", "9h9i"], 3);
    let mut to_fourth = moves.clone();
    to_fourth.extend(["5b5a"]);
    let rules = GameRules {
        try_rule: true,
        ..NO_LIMIT
    };
    // 玉が５一にいる局面は、1、5、9、13 手目に現れる。
    let cursor = play(BEFORE_TRY, &to_fourth);
    assert!(cursor.is_repetition());
    assert_eq!(
        cursor.judge_game_outcome(&NO_LIMIT),
        Some(GameOutcome::RepetitionDraw)
    );
    assert_eq!(
        cursor.judge_game_outcome(&rules),
        Some(GameOutcome::Try {
            winner: Color::Black
        })
    );
}

#[test]
fn reaching_the_max_moves_is_a_draw() {
    let rules = GameRules {
        max_moves: max_moves(2),
        ..NO_LIMIT
    };
    assert_eq!(
        judge(TWO_KINGS, &KING_SHUFFLE[..2], rules),
        Some(GameOutcome::MaxMoves)
    );
}

#[test]
fn below_the_max_moves_has_not_ended() {
    let rules = GameRules {
        max_moves: max_moves(3),
        ..NO_LIMIT
    };
    assert_eq!(judge(TWO_KINGS, &KING_SHUFFLE[..2], rules), None);
}

/// obs-shogi では、0、負の数、NaN が制限なしを表す。
#[test]
fn no_max_moves_has_no_limit() {
    assert_eq!(max_moves(0), None);
    assert_eq!(judge(TWO_KINGS, &KING_SHUFFLE[..2], NO_LIMIT), None);
}

#[test]
fn checkmate_comes_before_the_max_moves() {
    let rules = GameRules {
        try_rule: false,
        max_moves: max_moves(1),
    };
    assert_eq!(
        judge(BEFORE_CHECKMATE, &["6c5b"], rules),
        Some(GameOutcome::Checkmate {
            winner: Color::Black
        })
    );
}

/// obs-shogi のテストにはない例。
#[test]
fn a_try_comes_before_the_max_moves() {
    let rules = GameRules {
        try_rule: true,
        max_moves: max_moves(1),
    };
    assert_eq!(
        judge(BEFORE_TRY, &["5b5a"], rules),
        Some(GameOutcome::Try {
            winner: Color::Black
        })
    );
}

#[test]
fn the_winner_is_none_only_for_draws() {
    assert_eq!(GameOutcome::RepetitionDraw.winner(), None);
    assert_eq!(GameOutcome::MaxMoves.winner(), None);
    for outcome in [
        GameOutcome::Checkmate {
            winner: Color::White,
        },
        GameOutcome::Stalemate {
            winner: Color::White,
        },
        GameOutcome::Try {
            winner: Color::White,
        },
        GameOutcome::PerpetualCheck {
            winner: Color::White,
        },
    ] {
        assert_eq!(outcome.winner(), Some(Color::White));
    }
}
