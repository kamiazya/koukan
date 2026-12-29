# The colour calculation

What every implementation of koukan-color computes. The Rust is the reference; `vectors/color.txt` holds values of its
`f64` module.

## Values

| Name | Meaning |
|---|---|
| Packed colour | `0xAARRGGBB`, sRGB. The alpha is not read; packing writes `0xff` |
| Linear colour | Red, green and blue with the primaries of Rec. 709 and the white D65, 0 to 1 within the gamut |
| OKLab | Björn Ottosson's (2020), with the ten-digit matrices of his code, not the longer ones of CSS Color 4 |
| OKLCH | Lightness `l`, chroma `c` (0 or more) and hue `h` in degrees, 0 towards positive `a` and 90 towards positive `b`. A computed hue is in 0 to 360, 360 left out |

A hue is an angle, not a colour of its own:

- **Any finite hue is taken, and kept as it is given.** -30, 330 and 690 are the same hue. The larger the angle, the coarser
  its last bit: after 100 turns, OKLab was up to 4e-6 away from that of the angle within one turn in 32 bits (360 hues
  with `l` 0.7 and `c` 0.1), after 100,000 turns 7.1e-3, which is another colour. In 64 bits it was 7e-12 after 100,000 turns.
- **A grey is known by its chroma, not by its hue.** The hue computed for a grey has no meaning. Of the 16,777,216 colours of
  the screen, the 256 greys have a chroma of at most 3.8e-8 (2.7e-7 in 32 bits), and every other colour at least 1.05e-3
  (`feffff`). So any limit between, such as 1e-4, tells them apart. What still looks grey is up to the application.

## Steps

1. **Decode** `s` (0 to 1): `s / 12.92` up to 0.04045, else `((s + 0.055) / 1.055) ^ 2.4`.
2. **Encode** `v`, clamped to 0 to 1: `12.92 v` up to 0.0031308, else `1.055 v ^ (1 / 2.4) - 0.055`. To a byte: times 255,
   a half rounded up.
3. **To OKLab**: matrix, cube root, matrix. The cube root keeps the sign.
4. **Into the gamut**: a linear colour is shown if each component is within -1e-4 to 1 + 1e-4. If an OKLCH colour is not
   shown, its chroma is replaced by the low end of 24 halvings of 0 to `c`; lightness and hue stay. This is a chroma that
   can be shown, but not always the largest one: some hues leave the gamut and enter it again (`l` 0.345, `h` 264 and `c`
   0.4 give 0.203, though 0.2394 can be shown too). If no chroma tried is shown it becomes 0, and the encoding clamps the
   colour to white (lightness above 1) or black (below 0). Down to a lightness of about -0.046 the slack leaves some
   chroma, and the colour is black or a few steps from it.
5. **Relative luminance and contrast**: those of WCAG 2.2, from linear values: `0.2126 r + 0.7152 g + 0.0722 b`, and
   `(lighter + 0.05) / (darker + 0.05)`.
6. **Distance in OKLab**: the root of the sum of the squares of the three differences.
7. **Hues of a picture**: bins of equal width from 0 degrees. A colour counts if its chroma is at least a given value and
   its lightness is in a given range, the ends included. A hue is an angle: -30 and 330 are the same. The main hues are the
   bins with a colour by falling sum of the chroma (equal sums by rising hue), leaving out each nearer than a given number
   of bins to one taken before it. The mean chroma and the share of a main hue are those of its bin and of the bins up to a
   given number away, each bin once. The share is of all colours, also those that do not count.

What an application does with the colours (limits for grey, roles, themes, which hue to use) is not part of this.

## Numbers that are not finite, or overflow

No input is an error.

| Input | Result |
|---|---|
| OKLCH to a packed colour, lightness NaN or infinite | Black |
| OKLCH to a packed colour, lightness so large that its cube overflows in the matrices (from about 1e103 in 64 bits, 1e13 in 32 bits) | Black |
| OKLCH to a packed colour, chroma or hue NaN or infinite | The grey of the lightness |
| Linear to a packed colour | Component by component: NaN is 0, an infinity is clamped |
| In gamut? | No, if a component is NaN or infinite |
| Contrast, one luminance NaN | 1, the lowest contrast. NaN if both are |
| Hues of a picture | A colour with a NaN, an infinite lightness or an infinite hue counts only in the number of all colours. An infinite chroma counts, and the mean chroma is infinite |
| OKLCH to OKLab or linear, hue NaN or infinite | With a chroma of 0, the grey of the lightness. Else `a` and `b`, or the linear colour, are NaN |
| OKLab to OKLCH, `a` or `b` NaN | The hue is 0. The chroma is NaN (infinite if the other one is infinite) |
| Decoding, encoding, other conversions, distance | A NaN goes through |

