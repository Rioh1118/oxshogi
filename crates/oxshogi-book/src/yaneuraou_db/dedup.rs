//! 同じ指し手が2度書かれた局面を、先に書かれた方を残してまとめる。溜める列の空き容量もここが決める。
//!
//! 先頭がその局面の最善手、という並びの意味を保つため先に書かれた方を残す。やねうら王は後の行で置き換える
//! （obs-shogi の記録。`docs/state-transitions/yaneuraou-db-parse.md` の一次資料の表）。

use std::collections::{HashMap, HashSet};

use crate::book::{BookEntry, BookMove};
use crate::key::BookKey;

/// 溜める列を伸ばす最小の刻み。倍々に伸ばすと、33 手で容量 64 のように空きを残し、読み切るまで残る。
pub(crate) const MOVE_CHUNK: usize = 8;

/// 長い列は、長さのこの分の1ずつ伸ばす。決まった刻みだけで伸ばすと、伸ばすたびに溜めた全部を写しうるので、1つの局面の
/// 候補手の行の数の2乗になる。
const GROWTH_DIVISOR: usize = 8;

/// 1局面の候補手として長いと見なす数。普通の定跡は 10 手前後。これより長い列は、ちょうどの大きさへ移し替えない
/// （移し替える間だけ2本持つので、かえって膨らむ）。
pub(crate) const LONG_MOVE_LIST: usize = 32;

/// 候補手を溜める。倍々に伸ばさない。
pub(crate) fn push_without_doubling(buffered: &mut Vec<BookMove>, parsed: BookMove) {
    if buffered.len() == buffered.capacity() {
        buffered.reserve_exact(MOVE_CHUNK.max(buffered.len() / GROWTH_DIVISOR));
    }
    buffered.push(parsed);
}

/// 読み切った後に1回だけ、全部の局面の重複をまとめ、空き容量を落とす。
///
/// 局面を足すたびにまとめると、同じ局面が N 回に分けて書かれた定跡で、手間が N の2乗になる。
pub(crate) fn keep_first_of_each_move_everywhere(entries: &mut HashMap<BookKey, BookEntry>) {
    for entry in entries.values_mut() {
        keep_first_of_each_move(&mut entry.moves);
        entry.moves.shrink_to_fit();
    }
}

/// 同じ文字列の指し手を、先に来た方だけ残す。
///
/// 短い列は走査でまとめる（局面ごとに `HashSet` を作ると、確保が局面の数だけ増える）。長い列は走査が2乗になるので
/// `HashSet` でまとめる。
pub(crate) fn keep_first_of_each_move(moves: &mut Vec<BookMove>) {
    const SCAN_LIMIT: usize = 32;

    if moves.len() <= SCAN_LIMIT {
        // 残す手を前へ詰める。列を作り直すと、局面の数だけ確保が増える。
        let mut kept = 0;
        for read in 0..moves.len() {
            let (head, tail) = moves.split_at(read);
            let is_new = tail.first().is_some_and(|candidate| {
                !head
                    .iter()
                    .take(kept)
                    .any(|m| m.usi_move == candidate.usi_move)
            });
            if is_new {
                moves.swap(kept, read);
                kept += 1;
            }
        }
        moves.truncate(kept);
        return;
    }

    let mut seen: HashSet<&str> = HashSet::with_capacity(moves.len());
    let keep: Vec<bool> = moves
        .iter()
        .map(|m| seen.insert(m.usi_move.as_str()))
        .collect();
    let mut keep = keep.into_iter();
    moves.retain(|_| keep.next().unwrap_or(false));
}
