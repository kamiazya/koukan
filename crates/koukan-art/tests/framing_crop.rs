//! The crop that holds the rectangle of a subject, `koukan_art::framing::crop`: from any aspect
//! ratio of the picture to any aspect ratio of the crop.

use koukan_art::framing::crop::{Area, FALLBACK_Y, MARGIN, MIN_SHARE, Subject, count, frame_around};
use koukan_util::density::Density;
use proptest::prelude::*;

static SHAPES: Density = Density::new();
static SCATTER: Density = Density::new();

// The picture (aspect ratio 0.3 to 3, shorter side 200 to 3000 pixels); the crop has an aspect
// ratio of 0.3 to 3
fn screen() -> impl Strategy<Value = (f32, f32)> {
    (0.3f32..3.0, 200.0f32..3000.0).prop_map(|(ratio, short)| {
        if ratio >= 1.0 {
            (short * ratio, short)
        } else {
            (short, short / ratio)
        }
    })
}

// The width of the largest rectangle of the aspect ratio `aspect` in the picture
fn largest(w: f32, h: f32, aspect: f32) -> f32 {
    if w / h > aspect { h * aspect } else { w }
}

proptest! {
    // The crop is always inside the picture and has the wanted aspect ratio, wherever the subject
    // is, if it is cut off, if there is none, and for any minimum width
    #[test]
    fn the_frame_stays_inside_and_keeps_the_aspect(
        (w, h) in screen(),
        aspect in 0.3f32..3.0,
        cx in -0.5f32..1.5,
        cy in -0.5f32..1.5,
        size in 0.0f32..2.0,
        none in any::<bool>(),
        min_width in 0.0f32..4000.0,
    ) {
        let subject = (!none).then(|| Area::circle(cx * w, cy * h, size * w.min(h) / 2.0));
        let r = frame_around(&Subject { area: subject, points: Vec::new() }, w, h, aspect, min_width);
        prop_assert!(r.width > 0.0 && r.height > 0.0, "{r:?}");
        prop_assert!(((r.width / r.height) - aspect).abs() < 1e-3 * aspect.max(1.0), "aspect ratio {} / {aspect}", r.width / r.height);
        prop_assert!(r.x >= -1e-2 && r.y >= -1e-2, "{r:?}");
        prop_assert!(r.x + r.width <= w + 1e-1 && r.y + r.height <= h + 1e-1, "{r:?} / picture {w}×{h}");
    }

    // A subject that fits in the largest rectangle with its margin is always inside the crop
    #[test]
    fn a_subject_that_fits_is_whole(
        (w, h) in screen(),
        aspect in 0.3f32..3.0,
        fx in 0.0f32..1.0,
        fy in 0.0f32..1.0,
        fw in 0.02f32..1.0,
        fh in 0.02f32..1.0,
    ) {
        let (lw, lh) = (largest(w, h, aspect), largest(w, h, aspect) / aspect);
        // Places a subject that fits in the largest rectangle, with its margin, inside the picture
        let shrink = 1.0 + 2.0 * MARGIN;
        let (bw, bh) = (fw * lw / shrink / 1.01, fh * lh / shrink / 1.01);
        let side = bw.max(bh);
        let (bw, bh) = (bw.min(lw / shrink - 2.0 * MARGIN * side), bh.min(lh / shrink - 2.0 * MARGIN * side));
        prop_assume!(bw > 1.0 && bh > 1.0);
        let left = fx * (w - bw);
        let top = fy * (h - bh);
        let a = Area::builder().left(left).top(top).right(left + bw).bottom(top + bh).build();
        SHAPES.collect(&[
            if w > h { "wide picture" } else { "tall picture" },
            if aspect > 1.0 { "wide crop" } else { "tall crop" },
            if bw.max(bh) < MIN_SHARE * lw.min(lh) { "small" } else { "large" },
        ]);
        let r = frame_around(&Subject::of(a), w, h, aspect, 0.0);
        prop_assert!(r.contains(a, 1e-1), "{r:?} does not hold {a:?} (picture {w}×{h}, {aspect})");
    }

    // A subject larger than the largest rectangle: the largest rectangle on the centre of the
    // subject (moved only to stay inside the picture)
    #[test]
    fn a_subject_too_large_keeps_its_middle(
        (w, h) in screen(),
        aspect in 0.3f32..3.0,
        cx in 0.3f32..0.7,
        cy in 0.3f32..0.7,
    ) {
        let a = Area::circle(cx * w, cy * h, w.max(h));
        let r = frame_around(&Subject::of(a), w, h, aspect, 0.0);
        prop_assert!((r.width - largest(w, h, aspect)).abs() < 1e-1, "{r:?}");
        let (mx, my) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
        // The centre is that of the subject, or the crop is at the edge of the picture
        let ok_x = (mx - cx * w).abs() < 1e-1 || r.x.abs() < 1e-1 || (r.x + r.width - w).abs() < 1e-1;
        let ok_y = (my - cy * h).abs() < 1e-1 || r.y.abs() < 1e-1 || (r.y + r.height - h).abs() < 1e-1;
        prop_assert!(ok_x && ok_y, "{r:?}");
    }

    // Points that do not all fit: chooses a place with at least as many points as the centre (a
    // school scattered over the whole picture)
    #[test]
    fn a_scattered_group_keeps_the_most_points(
        (w, h) in screen(),
        aspect in 0.3f32..3.0,
        points in proptest::collection::vec((0.0f32..1.0, 0.0f32..1.0), 2..80),
        cluster in proptest::collection::vec((0.0f32..1.0, 0.0f32..1.0), 0..40),
        at in (0.0f32..1.0, 0.0f32..1.0),
    ) {
        // Scattered points, and points close together at one place
        let mut all: Vec<(f32, f32)> = points.iter().map(|(x, y)| (x * w, y * h)).collect();
        all.extend(cluster.iter().map(|(x, y)| ((at.0 + (x - 0.5) * 0.1) * w, (at.1 + (y - 0.5) * 0.1) * h)));
        let area = Area::gathered(&all, 0.0).expect("there are points");
        let s = Subject { area: Some(area), points: all.clone() };
        let r = frame_around(&s, w, h, aspect, 0.0);
        let middle = frame_around(&Subject::of(area), w, h, aspect, 0.0);
        SCATTER.collect(&[
            if (r.width - largest(w, h, aspect)).abs() < 1e-1 { "too large" } else { "fits" },
            if r == middle { "stays at the centre" } else { "moves to more points" },
        ]);
        prop_assert!(count(r, &all) >= count(middle, &all), "{} < {}", count(r, &all), count(middle, &all));
        prop_assert!(r.x >= -1e-2 && r.y >= -1e-2 && r.x + r.width <= w + 1e-1 && r.y + r.height <= h + 1e-1);
    }

    // The width is never below the minimum (the larger of MIN_SHARE of the largest rectangle and
    // the given minimum)
    #[test]
    fn the_width_never_drops_below_the_floor(
        (w, h) in screen(),
        aspect in 0.3f32..3.0,
        r in 0.0f32..50.0,
        min_width in 0.0f32..4000.0,
    ) {
        let f = frame_around(&Subject::of(Area::circle(w / 2.0, h / 2.0, r)), w, h, aspect, min_width);
        let l = largest(w, h, aspect);
        let floor = (l * MIN_SHARE).max(min_width).min(l);
        prop_assert!(f.width >= floor - 1e-2, "{} < {floor}", f.width);
    }
}

