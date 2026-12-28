//! 候補手の重複の除去と、候補手を溜める `Vec` の容量。
//!
//! 重複した指し手は、先頭が最善手という並びの意味を保つため、先に書かれた方を残す。やねうら王は後の行で置き換える
//! （obs-shogi の記録。`docs/state-transitions/yaneuraou-db-parse.md` の一次資料の表）。

use std::collections::{HashMap, HashSet};

use crate::book::{BookEntry, BookMove};
use crate::key::BookKey;

/// 容量を増やす最小の数。`Vec` に任せると2倍に増え、33 手で 64 手分の容量が残る。
pub(crate) const MOVE_CHUNK: usize = 8;

/// 長い並びでは、長さのこの数分の1ずつ容量を増やす。一定の数だけ増やすと、写す量の合計が行の数の2乗になる。
const GROWTH_DIVISOR: usize = 8;

/// これより候補手の多い局面を、長い並びとして扱う。普通の定跡の候補手は 10 手前後。
pub(crate) const LONG_MOVE_LIST: usize = 32;

/// 容量を2倍にせずに候補手を加える。
pub(crate) fn push_without_doubling(buffered: &mut Vec<BookMove>, parsed: BookMove) {
    if buffered.len() == buffered.capacity() {
        buffered.reserve_exact(MOVE_CHUNK.max(buffered.len() / GROWTH_DIVISOR));
    }
    buffered.push(parsed);
}

/// 全部の局面で、重複した指し手と余分な容量を除く。
///
/// 全部を読み終えた後に1回だけ呼ぶ。局面を加えるたびに行うと、同じ局面が N 回現れる定跡で、時間が N の2乗に比例する。
pub(crate) fn keep_first_of_each_move_everywhere(entries: &mut HashMap<BookKey, BookEntry>) {
    for entry in entries.values_mut() {
        keep_first_of_each_move(&mut entry.moves);
        entry.moves.shrink_to_fit();
    }
}

/// 同じ指し手の候補手を、最初の1つだけ残す。
pub(crate) fn keep_first_of_each_move(moves: &mut Vec<BookMove>) {
    const SCAN_LIMIT: usize = 32;

    // 局面ごとに `HashSet` や新しい `Vec` を確保しないように、短い並びは走査し、残す手を前に詰める。
    if moves.len() <= SCAN_LIMIT {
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
