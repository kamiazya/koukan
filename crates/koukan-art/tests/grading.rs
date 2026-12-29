//! Colour adjustment against the recorded vectors, the real-number formula, and the edge cases of the vignette.

use glam::Mat3;
use koukan_art::grading::{Vignette, grading_in, grading_out, vignette_at, vignette_parameters, white_balance};
use koukan_nature::sky::{self, Rgb};

fn entry(m: Mat3, name: &str) -> f32 {
    let d = &name.as_bytes()[name.len() - 2..];
    m.row(usize::from(d[0] - b'0'))[usize::from(d[1] - b'0')]
}

fn vignette(mid_point: f32, roundness: f32, feather: f32) -> Vignette {
    Vignette {
        mid_point,
        roundness,
        feather,
    }
}

/// `tests/vectors/grading-vectors.txt`: the name, the inputs and the output as hexadecimal bits, recorded from an
/// independent model (the Lean model of koukan up to commit edc6370, binary32 with round to nearest even).
#[test]
fn the_recorded_vectors_hold() {
    let mut n = 0;
    for line in include_str!("vectors/grading-vectors.txt").lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let w: Vec<u32> = f[2..].iter().map(|s| u32::from_str_radix(s, 16).unwrap()).collect();
        let x = |i: usize| f32::from_bits(w[i]);
        let got = match f[1] {
            name if name.starts_with("grading_in_") => entry(grading_in(x(0)), name),
            name if name.starts_with("white_balance_") => entry(white_balance(x(0)), name),
            name if name.starts_with("grading_out_") => entry(grading_out(), name),
            "vignette_mid_point" => vignette_parameters(vignette(x(0), x(1), x(2)), 1, 1).x,
            "vignette_radius" => vignette_parameters(vignette(0.0, x(0), x(1)), 1, 1).y,
            "vignette_aspect" => vignette_parameters(vignette(0.0, x(0), 0.0), w[1], w[2]).z,
            other => panic!("unknown function {other}"),
        };
        let want = f32::from_bits(w[w.len() - 1]);
        assert!(
            got.to_bits() == want.to_bits() || (got.is_nan() && want.is_nan()),
            "{line}: got {:08x}",
            got.to_bits()
        );
        n += 1;
    }
    assert_eq!(n, 1188);
}

/// A temperature of 0 leaves the colours almost unchanged; a positive one makes white warmer, a negative one cooler.
#[test]
fn the_temperature_moves_white_between_blue_and_red() {
    assert!(
        white_balance(0.0).abs_diff_eq(Mat3::IDENTITY, 2e-3),
        "{}",
        white_balance(0.0)
    );
    let ratio = |t: f32| {
        let white = white_balance(t) * glam::Vec3::ONE;
        white.x / white.z
    };
    assert!(ratio(0.5) > ratio(0.0) && ratio(0.0) > ratio(-0.5));
}

/// The white balance of koukan-nature, which takes one colour in `f64` and can be undone, is the same but for the digits of the
/// matrices. For one temperature both are linear, so the largest difference is at a corner of the cube of colours.
#[test]
fn the_white_balance_of_koukan_nature_stays_close() {
    let mut largest = 0.0f32;
    for temperature in (-1000..=1000i16).map(|t| f32::from(t) / 1000.0) {
        let art = white_balance(temperature);
        for corner in 1..8u8 {
            let [r, g, b] = [0, 1, 2].map(|bit| f32::from(corner >> bit & 1));
            let nature = sky::white_balance::apply(Rgb::new(r, g, b), temperature);
            let difference = art * glam::vec3(r, g, b) - glam::vec3(nature.r, nature.g, nature.b);
            largest = largest.max(difference.abs().max_element());
        }
    }
    println!("white balance: largest difference {largest:e}");
    assert!(largest <= 2.2e-5, "{largest:e}");
}

/// A negative roundness gives the radius of roundness 0, not a NaN.
#[test]
fn a_negative_roundness_gives_the_radius_of_zero() {
    for feather in [0.0, 0.5, 1.0] {
        let zero = vignette_parameters(vignette(0.5, 0.0, feather), 1920, 1080).y;
        for roundness in [-1e-30, -0.5, -3.0, f32::NEG_INFINITY] {
            let got = vignette_parameters(vignette(0.5, roundness, feather), 1920, 1080).y;
            assert_eq!(
                got.to_bits(),
                zero.to_bits(),
                "roundness {roundness}, feather {feather}"
            );
        }
    }
}

/// The middle keeps its brightness, and the corners are darker than the edges.
#[test]
fn the_vignette_darkens_toward_the_corners() {
    let p = vignette_parameters(vignette(0.5, 0.5, 0.5), 1920, 1080);
    let (middle, edge, corner) = (
        vignette_at(p, [0.5, 0.5]),
        vignette_at(p, [1.0, 0.5]),
        vignette_at(p, [1.0, 1.0]),
    );
    assert!(
        (middle - 1.0).abs() < 1e-6 && middle > edge && edge >= corner,
        "{middle} {edge} {corner}"
    );
}