## In a shader

The WGSL is in `shaders/`, one function a file, for linear colours as `vec3<f32>`. The numbers are those of the steps above;
`tests/wgsl.rs` compares the digits with the Rust. `koukan-gpu-check/tests/gpu.rs` compares the results with
the `f64` of this crate on a GPU, so with the source of the vectors.

| Function | Step | Meant for | Outside that | Largest difference allowed |
|---|---|---|---|---|
| `oklab` | 3, with `x ^ (1 / 3)` for the cube root | Colours within the gamut | A negative cone response is 0 (step 3 keeps the sign) | 1e-6 |
| `from_oklab` | 3, backwards | OKLab of colours within the gamut | A component below 0 is 0, one above 1 stays | The same packed colour after `oklab` |
| `luma` | 5, the luminance | Colours within the gamut | Not clamped | 5e-7 |
| `srgb_to_linear` | 1 | 0 to 1 | Not clamped: below 0 the straight part goes on, above 1 the curve | 5e-7, relative where the result is beyond -1 to 1 |
| `linear_to_srgb` | 2, without the bytes | 0 to 1 | Clamped to 0 to 1 | 5e-7 |

- `oklab`, `from_oklab` and `luma` are compared for every fifth value of each channel; the curve for all 256 values of a
  channel and at both ends of its straight part.
- The same file compares `oklab` (3e-6) and `from_oklab` (5e-7) outside the gamut with `koukan_art::color`, which has the
  same clamps in `f32`.
- The differences were measured on Mesa lavapipe, a GPU in software, and rounded up. WGSL bounds the error of `pow` but does
  not fix its bits, so another GPU can differ more; none was measured.
- A NaN or an infinity gives no defined result: WGSL lets a GPU assume that there is none.

## Vectors

One record a line, separated by spaces. `#` starts a comment. Write them again with
`cargo run --release -p koukan-color --example vectors`.

| Record | Fields |
|---|---|
| `tolerance` | Largest absolute difference allowed in 64-bit arithmetic; chroma up to which a colour is grey |
| `of` | Packed colour, `l`, `c`, `h`, relative luminance |
| `pack` | `l`, `c`, `h`, packed colour |
| `contrast` | Two packed colours, contrast |
| `hues` | Packed colours, `/`, main hues as `bin:mean chroma:share`: 36 bins, at least 3 apart, mean and share over the bin and one on each side, chroma from 0.03, lightness 0.15 to 0.97 |
| `grid` | FNV-1a (64 bits) over the packed colours, high byte first, of `l` = 0 to 1 by 0.01, `c` = 0 to 0.4 by 0.01, `h` = 0 to 359 by 1, `h` fastest |

- Packed colours are six hexadecimal digits, without the alpha; in `grid` they have the alpha `0xff`.
- **Packed colours and bins are exact.** Other numbers are within the tolerance. The hue of a grey is not compared: it is
  the direction of a rounding error.
- **In 32-bit arithmetic** OKLab is within 1e-6 for the colours of the screen, and packed colours within one step of a
  channel, except where a hue leaves the gamut and enters it again (step 4). If the chroma, or one that the halvings try,
  is at a border of the gamut on such a hue, the last bits decide between two chromas far apart. The largest differences
  found there were 49 steps for blue (`l` 0.4514, `c` 0.31300265052579207, `h` 264.029) and 5 for nearly black colours
  (`l` up to 0.062). A change of 1e-6 in the chroma does the same in 64 bits.
- A change of a formula, a constant or the rounding changes the vectors, and is a breaking change.

The vectors come from the Rust, so they show that implementations agree, not that the formulas are right.
`tests/independent.rs` checks the formulas against values that do not come from this code: the matrices of CSS Color 4
(W3C), which go through XYZ, for the colours of a coarse grid; the contrasts that WCAG names; and hues of pictures counted
by hand.
