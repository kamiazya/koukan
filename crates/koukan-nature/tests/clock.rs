//! Easing at a rate that is given for 30 frames a second.
#![cfg(feature = "motion")]

use koukan_nature::motion::clock::ease_per_frame;
use koukan_util::units::Seconds;

/// After two seconds the distance left is (1 - k)^60, at 1 to 1000 frames a second, also when short and long frames
/// take turns.
#[test]
fn easing_is_the_same_at_any_frame_rate() {
    for k in [0.0_f32, 0.001, 0.02, 0.1, 0.35, 0.8, 0.99, 1.0] {
        let expected = (1.0 - f64::from(k)).powi(60);
        for rate in [1_u16, 7, 10, 24, 29, 30, 31, 59, 60, 90, 120, 144, 240, 1000] {
            for uneven in [0.0_f32, 0.9] {
                let mut x = 1.0_f32;
                for _ in 0..rate {
                    for part in [1.0 - uneven, 1.0 + uneven] {
                        ease_per_frame(&mut x, 0.0, k, Seconds(part / f32::from(rate)));
                    }
                }
                let off = (f64::from(x) - expected).abs();
                // 0.00005 at most, from rounding
                assert!(off < 2e-4, "{k} at {rate}, {uneven}: {x} for {expected}");
            }
        }
    }
}
