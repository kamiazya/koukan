//! 種から決まる乱数(`xoshiro128++`。種は `SplitMix64` で広げる)。依存を足さずに、どの環境(CPU の種類・テスト)でも同じ並びになる。
//! 暗号には使わない(動きや模様のばらつきだけ)。

/// 乱数の並び。
#[derive(Clone, Debug)]
pub struct Rng {
    s: [u32; 4],
}

impl Rng {
    /// 種 `seed` から作る。同じ種なら同じ並び。
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut z = seed;
        let mut next = || {
            z = z.wrapping_add(GOLDEN);
            mix64(z)
        };
        let (a, b) = (next(), next());
        #[expect(
            clippy::cast_possible_truncation,
            reason = "上と下の 32 ビットに分ける(切り捨てが目的)"
        )]
        let s = [a as u32, (a >> 32) as u32, b as u32, (b >> 32) as u32];
        // すべて 0 の状態からは 0 しか出ないので避ける(SplitMix64 の 2 つがどちらも 0 になる種はないが、念のため)
        Self {
            s: if s == [0; 4] { [1, 0, 0, 0] } else { s },
        }
    }

    /// いまの状態(要約 `Habitat::digest` に混ぜる)。
    #[must_use]
    pub fn state(&self) -> [u32; 4] {
        self.s
    }

    /// 次の 32 ビット。
    pub fn next_u32(&mut self) -> u32 {
        let [s0, s1, s2, s3] = &mut self.s;
        let out = s0.wrapping_add(*s3).rotate_left(7).wrapping_add(*s0);
        let t = *s1 << 9;
        *s2 ^= *s0;
        *s3 ^= *s1;
        *s1 ^= *s2;
        *s0 ^= *s3;
        *s2 ^= t;
        *s3 = s3.rotate_left(11);
        out
    }

    /// 0 以上 1 未満(上の 24 ビットを使う。f32 の仮数に収まり、1 にならない)。
    pub fn next_f32(&mut self) -> f32 {
        #[expect(clippy::cast_precision_loss, reason = "24 ビットは f32 に誤差なく入る")]
        let v = (self.next_u32() >> 8) as f32;
        v * (1.0 / 16_777_216.0)
    }

    /// −1 以上 1 未満。
    pub fn signed(&mut self) -> f32 {
        self.next_f32() * 2.0 - 1.0
    }

    /// 表か裏か。
    pub fn next_bool(&mut self) -> bool {
        self.next_u32() >> 31 != 0
    }

    /// 長さ `len` の並びの番号(0 以上 `len` 未満。空なら 0)。
    pub fn index(&mut self, len: usize) -> usize {
        usize::try_from(self.next_int(u32::try_from(len).unwrap_or(u32::MAX))).unwrap_or(0)
    }

    /// 0 以上 `until` 未満(偏る所は引き直す)。
    pub fn next_int(&mut self, until: u32) -> u32 {
        if until <= 1 {
            return 0;
        }
        // until の倍数に収まる所だけを使う(余りの偏りをなくす)
        let zone = u32::MAX - (u32::MAX % until + 1) % until;
        loop {
            let v = self.next_u32();
            if v <= zone {
                return v % until;
            }
        }
    }

    /// 0 以上 1 未満の倍精度(53 ビット)。
    pub fn next_f64(&mut self) -> f64 {
        let hi = u64::from(self.next_u32() >> 6);
        let lo = u64::from(self.next_u32() >> 5);
        #[expect(clippy::cast_precision_loss, reason = "53 ビットは f64 に誤差なく入る")]
        let v = ((hi << 27) + lo) as f64;
        v / 9_007_199_254_740_992.0
    }
}

/// 種 `key` から決まる 0 以上 1 未満の数(`SplitMix64` の 1 歩。並びを持たずに、番号ごとの決まった値が要る所 — 風・ゆらぎの波の位相 — で使う)。
#[must_use]
pub fn unit_of(key: u64) -> f32 {
    let z = mix64(key.wrapping_add(GOLDEN));
    f32::from(u16::try_from(z >> 48).unwrap_or(0)) / 65_536.0
}

/// `SplitMix64` の 1 歩で足す数(黄金比の 2⁶⁴ 倍)。番号を散らす掛け算にも使う。
pub const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;
/// `SplitMix64` の混ぜ方の 1 つ目の掛け算(番号を散らす掛け算にも使う)と 2 つ目。
pub const MIX: u64 = 0xBF58_476D_1CE4_E5B9;
const MIX_2: u64 = 0x94D0_49BB_1331_11EB;

/// `SplitMix64` の混ぜ方(64 ビットをよく散らした 64 ビットに。足す数 [`GOLDEN`] は呼ぶ側で足す)。
#[must_use]
pub const fn mix64(v: u64) -> u64 {
    let mut z = v;
    z = (z ^ (z >> 30)).wrapping_mul(MIX);
    z = (z ^ (z >> 27)).wrapping_mul(MIX_2);
    z ^ (z >> 31)
}

/// splitmix32 の混ぜ方(番号を散らす。32 ビット)。
#[must_use]
pub const fn mix32(x: u32) -> u32 {
    let mut z = x.wrapping_add(0x9e37_79b9);
    z = (z ^ (z >> 16)).wrapping_mul(0x85eb_ca6b);
    z = (z ^ (z >> 13)).wrapping_mul(0xc2b2_ae35);
    z ^ (z >> 16)
}

/// xorshift32(13・17・5)の 1 歩。前に決めた配置をそのまま保つための古い並び(新しく使うのは [`Rng`])。
pub fn xorshift32(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

/// xorshift64(13・7・17)の 1 歩。前に決めた探し方をそのまま保つための古い並び(新しく使うのは [`Rng`])。
pub fn xorshift64(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}
