#!/usr/bin/env bash
# Negative controls: do the tests notice a wrong formula? Each line of a table below is one small
# change to a source file. The change is made in a copy of the workspace (target/negative/copy),
# and exactly the named tests must fail there. Usage: bash negative-controls.sh cpu|gpu
#
# A line fails if the change does not apply, the copy does not build, no test fails, or another
# set of tests (cpu) or of shaders (gpu) fails than the line names. After an intended change of a
# formula or of a test, update the line.
#
# kasane is not in the copy, and has controls of its own for its formulas. Where a test here compares with kasane,
# the change is on this side: in the test (T), or in the text that the build script of koukan-art takes from it (B).
set -euo pipefail
cd "$(dirname "$0")"

U=crates/koukan-util/src N=crates/koukan-nature/src A=crates/koukan-art/src T=crates/koukan-art/tests
K=crates/koukan-nature/shaders/sky

# name | file | sed expression | crate | test file, or lib for the unit tests | the tests that must fail
cpu_controls=(
    "rng-state-shift|$U/rng.rs|s/s1 << 9;/s1 << 10;/|koukan-util|rng|the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-output-rotation|$U/rng.rs|s/rotate_left(7)/rotate_left(6)/|koukan-util|rng|the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-seed-constant|$U/rng.rs|s/7F4A_7C15/7F4A_7C14/|koukan-util|rng|the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-first-multiplier|$U/rng.rs|s/1CE4_E5B9/1CE4_E5B8/|koukan-util|rng|the_mixing_functions_match_their_formulas the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-second-multiplier|$U/rng.rs|s/1331_11EB/1331_11EA/|koukan-util|rng|the_mixing_functions_match_their_formulas the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-f32-shift|$U/rng.rs|s/next_u32() >> 8)/next_u32() >> 7)/|koukan-util|rng|an_f32_is_the_top_bits_exactly numbers_are_spread_evenly"
    "sky-k|$N/sky/atmosphere.rs|/^const RAYLEIGH_K/s/62/63/|koukan-nature|sky|atmosphere_rounds_the_fourth_power_once every_visible_wavelength_is_within_the_measured_error the_recorded_bands_hold"
    "sky-nm-thousand|$N/sky/atmosphere.rs|/^pub fn rayleigh_nm/,/^}/s/1000.0/999.0/|koukan-nature|sky|atmosphere_rounds_the_fourth_power_once every_visible_wavelength_is_within_the_measured_error the_recorded_bands_hold"
    "sky-light-heights|$N/sky/atmosphere.rs|s/^const MULTI_HEIGHTS: usize = 12/const MULTI_HEIGHTS: usize = 6/|koukan-nature|sky|the_light_of_the_sky_is_close_to_its_formulas"
    "sky-ozone|$N/sky/clouds.rs|s/ozone_depth(680.0)/ozone_depth(640.0)/|koukan-nature|sky|ozone_dims_the_light_on_a_cloud_as_measured"
    "almanac-moon-age|$N/sky.rs|s/297.850_19/298.350_19/|koukan-nature|almanac|new_and_full_moon_are_within_45_minutes"
    "values-night-glow|$N/sky/atmosphere.rs|s/NIGHT_ZENITH \* (AIRGLOW_SHARE/0.0 * (AIRGLOW_SHARE/|koukan-nature|values|the_recorded_values_hold"
    "almanac-sun|$N/sky.rs|s/280.460 + /280.500 + /|koukan-nature|almanac|a_day_has_a_sunrise_only_if_the_sun_rises sunrise_and_sunset_are_within_seconds the_sun_is_where_it_should_be"
    "accuracy-limit|docs/reference/accuracy.md|s/0.02 degrees/0.005 degrees/|koukan-nature|almanac|the_sun_is_where_it_should_be"
    "almanac-horizon|$N/sky/almanac.rs|s/Degrees64(-0.833)/Degrees64(-0.85)/|koukan-nature|almanac|sunrise_and_sunset_are_within_seconds"
    "almanac-moon|$N/sky.rs|s/218.316/220.316/|koukan-nature|almanac|the_moon_is_within_3_and_a_half_degrees"
    "almanac-stars|$N/sky.rs|s/280.16 + /279.96 + /|koukan-nature|almanac|the_stars_are_within_a_third_of_a_degree"
    "almanac-day|$N/sky/almanac.rs|s/STEP_MINUTES: i64 = 5/STEP_MINUTES: i64 = 10/|koukan-nature|almanac|a_day_has_a_sunrise_only_if_the_sun_rises"
    "water-half|$N/water/grid.rs|/^pub fn elias_step/,/^}/s/0.5/0.51/|koukan-nature|water|a_surface_left_alone_comes_to_rest the_recorded_steps_hold"
    "water-north|$N/water/grid.rs|/^pub fn elias_step/,/^}/s/now\[k - n\]/now[k - n + 1]/|koukan-nature|water|a_surface_left_alone_comes_to_rest the_recorded_steps_hold"
    "water-model-keep|$N/water/grid.rs|/^pub fn elias_step/,/^}/s/\* keep\[k\]/* keep[k].sqrt()/|koukan-nature|water_model|no_step_adds_energy the_steps_of_the_model_hold"
    "water-model-before|$N/water/grid.rs|/^pub fn elias_step/,/^}/s/(around \* 0.5 - before\[k\]) \* keep\[k\]/around * 0.5 * keep[k] - before[k]/|koukan-nature|water_model|no_step_adds_energy the_steps_of_the_model_hold"
    "water-no-rest|$N/water/grid.rs|s/STILL: f32 = 1e-30/STILL: f32 = 0.0/|koukan-nature|water|a_surface_left_alone_comes_to_rest"
    "water-border|$N/water/grid.rs|s/i.max(j) + 1 == self.n/i.max(j) == self.n/|koukan-nature|water|a_surface_left_alone_comes_to_rest"
    "water-model-border|$N/water/grid.rs|s/i.max(j) + 1 == self.n/i.max(j) == self.n/|koukan-nature|water_model|a_drop_leaves_the_rim_dry"
    "water-viscous|$N/water/grid.rs|s/(1.0 - g, 1.0/(1.0 - 1.1 * g, 1.0/|koukan-nature|water_damping|a_swinging_wave_fades_alike_in_every_form long_waves_fade_more_slowly_with_the_viscous_damping no_wave_grows_without_drops"
    "water-courant|$N/water/grid.rs|s/let c2 = self.courant2;/let c2 = self.courant2 * 1.1;/|koukan-nature|water_damping|a_swinging_wave_fades_alike_in_every_form long_waves_fade_more_slowly_with_the_viscous_damping no_wave_grows_without_drops"
    "ease-rate|$N/motion/clock.rs|s/1.0 - (1.0 - k).powf(frames)/k * frames/|koukan-nature|clock|easing_is_the_same_at_any_frame_rate"
    "school-join|$N/motion/school.rs|s/^const JOIN: usize = 3;/const JOIN: usize = 2;/|koukan-nature|motion|a_fish_joins_the_group_around_it"
    "water-square|$N/water/grid.rs|s/2.0 - 20.0 \/ 6.0 \* c2/2.0 - 4.0 * c2/|koukan-nature|water_damping|long_waves_fade_more_slowly_with_the_viscous_damping"
    "wave-group|$N/water/ripple.rs|s/GRAVITY + 3.0 \*/GRAVITY + 2.0 */|koukan-nature|waves|groups_move_at_the_slope_of_the_frequency the_slowest_wave"
    "wave-sea|$N/water/wind_sea.rs|s/powf(-0.33)/powf(-0.3)/|koukan-nature|waves|a_wind_sea"
    "wave-phase|$N/water/wind_sea.rs|s/(omega \* within + self.phase)/(omega * within)/|koukan-nature|waves|the_phase_of_a_wave"
    "flow-eddy|$N/water/flow.rs|s/strength: side \* strength_for/strength: 0.9 * side * strength_for/|koukan-nature|flow|eddies_are_carried_and_fade"
    "drift-turn|$N/water/drift.rs|s/self.yaw += (0.5 \* vorticity/self.yaw += (0.6 * vorticity/|koukan-nature|flow|eddies_move_and_turn_what_floats"
    "rainbow-side|$N/sky/rainbow.rs|s/if k == 1 { -1.0 } else { 1.0 }/1.0/|koukan-nature|sky|rainbows_are_where_mie_theory_puts_them"
    "rainbow-width|$N/sky/rainbow.rs|s/(0.25 \* h).cbrt()/(0.12 * h).cbrt()/|koukan-nature|sky|rainbows_are_where_mie_theory_puts_them"
    "law-vortex|$N/water/vortex.rs|s/swirl \* dz, -swirl/swirl * dz, swirl/|koukan-nature|laws|a_vortex_turns_at_the_speed_asked_for the_fastest_ring_of_a_vortex the_flow_of_a_vortex"
    "law-vortex-speed|$N/water/vortex.rs|s/TAU \* core \* spin/TAU * core * LAMB_PEAK * spin/|koukan-nature|laws|a_vortex_turns_at_the_speed_asked_for"
    "law-phase|$N/sky/aerial.rs|s/c.clamp(-1.0, 1.0)).powf(1.5)/c.clamp(-1.0, 1.0)).powf(1.4)/|koukan-nature|laws|the_phase_function_of_haze_averages_to_one"
    "law-moon|$N/sky/moon_shape.rs|s/let edge = w \*/let edge = w * w */|koukan-nature|laws|the_moon_is_a_sphere_lit_by_the_sun"
    "law-moon-share|$N/sky/moon_shape.rs|s/f64::from(age)).cos()) \/ 2.0/f64::from(age)).cos()) \/ 2.1/|koukan-nature|laws|the_moon_is_a_sphere_lit_by_the_sun"
    "law-current|$N/water/current.rs|s/let r2 = radius \* radius;/let r2 = radius;/|koukan-nature|laws|the_current_of_a_pond_stays_inside"
    "law-gusts|$N/wind/gusts.rs|s/(2.0 \/ weight/(1.0 \/ weight/|koukan-nature|laws|gusts_have_the_stated_spread"
    "season-beech|$N/season/spring.rs|s/^pub const BEECH_SENSITIVITY: f32 = 0.28;/pub const BEECH_SENSITIVITY: f32 = 0.6;/|koukan-nature|seasons|spring_climbs_the_mountain"
    "law-shimmer|$N/sky/shimmer.rs|s/6.1 \* z \/ obukhov).powf(-2.0/6.1 * z \/ obukhov).powf(-1.0/|koukan-nature|laws|heat_shimmer_of_free_convection"
    "law-mirage|$N/sky/mirage.rs|s/78e-6 \* PRESSURE \/ (t \* t) \* (gradient/70e-6 * PRESSURE \/ (t * t) * (gradient/|koukan-nature|laws|rays_turn_back_above_warm_ground"
    "law-fog|$N/sky/fog.rs|s/(2.0 \* TAPER \* h)/(TAPER * h)/|koukan-nature|laws|the_column_of_fog_sums_its_density the_depth_of_fog_sums_along_the_ray"
    "law-fog-forms|$N/sky/fog.rs|s/ \* dawn \* night \* calm \* clear/ * dawn * night * calm/|koukan-nature|laws|what_radiation_fog_needs"
    "law-fog-ray|$N/sky/fog.rs|s/ \* slope.recip().hypot(1.0)/ \/ slope/|koukan-nature|laws|the_depth_of_fog_sums_along_the_ray"
    "documented-stars|$N/sky/stars.rs|s/\[-sp, 0.0, cp\]\]/[sp, 0.0, cp]]/|koukan-nature|documented|directions_in_the_scene_and_on_the_sky"
    "law-fall|$N/sky/virga.rs|s/(9.65, 10.3, 0.6)/(9.65, 10.3, 0.7)/|koukan-nature|laws|drops_from_half_a_millimetre_fall_as_fast_as_measured"
    "law-fall-fine|$N/sky/virga.rs|s/    0.992_696,/    0.95,/|koukan-nature|laws|drops_from_half_a_millimetre_fall_as_fast_as_measured fine_drops_fall_at_the_speed_where_drag_carries_them"
    "law-rain-air|$N/sky/virga.rs|s/273.15 - LAPSE/273.15 + LAPSE/|koukan-nature|laws|rain_evaporates_in_air_that_cools_upwards"
    "values-season|$N/season/foliage.rs|s/COLD_SUM: f32 = 60.0/COLD_SUM: f32 = 60.1/|koukan-nature|values|the_recorded_values_hold"
    "values-sky|$N/sky/shimmer.rs|s/HAURWITZ: f32 = 1098.0/HAURWITZ: f32 = 1099.0/|koukan-nature|values|the_recorded_values_hold"
    "values-wind|$N/wind/profile.rs|s/ROUGHNESS: Meters = Meters(0.05)/ROUGHNESS: Meters = Meters(0.051)/|koukan-nature|values|the_recorded_values_hold"
    "values-water|$N/water/vortex.rs|s/\[swirl \* dz, -swirl/[swirl * dz, swirl/|koukan-nature|values|the_recorded_values_hold"
    "values-motion|$N/motion/diel.rs|s/CREPUSCULAR_BASE: f32 = 0.45/CREPUSCULAR_BASE: f32 = 0.451/|koukan-nature|values|the_recorded_values_hold"
    "school-arc|$N/motion/body.rs|/let limits = TurnLimits/,/};/s/speed: self.speed,/speed: self.speed * 1.005,/|koukan-nature|school|a_resting_school_turns_along_arcs"
    "school-drift|crates/koukan-nature/tests/school.rs|s/ -= c \* dt \* activity/ -= 0.0 * c * dt * activity/|koukan-nature|school|a_resting_school_turns_along_arcs"
    "values-plant|$N/plant.rs|s/EXTINCTION: f32 = 0.5/EXTINCTION: f32 = 0.6/|koukan-nature|values|the_recorded_values_hold"
    "shader-syntax|$K/cloud_light.wgsl|s/return (1.0 - r)/return (1.0 - r))/|koukan-nature|shaders|every_sky_module_links_and_validates"
    "shader-type|$K/cloud_light.wgsl|s/return (1.0 - r)/return vec2(1.0) * (1.0 - r)/|koukan-nature|shaders|every_sky_module_links_and_validates"
    "shader-missing-function|$K/cirrus.wgsl|s/dome_fbm(/dome_fbm_gone(/|koukan-nature|shaders|every_sky_module_links_and_validates"
    "art-crop-need|$A/framing/crop.rs|s/sw.max(sh \* aspect)/sw.min(sh * aspect)/|koukan-art|framing_crop|a_subject_that_fits_is_whole crop_density"
    "art-crop-fallback|$A/framing/crop.rs|s/height \* FALLBACK_Y/height * 0.5/|koukan-art|framing_crop|without_a_subject_the_frame_sits_low_and_largest"
    "art-detail-inch|$A/detail.rs|s/INCH: f32 = 0.0254/INCH: f32 = 0.0354/|koukan-art|lib|detail::tests::a_padding_device_keeps_the_largest_size_inside_the_smallest_power_of_two detail::tests::the_eye_floor_follows_the_screen_density"
    "art-reveal-polish|$A/reveal.rs|s/Draft::Polish => POLISH_SECONDS/Draft::Polish => ROUGH_SECONDS/|koukan-art|lib|reveal::tests::a_new_screen_shape_polishes_the_carried_picture_instead_of_starting_over reveal::tests::rough_and_polish_pictures_are_cut_short"
    "art-plan-ground|$A/plan.rs|s/share(ground, MAX_GROUND_SHARE)/share(ground, 1.0)/|koukan-art|lib|plan::tests::short_pictures_keep_time_for_the_strokes"
    "art-wesl-import|crates/koukan-art/shaders/wesl/pigment.wgsl|s/Pigment, pg_body, pg_km/Pigment, pg_km/|koukan-art|shaders|every_module_links_and_validates"
    "sumi-k|$A/sumi.rs|s/\[0.035, /[0.035_000_1, /|koukan-art|vectors|sumi"
    "sumi-sign|$A/sumi.rs|s/let a = -v/let a = v/|koukan-art|vectors|sumi"
    "sumi-clamp-top|$A/sumi.rs|s/min(a, 87.0)/a/|koukan-art|vectors|sumi"
    "sumi-zero-sign|$A/sumi.rs|/} else {/,/}/s/0.0/-0.0/|koukan-art|vectors|sumi"
    "color-oklab-coef|$A/color.rs|s/2.4285922050/2.4285932050/|koukan-art|vectors|color pond"
    "color-floor|$A/lib.rs|s/x - x.floor()/x - x.trunc()/|koukan-art|vectors|color marks pond print"
    "color-cbrt|$A/color.rs|s,powf(1.0 / 3.0),powf(1.0 / 3.0001),|koukan-art|vectors|color pond"
    "color-dot-order|$A/lib.rs|s/(x\[0\] \* y\[0\] + x\[1\] \* y\[1\]) + x\[2\] \* y\[2\]/x[0] * y[0] + (x[1] * y[1] + x[2] * y[2])/|koukan-art|color|the_formulas_of_koukan_art"
    "color-luma-order|$A/color.rs|s/LinearRgb { r, g, b }.luminance().0/0.2126 * r + (0.7152 * g + 0.0722 * b)/|koukan-art|vectors|color"
    "brush-entry|$A/brush.rs|s/1.0 + 0.08/1.0 + 0.09/|koukan-art|vectors|brush"
    "brush-lift|$A/brush.rs|s/mix(0.5, 0.05, speed)/mix(0.5, 0.06, speed)/|koukan-art|vectors|brush marks"
    "grading-wb-coef|$A/grading.rs|s/-0.666_673_8/-0.666_673_9/|koukan-art|grading|the_recorded_vectors_hold"
    "grading-vignette|$A/grading.rs|s/1.0 + 4.0/1.0 + 4.01/|koukan-art|grading|the_recorded_vectors_hold"
    "grading-radius-clamp|$A/grading.rs|s/if v.roundness < 0.0 { 0.0 }/if v.roundness < 0.0 { oval }/|koukan-art|grading|a_negative_roundness_gives_the_radius_of_zero the_recorded_vectors_hold"
    "marks-split-tip|$A/marks.rs|s/1.0 - 0.7 \* speed/1.0 - 0.71 * speed/|koukan-art|vectors|marks"
    "marks-outline|$A/marks.rs|s/h \* 41.0/h * 42.0/|koukan-art|vectors|marks"
    "marks-paint|$A/marks.rs|s/0.04 + 0.14/0.04 + 0.15/|koukan-art|reference|stroke_paint_is_near_the_real_formula"
    "print-lower-edge|$A/print.rs|s/smoothstep(0.5 - soft/smoothstep(0.51 - soft/|koukan-art|vectors|print"
    "pond-noise-point|$A/pond.rs|s/911.0/912.0/|koukan-art|vectors|pond"
    "pond-night-weight|$A/pond.rs|s/0.6 \* night/0.60001 * night/|koukan-art|vectors|pond"
    "pond-floor|$A/pond.rs|/} else {/,/};/s/0.001/pond[1]/|koukan-art|reference|pond_floors_the_cloud_size"
    "pigment-ks-clamp|$A/pigment.rs|s/clamp(r, 0.005,/clamp(r, 0.0051,/|koukan-art|vectors|pigment"
    "pigment-km-scale|$A/pigment.rs|s/max(b\[1\], b\[2\])/b[1]/|koukan-art|vectors|pigment"
    "pigment-body-floor|$A/pigment.rs|/^pub fn pg_body(/,/^}/s/1e-4/2e-4/|koukan-art|vectors|pigment"
    "pigment-body-stable-guard|$A/pigment.rs|/^fn refl_stable/,/^}/s/q < 0.0/q < -3.0/|koukan-art|vectors|pigment"
    "pigment-km-stable-root|$A/pigment.rs|/^fn refl_stable/,/^}/s/(q + 2.0)/(q + 2.01)/|koukan-art|vectors|pigment"
    "css-oklab|$T/css_color_4.rs|s/0.7936177747023054/0.7936277747023054/|koukan-art|css_color_4|oklab_and_luminance_agree_with_css_color_4"
    "css-oklab-back|$T/css_color_4.rs|s/a: want\[1\],/a: want[1] * 1.000_01,/|koukan-art|css_color_4|oklab_and_luminance_agree_with_css_color_4"
    "css-luminance|$T/css_color_4.rs|s/luminance().0 - xyz\[1\]/luminance().0 - xyz[1] - 0.001 * c[1]/|koukan-art|css_color_4|oklab_and_luminance_agree_with_css_color_4"
    "color-digits|$K/adapt.wgsl|s/adapt_luma(c)/dot(c, vec3(0.2126, 0.7153, 0.0722))/|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-new-copy|$N/water.rs|$ a const WEIGHT: f32 = 0.715_2;|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-digits-xyz|$K/clear.wgsl|s/1.0570/1.0571/|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-digits-source|$T/constants.rs|s/0.215_803_757_3/0.215_803_757_4/|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-new-curve|$N/water.rs|$ a const SLOPE: f32 = 12.92;|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-white-balances|$N/sky.rs|s/WARM_STEP: f64 = 0.066;/WARM_STEP: f64 = 0.066_01;/|koukan-art|grading|the_white_balance_of_koukan_nature_stays_close"
    "screen-art-oklab|$A/color.rs|s/2.4285922050/2.4285932050/|koukan-art|color|the_formulas_of_koukan_art"
)

