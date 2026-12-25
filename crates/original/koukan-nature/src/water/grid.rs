//! 水面の高さの升目。円い水面を `N` × `N` の升目の高さとして、波の式(隣の升の平均へ引かれ、前の高さとの差で進む。Hugo Elias「2D
//! Water」の形)で毎回進める。水面に外から触れる所(どこで触れるかは呼ぶ側が決める)は升目をつつくだけで、波は自然に重なり(山と山で
//! 強まり、山と谷で打ち消す)、縁ではね返り、升ごとに決めた所で弱まる。描き手は升目の傾き([`GridWater::slopes`])を絵として読み、
//! 水の下のずれ(屈折)と照り返しに使う。輪の数がいくつでも、描く重さは変わらない(1 刻みの重さは升の数 N² に比例する)。
//!
//! 座標は水面の x・z(円の真ん中が原点)。升目は `-extent`〜`extent` の正方形で、半径 `extent` の外は縁(高さ 0 のまま)。

use koukan_util::units::Seconds;
/// 升目の一辺の数の既定と上限。升目の正方形の一辺(円の直径)を L、一辺の升の数を N とすると 1 升は L/N で、升目で表せる
/// いちばん短い波は 4L/N になる。上限は描き手の絵の大きさで決まる。
pub const N: usize = 128;
pub const MAX_N: usize = 512;
/// 手本の計算だけで使える升目の一辺の上限(描き手の絵には入らない)。
pub const MAX_REFERENCE_N: usize = 2048;
/// Elias の式のクーラン数の 2 乗(隣の 4 升の平均の 2 倍 − 前の高さ)。
const ELIAS: f32 = 0.5;
/// [`N`] の f32(数の変換の印を使わないため。テストで同じか確かめる)。
pub const N_F32: f32 = 128.0;
/// 進める刻み(秒)と、1 回に進める秒の上限(止まっていたあとの長い間は追いつこうとしない。刻み 4 つ分のほうが長ければそちら)。上限を
/// 刻みの数個分で切ると、描く枚数が少ないとき 1 枚の間が上限を超え、波が実際より遅く広がる。そこで上限は、呼ぶ側が見込むいちばん
/// 少ない描く枚数から選び、そこまでは実際の速さで進める。上限に刻み 1 つ分を足して、前の枚の端数を捨てない。
pub const STEP: f32 = 1.0 / 60.0;
pub const MAX_OWED: f32 = 0.25;
const OWED_SLACK: f32 = 1e-6;
/// 1 刻みで残る波の割合(水の粘りと、升目の細かさで消えない波を弱める。1 秒で 0.97^60 ≒ 16%。雨の輪は 1 秒ほどで消える)。
pub const DAMP: f32 = 0.97;
/// 実際の波の速さで進めるとき: 1 秒で残る波の割合(前の 0.97^60 と同じ)と、この波の式で波が 1 刻みに進む升の数(1/√2)・
/// 升目で表せるいちばん短い波(升 4 つ分)。
pub const KEEP_PER_SECOND: f32 = 0.161;
const CELLS_PER_STEP: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// 波が 1 刻みに進む升の数(クーラン数)の上限と下限。2 次元の波の式は 1/√2 を超えると崩れる(Elias の式はちょうど上限)。
/// 小さくすると同じ秒を細かい刻みで進める(手本と軽量版を切り替えるつまみ)。
pub const COURANT_MAX: f32 = CELLS_PER_STEP;
pub const COURANT_MIN: f32 = 0.05;

/// 升目の進め方のつまみ(手本と軽量版): クーラン数・波を弱める式・つつく山の広さの下限(m。0 なら升目の[`SPREAD`] 升。
/// 升目によらない本物の大きさにすると、升目を細かくしても同じ山になる)・つつく山の速さを決める秒(0 ならこの升目のクーラン数が上限のとき
/// の刻み)。
///
/// 升目は前の高さとの差を速さとみなすので、つつく山(「前は 0、いまは山」)は山の高さ ÷ 刻みの速さで打ち出す。刻みは升の大きさに
/// 比例するので、決めた秒にしないと、升目を細かくするほど強く打ち出す(手本が升目の細かさで収まらない)。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stepping {
    pub courant: f32,
    pub damping: Damping,
    pub poke_width: f32,
    pub impulse: f32,
    pub stencil: Stencil,
}

impl Stepping {
    /// 刻みを細かくしない、計算の軽い設定(`physical` と同じ)。
    pub const DEVICE: Self = Self {
        courant: COURANT_MAX,
        damping: Damping::Elias,
        poke_width: 0.0,
        impulse: 0.0,
        stencil: Stencil::Cross,
    };
}

