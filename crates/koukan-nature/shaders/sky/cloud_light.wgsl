// Light passing through clouds (WESL module `koukan_sky::cloud_light`).

// The brightness of a cloud base is the fraction of sunlight that gets through the cloud: the sun
// strikes the top, and only light scattered through the full thickness reaches the base. For a
// cloud that scatters without absorbing, the Eddington approximation gives the reflectance R(τ, μ0)
// = ((1−g)τ + (2/3 − μ0)(1 − e^(−τ/μ0))) / (4/3 + (1−g)τ), and the rest, 1 − R, gets through. τ is
// the optical thickness, μ0 the sine of the sun's elevation, and g = 0.85 the forward-scattering
// asymmetry of water droplets (Liou, "An Introduction to Atmospheric Radiation", chapter 6). The
// base is darker for thicker clouds and a lower sun.
public const DOME_CLOUD_G: f32 = 0.85;
// Fraction of light going down below a purely scattering cloud of optical thickness [tau], for a
// sun at the sine of elevation [mu] (which must be positive) over ground of albedo [ground]: T = 1
// − R of the Eddington approximation, increased by 1 / (1 − ground × R) for light bouncing between
// the ground and the cloud base (about double over snow).
public fn cloud_through(tau: f32, mu: f32, ground: f32) -> f32 {
    let scaled = (1.0 - DOME_CLOUD_G) * tau;
    // With a high sun and thin cloud the approximate reflectance would be negative, so it is
    // limited to 0.
    let r = max((scaled + (2.0 / 3.0 - mu) * (1.0 - exp(-tau / mu))) / (4.0 / 3.0 + scaled), 0.0);
    return (1.0 - r) / (1.0 - ground * r);
}
