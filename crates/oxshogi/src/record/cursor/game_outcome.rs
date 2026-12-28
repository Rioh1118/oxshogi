//! 終局の判定。

use super::RecordCursor;
use crate::color::{reverse_color, Color};
use std::num::NonZeroUsize;

/// 対局ごとに異なる、終局の規則。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(default, rename_all = "camelCase")
)]
pub struct GameRules {
    /// 真なら、トライルールを使う。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    pub try_rule: bool,
    /// 最大手数。今の手の手数がこの値以上なら引き分けにする。`None` なら制限しない。
    #[cfg_attr(feature = "tsify", tsify(optional))]
    #[cfg_attr(feature = "tsify", tsify(type = "number"))]
    pub max_moves: Option<NonZeroUsize>,
}

/// 局面と手順から決まる終局。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "tsify",
    derive(serde::Serialize, serde::Deserialize, tsify::Tsify),
    serde(tag = "type", rename_all = "camelCase")
)]
pub enum GameOutcome {
    /// 詰み。
    Checkmate {
        /// 勝った側。
        winner: Color,
    },
    /// 手詰まり。手番の側が負ける。
    Stalemate {
        /// 勝った側。
        winner: Color,
    },
    /// トライ。
    Try {
        /// 勝った側。
        winner: Color,
    },
    /// 千日手による引き分け。
    RepetitionDraw,
    /// 連続王手の千日手。王手を続けた側が負ける。
    PerpetualCheck {
        /// 勝った側。
        winner: Color,
    },
    /// 最大手数に達したことによる引き分け。
    MaxMoves,
}

impl GameOutcome {
    /// 勝った側を返す。引き分けなら `None` を返す。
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
    /// 今の手で対局が終わっているかを判定する。終わっていなければ `None` を返す。
    ///
    /// 複数に該当する場合は、詰みまたは手詰まり、トライ、千日手、最大手数の順に優先する。
    /// 手数は、棋譜の開始局面から数え、特殊な指し手も1手とする。投了のように、局面と手順から決まらない終局は判定しない。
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

    fn is_last_move_try(&self) -> bool {
        let Some(played) = self.line.last_move() else {
            return false;
        };
        let mut before = self.position.clone();
        before.undo_move(played);
        before.is_try_move(played)
    }
}