/// 隣の升の読み方(手本と軽量版のつまみ)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stencil {
    /// 上下左右の 4 升(Elias の形)。波の速さが向きで違い、細かい波ほど斜めに速く進むので、升 4〜8 つ分の輪は角の丸い四角になる。
    Cross,
    /// 斜めの 4 升も 1/4 の重みで足す 9 点の形(ラプラシアン ≈ (4×上下左右 + 斜め − 20×真ん中) / 6)。波の速さの向きの違いが 4 次の小ささになり、
    /// 輪が丸い(クーラン数の上限は √(3/4) で、1/√2 のままでよい)。
    Square,
}

/// 波を弱める式(手本と軽量版のつまみ)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Damping {
    /// Elias の形: 新しい高さ全体に 1 刻みで残る割合を掛ける(計算の軽い形)。前の高さにも掛かるので、波を引き戻す見かけの力が足され
    /// (波の式に 2γ/Δt の質量の項が入るのと同じ)、刻みが細かいほど長い波が遅れ、真ん中が揺れ続ける。
    Elias,
    /// 速さに比例する抵抗(`h_tt + 2γ h_t = c² ∇² h` の差分。振幅が 1 秒で [`KEEP_PER_SECOND`] の平方根に減るのは Elias の形と同じ)。手本。
    Viscous,
}
const SHORTEST_CELLS: f32 = 4.0;
/// 減衰を強める升([`GridWater::cover`] で決める)で、ふつうの升の残る割合に掛ける割合(波はほとんど通らない)。
pub const UNDER_PAD: f32 = 0.6;
/// つついたときの山の広がり(升。ガウスの標準偏差)。
pub const SPREAD: f32 = 0.8;

/// 水面の高さの升目。
#[derive(Clone, Debug)]
pub struct GridWater {
    extent: f32,
    /// 一辺の升の数・1 刻みの秒・1 刻みで残る割合。
    n: usize,
    step: f32,
    damp: f32,
    /// 波が 1 刻みに進む升の数の 2 乗(クーラン数の 2 乗。Elias の式は 1/2)と、つついたとき前の高さにも足す割合(1 − 刻み ÷ 打ち出す秒。
    /// 刻みを細かくしない設定では 0)。前の高さにも足すと、山の速さが 山の高さ ÷ 打ち出す秒 になる(`Stepping` の `impulse`。足さないと、刻みが細かいほど
    /// 強く打ち出し、内側に長い尾を引いた)。
    courant2: f32,
    lag: f32,
    damping: Damping,
    stencil: Stencil,
    /// つつく山の広さ(ガウスの標準偏差)の下限(水面の座標。0 なら升目の [`SPREAD`] 升)。
    wide: f32,
    now: Vec<f32>,
    before: Vec<f32>,
    /// 升ごとの残る割合(縁の外は 0。減衰を強める升は小さい)。
    keep: Vec<f32>,
    /// 升の列(行)の真ん中の座標(x にも z にも使う)。
    coords: Vec<f32>,
    /// 進めていない時間(秒)。
    owed: f32,
    /// GPU で進めるときの、まだ渡していない仕事(None なら CPU で進める。[`Self::defer`])。
    plan: Option<GridPlan>,
}

/// GPU で進める升目の、渡すまでにたまった仕事(手本と軽量版: 1 刻みの重さは升の数 N² に比例し、[`GridWater::physical`] では
/// 升を細かくすると刻みも短くなって 1 秒あたりの刻みの数が N に比例するので、1 秒(1 枚)あたりの重さは N³ に比例する。大きい升目を
/// CPU で毎枚進めると 1 枚の時間の予算を超えうるので、GPU に移す)。GPU の側(`gpu`。
/// feature `gpu`)が、区切りごとに「つつく → 刻む」の順で同じ式を GPU で動かす。高さは GPU だけが持つ。
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct GridPlan {
    /// つつく山: x・z(水面の座標)・高さ・広さ(ガウスの標準偏差。届くのはその 3 倍)。
    pub pokes: Vec<[f32; 4]>,
    /// 区切り: (ここまでのつつく山の数, そのあと進める刻みの数)。つつく山は前の区切りの続きから。
    pub runs: Vec<(u32, u32)>,
    /// 升ごとの残る割合([`GridWater::keep`])を送り直すか(作った・減衰を強める升が変わった)。
    pub keep_changed: bool,
    /// 高さを静かな水に戻すか(描かずに長く進めて、ためられる仕事の上限を超えた。そのころには波はほぼ静まっている)。
    pub restart: bool,
}

