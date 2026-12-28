//! 複製した後に変更しても、変更していない部分を共有する可変長の配列。

use std::sync::Arc;

/// 木の1つの `Chunk` が持つ要素の数は、最大で `2^BITS`。
const BITS: u32 = 5;
const WIDTH: usize = 1 << BITS;
const MASK: usize = WIDTH - 1;

#[derive(Debug)]
enum Chunk<T> {
    Leaf(Arc<Vec<Option<Arc<T>>>>),
    Inner(Arc<Vec<Chunk<T>>>),
}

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

/// 要素を末端に持つ 32 分木で表した、可変長の配列。
///
/// 複製は一定の時間で終わる。要素を変更すると、ルートからその要素までのうち、共有している部分だけを写す。
#[derive(Debug)]
pub(crate) struct SharedVec<T> {
    root: Chunk<T>,
    /// ルートから `Chunk::Leaf` までの段数。ルートが `Chunk::Leaf` なら 0。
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
    /// 空にした要素も数える。
    pub(crate) fn len(&self) -> usize {
        self.len
    }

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

    pub(crate) fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.slot_mut(index)?.as_mut().map(Arc::make_mut)
    }

    /// 要素を空にする。他の要素の位置は変わらない。
    pub(crate) fn clear_slot(&mut self, index: usize) {
        if let Some(slot) = self.slot_mut(index) {
            *slot = None;
        }
    }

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
    /// 複製した後に、どちらの配列も変更していなければ真を返す。
    pub(crate) fn shares_root_with(&self, other: &Self) -> bool {
        match (&self.root, &other.root) {
            (Chunk::Leaf(a), Chunk::Leaf(b)) => Arc::ptr_eq(a, b),
            (Chunk::Inner(a), Chunk::Inner(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// 同じ位置の `Chunk::Leaf` のうち、共有している数と、全部の数を返す。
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

    /// `tests/support/config.rs` の設定に合わせる。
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
        /// 位置は、今の長さで割った余りにする。
        Set(usize, i32),
        /// 位置は、今の長さで割った余りにする。
        ClearSlot(usize),
        /// 今の配列を複製して残す。
        Clone,
        /// 残した配列の1つに戻す。番号は、残した数で割った余りにする。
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

        /// 木が3段になる、1,024 個より多い要素からも始める。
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