UG=crates/koukan-util/shaders NG=crates/koukan-nature/shaders/plain AG=crates/koukan-art/shaders
B=crates/koukan-art/build.rs
ART=art_agrees_within_the_measured_tolerances
W=crates/koukan-nature/src/water/gpu
WAVES=light_on_the_sea_floor_is_that_of_its_waves
ENTERS=light_enters_the_water_by_the_laws_of_snell_and_fresnel
SKY=the_sky_agrees_with_the_library
LAWS=the_sky_follows_its_laws

# name | file | sed expression | the test that must fail | the text its failure must contain
gpu_controls=(
    "gpu-rng-state-shift|$UG/rng.wgsl|s/s1 << 9u/s1 << 10u/|random_numbers_are_the_same_words|the sequences differ"
    "gpu-rng-f32-shift|$UG/rng.wgsl|s/f32(u >> 8u)/f32(u >> 7u)/|random_numbers_are_the_same_words|the sequences differ"
    "gpu-rng-seed-carry|$UG/rng.wgsl|s/select(0u, 1u, cse_14 < seed_lo)/0u/|random_numbers_are_the_same_words|the sequences differ"
    "gpu-rng-mix-constant|$UG/rng.wgsl|/^fn splitmix64_mix(/,/^}/s/321982955u/321982954u/|random_numbers_are_the_same_words|the free functions differ"
    "gpu-rng-product-digit|$UG/rng.wgsl|/^fn splitmix64_mix(/,/^}/s/58809u/58808u/|random_numbers_are_the_same_words|the free functions differ"
    "gpu-sky-nm-thousand|$NG/rayleigh.wgsl|/^fn rayleigh_nm/,/^}/s/1000.0/999.0/|rayleigh_bands_are_the_same_bits|the bands differ"
    "gpu-water-half|$NG/water_tick.wgsl|s/(0.5)/(0.51)/|water_step_is_the_same_bits|the water step differs"
    "gpu-sumi-k|$AG/sumi.wgsl|s/vec3(0.035, /vec3(0.0350001, /|$ART|beyond the tolerance: [\"sumi\"]"
    "gpu-sumi-far|$AG/sumi.wgsl|s/vec3(87.0)/vec3(200.0)/|sumi_far_outside_the_range_is_finite|not finite: item"
    "gpu-color-hash|$AG/wesl/color.wgsl|s/33.33/33.34/|$ART|beyond the tolerance: [\"hash21, value_noise\", \"marks\", \"pond\", \"pond floor\"]"
    "gpu-color-oklab|$B|s/{function}\")/&.replace(\"0.7936177850\", \"0.7936277850\")/|$ART|beyond the tolerance: [\"oklab\", \"pond\", \"pond floor\"]"
    "gpu-color-back|$B|s/{function}\")/&.replace(\"1.7076147010\", \"1.7176147010\")/|colors_of_the_screen_agree_with_kasane|beyond the tolerance: oklab"
    "gpu-color-luma|$B|s/{function}\")/&.replace(\"0.7152\", \"0.7153\")/|colors_of_the_screen_agree_with_kasane|beyond the tolerance: oklab"
    "gpu-color-cbrt-sign|$B|s/{function}\")/&.replace(\"let r = pow\", \"let r = -pow\")/|$ART|beyond the tolerance: [\"oklab\", \"pond\", \"pond floor\"]"
    "gpu-brush-entry|$AG/wesl/brush.wgsl|s/1.0 + 0.08/1.0 + 0.09/|$ART|beyond the tolerance: [\"brush\"]"
    "gpu-marks-outline|$AG/wesl/marks.wgsl|s/h \* 41.0/h * 42.0/|$ART|beyond the tolerance: [\"marks\"]"
    "gpu-print-lower-edge|$AG/print.wgsl|s/smoothstep(0.5 - soft/smoothstep(0.51 - soft/|$ART|beyond the tolerance: [\"print\"]"
    "gpu-pond-night|$AG/pond.wgsl|s/0.6 \* night/0.61 * night/|$ART|beyond the tolerance: [\"pond\"]"
    "gpu-pond-floor|$AG/pond.wgsl|s/select(0.001, pond.y/select(pond.y, pond.y/|$ART|beyond the tolerance: [\"pond floor\"]"
    "gpu-pigment-km-ks|$AG/wesl/pigment_mix.wgsl|s/(2.0 \* c)/(2.01 * c)/|$ART|beyond the tolerance: [\"pigment\"]"
    "gpu-pigment-body-floor|$AG/wesl/pigment_mix.wgsl|/^public fn pg_body(/,/^}/s/1e-4/2e-4/|$ART|beyond the tolerance: [\"pigment body floor\"]"
    "gpu-grid-back|$N/water/water.wgsl|s/- p.back \* before/- before/|water_grid_follows_the_cpu|the water grid differs: fine"
    "gpu-grid-corners|$N/water/water.wgsl|s/p.square == 1u/p.square == 2u/|water_grid_follows_the_cpu|the water grid differs: fine"
    "gpu-grid-poke|$N/water/water.wgsl|s/(2.0 \* s.w \* s.w)/(2.01 * s.w * s.w)/|water_grid_follows_the_cpu|the water grid differs: device"
    "gpu-grid-runs|$W.rs|s/            from = to;//|water_grid_follows_the_cpu|the water grid differs: device"
    "gpu-grid-border|$N/water/grid.rs|s/i.max(j) + 1 == self.n/i.max(j) == self.n/|water_grid_follows_the_cpu|does not come to rest: device"
    "gpu-floor-snell|$W/floor_light.wgsl|s/- sqrt(k)) \* n/- k) * n/|$ENTERS|differs: floor light"
    "gpu-floor-fresnel|$W/floor_light.wgsl|s/0.5 \* (rs + rp)/rs/|$ENTERS|differs: floor light"
    "gpu-sea-fresnel|$W/sea_light.wgsl|s/0.5 \* (rs + rp)/rs/|$ENTERS|differs: sea light"
    "gpu-refract-rust|$W/floor_light.rs|s/- k.sqrt()) \* n/- k) * n/|$ENTERS|differs: refract"
    "gpu-floor-depth|$W/floor_light.wgsl|s/ \* light.toward.w;/;/|light_on_the_bottom_is_that_of_a_lens|differs: flat, low sun"
    "gpu-floor-lean|$W/floor_light.wgsl|s/vec3(-s.x, 1.0, -s.y)/vec3(s.x, 1.0, s.y)/|light_on_the_bottom_is_that_of_a_lens|differs: leaning, low sun"
    "gpu-sea-area|$W/sea_light.wgsl|s/placed_area \/ max/0.9 * placed_area \/ max/|$WAVES|differs: still"
    "gpu-floor-gain|$W/floor_light.wgsl|s/ + f) \* i.gain/ + f)/|light_on_the_bottom_is_that_of_a_lens|differs: leaning, low sun"
    "gpu-sea-depth|$W/sea_light.wgsl|s/1e-4)) \* depth/1e-4))/|$WAVES|differs: rippled"
    "gpu-sea-clock|$W/sea_light.wgsl|s/- omega/+ omega/|$WAVES|differs: rippled"
    "gpu-sea-slope|$W/sea_light.wgsl|s/s += k \*/s -= k */|$WAVES|differs: rippled"
    "gpu-sea-upside-down|$W/sea_light.wgsl|s/uv.y \* 2.0 - 1.0/1.0 - uv.y * 2.0/|$WAVES|differs: rippled"
    "gpu-dusk-width|$K/twilight.wgsl|s/PER_DEGREE: f32 = 2.37/PER_DEGREE: f32 = 2.47/|$SKY|the sky differs: [\"twilight\"]"
    "gpu-dusk-table|$K/twilight.wgsl|s/vec4(-3.0, 13.0, 50.0, 1.0)/vec4(-3.0, 13.0, 51.0, 1.0)/|$SKY|the sky differs: [\"twilight\"]"
    "gpu-star-dimmed|$K/stars.wgsl|s/0.50572/0.51572/|$SKY|the sky differs: [\"dimmed stars\"]"
    "gpu-star-grid|$K/stars.wgsl|s/atan2(eq.y, eq.x)/atan2(-eq.y, eq.x)/|$SKY|the sky differs: [\"way back of stars\"]"
    "gpu-star-dir|$K/stars.wgsl|s/let polar = p.y/let polar = 0.999 * p.y/|$SKY|the sky differs: [\"places of stars\", \"way back of stars\"]"
    "gpu-shell-root|$K/shell.wgsl|s/h \* (2.0 \* EARTH_KM + h)/h * 2.0 * EARTH_KM/|$LAWS|the sky differs: [\"cloud layer\", \"pattern of the cloud layer\"]"
    "gpu-shell-slant|$K/shell.wgsl|s/(b + t) \/ (EARTH_KM + h)/(b + t) \/ EARTH_KM/|$LAWS|the sky differs: [\"pattern of the cloud layer\"]"
    "gpu-ozone-shell|$K/ozone.wgsl|s/SHELL: f32 = 0.99656/SHELL: f32 = 0.9969/|$LAWS|the sky differs: [\"ozone\"]"
    "gpu-cloud-through|$K/cloud_light.wgsl|s/2.0 \/ 3.0 - mu/2.0 \/ 3.0 + mu/|$LAWS|the sky differs: [\"light through a cloud\"]"
    "gpu-clear-coefficient|$K/clear.wgsl|s/0.1206 \* t/0.1306 * t/|the_clear_sky_is_that_of_preetham|the clear sky differs"
    "gpu-corona-place|$K/corona.wgsl|s/LAMBDA: f32 = 0.55/LAMBDA: f32 = 0.56/|$SKY|the sky differs: [\"corona\"]"
    "gpu-mirror-fast|$K/reflection.wgsl|s/(c \* (g - c) + 1.0)/(c * (g - c) + 1.01)/|$SKY|the sky differs: [\"water mirror\", \"water mirror, flat\"]"
    "gpu-mirror-total|$K/reflection.wgsl|s/if sin_t2 >= 1.0/if sin_t2 >= 9.0/|$SKY|light leaves the water at a flat angle"
    "gpu-rain-drops|$K/rain.wgsl|s/DROP_K: f32 = 0.89/DROP_K: f32 = 0.9/|$SKY|the sky differs: [\"rain\"]"
    "gpu-rain-virga|$K/rain.wgsl|s/mix(virga.x, virga.y, t)/mix(virga.y, virga.x, t)/|$SKY|the sky differs: [\"single values\"]"
    "gpu-bow-rows|$K/rainbow.wgsl|s/BOW_STEP: f32 = 0.25/BOW_STEP: f32 = 0.2/|$SKY|the sky differs: [\"rows of the rainbow\"]"
    "gpu-moon-hue|$N/sky/night_sky.rs|s/new(0.3, 0.55, 0.95)/new(0.3, 0.56, 0.95)/|$SKY|the sky differs: [\"single values\"]"
    "gpu-star-no-number|$K/stars.wgsl|s/acos(clamp(eq.z, -1.0, 1.0))/acos(eq.z * 2.0)/|$SKY|no star at"
    "gpu-moon-wanes|$K/moon_disc.wgsl|s/select(-edge, w,/select(edge, w,/|$SKY|the moon at"
)

