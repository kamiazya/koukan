// The Rayleigh scattering coefficient of air, K / λ⁴ (1/km, λ in µm, K = 0.00124062), per band
// (rayleigh_band, λ = (415 + 30 k) / 1000) and per wavelength in nm (rayleigh_nm), in the order of
// koukan_nature::sky::rayleigh_nm (λ⁴ as two squarings). Plain WGSL, no imports.
//
// Written by the code generator of koukan up to commit edc6370 and edited by hand since.

fn rayleigh_nm(wavelength_nm: f32) -> f32 {
    let l = wavelength_nm / 1000.0;
    let l2 = l * l;
    return 0.00124062 / (l2 * l2);
}

fn rayleigh_band(k: u32) -> f32 {
    return rayleigh_nm(415.0 + 30.0 * f32(k));
}
