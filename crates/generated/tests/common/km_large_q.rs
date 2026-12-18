//! Research candidates for the Kubelka–Munk reflectance `R(q) = 1 + q - sqrt(q q + 2 q)` at large
//! and extreme `q` (docs/research/km-large-q-preregistration.md, docs/research/km-large-q.md).
//! Written by hand; NOT generated, not part of the library, and not used by any generated function
//! or default. Every expression is evaluated in the order written, one rounding per operation (Rust
//! does not contract to FMA), as in research/km-large-q/measure.py.

#![allow(dead_code)]

/// The thresholds `tau = 2^e` of the range-switched candidates.
pub const TAU_EXP: [i32; 7] = [10, 16, 20, 24, 32, 48, 60];

pub fn tau(e: i32) -> f32 {
    f32::from_bits(((127 + e) as u32) << 23)
}

/// A, the current expression.
pub fn refl_a(q: f32) -> f32 {
    (1.0 + q) - (q * q + 2.0 * q).sqrt()
}

/// C: `1 / ((1 + q) + sqrt(q (q + 2)))`.
pub fn refl_c(q: f32) -> f32 {
    1.0 / ((1.0 + q) + (q * (q + 2.0)).sqrt())
}

/// D: `1 / ((1 + q) + sqrt(q) sqrt(q + 2))`.
pub fn refl_d(q: f32) -> f32 {
    1.0 / ((1.0 + q) + q.sqrt() * (q + 2.0).sqrt())
}

/// F: `r / ((1 + r) + sqrt(1 + u))`, `r = 1/q`, `u = 2/q`.
pub fn refl_f(q: f32) -> f32 {
    let r = 1.0 / q;
    let u = 2.0 / q;
    r / ((1.0 + r) + (1.0 + u).sqrt())
}

/// F2: `r / ((1 + r) + sqrt(1 + 2 r))`, `r = 1/q`.
pub fn refl_f2(q: f32) -> f32 {
    let r = 1.0 / q;
    r / ((1.0 + r) + (1.0 + 2.0 * r).sqrt())
}

/// P: `0.5 / (1 + q)`.
pub fn refl_p(q: f32) -> f32 {
    0.5 / (1.0 + q)
}

/// NC, the negative control: C with the `+` before `sqrt` replaced by `-`.
pub fn refl_nc(q: f32) -> f32 {
    1.0 / ((1.0 + q) - (q * (q + 2.0)).sqrt())
}

/// The guard of the stable functions: `sqrt(q)` (NaN) for `q < 0`.
pub fn guard(q: f32, y: f32) -> f32 {
    if q < 0.0 {
        q.sqrt()
    } else {
        y
    }
}

/// The base candidates in the column order of the vectors (measure.py COLS[..7]).
pub const BASE: [fn(f32) -> f32; 7] = [refl_a, refl_c, refl_d, refl_f, refl_f2, refl_p, refl_nc];
/// The second forms of the range-switched candidates CF, CF2, CD, CP.
pub const SECOND: [fn(f32) -> f32; 4] = [refl_f, refl_f2, refl_d, refl_p];
/// Their column in the vectors.
pub const SECOND_COL: [usize; 4] = [3, 4, 2, 5];
pub const HYBRID_NAMES: [&str; 4] = ["CF", "CF2", "CD", "CP"];

/// `q < tau ? C : second`, written with `if`.
pub fn hybrid_if(q: f32, t: f32, second: fn(f32) -> f32) -> f32 {
    if q < t {
        refl_c(q)
    } else {
        second(q)
    }
}

/// `q < tau ? C : second`, as an arithmetic select: both forms computed, then chosen by a mask.
pub fn hybrid_select(q: f32, t: f32, second: fn(f32) -> f32) -> f32 {
    let a = refl_c(q);
    let b = second(q);
    let m = 0u32.wrapping_sub(u32::from(q < t));
    f32::from_bits((a.to_bits() & m) | (b.to_bits() & !m))
}

/// The guarded select form: the guard is a select as well.
pub fn guard_select(q: f32, y: f32) -> f32 {
    let g = q.sqrt();
    let m = 0u32.wrapping_sub(u32::from(q < 0.0));
    f32::from_bits((g.to_bits() & m) | (y.to_bits() & !m))
}

