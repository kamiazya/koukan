//! Weather report at ground level: kind of weather, cloud, wind, rain, temperature and dew point. It is the
//! input of the weather diary [`crate::sky::diary`], and callers can use it to choose light and scenery.

use crate::sky::Place;
use crate::sky::wet_ground::LastRain;
use koukan_util::units::{Bearing, Celsius, EpochMillis, MetersPerSecond, Millis};

/// Broad kind of weather at the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SkyWeather {
    Clear,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Thunder,
}

/// Hourly temperatures: the time of the first value, and the values in °C.
#[derive(Clone, Debug, PartialEq)]
pub struct AirTemps {
    pub start_millis: EpochMillis,
    pub celsius: Vec<Celsius>,
}

/// Weather at the ground. Unknown values are `None`.
#[derive(Clone, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct SkyReport {
    pub weather: SkyWeather,
    pub cloud: Option<f32>,
    pub wind_ms: Option<MetersPerSecond>,
    /// Bearing the wind blows from (the meteorological convention, as in `wind_from_direction` of MET
    /// Norway), or `None` if unknown.
    pub wind_from: Option<Bearing>,
    pub fetched_at: EpochMillis,
    pub rain_mm: Option<f32>,
    /// Whether the rain is drizzle, with fine drops that fall slowly (codes 3xx of `OpenWeatherMap`).
    pub drizzle: bool,
    pub air: Option<AirTemps>,
    /// The last report of rain, remembered by the caller, or `None`.
    pub last_rain: Option<LastRain>,
    /// Cloud cover per height layer, or `None` if unknown.
    pub decks: Option<crate::sky::clouds::CloudDecks>,
    /// Dew point at the ground (°C), or `None` if unknown.
    pub dew_point: Option<Celsius>,
}

/// Fallback place when the location is unknown (Tokyo).
pub const HOME: Place = Place {
    latitude: 35.68,
    longitude: 139.77,
};

/// Age at which a report is no longer used (6 hours). It should be longer than the interval between
/// updates, so that a late update leaves no gap.
pub const SKY_EXPIRE_MILLIS: Millis = Millis(6 * 60 * 60 * 1000);
/// Hourly rain assumed on a rainy day when the amount is unknown (mm).
pub const RAIN_GUESS_MM: f32 = 3.0;
/// Hourly snow assumed on a snowy day when the amount is unknown (mm of water). `diary` uses the same
/// value.
pub const SNOW_GUESS_MM: f32 = 1.2;
/// Hourly rain assumed for drizzle when the amount is unknown (mm; the amount of ordinary drizzle, code 301
/// of `OpenWeatherMap`).
pub const DRIZZLE_GUESS_MM: f32 = 0.5;

impl SkyWeather {
    /// All kinds, in the order used when they are passed as numbers.
    pub const ALL: [Self; 6] = [
        Self::Clear,
        Self::Cloudy,
        Self::Fog,
        Self::Rain,
        Self::Snow,
        Self::Thunder,
    ];

    /// The name used when saving the value.
    #[must_use]
    pub const fn saved_name(self) -> &'static str {
        match self {
            Self::Clear => "CLEAR",
            Self::Cloudy => "CLOUDY",
            Self::Fog => "FOG",
            Self::Rain => "RAIN",
            Self::Snow => "SNOW",
            Self::Thunder => "THUNDER",
        }
    }
}
