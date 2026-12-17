//! The research candidates of docs/research/km-large-q.md (tests/common/km_large_q.rs) in Rust
//! `f32`, against numpy `float32`. Written by hand. The cross-check reads the binary vectors that
//! `research/km-large-q/measure.py OUTDIR vectors FILE` writes (too large to keep in the
//! repository), so it is ignored by default and run with
//! `KM_LARGE_Q_VECTORS=FILE cargo test --release --test km_large_q -- --ignored --nocapture`.
//! It reports differences (counts per column and domain, and the records for measure.py
//! crosscheck) and asserts only that the vectors were read. Accuracy is measured by measure.py.

use koukan_evident_rng::pigment::pg_body;

#[path = "common/km_large_q.rs"]
mod km;

use km::*;

/// Negative control of the pre-registration: the current expression (candidate A, the generated
/// `pg_body`) returns a negative reflectance at this input, and A here is the same function.
#[test]
fn counterexample() {
    let (k, s) = (9.350_367_546_081_543_f32, 2.733_606_015_681_289e-5_f32);
    assert_eq!(pg_body(k, s), -0.007_812_5);
    let q = k / if s < 1e-4 { 1e-4 } else { s };
    assert_eq!(refl_a(q), -0.007_812_5);
    assert!(refl_c(q) > 0.0);
}

/// Every candidate and form of every vector row against numpy.
#[test]
#[ignore]
fn cross_check_vectors() {
    let path = std::env::var("KM_LARGE_Q_VECTORS").expect("KM_LARGE_Q_VECTORS names the vectors file");
    let w = read_vectors(&path);
    let names = column_names();
    let ncols = names.len() - 2;
    let mut d = Diffs::new(names.len());
    let mut rows = 0;
    for (i, r) in w.chunks_exact(14).enumerate() {
        let q = f32::from_bits(r[0]);
        let tag = r[1] as usize;
        let cpu = cpu_row(q);
        let np = numpy_row(r);
        assert_eq!(cpu.len(), ncols);
        for c in 0..ncols {
            d.compare(i, tag, c, cpu[c], np[c]);
        }
        // the generated pg_body with s = 1 is A
        d.compare(i, tag, 0, pg_body(q, 1.0).to_bits(), np[0]);
        rows += 1;
    }
    println!("rows: {rows}");
    d.report("rust vs numpy", &names, "KM_LARGE_Q_COUNTS", "KM_LARGE_Q_DIFFS");
    assert!(rows > 0);
}

/// The pg_body samples E1 and E2 (`FILE.e`: per pair k, s, then numpy's q and its A, C, D, F, F2,
/// P): the generated `pg_body`, the quotient and the candidates against numpy.
#[test]
#[ignore]
fn cross_check_pg_body_samples() {
    let path = std::env::var("KM_LARGE_Q_VECTORS").expect("KM_LARGE_Q_VECTORS names the vectors file");
    let bytes = std::fs::read(format!("{path}.e")).expect("cannot read the pg_body vectors");
    let w: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    let fs: [fn(f32) -> f32; 6] = [refl_a, refl_c, refl_d, refl_f, refl_f2, refl_p];
    let mut differ = [0usize; 8];
    let mut n = 0;
    for r in w.chunks_exact(9) {
        let (k, s) = (f32::from_bits(r[0]), f32::from_bits(r[1]));
        let q = k / if s < 1e-4 { 1e-4 } else { s };
        differ[0] += usize::from(q.to_bits() != r[2]);
        differ[1] += usize::from(pg_body(k, s).to_bits() != r[3]);
        for (j, f) in fs.iter().enumerate() {
            differ[2 + j] += usize::from(f(q).to_bits() != r[3 + j]);
        }
        n += 1;
    }
    println!("pg_body samples: {n} pairs; differences q {}, pg_body {}, A C D F F2 P {:?}", differ[0], differ[1], &differ[2..]);
    assert!(n > 0);
}