/// The names of the result columns (measure.py column_names): the 12 vector columns, then per
/// range-switched candidate and threshold the if, select, guarded if and guarded select forms, then
/// the two GPU probes.
pub fn column_names() -> Vec<String> {
    let mut v: Vec<String> =
        ["A", "C", "D", "F", "F2", "P", "NC", "Cs", "Ds", "Fs", "F2s", "Ps"].iter().map(|s| s.to_string()).collect();
    for h in HYBRID_NAMES {
        for e in TAU_EXP {
            for form in ["if", "select", "if guarded", "select guarded"] {
                v.push(format!("{h}@2^{e} {form}"));
            }
        }
    }
    v.push("probe q*2".into());
    v.push("probe q*0.5".into());
    v
}

/// Every CPU result of one input, in column order (without the probes).
pub fn cpu_row(q: f32) -> Vec<u32> {
    let mut v: Vec<u32> = BASE.iter().map(|f| f(q).to_bits()).collect();
    for f in [refl_c, refl_d, refl_f, refl_f2, refl_p] {
        v.push(guard(q, f(q)).to_bits());
    }
    for second in SECOND {
        for e in TAU_EXP {
            let t = tau(e);
            v.push(hybrid_if(q, t, second).to_bits());
            v.push(hybrid_select(q, t, second).to_bits());
            v.push(guard(q, hybrid_if(q, t, second)).to_bits());
            v.push(guard_select(q, hybrid_select(q, t, second)).to_bits());
        }
    }
    v
}

/// The numpy results of one vector row (q, tag, then the 12 columns), extended to every column the
/// same way numpy's `where` forms them from its base results.
pub fn numpy_row(w: &[u32]) -> Vec<u32> {
    let q = f32::from_bits(w[0]);
    let col = |j: usize| w[2 + j];
    let mut v: Vec<u32> = (0..12).map(col).collect();
    for s in SECOND_COL {
        for e in TAU_EXP {
            let h = if q < tau(e) { col(1) } else { col(s) };
            let g = if q < 0.0 { col(7) } else { h };
            v.extend([h, h, g, g]);
        }
    }
    v
}

/// The vectors written by measure.py (14 little-endian words per row).
pub fn read_vectors(path: &str) -> Vec<u32> {
    let bytes = std::fs::read(path).expect("cannot read the vectors");
    let w: Vec<u32> = bytes.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    assert_eq!(w.len() % 14, 0);
    w
}

pub const TAGS: [&str; 8] = ["Z", "T", "N", "V1", "V2", "V3", "V4", "X"];

/// Counts of differing results per column and tag: `[value differences, NaN-payload differences]`,
/// and the records `(row, column, got, reference)` of the value differences.
pub struct Diffs {
    pub counts: Vec<[[u64; 2]; 8]>,
    pub records: Vec<u8>,
}

impl Diffs {
    pub fn new(columns: usize) -> Self {
        Diffs { counts: vec![[[0; 2]; 8]; columns], records: Vec::new() }
    }

    pub fn compare(&mut self, row: usize, tag: usize, col: usize, got: u32, reference: u32) {
        if got == reference {
            return;
        }
        let nan = f32::from_bits(got).is_nan() && f32::from_bits(reference).is_nan();
        self.counts[col][tag][usize::from(nan)] += 1;
        if !nan && self.records.len() < (64 << 20) {
            for x in [row as u32, col as u32, got, reference] {
                self.records.extend_from_slice(&x.to_le_bytes());
            }
        }
    }

    /// Prints one `COUNT` line per nonzero cell and writes the counts and records when the
    /// environment names files for them.
    pub fn report(&self, what: &str, names: &[String], counts_env: &str, records_env: &str) {
        let mut text = String::new();
        let mut total = [0u64; 2];
        for (c, per) in self.counts.iter().enumerate() {
            for (t, n) in per.iter().enumerate() {
                if n[0] + n[1] > 0 {
                    text.push_str(&format!("COUNT\t{}\t{}\t{}\t{}\n", names[c], TAGS[t], n[0], n[1]));
                    total[0] += n[0];
                    total[1] += n[1];
                }
            }
        }
        print!("{text}");
        println!("{what}: {} value differences, {} NaN-payload differences", total[0], total[1]);
        if let Ok(p) = std::env::var(counts_env) {
            std::fs::write(p, &text).expect("cannot write the counts");
        }
        if let Ok(p) = std::env::var(records_env) {
            std::fs::write(p, &self.records).expect("cannot write the records");
        }
    }
}