copy=target/negative/copy
logs=target/negative/logs
export CARGO_TARGET_DIR="$PWD/target/negative/build"
rm -rf "$copy" "$logs"
mkdir -p "$copy" "$logs"
cp -r Cargo.toml Cargo.lock crates docs test-vectors "$copy/"

failed=0
miss() {
    echo "negative control $1: $2 (see $logs/$1.txt)" >&2
    failed=1
}

# change NAME FILE EXPRESSION: changes the copy; restore FILE: puts the file back.
change() {
    sed "$3" "$2" > "$copy/$2"
    if cmp -s "$2" "$copy/$2"; then
        miss "$1" "the change did not apply"
        return 1
    fi
}
restore() { cp "$1" "$copy/$1"; }

cpu() {
    local line name file expr crate test want got
    for line in "${cpu_controls[@]}"; do
        IFS='|' read -r name file expr crate test want <<< "$line"
        change "$name" "$file" "$expr" || continue
        if [ "$test" = lib ]; then test=(--lib); else test=(--test "$test"); fi
        cargo test --locked --release --manifest-path "$copy/Cargo.toml" -p "$crate" --all-features \
            "${test[@]}" > "$logs/$name.txt" 2>&1 || true
        restore "$file"
        got=$(sed -nE 's/^test ([a-z0-9_:]+) .*FAILED$/\1/p' "$logs/$name.txt" | sort | tr '\n' ' ')
        if ! grep -q '^test result: ' "$logs/$name.txt"; then
            miss "$name" "the tests did not run"
        elif [ "${got% }" != "$want" ]; then
            miss "$name" "failing tests '${got% }', expected '$want'"
        else
            echo "negative control $name: detected ($want)"
        fi
    done
    echo "${#cpu_controls[@]} CPU negative controls"
}

gpu() {
    local line name file expr test want
    export VK_ICD_FILENAMES="${VK_ICD_FILENAMES:-/usr/share/vulkan/icd.d/lvp_icd.json}"
    for line in "${gpu_controls[@]}"; do
        IFS='|' read -r name file expr test want <<< "$line"
        change "$name" "$file" "$expr" || continue
        cargo test --locked --release --manifest-path "$copy/Cargo.toml" -p koukan-gpu-check \
            --test gpu "$test" -- --exact > "$logs/$name.txt" 2>&1 || true
        restore "$file"
        if ! grep -q "^test $test .*FAILED$" "$logs/$name.txt"; then
            miss "$name" "$test did not fail"
        elif ! grep -qF -- "$want" "$logs/$name.txt"; then
            miss "$name" "the failure does not say '$want'"
        else
            echo "negative control $name: detected ($want)"
        fi
    done
    echo "${#gpu_controls[@]} GPU negative controls"
}

case "${1:-}" in
    cpu | gpu) "$1" ;;
    *) echo "usage: bash negative-controls.sh cpu|gpu" >&2; exit 2 ;;
esac
exit "$failed"
