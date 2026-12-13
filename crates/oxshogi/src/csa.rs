//! CSA 形式。いまあるのは、特殊な指し手と CSA の語（`TORYO` など）の対応だけ。

use crate::color::Color;
use crate::moves::{any_special_move, special_move, SpecialMove, SpecialMoveType};

/// CSA の特殊な指し手の語 `name`（`%` を除いたもの）を、特殊な指し手にする。
///
/// `+ILLEGAL_ACTION`・`-ILLEGAL_ACTION` は、`color`（その手番）の側の反則負けか反則勝ちにする。CSA に無い語は、
/// その語を名前にした名前だけの特殊な指し手にする。
pub fn special_move_by_name(name: &str, color: Color) -> SpecialMove {
    use SpecialMoveType as Type;
    let kind = match name {
        "CHUDAN" => Type::Interrupt,
        "TORYO" => Type::Resign,
        "MAX_MOVES" => Type::MaxMoves,
        "JISHOGI" => Type::Impass,
        "HIKIWAKE" => Type::Draw,
        "SENNICHITE" => Type::RepetitionDraw,
        "TSUMI" => Type::Mate,
        "FUZUMI" => Type::NoMate,
        "TIME_UP" => Type::Timeout,
        "ILLEGAL_MOVE" => Type::FoulLose,
        "+ILLEGAL_ACTION" if color == Color::Black => Type::FoulLose,
        "+ILLEGAL_ACTION" => Type::FoulWin,
        "-ILLEGAL_ACTION" if color == Color::White => Type::FoulLose,
        "-ILLEGAL_ACTION" => Type::FoulWin,
        "KACHI" => Type::EnteringOfKing,
        _ => return any_special_move(name).into(),
    };
    special_move(kind).into()
}

/// 特殊な指し手 `special` の CSA の語（`%` を除いたもの）。`color` はその手番。
///
/// CSA に語の無いもの（開始・不戦勝・不戦敗・トライと、名前だけの特殊な指し手）は `None`。
pub fn csa_special_move_name(special: &SpecialMove, color: Color) -> Option<&'static str> {
    use SpecialMoveType as Type;
    let SpecialMove::Predefined(predefined) = special else {
        return None;
    };
    let name = match predefined.kind() {
        Type::Interrupt => "CHUDAN",
        Type::Resign => "TORYO",
        Type::MaxMoves => "MAX_MOVES",
        Type::Impass => "JISHOGI",
        Type::Draw => "HIKIWAKE",
        Type::RepetitionDraw => "SENNICHITE",
        Type::Mate => "TSUMI",
        Type::NoMate => "FUZUMI",
        Type::Timeout => "TIME_UP",
        Type::FoulLose => "ILLEGAL_MOVE",
        Type::FoulWin if color == Color::Black => "-ILLEGAL_ACTION",
        Type::FoulWin => "+ILLEGAL_ACTION",
        Type::EnteringOfKing => "KACHI",
        Type::Start | Type::WinByDefault | Type::LoseByDefault | Type::Try => return None,
    };
    Some(name)
}
