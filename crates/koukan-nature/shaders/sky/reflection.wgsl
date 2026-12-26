// Fresnel reflection at a water surface (WESL module `koukan_sky::reflection`).

// Reflectance for unpolarized light at a surface with the ratio of refractive indices [eta] (far
// side ÷ near side) and the cosine of the angle of incidence [cos_i]: the Fresnel equations,
// averaged over s and p polarization. 1 for total reflection.
public fn fresnel_unpolarized(cos_i: f32, eta: f32) -> f32 {
    let sin_t2 = (1.0 - cos_i * cos_i) / (eta * eta);
    if sin_t2 >= 1.0 {
        return 1.0;
    }
    let cos_t = sqrt(1.0 - sin_t2);
    let rs = (cos_i - eta * cos_t) / (cos_i + eta * cos_t);
    let rp = (eta * cos_i - cos_t) / (eta * cos_i + cos_t);
    return 0.5 * (rs * rs + rp * rp);
}

// Refractive index of water (Hale & Querry 1973). MIRROR_OLD selects a simpler form: Schlick's
// approximation (0.02 at normal incidence, 5 to 13% brighter at grazing angles), with the same
// weight for every wave facet.
public const WATER_N: f32 = 1.333;
public const MIRROR_OLD: bool = false;

// Reflectance of a water surface for unpolarized light ([cos_i] is the cosine between the incoming
// light and the normal).
public fn water_fresnel(cos_i: f32) -> f32 {
    let c = clamp(cos_i, 1e-4, 1.0);
    if MIRROR_OLD {
        return 0.02 + 0.98 * pow(1.0 - c, 5.0);
    }
    // A closed form equal to fresnel_unpolarized (Cook & Torrance 1982; one square root and two
    // divisions).
    let g = sqrt(WATER_N * WATER_N - 1.0 + c * c);
    let a = (g - c) / (g + c);
    let b = (c * (g + c) - 1.0) / (c * (g - c) + 1.0);
    return 0.5 * a * a * (1.0 + b * b);
}

// Weight with which a wave facet is seen, when looking down at the angle [d] on water and the facet
// reflects light from the elevation [e] (rad). The facet is tilted toward the viewer by (e − d)/2,
// and the line of sight meets it at the angle (d + e)/2. At grazing angles, facets tilted toward
// the viewer look large and those tilted away look narrow (the distribution of visible slopes: that
// of Cox and Munk × the cosine between the view direction and the facet normal). With equal
// weights, the reflected sky would appear 3 to 5° too low on a windy day.
public fn facet_seen(d: f32, e: f32) -> f32 {
    if MIRROR_OLD {
        return 1.0;
    }
    return max(sin(0.5 * (d + e)), 0.0);
}
