//! How much heap the water grid and the star map use, at three sizes.
//!
//! A global allocator counts the allocations, the bytes allocated and the most bytes held at
//! once while one call runs. The counts depend only on the input, so they are pinned exactly
//! rather than timed, and one extra allocation fails the test at any size. The three sizes show
//! how each count grows with the input: none for the water grid, and the answer alone, of
//! width × height × 4 bytes, for the star map.
//!
//! `realloc` and `alloc_zeroed` keep the default bodies, which go through `alloc` and
//! `dealloc`, so a reallocation counts as a new allocation: the pinned numbers are those of
//! this allocator, not of the system's.
//!
//! The counters are global, so this file holds a single test: two tests in one binary would
//! run on two threads and count each other's allocations. An allocation whose memory is never
//! used can be removed by the compiler in an optimized build, and is then not seen.

use koukan_nature::sky::stars::star_map;
use koukan_nature::water::grid::{GridWater, elias_step};
use koukan_nature::water::ripple::Ripples;
use koukan_util::units::Seconds;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
static COUNT: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is passed to `System` unchanged; the counters only observe.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract for `alloc` is passed on as it is.
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            COUNT.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
            let now = LIVE.fetch_add(layout.size(), Relaxed) + layout.size();
            PEAK.fetch_max(now, Relaxed);
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract for `dealloc` is passed on as it is.
        unsafe { System.dealloc(p, layout) };
        LIVE.fetch_sub(layout.size(), Relaxed);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// What one call used: allocations, bytes allocated in all, and the most bytes held at once
/// above what was held when it started.
#[derive(Debug, PartialEq, Eq)]
struct Use {
    allocations: usize,
    bytes: usize,
    peak: usize,
}

fn measure(f: impl FnOnce()) -> Use {
    let base = LIVE.load(Relaxed);
    PEAK.store(base, Relaxed);
    let (count, bytes) = (COUNT.load(Relaxed), BYTES.load(Relaxed));
    f();
    Use {
        allocations: COUNT.load(Relaxed) - count,
        bytes: BYTES.load(Relaxed) - bytes,
        peak: PEAK.load(Relaxed) - base,
    }
}

const NONE: Use = Use {
    allocations: 0,
    bytes: 0,
    peak: 0,
};

#[test]
fn heap_use_is_pinned_at_three_sizes() {
    for n in [32, 64, 128] {
        let now = vec![0.25f32; n * n];
        let keep = vec![0.99f32; n * n];
        let mut before = vec![0.5f32; n * n];
        let used = measure(|| elias_step(n, black_box(&now), &mut before, &keep));
        assert_eq!(used, NONE, "elias_step at {n}");
        black_box(&before);

        let mut water = GridWater::physical(1.0, Ripples::new(0.05), n);
        water.poke(0.1, 0.2, 0.02);
        water.advance(Seconds(1.0 / 60.0));
        let used = measure(|| {
            for _ in 0..60 {
                water.advance(black_box(Seconds(1.0 / 60.0)));
            }
        });
        assert_eq!(used, NONE, "GridWater::advance for a second at {n}");

        // The first call sizes `out`; later calls reuse it.
        let mut out = Vec::new();
        water.slopes(&mut out);
        let used = measure(|| water.slopes(&mut out));
        assert_eq!(used, NONE, "GridWater::slopes into a sized vector at {n}");
        black_box(&out);
    }
    for (w, h) in [(256, 128), (512, 256), (1024, 512)] {
        let mut map = Vec::new();
        let used = measure(|| map = star_map(black_box(w), black_box(h)));
        // The answer, one RGBA8 pixel per cell, and nothing else.
        let answer = Use {
            allocations: 1,
            bytes: w * h * 4,
            peak: w * h * 4,
        };
        assert_eq!(used, answer, "star_map at {w}x{h}");
        black_box(&map);
    }
}
