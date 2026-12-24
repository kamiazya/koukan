// One step of koukan-nature's water surface grid (GridWater::tick: Hugo Elias's 2-D water,
// C² = 1/2, the cross stencil, the damping factor on the whole new height) on 128 x 128 f32
// cells stored row by row. Generated from a Lean model by koukan-evident through the shared IR
// of evidentc; do not edit. Claims: water-manifest.json. WGSL only; no WESL-only syntax.
//
// water_tick replaces the previous heights behind `before` by the next ones, from `now` and the
// per-cell factors `keep`; the border cells are not written. The three pointers must point to
// different variables. Lean theorem KoukanEvident.Water.stepWgsl_next.
//
// water_flush replaces every zero or subnormal height (|x| < 2^-126) by the zero of its sign and
// keeps every other value: two comparisons, and x * 0 only where that is exact. The caller runs
// it on `now` and on `before` after every N-th step (koukan #30). A GPU that flushes subnormals
// does not reach zero this way (water-manifest.json, ftz_residual). Lean theorem
// KoukanEvident.Water.flushWgsl_map.

fn water_tick(now: ptr<function, array<f32, 16384>>, before: ptr<function, array<f32, 16384>>, keep: ptr<function, array<f32, 16384>>) {
    for (var j = 0u; j < 126u; j++) {
        for (var i = 0u; i < 126u; i++) {
            let west = (*now)[(((j + 1u) * 128u) + (i + 1u)) + 4294967295u];
            let east = (*now)[(((j + 1u) * 128u) + (i + 1u)) + 1u];
            let north = (*now)[(((j + 1u) * 128u) + (i + 1u)) + 4294967168u];
            let south = (*now)[(((j + 1u) * 128u) + (i + 1u)) + 128u];
            let old = (*before)[((j + 1u) * 128u) + (i + 1u)];
            let factor = (*keep)[((j + 1u) * 128u) + (i + 1u)];
            (*before)[((j + 1u) * 128u) + (i + 1u)] = ((((((west) + (east)) + (north)) + (south)) * (0.5)) - (old)) * (factor);
        }
    }
}

fn water_flush(heights: ptr<function, array<f32, 16384>>) {
    for (var k = 0u; k < 16384u; k++) {
        let x = (*heights)[k];
        (*heights)[k] = select(x, select(x, (x) * (0.), (-0.00000000000000000000000000000000000001175494350822287508) < (x)), (x) < (0.00000000000000000000000000000000000001175494350822287508));
    }
}
