//! 乱数を使うテストの設定。各テストのファイルが `#[path]` で読み込む。

use proptest::test_runner::{Config as ProptestConfig, RngSeed};

/// 変えると、全部の入力が変わる。
const SEED: u64 = 0x6f78_7368_6f67_6931;

/// 乱数の種と件数を固定し、反例をファイルに保存しない設定を返す。
///
/// 環境変数 `PROPTEST_RNG_SEED` と `PROPTEST_CASES` を指定すると、その値を使う。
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