/// 1 枚に渡せる区切りとつつく山の上限(GPU の `gpu` と同じ)。超えたら、ためた仕事を捨てて静かな水からやり直す。
pub const PLAN_RUNS: usize = 64;
pub const PLAN_POKES: usize = 256;

impl GridPlan {
    // ためた仕事を捨てて、静かな水からやり直す印を付ける
    fn overflow(&mut self) {
        self.pokes.clear();
        self.runs.clear();
        self.restart = true;
    }
}

/// 1 刻みの式の係数(CPU の `tick_fine` と GPU の `water.wgsl` で同じ): 新しい高さ = (C²×隣の和 + 真ん中×高さ − 戻す×前の高さ) × 掛ける、
/// それに升ごとの残る割合 × 升の割合。9 点なら隣の和は (4×上下左右 + 斜め) / 6。つついたとき前の高さにも足す割合 `lag`。
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Kernel {
    pub c2: f32,
    pub centre: f32,
    pub back: f32,
    pub scale: f32,
    pub local: f32,
    pub square: bool,
    pub lag: f32,
}

impl GridWater {
    /// 半径 `extent` の水面の升目(静かな水。一辺 [`N`] 升・[`STEP`] 秒刻みの決まった作り)。
    #[must_use]
    pub fn new(extent: f32) -> Self {
        Self::sized(extent, N, STEP, DAMP)
    }

    /// 実際の波の速さで広がる升目: 水面の座標の 1 が `ripples` の m で、半径 `extent` を一辺 `n` 升(`MAX_N` まで)。刻みの秒は、
    /// 升目で表せる波(升 4 つ分と、大きさの倍率 1 の輪の波長の長いほう)の群速度で波が進むように決める(この波の式では、波は 1 刻みに
    /// 1/√2 升進む)。水面の物理の大きさによらず、同じ m/秒で広がる。
    #[must_use]
    pub fn physical(extent: f32, ripples: crate::water::ripple::Ripples, n: usize) -> Self {
        Self::physical_with(extent, ripples, n.clamp(8, MAX_N), Stepping::DEVICE)
    }

    /// [`Self::physical`] の細かさのつまみつき(手本と軽量版): 一辺 `n` 升(8〜[`MAX_REFERENCE_N`]。[`MAX_N`]
    /// より細かい升目は描き手の絵に入らないので、手本の計算だけ)、波が 1 刻みに進む升の数 `courant` ([`COURANT_MIN`]〜
    /// [`COURANT_MAX`]。小さいほど刻みが細かい)、波を弱める式、つつく山の広さの下限([`Stepping`])。[`Stepping::DEVICE`]
    /// なら[`Self::physical`] と同じ升目(最後の桁まで)。
    #[must_use]
    pub fn physical_with(extent: f32, ripples: crate::water::ripple::Ripples, n: usize, stepping: Stepping) -> Self {
        let n = n.clamp(8, MAX_REFERENCE_N);
        let courant = stepping.courant.clamp(COURANT_MIN, COURANT_MAX);
        let cell_m = 2.0 * extent * ripples.unit / f32::from(u16::try_from(n).unwrap_or(u16::MAX));
        let wavelength = (SHORTEST_CELLS * cell_m).max(crate::water::ripple::RING_WAVELENGTH);
        let speed = crate::water::ripple::group_speed(wavelength);
        let step = (cell_m * courant / speed.max(1e-4)).clamp(1e-4, 0.1);
        let mut g = Self::sized(extent, n, step, KEEP_PER_SECOND.powf(step));
        // 上限は Elias の式のまま(1/√2 の 2 乗は f32 で 1/2 にならない)
        if courant < COURANT_MAX {
            g.courant2 = courant * courant;
        }
        // 打ち出す秒(決めていなければ、この升目のクーラン数が上限のときの刻み)
        let impulse = if stepping.impulse > 0.0 {
            stepping.impulse
        } else if courant < COURANT_MAX {
            step * COURANT_MAX / courant
        } else {
            step
        };
        if step < impulse {
            g.lag = (1.0 - step / impulse).clamp(0.0, 1.0);
        }
        g.damping = stepping.damping;
        g.stencil = stepping.stencil;
        g.wide = (stepping.poke_width / ripples.unit.max(1e-6)).max(0.0);
        g
    }

