#!/usr/bin/env bash
# Negative controls: do the tests notice a wrong formula? Each line of a table below is one small
# change to a source file. The change is made in a copy of the workspace (target/negative/copy),
# and exactly the named tests must fail there. Usage: bash negative-controls.sh cpu|gpu
#
# A line fails if the change does not apply, the copy does not build, no test fails, or another
# set of tests (cpu) or of shaders (gpu) fails than the line names. After an intended change of a
# formula or of a test, update the line.
set -euo pipefail
cd "$(dirname "$0")"

U=crates/koukan-util/src N=crates/koukan-nature/src A=crates/koukan-art/src C=crates/koukan-color/src
K=crates/koukan-nature/shaders/sky

# name | file | sed expression | crate | test file, or lib for the unit tests | the tests that must fail
cpu_controls=(
    "rng-state-shift|$U/rng.rs|s/s1 << 9;/s1 << 10;/|koukan-util|rng|the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-output-rotation|$U/rng.rs|s/rotate_left(7)/rotate_left(6)/|koukan-util|rng|the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-seed-constant|$U/rng.rs|s/7F4A_7C15/7F4A_7C14/|koukan-util|rng|the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-first-multiplier|$U/rng.rs|s/1CE4_E5B9/1CE4_E5B8/|koukan-util|rng|the_mixing_functions_match_their_formulas the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-second-multiplier|$U/rng.rs|s/1331_11EB/1331_11EA/|koukan-util|rng|the_mixing_functions_match_their_formulas the_numbers_match_the_reference the_recorded_vectors_hold"
    "rng-f32-shift|$U/rng.rs|s/next_u32() >> 8)/next_u32() >> 7)/|koukan-util|rng|numbers_are_spread_evenly"
    "sky-k|$N/sky/atmosphere.rs|/^const RAYLEIGH_K/s/62/63/|koukan-nature|sky|atmosphere_rounds_the_fourth_power_once every_visible_wavelength_is_within_the_measured_error the_recorded_bands_hold"
    "sky-nm-thousand|$N/sky/atmosphere.rs|/^pub fn rayleigh_nm/,/^}/s/1000.0/999.0/|koukan-nature|sky|atmosphere_rounds_the_fourth_power_once every_visible_wavelength_is_within_the_measured_error the_recorded_bands_hold"
    "water-half|$N/water/grid.rs|/^pub fn elias_step/,/^}/s/0.5/0.51/|koukan-nature|water|the_recorded_steps_hold"
    "water-north|$N/water/grid.rs|/^pub fn elias_step/,/^}/s/now\[k - n\]/now[k - n + 1]/|koukan-nature|water|the_recorded_steps_hold"
    "values-season|$N/season/foliage.rs|s/COLD_SUM: f32 = 60.0/COLD_SUM: f32 = 60.1/|koukan-nature|values|the_recorded_values_hold"
    "values-sky|$N/sky/shimmer.rs|s/HAURWITZ: f32 = 1098.0/HAURWITZ: f32 = 1099.0/|koukan-nature|values|the_recorded_values_hold"
    "values-wind|$N/wind/profile.rs|s/ROUGHNESS: Meters = Meters(0.05)/ROUGHNESS: Meters = Meters(0.051)/|koukan-nature|values|the_recorded_values_hold"
    "values-water|$N/water/vortex.rs|s/\[swirl \* dz, -swirl/[swirl * dz, swirl/|koukan-nature|values|the_recorded_values_hold"
    "values-motion|$N/motion/diel.rs|s/CREPUSCULAR_BASE: f32 = 0.45/CREPUSCULAR_BASE: f32 = 0.451/|koukan-nature|values|the_recorded_values_hold"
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
    "color-luma-order|$C/lib.rs|s/0.2126 \* self.r + 0.7152 \* self.g + 0.0722 \* self.b/0.2126 * self.r + (0.7152 * self.g + 0.0722 * self.b)/|koukan-art|vectors|color"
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
    "screen-decode-end|$C/lib.rs|s/v <= 0.04045/v <= 0.0406/|koukan-color|independent|the_transfer_of_srgb"
    "screen-encode-power|$C/lib.rs|s,powf(1.0 / 2.4),powf(1.0 / 2.41),|koukan-color|independent|the_transfer_of_srgb"
    "screen-encode-round|$C/lib.rs|s/\* 255.0 + 0.5)/* 255.0)/|koukan-color|vectors|a_grid_of_oklch colors_to_oklch_and_luminance oklch_to_colors"
    "screen-oklab-coef|$C/lib.rs|s/0.7936177850/0.7936277850/|koukan-color|independent|distances_by_hand oklab_and_luminance_agree_with_css_color_4 oklab_outside_the_gamut"
    "screen-oklab-back-coef|$C/lib.rs|s/2.6097574011/2.6097674011/|koukan-color|independent|oklab_and_luminance_agree_with_css_color_4"
    "screen-cbrt-sign|$C/lib.rs|s/map(\$module::cbrt)/map(\$module::abs).map(\$module::cbrt)/|koukan-color|independent|oklab_outside_the_gamut"
    "color-digits|$K/adapt.wgsl|s/0.7152/0.7153/|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-new-copy|$N/water.rs|$ a const WEIGHT: f32 = 0.715_2;|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-digits-xyz|$K/clear.wgsl|s/1.0570/1.0571/|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-digits-source|$C/lib.rs|s/0.2158037573/0.2158037574/|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-new-curve|$N/water.rs|$ a const SLOPE: f32 = 12.92;|koukan-art|constants|every_copy_of_a_formula_has_the_same_digits"
    "color-white-balances|$N/sky.rs|s/WARM_STEP: f64 = 0.066;/WARM_STEP: f64 = 0.066_01;/|koukan-art|grading|the_white_balance_of_koukan_nature_stays_close"
    "screen-luminance-weight|$C/lib.rs|s/0.7152 \* self.g + 0.0722/0.7142 * self.g + 0.0732/|koukan-color|independent|oklab_and_luminance_agree_with_css_color_4"
    "screen-contrast-flare|$C/lib.rs|s/max(other.0) + 0.05/max(other.0) + 0.04/|koukan-color|independent|contrasts_of_wcag numbers_that_are_nan"
    "screen-distance|$C/lib.rs|s/(l \* l + a \* a + b \* b)/(l * l + a * a - b * b)/|koukan-color|independent|any_finite_hue_is_an_angle distances_by_hand"
    "screen-gamut-slack|$C/lib.rs|s/(-1e-4..=1.0 + 1e-4)/(0.0..=1.0)/|koukan-color|independent|lightness_outside_0_to_1 the_gamut"
    "screen-gamut-high|$C/lib.rs|s/c: low, ..self/c: high, ..self/|koukan-color|independent|colors_that_are_not_finite lightness_outside_0_to_1 the_gamut"
    "screen-gamut-steps|$C/lib.rs|s/for _ in 0..24/for _ in 0..12/|koukan-color|vectors|a_grid_of_oklch oklch_to_colors"
    "screen-hue-turn|$C/lib.rs|s/if h < 360.0 { h } else { 0.0 }/h/|koukan-color|independent|hues_are_below_a_full_turn hues_that_are_not_finite"
    "screen-hue-infinite|$C/lib.rs|s/if !self.h.0.is_finite()/if self.h.0.is_nan()/|koukan-color|independent|hues_that_are_not_finite"
    "screen-hue-of-grey|$C/lib.rs|s/if v.c == 0.0 \&\& /if false \&\& /|koukan-color|independent|hues_that_are_not_finite"
    "screen-art-oklab|$A/color.rs|s/2.4285922050/2.4285932050/|koukan-art|color|the_formulas_of_koukan_art"
    "hues-circle|$C/hue.rs|s/d.min(bins - d)/d/|koukan-color|independent|hues_counted_by_hand"
    "hues-turn|$C/hue.rs|s/ as usize % bins;/ as usize;/|koukan-color|independent|hues_counted_by_hand"
    "hues-order|$C/hue.rs|s/self.chroma\[b\].total_cmp(&self.chroma\[a\])/self.count[b].cmp(\&self.count[a])/|koukan-color|independent|hues_counted_by_hand hues_of_colors_that_are_not_finite"
    "hues-twice|$C/hue.rs|s/(2 \* each_side + 1).min(bins)/(2 * each_side + 1)/|koukan-color|independent|hues_counted_by_hand"
    "hues-share|$C/hue.rs|s/all.colors += 1;/all.colors += u64::from(color.c >= chromatic.min_chroma);/|koukan-color|independent|hues_counted_by_hand"
    "screen-wgsl-oklab|crates/koukan-color/shaders/from_oklab.wgsl|s/0.2158037573/0.2158037574/|koukan-color|wgsl|the_shaders_have_the_digits_of_the_rust"
    "screen-wgsl-curve|crates/koukan-color/shaders/linear_to_srgb.wgsl|s/0.0031308/0.003131/|koukan-color|wgsl|the_shaders_have_the_digits_of_the_rust"
)

