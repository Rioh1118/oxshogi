//! 表記。指し手を人が読む文字列にする書き方。いまあるのは、相対表記（`右`・`上` など）を求める関数だけ。

use crate::color::Color;
use crate::direction::{
    direction_to_h_direction, direction_to_v_direction, reverse_direction, Direction, HDirection,
    VDirection,
};
use crate::moves::{Move, MoveFrom};
use crate::piece::{Piece, PieceType};
use crate::position::Position;

/// 指し手 `played` を局面 `position`（指す前の局面）で書くときに、同じ升へ動ける同じ駒と見分けるために付ける語を返す。
///
/// 語は `左`・`直`・`右` のどれかと `上`・`寄`・`引` のどれかを、この順に繋いだもの。打つ手は、盤に同じ升へ動ける
/// 同じ駒があるときだけ `打`。見分ける駒が無ければ空の文字列。指し手が合法かは見ない。
pub fn direction_modifier(played: Move, position: &Position) -> String {
    let piece = Piece::new(played.color(), played.piece_type());
    let from = match played.from() {
        MoveFrom::Square(square) => Some(square),
        MoveFrom::Drop(_) => None,
    };
    let others: Vec<_> = position
        .list_attackers_by_piece(played.to(), piece)
        .into_iter()
        .filter(|square| Some(*square) != from)
        .collect();
    let Some(from) = from else {
        // 盤に同じ升へ動ける同じ駒があるときは、駒台から打つことを書く。
        return if others.is_empty() { "" } else { "打" }.to_owned();
    };

    // 向きは手番の側から見る。升が同じ線の上に無ければ向きは無く、上下にも左右にも動かないものとして扱う
    // （tsshogi は向きを空の文字列にし、上下と左右の成分を「動かない」にする）。
    let seen_by_mover = |direction: Option<Direction>| match played.color() {
        Color::Black => direction,
        Color::White => direction.map(reverse_direction),
    };
    let v_of =
        |direction: Option<Direction>| direction.map_or(VDirection::None, direction_to_v_direction);
    let h_of =
        |direction: Option<Direction>| direction.map_or(HDirection::None, direction_to_h_direction);
    let my_direction = seen_by_mover(from.direction_to(played.to()));
    let my_v = v_of(my_direction);
    let my_h = h_of(my_direction);
    let other_directions: Vec<_> = others
        .iter()
        .map(|square| seen_by_mover(square.direction_to(played.to())))
        .collect();
    // 左右の向きがこの手と同じ駒は、上下で見分ける。上下の向きが同じ駒は、左右で見分ける。
    let v_directions: Vec<VDirection> = other_directions
        .iter()
        .filter(|direction| h_of(**direction) == my_h)
        .map(|direction| v_of(*direction))
        .collect();
    let h_directions: Vec<HDirection> = other_directions
        .iter()
        .filter(|direction| v_of(**direction) == my_v)
        .map(|direction| h_of(*direction))
        .collect();

    let mut modifier = String::new();
    let mut no_vertical = false;
    if let Some(&first_h) = h_directions.first() {
        if matches!(played.piece_type(), PieceType::Horse | PieceType::Dragon) {
            // 馬と竜は2枚しか無いので「直」を使わない。
            if my_h == HDirection::Left
                || (my_h == HDirection::None && first_h == HDirection::Right)
            {
                modifier.push('右');
            } else if my_h == HDirection::Right
                || (my_h == HDirection::None && first_h == HDirection::Left)
            {
                modifier.push('左');
            }
        } else {
            match my_h {
                HDirection::Left => modifier.push('右'),
                HDirection::None => {
                    modifier.push('直');
                    // 後ろへ3方向に動けて3枚以上ある駒は無いので、「直」と上下の語を同時に使わない。
                    no_vertical = true;
                }
                HDirection::Right => modifier.push('左'),
            }
        }
    }
    if !no_vertical && (!v_directions.is_empty() || (h_directions.is_empty() && !others.is_empty()))
    {
        modifier.push(match my_v {
            VDirection::Down => '引',
            VDirection::None => '寄',
            VDirection::Up => '上',
        });
    }
    modifier
}
