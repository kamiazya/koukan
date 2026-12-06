//! 分野をまたぐ小さな数の道具。

/// なめらかに 0 → 1(3t² − 2t³。`t` は 0〜1 に収める)。
pub fn smooth(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// `x` が `from` から `to` へ進むにつれて、なめらかに 0 → 1(GLSL・WGSL の `smoothstep` と同じ)。
/// 単位の型(度など)でも、`f32` でも使える(3 つは同じ単位。割った比は単位のない数)。
pub fn smoothstep<T>(from: T, to: T, x: T) -> f32
where
    T: Copy + std::ops::Sub<Output = T> + std::ops::Div<Output = f32>,
{
    smooth((x - from) / (to - from))
}
