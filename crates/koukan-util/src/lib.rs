//! Small tools that belong to no particular field. Each is a feature; none is on by default.
//!
//! | Module | Feature | Contents |
//! |---|---|---|
//! | [`rng`] | `rng` | Seeded pseudo-random numbers (`xoshiro128++`) and mixing functions |
//! | [`density`] | `density` | Checks the distribution of the inputs of a property-based test |
//! | [`digest`] | `digest` | Digests of state (FNV-1a) |
//! | [`units`] | `units` | Unit types (degrees, radians, bearings, lengths, times, ...) |

/// Runs the Rust examples of the README as tests, so that the text and the API stay in step.
#[cfg(all(doctest, feature = "rng"))]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(feature = "density")]
pub mod density;
#[cfg(feature = "digest")]
pub mod digest;
#[cfg(feature = "rng")]
pub mod rng;
#[cfg(feature = "units")]
pub mod units;
