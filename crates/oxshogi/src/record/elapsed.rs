//! 合計の消費時間。ノードに持たずに導く（`docs/decisions.md` の「木の型の形を決めたこと」）。

use super::{Node, NodeId, Record};
use crate::helpers::time::{push_milliseconds_as_hhmmss, push_milliseconds_as_mss};

/// 求めた合計の消費時間を、手数ごとに覚えておく値。手順や木を辿りながら、ノードの合計を前の値に足して求める。
///
/// [`Node::total_elapsed_ms`] は、引くたびに2つ前のノードを開始局面まで遡って足す。全部のノードで引くと手数の2乗になる。
/// この値に、深さ優先で1本の手順を辿り終えてから兄弟へ移る順（[`crate::Record::iter`] の順や、1本の手順の順）で渡せば、
/// 1つのノードあたり一定の時間で済む。覚えるのは手数ごとに1つのノードなので、2本の手順を1手ずつ交互に渡すと、
/// 渡すたびに分かれ目まで遡る。どの順で渡しても、[`Node::total_elapsed_ms`] と同じ値を返す。
///
/// 覚えるのは、作るときに渡した版のノードだけ。別の版のノードは、覚えずに遡って足す（消費時間を書き換えた版で、古い合計を
/// 返さないため）。
#[derive(Debug, Clone)]
pub struct ElapsedTotals<'a> {
    record: &'a Record,
    // 添字は手数。最後に求めた、その手数のノードと合計。
    by_ply: Vec<Option<(NodeId, f64)>>,
}

impl<'a> ElapsedTotals<'a> {
    /// 版 `record` のノードの合計を覚える値。まだ何も覚えていない。
    pub fn new(record: &'a Record) -> Self {
        Self {
            record,
            by_ply: Vec::new(),
        }
    }

    /// ノード `node` を指した側の、この手までの消費時間の合計（ミリ秒）。[`Node::total_elapsed_ms`] と同じ値。
    pub fn total_elapsed_ms(&mut self, node: Node<'_>) -> f64 {
        if !std::ptr::eq(node.record, self.record) {
            return ElapsedTotals::new(node.record).total_elapsed_ms(node);
        }
        let before = node.prev().and_then(|parent| parent.prev());
        // 親が子より先に来る順では、2つ前のノードの合計を覚えているので、遡らずに足す。
        let known = match before {
            None => Some(node.elapsed_ms()),
            Some(before) => self
                .remembered(before)
                .map(|total| node.elapsed_ms() + total),
        };
        if let Some(total) = known {
            self.remember(node, total);
            return total;
        }
        // 2つ前ずつ遡り、覚えている合計に着いたら止める。
        let mut same_side = vec![node];
        let mut base = None;
        let mut at = node;
        while let Some(before) = at.prev().and_then(|parent| parent.prev()) {
            if let Some(total) = self.remembered(before) {
                base = Some(total);
                break;
            }
            same_side.push(before);
            at = before;
        }
        // ルートに近い方から足す。浮動小数の和は足す順で変わりうる。0 から足し始めると、ルートに近いノードの -0 が 0 になるので、
        // ルートに近いノードの時間から足し始める。
        let mut total = base;
        for step in same_side.iter().rev() {
            let sum = match total {
                Some(before) => step.elapsed_ms() + before,
                None => step.elapsed_ms(),
            };
            self.remember(*step, sum);
            total = Some(sum);
        }
        total.unwrap_or_default()
    }

    /// ノード `node` の消費時間を表示する文字列。[`Node::time_text`] と同じ文字列。
    pub fn time_text(&mut self, node: Node<'_>) -> String {
        let total = self.total_elapsed_ms(node);
        let mut text = String::with_capacity(16);
        push_milliseconds_as_mss(&mut text, node.elapsed_ms());
        text.push_str(" / ");
        push_milliseconds_as_hhmmss(&mut text, total);
        text
    }

    fn remembered(&self, node: Node<'_>) -> Option<f64> {
        match self.by_ply.get(node.ply()) {
            Some(Some((id, total))) if *id == node.id() => Some(*total),
            _ => None,
        }
    }

    fn remember(&mut self, node: Node<'_>, total: f64) {
        let ply = node.ply();
        if self.by_ply.len() <= ply {
            self.by_ply.resize(ply + 1, None);
        }
        if let Some(slot) = self.by_ply.get_mut(ply) {
            *slot = Some((node.id(), total));
        }
    }
}
