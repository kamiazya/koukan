//! Wind at cloud height, estimated from the surface wind, the turning of the boundary layer and the westerlies.

/// From the wind at 10 m to the wind above the boundary layer: without surface friction it is faster and, in the
/// northern hemisphere, turned to the right (Ekman spiral; about 30° and 1.8 times the speed over land).
pub const ALOFT_VEER: f32 = 30.0;
pub const ALOFT_GAIN: f32 = 1.8;
/// Increase of the westerly wind with height above the boundary layer (m/s per km), caused by the north–south
/// temperature difference (thermal wind). The values are for Japan, where the jet stream is strong in winter and
/// weak in summer, when it moves north (upper-air normals at Tateno: about 60 m/s at 300 hPa (9 km) in winter, 15
/// to 20 m/s in summer). The increase starts at [`ALOFT_BASE`] metres.
pub const SHEAR_WINTER: f32 = 6.0;
pub const SHEAR_SUMMER: f32 = 1.8;
pub const ALOFT_BASE: f32 = 1000.0;
/// Day of the year when the westerlies are strongest (end of January).
const SHEAR_PEAK_DAY: f32 = 30.0;

/// Wind that carries clouds at `height` (m), as east and north components (m/s). `from` is the bearing the
/// surface wind blows from, `speed` its speed at 10 m, and `day_of_year` sets the season. This is an estimate for
/// when only the surface wind is known: low clouds move faster than the surface wind and to its right, and higher
/// clouds turn toward the westerlies. The constants suit mid-latitudes of the northern hemisphere near Japan.
#[must_use]
pub fn aloft(
    from: koukan_util::units::Bearing,
    speed: koukan_util::units::MetersPerSecond,
    height: f32,
    day_of_year: i32,
) -> [f32; 2] {
    let speed = speed.0;
    let toward = (from.degrees().0 + 180.0 + ALOFT_VEER).to_radians();
    let geo = speed.max(0.0) * ALOFT_GAIN;
    let day = f32::from(u16::try_from(day_of_year.rem_euclid(366)).unwrap_or(0));
    let season = ((day - SHEAR_PEAK_DAY) / 365.0 * std::f32::consts::TAU).cos();
    let shear = SHEAR_SUMMER + (SHEAR_WINTER - SHEAR_SUMMER) * (season + 1.0) / 2.0;
    let west = shear * (height - ALOFT_BASE).max(0.0) / 1000.0;
    [geo * toward.sin() + west, geo * toward.cos()]
}