UG=crates/koukan-util/shaders NG=crates/koukan-nature/shaders/plain AG=crates/koukan-art/shaders
CG=crates/koukan-color/shaders
ART=art_agrees_within_the_measured_tolerances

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
    "gpu-color-oklab|$CG/oklab.wgsl|s/0.7936177850/0.7936277850/|$ART|beyond the tolerance: [\"oklab\", \"pond\", \"pond floor\"]"
    "gpu-color-back|$CG/from_oklab.wgsl|s/1.7076147010/1.7176147010/|colors_of_the_screen_agree_with_koukan_color|beyond the tolerance: oklab"
    "gpu-color-luma|$CG/luma.wgsl|s/0.7152/0.7153/|colors_of_the_screen_agree_with_koukan_color|beyond the tolerance: oklab"
    "gpu-color-cbrt-sign|$CG/oklab.wgsl|s/let r = pow/let r = -pow/|$ART|beyond the tolerance: [\"oklab\", \"pond\", \"pond floor\"]"
    "gpu-curve-decode|$CG/srgb_to_linear.wgsl|s/vec3(2.4)/vec3(2.41)/|the_curve_of_srgb_agrees_with_koukan_color|beyond the tolerance: decoding"
    "gpu-curve-encode|$CG/linear_to_srgb.wgsl|s/12.92 \* c/12.93 * c/|the_curve_of_srgb_agrees_with_koukan_color|beyond the tolerance: decoding"
    "gpu-brush-entry|$AG/wesl/brush.wgsl|s/1.0 + 0.08/1.0 + 0.09/|$ART|beyond the tolerance: [\"brush\"]"
    "gpu-marks-outline|$AG/wesl/marks.wgsl|s/h \* 41.0/h * 42.0/|$ART|beyond the tolerance: [\"marks\"]"
    "gpu-print-lower-edge|$AG/print.wgsl|s/smoothstep(0.5 - soft/smoothstep(0.51 - soft/|$ART|beyond the tolerance: [\"print\"]"
    "gpu-pond-night|$AG/pond.wgsl|s/0.6 \* night/0.61 * night/|$ART|beyond the tolerance: [\"pond\"]"
    "gpu-pond-floor|$AG/pond.wgsl|s/select(0.001, pond.y/select(pond.y, pond.y/|$ART|beyond the tolerance: [\"pond floor\"]"
    "gpu-pigment-km-ks|$AG/wesl/pigment_mix.wgsl|s/(2.0 \* c)/(2.01 * c)/|$ART|beyond the tolerance: [\"pigment\"]"
    "gpu-pigment-body-floor|$AG/wesl/pigment_mix.wgsl|/^public fn pg_body(/,/^}/s/1e-4/2e-4/|$ART|beyond the tolerance: [\"pigment body floor\"]"
)

copy=target/negative/copy
logs=target/negative/logs
export CARGO_TARGET_DIR="$PWD/target/negative/build"
rm -rf "$copy" "$logs"
mkdir -p "$copy" "$logs"
cp -r Cargo.toml Cargo.lock crates "$copy/"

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
