//! Chooses the size at which to draw a still picture, from the detail the eye can see and the
//! memory the device really takes.
//!
//! - Eye: visual acuity 1.0 resolves one arc minute ([`ARC_MINUTE`]). Where the pixels are closer
//!   together than that at the viewing distance [`VIEW_METERS`], their detail does not reach the
//!   eye ([`eye_floor`]). The caller gives the density of the display (ppi).
//! - Memory: the caller answers how many bytes the device needs for a picture of a given size. A GPU
//!   may pad a render target to powers of two in both directions, so that 1080×2400 takes the
//!   memory of 2048×4096 (3.2 times). On a device that does not pad, the memory is nearly
//!   proportional to the size.
//! - Choice ([`pick`]): every size from the limit of the eye to the requested size looks the same,
//!   so take the largest of the sizes that need the least memory. For example, for a 1080×2400 display of
//!   405 ppi, the limit of the eye is 0.72; a padding device gets 0.853, which fits in 1024×2048,
//!   and one that does not pad gets the limit itself.

/// The angle that visual acuity 1.0 resolves (one arc minute; Snellen 20/20).
pub const ARC_MINUTE: f32 = std::f32::consts::PI / (180.0 * 60.0);

/// The viewing distance (m). The mean distance for reading text on a phone is 32 to 36 cm
/// (Bababekova et al. 2011, Optometry and Vision Science 88(7)). A shorter distance needs more
/// detail, so this is on the short side, 30 cm.
pub const VIEW_METERS: f32 = 0.30;

/// One inch (m).
const INCH: f32 = 0.0254;

/// The share of the density `ppi` that the eye can resolve from [`VIEW_METERS`] (0 to 1; 1 if the
/// density is unknown, that is, 0 or less or not a number).
#[must_use]
pub fn eye_floor(ppi: f32) -> f32 {
    if !(ppi.is_finite() && ppi > 0.0) {
        return 1.0;
    }
    let eye_ppi = INCH / (VIEW_METERS * ARC_MINUTE.tan());
    (eye_ppi / ppi).min(1.0)
}

/// The size of a picture drawn at `scale` times the display size `screen` in pixels (at least 1,
/// rounded down; the render target must be rounded the same way).
#[must_use]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "the picture sizes are in the thousands"
)]
pub fn size_at(screen: (u32, u32), scale: f32) -> (u32, u32) {
    let at = |v: u32| ((v as f32 * scale) as u32).max(1);
    (at(screen.0), at(screen.1))
}

/// Replaces the requested scale `requested` by the largest of the scales between the limit of the
/// eye `floor` and `requested` for which the device takes the fewest bytes. `bytes` gives the bytes
/// for a picture size, or `None` if the device cannot say. The scale stays as requested if the
/// limit is not below it or the device cannot say. The bytes are assumed not to fall as the size
/// grows, so the height in pixels is found by bisection (`bytes` is called a little over ten
/// times).
#[must_use]
#[expect(clippy::cast_precision_loss, reason = "the picture sizes are in the thousands")]
pub fn pick(requested: f32, floor: f32, screen: (u32, u32), bytes: impl Fn((u32, u32)) -> Option<u64>) -> f32 {
    if floor.is_nan() || floor >= requested || screen.1 == 0 {
        return requested;
    }
    let height = screen.1 as f32;
    // (the scale that gives a height of h pixels, at the middle of the pixel so that rounding down
    // does not give h - 1)
    let scale_of = |h: u32| ((h as f32 + 0.5) / height).min(requested);
    let low = size_at(screen, floor).1;
    let high = size_at(screen, requested).1;
    let Some(least) = bytes(size_at(screen, floor)) else {
        return requested;
    };
    // (the height low is the limit of the eye itself; search above it for the largest height that
    // still needs only `least`)
    let (mut fits, mut over) = (low, high + 1);
    while over - fits > 1 {
        let mid = fits + (over - fits) / 2;
        if bytes(size_at(screen, scale_of(mid))).is_some_and(|b| b <= least) {
            fits = mid;
        } else {
            over = mid;
        }
    }
    if fits == low { floor } else { scale_of(fits) }
}

