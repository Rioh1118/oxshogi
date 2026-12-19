//! 64 ビットのメルセンヌ・ツイスタ（C++ の `std::mt19937_64`）。Apery の鍵の乱数表を作るためだけに使う。
//!
//! 算法と定数は C++ の規格による（ISO/IEC 14882:2017 の [rand.eng.mers] の `mersenne_twister_engine` と、[rand.predef] の
//! `mt19937_64` の定数）。規格は、既定の種で作った値の 10000 番目の出力が 9981545732273789042 であることを求める。
//! 表は定数の計算で作るので、ここの関数は実行中には呼ばれない。

const STATE_WORDS: usize = 312;
const SHIFT_SIZE: usize = 156;
const MASK_BITS: u32 = 31;
const XOR_MASK: u64 = 0xb502_6f5a_a966_19e9;
const TEMPERING_U: u32 = 29;
const TEMPERING_D: u64 = 0x5555_5555_5555_5555;
const TEMPERING_S: u32 = 17;
const TEMPERING_B: u64 = 0x71d6_7fff_eda6_0000;
const TEMPERING_T: u32 = 37;
const TEMPERING_C: u64 = 0xfff7_eee0_0000_0000;
const TEMPERING_L: u32 = 43;
const INITIALIZATION_MULTIPLIER: u64 = 6_364_136_223_846_793_005;
/// `mt19937_64::default_seed`。
pub(super) const DEFAULT_SEED: u64 = 5489;

pub(super) struct Mt19937_64 {
    state: [u64; STATE_WORDS],
    next: usize,
}

// 定数の計算でだけ使うので、添字が外れればコンパイルが落ちる。
#[allow(clippy::indexing_slicing)]
impl Mt19937_64 {
    pub(super) const fn new(seed: u64) -> Self {
        let mut state = [0u64; STATE_WORDS];
        state[0] = seed;
        let mut i = 1;
        while i < STATE_WORDS {
            let previous = state[i - 1];
            state[i] = INITIALIZATION_MULTIPLIER
                .wrapping_mul(previous ^ (previous >> 62))
                .wrapping_add(i as u64);
            i += 1;
        }
        Self {
            state,
            next: STATE_WORDS,
        }
    }

    pub(super) const fn next_u64(&mut self) -> u64 {
        if self.next >= STATE_WORDS {
            self.twist();
        }
        let mut y = self.state[self.next];
        self.next += 1;
        y ^= (y >> TEMPERING_U) & TEMPERING_D;
        y ^= (y << TEMPERING_S) & TEMPERING_B;
        y ^= (y << TEMPERING_T) & TEMPERING_C;
        y ^ (y >> TEMPERING_L)
    }

    const fn twist(&mut self) {
        let lower_mask: u64 = (1 << MASK_BITS) - 1;
        let upper_mask = !lower_mask;
        let mut i = 0;
        while i < STATE_WORDS {
            let joined =
                (self.state[i] & upper_mask) | (self.state[(i + 1) % STATE_WORDS] & lower_mask);
            let mut shifted = joined >> 1;
            if joined & 1 != 0 {
                shifted ^= XOR_MASK;
            }
            self.state[i] = self.state[(i + SHIFT_SIZE) % STATE_WORDS] ^ shifted;
            i += 1;
        }
        self.next = 0;
    }
}
