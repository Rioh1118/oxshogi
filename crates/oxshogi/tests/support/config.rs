//! 性質のテストの設定。`#[path]` で、性質のテストのファイルごとに読み込む。

use proptest::test_runner::{Config as ProptestConfig, RngSeed};

/// 必須の検査で使う種。変えると入力が全部変わる。
const SEED: u64 = 0x6f78_7368_6f67_6931;

/// 種と件数を固定し、反例をファイルに残さない設定。環境変数（`PROPTEST_RNG_SEED`・`PROPTEST_CASES`）で種か件数を
/// 渡したときは、それを使う。種を変えて長く回すのは手元で行う。
pub fn config(cases: u32) -> ProptestConfig {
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
            RngSeed::Fixed(SEED)
        },
        failure_persistence: None,
        ..from_env
    }
}
