// The Rayleigh scattering coefficient of air, K / λ⁴ (1/km, λ in µm, K = 0.00124062), per
// band (rayleigh_band, λ = (415 + 30 k) / 1000) and per wavelength in nm (rayleigh_nm).
// Generated from a Lean model by koukan-evident through the shared IR of evidentc; do not
// edit. Claims: sky-manifest.json. WGSL only; no WESL-only syntax.

fn rayleigh_band(k: u32) -> f32 {
    return (0.00124062) / (((((415.) + ((30.) * (f32(k)))) / (1000.)) * (((415.) + ((30.) * (f32(k)))) / (1000.))) * ((((415.) + ((30.) * (f32(k)))) / (1000.)) * (((415.) + ((30.) * (f32(k)))) / (1000.))));
}

fn rayleigh_nm(wavelength_nm: f32) -> f32 {
    return (0.00124062) / ((((wavelength_nm) / (1000.)) * ((wavelength_nm) / (1000.))) * (((wavelength_nm) / (1000.)) * ((wavelength_nm) / (1000.))));
}