/// Fills a picture of the aspect ratio `to` (width ÷ height) with the middle of a picture of the
/// aspect ratio `from`, without distortion: the scale and the offset (scale x, scale y, offset x,
/// offset y) from a position in the target (0 to 1) to the position in the source. Unchanged if the
/// ratios are equal. Used to carry the picture over when the surface changes its shape, such as on
/// a folding display.
#[must_use]
pub fn cover(from: f32, to: f32) -> [f32; 4] {
    if !(from.is_finite() && to.is_finite() && from > 0.0 && to > 0.0) {
        return [1.0, 1.0, 0.0, 0.0];
    }
    if to >= from {
        // (the target is wider: use the full width of the source and cut the top and bottom)
        let share = from / to;
        [1.0, share, 0.0, (1.0 - share) / 2.0]
    } else {
        let share = to / from;
        [share, 1.0, (1.0 - share) / 2.0, 0.0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (u32, u32) = (1080, 2400);

    /// A device that pads both sides to powers of two, 8 bytes per pixel (`Rgba16Float`; the form
    /// of the `bytes` argument).
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the form of the `bytes` argument, which returns an Option"
    )]
    fn padded((w, h): (u32, u32)) -> Option<u64> {
        Some(u64::from(w.next_power_of_two()) * u64::from(h.next_power_of_two()) * 8)
    }

    /// A device that does not pad (rounded up to 4 KB pages).
    #[expect(
        clippy::unnecessary_wraps,
        reason = "the form of the `bytes` argument, which returns an Option"
    )]
    fn exact((w, h): (u32, u32)) -> Option<u64> {
        Some((u64::from(w) * u64::from(h) * 8).div_ceil(4096) * 4096)
    }

    #[test]
    fn the_eye_floor_follows_the_screen_density() {
        // (one arc minute at 30 cm is about 291 ppi)
        assert!((eye_floor(291.0) - 1.0).abs() < 0.01);
        assert!((eye_floor(405.0) - 0.72).abs() < 0.01);
        assert!((eye_floor(582.0) - 0.5).abs() < 0.01);
        assert!((eye_floor(200.0) - 1.0).abs() < f32::EPSILON);
        assert!((eye_floor(0.0) - 1.0).abs() < f32::EPSILON);
        assert!((eye_floor(f32::NAN) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn a_padding_device_keeps_the_largest_size_inside_the_smallest_power_of_two() {
        let s = pick(1.0, eye_floor(405.0), SCREEN, padded);
        let size = size_at(SCREEN, s);
        assert_eq!(padded(size), Some(1024 * 2048 * 8), "{size:?}");
        // (one pixel more would need the next power of two)
        assert!(size.1 == 2048 || size.0 == 1024, "{size:?}");
        assert!((s - 0.853).abs() < 0.001, "{s}");
    }

    #[test]
    fn an_exact_device_goes_down_to_the_eye_floor() {
        let floor = eye_floor(405.0);
        let s = pick(1.0, floor, SCREEN, exact);
        assert!((s - floor).abs() < 0.002, "{s} {floor}");
    }

    #[test]
    fn nothing_changes_when_the_eye_sees_every_pixel_or_the_device_cannot_say() {
        assert!((pick(1.0, 1.0, SCREEN, padded) - 1.0).abs() < f32::EPSILON);
        assert!((pick(0.6, 0.72, SCREEN, padded) - 0.6).abs() < f32::EPSILON);
        assert!((pick(1.0, 0.72, SCREEN, |_| None) - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_pick_never_costs_more_than_the_floor_and_stays_between_floor_and_request() {
        for ppi in [250.0, 300.0, 405.0, 450.0, 520.0, 600.0] {
            for screen in [(1080, 2400), (1000, 2500), (2000, 2200), (1440, 3120), (720, 1600)] {
                for device in [padded as fn((u32, u32)) -> Option<u64>, exact] {
                    let floor = eye_floor(ppi);
                    let s = pick(1.0, floor, screen, device);
                    assert!(s >= floor.min(1.0) - 1e-3 && s <= 1.0, "{ppi} {screen:?} {s}");
                    assert!(
                        device(size_at(screen, s)) <= device(size_at(screen, floor)),
                        "{ppi} {screen:?} {s} {floor} {:?} {:?}",
                        size_at(screen, s),
                        size_at(screen, floor)
                    );
                }
            }
        }
    }

    /// The source positions of the two corners of the target (0 and 1).
    fn ends(crop: [f32; 4]) -> [f32; 4] {
        let [sx, sy, ox, oy] = crop;
        [ox, oy, sx + ox, sy + oy]
    }

    #[test]
    fn covering_keeps_the_shape_and_crops_the_middle() {
        assert_eq!(
            cover(0.45, 0.45).map(f32::to_bits),
            [1.0, 1.0, 0.0, 0.0].map(f32::to_bits)
        );
        // (a display made shorter, 1080x2400 → 1080x1800: the full width, with 1/8 cut at the top
        // and at the bottom)
        let [x0, y0, x1, y1] = ends(cover(1080.0 / 2400.0, 1080.0 / 1800.0));
        assert!(x0.abs() < 1e-6 && (x1 - 1.0).abs() < 1e-6);
        assert!((y0 - 0.125).abs() < 1e-6 && (y1 - 0.875).abs() < 1e-6, "{y0} {y1}");
        for from in [0.4_f32, 0.45, 0.9, 1.0, 1.8, 2.2] {
            for to in [0.4_f32, 0.45, 0.9, 1.0, 1.8, 2.2] {
                let c = cover(from, to);
                let [x0, y0, x1, y1] = ends(c);
                // Reads only inside the source, uses all of one direction, and does not distort
                // (the ratio of the part cut out is the ratio of the target)
                assert!(
                    x0 >= -1e-6 && y0 >= -1e-6 && x1 <= 1.0 + 1e-6 && y1 <= 1.0 + 1e-6,
                    "{from} {to} {c:?}"
                );
                assert!(
                    (c[0] - 1.0).abs() < 1e-6 || (c[1] - 1.0).abs() < 1e-6,
                    "{from} {to} {c:?}"
                );
                assert!(((c[0] * from) / c[1] - to).abs() < 1e-4, "{from} {to} {c:?}");
                assert!(
                    (x0 + x1 - 1.0).abs() < 1e-5 && (y0 + y1 - 1.0).abs() < 1e-5,
                    "{from} {to} {c:?}"
                );
            }
        }
        assert_eq!(
            cover(f32::NAN, 1.0).map(f32::to_bits),
            [1.0, 1.0, 0.0, 0.0].map(f32::to_bits)
        );
        assert_eq!(
            cover(0.0, 1.0).map(f32::to_bits),
            [1.0, 1.0, 0.0, 0.0].map(f32::to_bits)
        );
    }
}
