//! 合計の消費時間。

use super::{Node, NodeId, Record};
use crate::helpers::time::{push_milliseconds_as_hhmmss, push_milliseconds_as_mss};

/// 合計の消費時間を求め、求めた値を次の計算に使う。
///
/// [`Record::iter`] の順か、手順に沿ってノードを渡すと、1つのノードごとの計算が一定の時間で終わる。
/// 別の順に渡しても結果は変わらない。[`ElapsedTotals::new`] に渡した棋譜以外のノードは、複製した棋譜のものも、記憶を使わずに計算する。
#[derive(Debug, Clone)]
pub struct ElapsedTotals<'a> {
    record: &'a Record,
    /// 手数ごとに、最後に求めたノードと合計を持つ。
    by_ply: Vec<Option<(NodeId, f64)>>,
}

impl<'a> ElapsedTotals<'a> {
    /// `record` のノードの合計を求める値を作る。
    pub fn new(record: &'a Record) -> Self {
        Self {
            record,
            by_ply: Vec::new(),
        }
    }

    /// `node` を指した側の、その手までの消費時間の合計（ミリ秒）を返す。
    pub fn total_elapsed_ms(&mut self, node: Node<'_>) -> f64 {
        if !std::ptr::eq(node.record, self.record) {
            return ElapsedTotals::new(node.record).total_elapsed_ms(node);
        }
        let before = node.prev().and_then(|parent| parent.prev());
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
        // `f64` の和は足す順序で変わるため、開始局面に近い手から足す。0 を初期値にすると、`-0.0` が `0.0` に変わる。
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

    /// `node` の消費時間と合計の消費時間を `M:SS / HH:MM:SS` で返す。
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
