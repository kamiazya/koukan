//! Checks the distribution of the inputs of a property-based test. A test counts labels with
//! [`Density::collect`], and [`Density::check`] fails if a label is rarer than its minimum, that
//! is, if the generator hardly ever produces the cases the test is meant to cover.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The count of each label. A property runs many times, so the counts are behind a mutex.
pub struct Density {
    counts: Mutex<BTreeMap<&'static str, usize>>,
    total: Mutex<usize>,
}

impl Density {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            counts: Mutex::new(BTreeMap::new()),
            total: Mutex::new(0),
        }
    }

    /// Counts one input, with any number of labels (possibly none).
    pub fn collect(&self, labels: &[&'static str]) {
        *open(&self.total) += 1;
        let mut counts = open(&self.counts);
        for l in labels {
            *counts.entry(l).or_default() += 1;
        }
    }

    /// Checks that each label has at least its `minimum` share, in percent.
    ///
    /// # Panics
    /// If a label is rarer than its minimum.
    pub fn check(&self, minimum: &[(&'static str, f64)]) {
        let total = *open(&self.total);
        let counts = open(&self.counts);
        for (label, percent) in minimum {
            let got = counts.get(label).copied().unwrap_or(0);
            #[expect(clippy::cast_precision_loss, reason = "the counts are small")]
            let share = if total == 0 {
                0.0
            } else {
                got as f64 * 100.0 / total as f64
            };
            // With DENSITY_REPORT set, prints the shares, to help choose the minimums
            if std::env::var_os("DENSITY_REPORT").is_some() {
                eprintln!("DENSITY {label} {share:.2} {percent}");
            }
            assert!(
                share >= *percent,
                "input distribution: \"{label}\" is {share:.1}% (minimum {percent}%, {got}/{total})"
            );
        }
    }
}

/// Locks `m`. The counts stay usable after another test panicked while holding the lock.
fn open<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for Density {
    fn default() -> Self {
        Self::new()
    }
}

/// Defines a test that runs the property `$property` once more and then checks `$density`.
/// Choose minimums well below the expected shares, or the test fails now and then.
///
/// ```ignore
/// density_check!(sign_density: abs_is_not_negative, SIGN, [("negative", 25.0), ("positive", 25.0)]);
/// ```
#[macro_export]
macro_rules! density_check {
    ($name:ident: $property:ident, $density:expr, [$(($label:literal, $min:expr)),* $(,)?]) => {
        #[test]
        fn $name() {
            $property();
            $density.check(&[$(($label, $min)),*]);
        }
    };
}
