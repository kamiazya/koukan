// One step of the water surface grid of koukan_nature::water::grid (Hugo Elias's 2-D water:
// C² = 1/2, the cross stencil, the damping factor on the whole new height) on 128 x 128 f32 cells
// stored row by row, the same arithmetic as koukan_nature::water::grid::elias_step.
//
// water_tick replaces the previous heights behind `before` by the next ones, from `now` and the
// per-cell factors `keep`; the border cells are not written, and the caller swaps `now` and
// `before`. The three pointers must point to different variables. One invocation steps the whole
// grid: a building block and a reference, not a parallel kernel. Plain WGSL, no imports.
//
// Written by the code generator of koukan up to commit edc6370 and edited by hand since.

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
