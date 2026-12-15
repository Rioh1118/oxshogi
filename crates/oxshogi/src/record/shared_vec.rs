//! 複製した値どうしで中身を共有する配列。棋譜の版がノードを並べるのに使う。
//!
//! 32 分木で、葉は要素を `Arc` で持つ。複製はルートの `Arc` を写すだけ。書き換えは `Arc::make_mut` で、
//! 共有している節だけを葉からルートまで写す。共有していなければ、その場で書き換える。
//!
//! 枠は空にでき（[`SharedVec::clear_slot`]）、空の枠は要素の分のメモリを持たない。空にしても詰めず、添字は変わらない。

use std::sync::Arc;

const BITS: u32 = 5;
const WIDTH: usize = 1 << BITS;
const MASK: usize = WIDTH - 1;

#[derive(Debug)]
enum Chunk<T> {
    Leaf(Arc<Vec<Option<Arc<T>>>>),
    Inner(Arc<Vec<Chunk<T>>>),
}

// `T: Clone` を求めないよう手で書く。写すのは `Arc` だけ。
impl<T> Clone for Chunk<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Leaf(items) => Self::Leaf(Arc::clone(items)),
            Self::Inner(children) => Self::Inner(Arc::clone(children)),
        }
    }
}

impl<T> Chunk<T> {
    fn empty(height: u32) -> Self {
        if height == 0 {
            Self::Leaf(Arc::new(Vec::new()))
        } else {
            Self::Inner(Arc::new(Vec::new()))
        }
    }
}

#[derive(Debug)]
pub(crate) struct SharedVec<T> {
    root: Chunk<T>,
    /// 葉の上に重なる節の数。0 ならルートが葉。
    height: u32,
    len: usize,
}

impl<T> Clone for SharedVec<T> {
    fn clone(&self) -> Self {
        Self {
            root: self.root.clone(),
            height: self.height,
            len: self.len,
        }
    }
}

impl<T> Default for SharedVec<T> {
    fn default() -> Self {
        Self {
            root: Chunk::empty(0),
            height: 0,
            len: 0,
        }
    }
}

fn slot(index: usize, height: u32) -> usize {
    (index >> (BITS * height)) & MASK
}

impl<T: Clone> SharedVec<T> {
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// 添字 `index` の要素。範囲の外か、空にした枠なら `None`。
    pub(crate) fn get(&self, index: usize) -> Option<&T> {
        if index >= self.len {
            return None;
        }
        let mut chunk = &self.root;
        let mut height = self.height;
        loop {
            match chunk {
                Chunk::Leaf(items) => return items.get(index & MASK)?.as_deref(),
                Chunk::Inner(children) => {
                    chunk = children.get(slot(index, height))?;
                    height = height.checked_sub(1)?;
                }
            }
        }
    }

    /// 書き換える要素を返す。範囲の外か、空にした枠なら `None`。共有している節と要素は、ここで写す。
    pub(crate) fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.slot_mut(index)?.as_mut().map(Arc::make_mut)
    }

    /// 添字 `index` の枠を空にする。範囲の外なら何もしない。
    pub(crate) fn clear_slot(&mut self, index: usize) {
        if let Some(slot) = self.slot_mut(index) {
            *slot = None;
        }
    }

    // 共有している節は、ここで写す。
    fn slot_mut(&mut self, index: usize) -> Option<&mut Option<Arc<T>>> {
        if index >= self.len {
            return None;
        }
        let mut chunk = &mut self.root;
        let mut height = self.height;
        loop {
            match chunk {
                Chunk::Leaf(items) => return Arc::make_mut(items).get_mut(index & MASK),
                Chunk::Inner(children) => {
                    chunk = Arc::make_mut(children).get_mut(slot(index, height))?;
                    height = height.checked_sub(1)?;
                }
            }
        }
    }

    pub(crate) fn push(&mut self, item: T) {
        let capacity = WIDTH.checked_pow(self.height + 1).unwrap_or(usize::MAX);
        if self.len == capacity {
            let old = std::mem::replace(&mut self.root, Chunk::empty(0));
            self.root = Chunk::Inner(Arc::new(vec![old]));
            self.height += 1;
        }
        let index = self.len;
        let mut chunk = &mut self.root;
        let mut height = self.height;
        loop {
            match chunk {
                Chunk::Leaf(items) => {
                    Arc::make_mut(items).push(Some(Arc::new(item)));
                    self.len += 1;
                    return;
                }
                Chunk::Inner(children) => {
                    let Some(below) = height.checked_sub(1) else {
                        return;
                    };
                    let children = Arc::make_mut(children);
                    let at = slot(index, height);
                    if at == children.len() {
                        children.push(Chunk::empty(below));
                    }
                    let Some(child) = children.get_mut(at) else {
                        return;
                    };
                    chunk = child;
                    height = below;
                }
            }
        }
    }
}

