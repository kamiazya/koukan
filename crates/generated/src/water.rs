//! One step of koukan-nature's water surface grid (`water::grid::GridWater::tick`: Hugo
//! Elias's 2-D water, C² = 1/2, the cross stencil, the damping factor on the whole new height)
//! on 128 x 128 f32 cells stored row by row. Generated from a Lean model by koukan-evident
//! through the shared IR of evidentc; do not edit. Claims: water-manifest.json.
//!
//! For every interior cell k, with around = ((now[k-1] + now[k+1]) + now[k-n]) + now[k+n]:
//! before[k] = (around * 0.5 - before[k]) * keep[k], each f32 operation rounded once. The border
//! cells of `before` are not written. The caller swaps `now` and `before` to take the next step,
//! as the original does.
//! Lean theorem KoukanEvident.Water.stepRust_next: the Rust AST of this function leaves
//! KoukanEvident.Water.next in `before`, over every binary32 arithmetic; no index panics.

pub fn water_tick(now: &[f32; 16384], before: &mut [f32; 16384], keep: &[f32; 16384]) {
    for j in 0..126u32 {
        for i in 0..126u32 {
            let west = now[j.wrapping_add(1u32).wrapping_mul(128u32).wrapping_add(i.wrapping_add(1u32)).wrapping_add(4294967295u32) as usize];
            let east = now[j.wrapping_add(1u32).wrapping_mul(128u32).wrapping_add(i.wrapping_add(1u32)).wrapping_add(1u32) as usize];
            let north = now[j.wrapping_add(1u32).wrapping_mul(128u32).wrapping_add(i.wrapping_add(1u32)).wrapping_add(4294967168u32) as usize];
            let south = now[j.wrapping_add(1u32).wrapping_mul(128u32).wrapping_add(i.wrapping_add(1u32)).wrapping_add(128u32) as usize];
            let old = before[j.wrapping_add(1u32).wrapping_mul(128u32).wrapping_add(i.wrapping_add(1u32)) as usize];
            let factor = keep[j.wrapping_add(1u32).wrapping_mul(128u32).wrapping_add(i.wrapping_add(1u32)) as usize];
            before[j.wrapping_add(1u32).wrapping_mul(128u32).wrapping_add(i.wrapping_add(1u32)) as usize] = ((((((west) + (east)) + (north)) + (south)) * (0.5)) - (old)) * (factor);
        }
    }
}