    fn sized(extent: f32, n: usize, step: f32, damp: f32) -> Self {
        let mut g = Self {
            extent,
            n,
            step,
            damp,
            courant2: ELIAS,
            lag: 0.0,
            damping: Damping::Elias,
            stencil: Stencil::Cross,
            wide: 0.0,
            now: vec![0.0; n * n],
            before: vec![0.0; n * n],
            keep: vec![0.0; n * n],
            coords: Vec::with_capacity(n),
            owed: 0.0,
            plan: None,
        };
        let c = g.cell();
        let mut at = -extent + c / 2.0;
        for _ in 0..n {
            g.coords.push(at);
            at += c;
        }
        g.cover(&[]);
        g
    }

    /// 一辺の升の数。
    #[must_use]
    pub const fn side(&self) -> usize {
        self.n
    }

    /// 1 刻みの秒。
    #[must_use]
    pub const fn step(&self) -> f32 {
        self.step
    }

    /// 升目の半径。
    #[must_use]
    pub const fn extent(&self) -> f32 {
        self.extent
    }

    /// 1 升の大きさ(水面の座標)。
    #[must_use]
    pub fn cell(&self) -> f32 {
        2.0 * self.extent / f32::from(u16::try_from(self.n).unwrap_or(u16::MAX))
    }

    /// 升 (i, j) の真ん中の x・z。
    fn center(&self, i: usize, j: usize) -> (f32, f32) {
        (self.coords[i], self.coords[j])
    }

    /// 丸い範囲 `covers` の中の升を、減衰を強める升にする(範囲が変わったら毎回呼ぶ)。
    pub fn cover(&mut self, covers: &[Cover]) {
        let r2 = self.extent * self.extent;
        for j in 0..self.n {
            for i in 0..self.n {
                let (x, z) = self.center(i, j);
                let inside = x * x + z * z < r2;
                let under = covers.iter().any(|c| (x - c.x).hypot(z - c.z) < c.r);
                self.keep[j * self.n + i] = match (inside, under) {
                    (false, _) => 0.0,
                    (true, true) => self.damp * UNDER_PAD,
                    (true, false) => self.damp,
                };
            }
        }
        if let Some(plan) = &mut self.plan {
            plan.keep_changed = true;
        }
    }

    /// 丸い範囲 `walls`(水面の座標の x・z と半径の丸の並び)の中の升を縁にする(波は通り抜けず、はね返る。置き直したら
    /// また呼ぶ。`cover` を呼ぶと消える)。
    pub fn wall(&mut self, walls: &[[f32; 3]]) {
        // 丸ごとに、丸を囲む升だけを見る(丸が多くても升目全体は見ない。升の真ん中の並びは小さい順)
        let coords = &self.coords;
        let span =
            |mid: f32, r: f32| coords.partition_point(|&v| v < mid - r)..coords.partition_point(|&v| v <= mid + r);
        for &[cx, cz, r] in walls {
            for j in span(cz, r) {
                for i in span(cx, r) {
                    let (x, z) = self.center(i, j);
                    if (x - cx).hypot(z - cz) < r {
                        self.keep[j * self.n + i] = 0.0;
                    }
                }
            }
        }
        if let Some(plan) = &mut self.plan {
            plan.keep_changed = true;
        }
    }

    /// 升目で表せるいちばん短い波(水面の座標): ふつうは升 4 つ分。つつく山の広さに下限があれば、その山が立てる波のいちばん強い波長
    /// (2π × 広さ。ガウスの山の波の強さは波数 1/広さ で山になる)。これより短い輪は、呼ぶ側が弱めて入れる。
    #[must_use]
    pub fn shortest(&self) -> f32 {
        let c = self.cell();
        if self.wide > SPREAD * c {
            std::f32::consts::TAU * self.wide
        } else {
            SHORTEST_CELLS * c
        }
    }

    /// (x, z) を高さ `height` だけ持ち上げる(水面に物が触れる。山のまわりはガウスで広がる)。縁の外は動かさない。山の広さに下限が
    /// あれば([`Stepping`])、広げた分だけ高くして同じ傾きにする。
    pub fn poke(&mut self, x: f32, z: f32, height: f32) {
        let c = self.cell();
        let own = SPREAD * c;
        let (spread, reach, height) = if self.wide > own {
            (self.wide, 3.0 * self.wide, height * self.wide / own)
        } else {
            (own, SPREAD * 3.0 * c, height)
        };
        if let Some(plan) = &mut self.plan {
            if plan.pokes.len() >= PLAN_POKES {
                plan.overflow();
            }
            plan.pokes.push([x, z, height, spread]);
            return;
        }
        for j in 0..self.n {
            let dz = self.coords[j] - z;
            if dz.abs() > reach {
                continue;
            }
            for i in 0..self.n {
                let dx = self.coords[i] - x;
                let k = j * self.n + i;
                if dx.abs() > reach || self.keep[k] <= 0.0 {
                    continue;
                }
                let lift = height * (-(dx * dx + dz * dz) / (2.0 * spread * spread)).exp();
                self.now[k] += lift;
                if self.lag.to_bits() != 0 {
                    self.before[k] += lift * self.lag;
                }
            }
        }
    }