#[cfg(test)]
impl<T> SharedVec<T> {
    /// ルートを共有していれば真。複製しただけで、何も写していないことを見る。
    pub(crate) fn shares_root_with(&self, other: &Self) -> bool {
        match (&self.root, &other.root) {
            (Chunk::Leaf(a), Chunk::Leaf(b)) => Arc::ptr_eq(a, b),
            (Chunk::Inner(a), Chunk::Inner(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// 2つの配列の同じ位置の葉のうち、共有している葉の数と、葉の数。
    pub(crate) fn shared_leaves(&self, other: &Self) -> (usize, usize) {
        fn walk<T>(a: &Chunk<T>, b: Option<&Chunk<T>>, counts: &mut (usize, usize)) {
            match a {
                Chunk::Leaf(items) => {
                    counts.1 += 1;
                    if matches!(b, Some(Chunk::Leaf(other)) if Arc::ptr_eq(items, other)) {
                        counts.0 += 1;
                    }
                }
                Chunk::Inner(children) => {
                    let others = match b {
                        Some(Chunk::Inner(others)) => Some(others),
                        _ => None,
                    };
                    for (at, child) in children.iter().enumerate() {
                        walk(child, others.and_then(|others| others.get(at)), counts);
                    }
                }
            }
        }
        let mut counts = (0, 0);
        walk(&self.root, Some(&other.root), &mut counts);
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_what_was_pushed_across_several_levels() {
        let mut shared = SharedVec::default();
        let count = WIDTH * WIDTH * 2 + 7;
        for i in 0..count {
            shared.push(i);
        }
        assert_eq!(shared.len(), count);
        assert!((0..count).all(|i| shared.get(i) == Some(&i)));
        assert_eq!(shared.get(count), None);
    }

    #[test]
    fn writing_a_clone_leaves_the_original_unchanged() {
        let mut original = SharedVec::default();
        for i in 0..2000 {
            original.push(i);
        }
        let mut changed = original.clone();
        *changed.get_mut(1500).unwrap() = -1;
        changed.push(2000);
        assert_eq!(original.get(1500), Some(&1500));
        assert_eq!(original.len(), 2000);
        assert_eq!(changed.get(1500), Some(&-1));
        assert_eq!(changed.get(2000), Some(&2000));
    }

    #[test]
    fn a_write_copies_only_the_path_to_the_written_item() {
        let mut original = SharedVec::default();
        for i in 0..(WIDTH * WIDTH) {
            original.push(i as i64);
        }
        let mut changed = original.clone();
        *changed.get_mut(0).unwrap() = -1;
        let (Chunk::Inner(before), Chunk::Inner(after)) = (&original.root, &changed.root) else {
            panic!("2段の木になっていない");
        };
        let shared_leaves = before
            .iter()
            .zip(after.iter())
            .filter(|pair| match pair {
                (Chunk::Leaf(a), Chunk::Leaf(b)) => Arc::ptr_eq(a, b),
                _ => false,
            })
            .count();
        assert_eq!(shared_leaves, WIDTH - 1);
    }
}

#[cfg(test)]
mod properties {
    use super::*;
    use proptest::prelude::*;
    use proptest::test_runner::RngSeed;

    /// `tests/support/config.rs` と同じ決まり: 種と件数を固定し、反例をファイルに残さない。環境変数で渡せば、それを使う。
    fn config(cases: u32) -> ProptestConfig {
        let from_env = ProptestConfig::default();
        ProptestConfig {
            cases: if std::env::var_os("PROPTEST_CASES").is_some() {
                from_env.cases
            } else {
                cases
            },
            rng_seed: if std::env::var_os("PROPTEST_RNG_SEED").is_some() {
                from_env.rng_seed
            } else {
                RngSeed::Fixed(0x6f78_7368_6f67_6931)
            },
            failure_persistence: None,
            ..from_env
        }
    }

    #[derive(Debug, Clone)]
    enum Operation {
        Push(i32),
        /// 添字は今の長さで割った余りにする。
        Set(usize, i32),
        /// 添字は今の長さで割った余りにする。
        ClearSlot(usize),
        /// 今の版を複製して取っておく。
        Clone,
        /// 取っておいた版の1つへ戻る。添字は取っておいた数で割った余りにする。
        Restore(usize),
    }

    fn operation() -> impl Strategy<Value = Operation> {
        prop_oneof![
            6 => any::<i32>().prop_map(Operation::Push),
            3 => (any::<usize>(), any::<i32>()).prop_map(|(index, value)| Operation::Set(index, value)),
            1 => any::<usize>().prop_map(Operation::ClearSlot),
            1 => Just(Operation::Clone),
            1 => any::<usize>().prop_map(Operation::Restore),
        ]
    }

    proptest! {
        #![proptest_config(config(64))]

        // 要件 7: 操作の列を `Vec`（空にした枠は `None`）と並べて流し、途中で取った全部の版で中身が `Vec` と同じ。取っておいた版へ戻るたびに
        // 列が短くなるので、先に積んだ列から始めて、木が3段（1,025 要素より多い）になる場合も作る。
        #[test]
        fn every_version_holds_what_a_vec_would(
            prefix in proptest::collection::vec(any::<i32>(), 0..2500),
            operations in proptest::collection::vec(operation(), 0..3000),
        ) {
            let mut shared = SharedVec::default();
            let mut model = Vec::new();
            for value in prefix {
                shared.push(value);
                model.push(Some(value));
            }
            let mut versions: Vec<(SharedVec<i32>, Vec<Option<i32>>)> = Vec::new();
            for operation in operations {
                match operation {
                    Operation::Push(value) => {
                        shared.push(value);
                        model.push(Some(value));
                    }
                    Operation::Set(index, value) if !model.is_empty() => {
                        let index = index % model.len();
                        if let Some(item) = shared.get_mut(index) {
                            *item = value;
                        }
                        if let Some(item) = &mut model[index] {
                            *item = value;
                        }
                    }
                    Operation::Set(..) => {}
                    Operation::ClearSlot(index) if !model.is_empty() => {
                        let index = index % model.len();
                        shared.clear_slot(index);
                        model[index] = None;
                    }
                    Operation::ClearSlot(_) => {}
                    Operation::Clone => versions.push((shared.clone(), model.clone())),
                    Operation::Restore(index) if !versions.is_empty() => {
                        (shared, model) = versions[index % versions.len()].clone();
                    }
                    Operation::Restore(_) => {}
                }
            }
            versions.push((shared, model));
            for (shared, model) in &versions {
                prop_assert_eq!(shared.len(), model.len());
                for (index, value) in model.iter().enumerate() {
                    prop_assert_eq!(shared.get(index), value.as_ref());
                }
                prop_assert_eq!(shared.get(model.len()), None);
            }
        }
    }
}