// The minimums are about half of the lowest share in 30 runs (a tall picture was 21% at the lowest,
// so a minimum of 20% failed now and then)
koukan_util::density_check!(crop_density: a_subject_that_fits_is_whole, SHAPES, [("wide picture", 20.0), ("tall picture", 10.0), ("wide crop", 20.0), ("tall crop", 10.0), ("small", 3.0), ("large", 20.0)]);

koukan_util::density_check!(scatter_density: a_scattered_group_keeps_the_most_points, SCATTER, [("too large", 20.0), ("moves to more points", 10.0)]);

// The rectangle of a school: one straggler does not stretch it; it stays around the centroid
#[test]
fn a_straggler_does_not_stretch_the_group() {
    let mut points: Vec<(f32, f32)> = (0_u8..30)
        .map(|i| (500.0 + f32::from(i % 6) * 10.0, 800.0 + f32::from(i / 6) * 10.0))
        .collect();
    points.push((50.0, 50.0));
    let a = Area::gathered(&points, 20.0).expect("a rectangle");
    assert!(a.left > 200.0 && a.top > 400.0, "{a:?}");
    assert!(Area::gathered(&[], 1.0).is_none());
}

// Without a subject, the largest rectangle, centred across and a little low
#[test]
fn without_a_subject_the_frame_sits_low_and_largest() {
    let r = frame_around(&Subject::default(), 1000.0, 2500.0, 1.0, 0.0);
    assert_eq!(r.width.to_bits(), 1000.0_f32.to_bits());
    assert_eq!(r.x.to_bits(), 0.0_f32.to_bits());
    assert!((r.y + r.height / 2.0 - 2500.0 * FALLBACK_Y).abs() < 1.0, "{r:?}");
}
