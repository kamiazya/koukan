//! Physics of wind near the ground: mean wind speed by height (log law), turbulence intensity (Eurocode) and how
//! far wind ruffles water ([`profile`]); a seeded field of instantaneous wind speed ([`Gusts`]); wind at cloud
//! height (`aloft`); and a period for motion that must loop (`looping`).

pub mod aloft;
pub mod gusts;
pub mod looping;
pub mod profile;

pub use gusts::{Gusts, Instant};
pub use profile::{CARRY, LOWEST, REPORT_HEIGHT, ROUGHNESS, intensity, mean_at, ruffle};
