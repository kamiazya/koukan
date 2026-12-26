//! Whether the discs of the sun and moon and their direct light get through the cloud. Nimbostratus that
//! brings rain or snow, and fog, have optical depths of several tens (direct light is e^−τ, below 10⁻¹⁰)
//! and no gaps. The same goes for a complete layer of stratus or stratocumulus. Such a sky shows no sun or
//! moon disc (including the moon in daytime), stars, coronas, crepuscular rays, sharp shadows, or glitter
//! on water; light scattered through the cloud still lights the sky and ground. In a sunshower, the rain
//! that shows rainbows, the cloud is broken and the sun shines through the gaps. This module only gives the
//! upper limit ("are there gaps?"). With less cloud, the shape of the gaps is up to the cloud pattern of
//! the renderer.

use crate::sky::Weather;
use crate::sky::math::smoothstep;
use koukan_util::units::Share;

/// Cloud cover above which the sun is taken as hidden during rain or snow. Below it there may be sunshowers
/// or breaks in showers. `rainbow` uses the same rule.
pub const SUNLIT_IN_RAIN: f32 = 0.75;
/// Cloud cover at which cloud without rain or snow starts to count as a layer without gaps, and at which it
/// fully does.
const SHEET_FROM: f32 = 0.95;
const SHEET_FULL: f32 = 1.0;

/// Upper limit on the share of direct light, and of the sun and moon discs, that gets through the cloud in
/// the weather `weather` (0 to 1). At 0 there is no disc and no direct light.
#[must_use]
pub fn direct(weather: &Weather) -> Share {
    let fog = weather.haze.rest().get();
    let cloud = weather.cloud.get();
    let falling = weather.rain || weather.snowing;
    let rain_gap = if falling {
        1.0 - smoothstep(SUNLIT_IN_RAIN - 0.1, SUNLIT_IN_RAIN, cloud)
    } else {
        1.0
    };
    let sheet = 1.0 - smoothstep(SHEET_FROM, SHEET_FULL, cloud);
    Share::new(rain_gap * fog * sheet)
}

/// [`direct`] for the sky above a fog layer, for a viewer outside the fog, such as one who sees a summit
/// above fog on a plain. Fog is a layer some tens of metres to 200 m thick, so the sun reaches the
/// mountains and sky above it through gaps in the cloud.
#[must_use]
pub fn above_fog(weather: &Weather) -> Share {
    // In foggy weather without cloud cover per layer, the reported cover is taken to be the fog itself
    let cloud = if weather.haze.get() > 0.5 && !weather.layers_reported {
        0.0
    } else {
        weather.cloud.get()
    };
    let falling = weather.rain || weather.snowing;
    let rain_gap = if falling {
        1.0 - smoothstep(SUNLIT_IN_RAIN - 0.1, SUNLIT_IN_RAIN, cloud)
    } else {
        1.0
    };
    let sheet = 1.0 - smoothstep(SHEET_FROM, SHEET_FULL, cloud);
    Share::new(rain_gap * sheet)
}