    /// (x, z) から半径 `reach` の中の升の、列と行の範囲(始めと終わりの次。升目に掛からなければ None)。
    #[must_use]
    pub fn span(&self, x: f32, z: f32, reach: f32) -> Option<(usize, usize, usize, usize)> {
        if !(reach.is_finite() && x.is_finite() && z.is_finite()) {
            return None;
        }
        // 升の真ん中の座標は小さい順に並んでいるので、範囲の端を二分探索で探す
        let range = |v: f32| {
            (
                self.coords.partition_point(|&c| c < v - reach),
                self.coords.partition_point(|&c| c <= v + reach),
            )
        };
        let ((i0, i1), (j0, j1)) = (range(x), range(z));
        (i0 < i1 && j0 < j1).then_some((i0, i1, j0, j1))
    }

    /// 升 `i` の真ん中の座標(x にも z にも使う。外なら 0)。
    #[must_use]
    pub fn coord(&self, i: usize) -> f32 {
        self.coords.get(i).copied().unwrap_or(0.0)
    }

    /// `dt` 秒進める(決まった刻みで。描く枚数によらず同じ速さで広がる)。
    pub fn advance(&mut self, dt: Seconds) {
        let dt = dt.0;
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.owed = (self.owed + dt).min(MAX_OWED.max(self.step * 4.0) + self.step);
        // 端数の足し算の誤差で 1 刻み遅れないよう、ほんの少し手前で刻む
        let mut ticks = 0_u32;
        while self.owed >= self.step - OWED_SLACK {
            self.owed -= self.step;
            ticks += 1;
            if self.plan.is_none() {
                self.tick();
            }
        }
        if let Some(plan) = &mut self.plan
            && ticks > 0
        {
            if plan.runs.len() >= PLAN_RUNS {
                plan.overflow();
            }
            plan.runs
                .push((u32::try_from(plan.pokes.len()).unwrap_or(u32::MAX), ticks));
        }
    }

    /// GPU で進めるか。入れると、つつく山と刻みの数をためるだけで高さは CPU で進めない([`Self::take_plan`] で渡す)。切ると CPU
    /// に戻す(高さは静かな水から)。
    pub fn defer(&mut self, on: bool) {
        if on == self.plan.is_some() {
            return;
        }
        self.now.fill(0.0);
        self.before.fill(0.0);
        self.plan = on.then(|| GridPlan {
            keep_changed: true,
            ..GridPlan::default()
        });
    }

    /// GPU で進めているか。
    #[must_use]
    pub const fn deferred(&self) -> bool {
        self.plan.is_some()
    }

    /// たまった仕事を渡す(残りのつつく山は刻まない区切りにする)。GPU で進めていなければ空。
    pub fn take_plan(&mut self) -> GridPlan {
        let Some(plan) = &mut self.plan else {
            return GridPlan::default();
        };
        let poked = u32::try_from(plan.pokes.len()).unwrap_or(u32::MAX);
        if plan.runs.last().map_or(0, |r| r.0) < poked {
            plan.runs.push((poked, 0));
        }
        std::mem::take(plan)
    }

    /// 升ごとの残る割合(縁の外は 0。減衰を強める升は小さい)。
    #[must_use]
    pub fn keep(&self) -> &[f32] {
        &self.keep
    }

    /// 1 刻みの式の係数(CPU の刻みと同じ)。
    #[must_use]
    pub fn kernel(&self) -> Kernel {
        let square = self.stencil == Stencil::Square;
        let c2 = self.courant2;
        let centre = if square { 2.0 - 20.0 / 6.0 * c2 } else { 2.0 - 4.0 * c2 };
        let (back, scale, local) = self.damping_terms();
        Kernel {
            c2,
            centre,
            back,
            scale,
            local,
            square,
            lag: self.lag,
        }
    }

