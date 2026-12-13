//! 対局の終局の判定（詰み・手詰まり、トライ、千日手・連続王手の千日手、最大手数）。tsshogi に無い。
//!
//! 判定の順と最大手数の読み方は obs-shogi の `judgeRecord`（`src/entities/game/lib/gameOutcome.ts`）と同じにした。
//! 形の理由は `docs/decisions.md` の「千日手と終局の判定を置いたこと」にある。

use super::RecordCursor;
use crate::color::{reverse_color, Color};
use std::num::NonZeroUsize;

/// 終局の判定に使う対局の決まり。既定（[`Default`]）はトライルールなし、最大手数なし。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct GameRules {
    /// 真なら、トライの手（[`crate::Position::is_try_move`]）で、指した側の勝ちにする。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub try_rule: bool,
    /// 最大手数。今のノードの手数がこれ以上なら引き分けにする。`None` は上限なし。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    #[cfg_attr(feature = "tsify", tsify(type = "number"))]
    pub max_moves: Option<NonZeroUsize>,
}

/// 終局の種類と勝った側。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(tag = "type", rename_all = "camelCase")
)]
pub enum GameOutcome {
    /// 詰み。手番の側に合法手が無く、王手がかかっている。
    Checkmate {
        /// 勝った側（直前に指した側）。
        winner: Color,
    },
    /// 手詰まり。手番の側に合法手が無く、王手はかかっていない。勝ち負けは詰みと同じ。
    Stalemate {
        /// 勝った側（直前に指した側）。
        winner: Color,
    },
    /// トライルール。
    Try {
        /// 勝った側（トライの手を指した側）。
        winner: Color,
    },
    /// 千日手。引き分け。
    RepetitionDraw,
    /// 連続王手の千日手。王手を続けた側の反則負け。
    PerpetualCheck {
        /// 勝った側（王手を続けられた側）。
        winner: Color,
    },
    /// 最大手数。引き分け。
    MaxMoves,
}

impl GameOutcome {
    /// 勝った側。引き分けなら `None`。
    pub fn winner(&self) -> Option<Color> {
        match *self {
            Self::Checkmate { winner }
            | Self::Stalemate { winner }
            | Self::Try { winner }
            | Self::PerpetualCheck { winner } => Some(winner),
            Self::RepetitionDraw | Self::MaxMoves => None,
        }
    }
}

impl RecordCursor {
    /// 今の局面で対局が終わっていれば、その終局を返す。終わっていなければ `None`。
    ///
    /// 次の順に見て、最初に当たったものを返す。勝ち負けの付くものが先で、詰んだ局面は最大手数に達していても詰み。
    ///
    /// 1. 詰み・手詰まり: 手番の側に合法手（[`crate::Position::list_legal_moves`]）が無い
    /// 2. トライ: `rules.try_rule` が真で、今の手がトライの手
    /// 3. 千日手・連続王手の千日手: [`RecordCursor::is_repetition`] が真。[`RecordCursor::perpetual_check`] が側を返せば
    ///    連続王手の千日手
    /// 4. 最大手数: 今のノードの手数が `rules.max_moves` 以上
    ///
    /// 最大手数と比べる手数は今のノードの手数で、棋譜の開始局面から数える。途中の局面から始めた対局で、その局面までの
    /// 手も数えるなら、その手も棋譜に積んでおく。今の手が特殊な指し手なら、それも1手と数え、トライにはならない。
    pub fn judge_game_outcome(&self, rules: &GameRules) -> Option<GameOutcome> {
        let last_mover = reverse_color(self.position.color());
        if !self.position.has_legal_move() {
            return Some(if self.position.is_checked() {
                GameOutcome::Checkmate { winner: last_mover }
            } else {
                GameOutcome::Stalemate { winner: last_mover }
            });
        }
        if rules.try_rule && self.is_last_move_try() {
            return Some(GameOutcome::Try { winner: last_mover });
        }
        if self.is_repetition() {
            return Some(match self.perpetual_check() {
                Some(checking) => GameOutcome::PerpetualCheck {
                    winner: reverse_color(checking),
                },
                None => GameOutcome::RepetitionDraw,
            });
        }
        if rules.max_moves.is_some_and(|max| self.ply >= max.get()) {
            return Some(GameOutcome::MaxMoves);
        }
        None
    }

    // トライの手かは指す前の局面で見るので、今の手を戻した局面を作る。
    fn is_last_move_try(&self) -> bool {
        let Some(played) = self.line.last_move() else {
            return false;
        };
        let mut before = self.position.clone();
        before.undo_move(played);
        before.is_try_move(played)
    }
}