    // 弱め方の係数: (前の高さを戻す割合, 全体に掛ける割合, 升ごとの残る割合に掛ける割合)
    fn damping_terms(&self) -> (f32, f32, f32) {
        match self.damping {
            Damping::Elias => (1.0, 1.0, 1.0),
            Damping::Viscous => {
                let g = -0.5 * self.damp.max(f32::MIN_POSITIVE).ln();
                (1.0 - g, 1.0 / (1.0 + g), 1.0 / self.damp.max(f32::MIN_POSITIVE))
            }
        }
    }

    // 1 刻み: 新しい高さ = 隣の 4 升の平均の 2 倍 − 前の高さ(を半分にした Elias の形)。縁の外は 0
    fn tick(&mut self) {
        if self.courant2.to_bits() != ELIAS.to_bits()
            || self.damping == Damping::Viscous
            || self.stencil == Stencil::Square
        {
            self.tick_fine();
            return;
        }
        let n = self.n;
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * self.n + i;
                let around = self.now[k - 1] + self.now[k + 1] + self.now[k - n] + self.now[k + n];
                self.before[k] = (around * 0.5 - self.before[k]) * self.keep[k];
            }
        }
        std::mem::swap(&mut self.now, &mut self.before);
    }

    // つまみつきの 1 刻み(波の式の差分の一般の形): 新しい高さ = C²×(隣の升の和 − 4×高さ) + 2×高さ − 前の高さ(上下左右の 4 升で C² = 1/2 なら
    // Elias の形。9 点の形では隣の升の和を (4×上下左右 + 斜め) / 6 に、真ん中の重みを 20/6 にする)。
    // 弱め方は Elias の形なら全体に残る割合を掛け、抵抗なら g = γΔt で (… − (1 − g)×前の高さ) / (1 + g)。減衰を強める升と縁の外は、升ごとの
    // 残る割合のふつうの升に対する比(減衰を強める升 UNDER_PAD・縁の外 0)を掛ける
    fn tick_fine(&mut self) {
        let n = self.n;
        let Kernel {
            c2,
            centre,
            back,
            scale,
            local,
            square,
            ..
        } = self.kernel();
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * self.n + i;
                let edges = self.now[k - 1] + self.now[k + 1] + self.now[k - n] + self.now[k + n];
                let around = if square {
                    let corners = self.now[k - n - 1] + self.now[k - n + 1] + self.now[k + n - 1] + self.now[k + n + 1];
                    (4.0 * edges + corners) / 6.0
                } else {
                    edges
                };
                let next = (around * c2 + self.now[k] * centre - back * self.before[k]) * scale;
                self.before[k] = next * self.keep[k] * local;
            }
        }
        std::mem::swap(&mut self.now, &mut self.before);
    }

    /// 波が 1 刻みに進む升の数(クーラン数)。
    #[must_use]
    pub fn courant(&self) -> f32 {
        self.courant2.sqrt()
    }

    /// 升 (i, j) の高さ。
    #[must_use]
    pub fn height(&self, i: usize, j: usize) -> f32 {
        self.now.get(j * self.n + i).copied().unwrap_or(0.0)
    }

    /// (x, z) の高さ(いちばん近い升)。
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let near = |v: f32| {
            (0..self.n)
                .min_by(|&a, &b| (self.coords[a] - v).abs().total_cmp(&(self.coords[b] - v).abs()))
                .unwrap_or(0)
        };
        self.height(near(x), near(z))
    }

    /// 升ごとの傾き(高さの x・z の微分。隣の升の差から)を `out` に、x・z の順で並べて書く(長さ 2 × 一辺 × 一辺)。描き手が絵にして読む。
    pub fn slopes(&self, out: &mut Vec<f32>) {
        let n = self.n;
        out.clear();
        out.resize(2 * n * n, 0.0);
        let twice = 2.0 * self.cell();
        for j in 1..n - 1 {
            for i in 1..n - 1 {
                let k = j * n + i;
                out[2 * k] = (self.now[k + 1] - self.now[k - 1]) / twice;
                out[2 * k + 1] = (self.now[k + n] - self.now[k - n]) / twice;
            }
        }
    }

    /// 水面の波の大きさ(高さの 2 乗の和。静かになっていくかの確かめ)。
    #[must_use]
    pub fn energy(&self) -> f32 {
        self.now.iter().map(|h| h * h).sum()
    }
}

/// 減衰を強める丸い範囲([`GridWater::cover`])。真ん中と半径。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    pub x: f32,
    pub z: f32,
    pub r: f32,
}
