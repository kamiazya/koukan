# Test vectors

Inputs and expected values of some functions of [koukan](https://github.com/kamiazya/koukan), parts for drawing nature and paintings with a program: the width of a brush stroke, tone steps, sumi ink, the mixing of pigments, and random numbers. Use them to check another implementation, in any language. You do not need to read the Rust: the formulas are below.

They are samples, not a proof: an implementation that agrees with all of them can still be wrong elsewhere. If you read a copy of this file in another project, its links to other directories lead into the koukan repository.

## License

These files are under [CC0-1.0](LICENSE): copy them, change them and distribute them, without asking and without naming the source.

- `brush.txt`
- `print.txt`
- `sumi.txt`
- `pigment.txt`
- `rng.txt`
- `README.md`, this file

CC0 does not grant any patent or trademark rights.

This holds for the listed files only. Being in this directory does not put a file under CC0. CC0 cannot be taken back, so a file is added to the list only after its origin has been checked. The programs that made the values, the tests that read them, the other recorded values and the rest of koukan are under [AGPL-3.0-only](../LICENSE), except for the parts in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).

## The files

| File | Checks | Cases | Compare |
|---|---|---|---|
| [`brush.txt`](#brushtxt) | where a brush stroke lifts off, and its width | 2,357 | bit for bit |
| [`print.txt`](#printtxt) | a lightness gathered into flat tones | 2,130 | bit for bit |
| [`sumi.txt`](#sumitxt) | paper under sumi ink | 3,306 | within a few ULP, because of `exp` |
| [`pigment.txt`](#pigmenttxt) | two colours mixed as pigments, and thick paint | 4,693 | bit for bit |
| [`rng.txt`](#rngtxt) | random numbers from a seed, and functions that scatter bits | 1,260 | exact integers |

ASCII text, one case per line, fields separated by single spaces, no comments. The functions can still change while koukan is young, so note the commit when you copy the files.

### Numbers and arithmetic of the first four files

Each line is `FILE FUNCTION ARGUMENT... RESULT`; `FILE` is the name of the file without `.txt`. Arguments and results are 32-bit floating-point numbers (IEEE 754 binary32, `f32`), written as the 8 hexadecimal digits of their bits: `3f800000` is 1, `80000000` is −0. Some arguments are NaN, an infinity or −0, or lie outside the range that is meant for the function.

To get the same bits:

- Calculate in `f32`. Round after each single operation (`+`, `-`, `*`, `/`, `sqrt`), to nearest, ties to even. Round each decimal constant below to `f32` before you use it.
- Keep the order: operators of the same rank from left to right, `*` and `/` before `+` and `-`. `x * y * z` is `(x * y) * z`.
- Do not fuse a multiplication and an addition into one operation (FMA), and turn off compiler options such as "fast math": either can change the last bits.
- Subnormal numbers must not be flushed to zero.
- Treat any NaN as equal to any other NaN. `0` and `-0` are different.

A comparison with a NaN is false, so the order of the operands matters in these helpers, which the formulas below use:

```text
max(a, b)              = b if a < b, otherwise a
min(a, b)              = b if b < a, otherwise a
clamp(x, low, high)    = min(max(x, low), high)
mix(a, b, t)           = a * (1 - t) + b * t
smoothstep(low, high, x) = u * u * (3 - 2 * u), where u = clamp((x - low) / (high - low), 0, 1)
fract(x)               = x - floor(x)
```

They are the built-in functions of WGSL, by the definitions in its specification. A GPU may calculate them in another way, so do not expect these bits from a shader.

### brush.txt

`brush cv_stroke_lift SPEED RESULT`, 37 cases: the place along the stroke where the brush starts to lift.

`brush cv_stroke_width T SPEED WIDE HALF_LEN RESULT`, 2,320 cases: the factor by which to multiply the width of the brush at the place `T`.

- `T` is the place along the stroke, from −1 (the entry) to 1 (the exit). It has no unit.
- `SPEED` is the speed of the brush, from 0 (slow) to 1 (fast).
- `WIDE` is the width of the brush and `HALF_LEN` half the length of the stroke, both in the same unit, for example pixels.

```text
cv_stroke_lift(speed) = mix(0.5, 0.05, speed)

w = 1 - clamp((t + 1) / max(0.5 * wide / max(half_len, 0.001), 0.001), 0, 1)
cv_stroke_width(t, speed, wide, half_len) =
    (1 + 0.08 * (1 - smoothstep(-1, -0.6, t)))
    * mix(1, mix(0.7, 0.25, speed), smoothstep(cv_stroke_lift(speed), 1, t))
    * mix(0.6, 1, sqrt(1 - w * w))
```

Inputs: for the lift, `SPEED` from 0 to 1 in steps of 1/32, then −0, +∞, −∞ and NaN. For the width, every combination of `T` from −1.5 to 1.5 in steps of 1/8 and those four, `SPEED` in 0, 1/4, 1/2, 3/4, 1, `WIDE` in 0, 1/8, 1, 4 and `HALF_LEN` in 0, 1/1024, 1, 8.

### print.txt

`print print_steps L STEPS SOFT RESULT`: the lightness `L` gathered into flat tones with soft borders.

- `L` is a lightness from 0 to 1, and so is the result.
- `STEPS` is the number of steps from 0 to 1.
- `SOFT` is half the width of a soft border, as a share of one step.

```text
s = l * steps
print_steps(l, steps, soft) = (floor(s) + smoothstep(0.5 - soft, 0.5 + soft, fract(s))) / steps
```

Inputs: every combination of `L` from 0 to 1 in steps of 1/64, then −0, 1.5, −0.25, +∞, −∞ and NaN; `STEPS` in 3, 4, 5, 6, 8; and `SOFT` in 0, 1/64, 1/16, 1/8, 1/4, 15/32. With `SOFT` = 0, the result is NaN where `fract(s)` is 1/2 (0 divided by 0).

### sumi.txt

`sumi CHANNEL PAPER WASH V RESULT`: the colour of paper under ink, by the Beer–Lambert law, for one channel. Here the second field is the channel: `r`, `g` or `b`.

- `PAPER` is the colour of the paper and `WASH` a factor for it, both in this channel of linear RGB, from 0 to 1.
- `V` is the density of the ink, from 0 (none) to 1 (the darkest).

```text
a = -v * K
sumi_ink(paper, wash, v) = paper * wash * exp(min(a, 87))   if a > -87
                           0                                otherwise, also if v is NaN
```

`K` is `ln(P / I)`, where `P` is the colour of bare paper and `I` that of the darkest ink:

| Channel | `P` | `I` | `K` | Bits of `K` |
|---|---|---|---|---|
| `r` | 0.90 | 0.035 | 3.2470467 | `404fcf9d` |
| `g` | 0.87 | 0.037 | 3.1575754 | `404a15b7` |
| `b` | 0.80 | 0.045 | 2.8779492 | `40383052` |

**Comparing.** The expected values were calculated with an `exp` made of `f32` operations: a reduction of the argument and a polynomial with the coefficients 1/i! of the Taylor series. The `exp` of your language will round some results in another way, so allow a small distance. The test of koukan, which uses the `exp` of Rust, allows 1 ULP where `V` is from 0 to 1, and 2 ULP elsewhere. That also holds for an `exp` calculated as a double and then rounded to `f32`; a less exact one needs more (the `f32` one of NumPy 2.5.3 reached 2 ULP also where `V` is from 0 to 1). 1 ULP is one step to the next `f32`: for two results of the same sign, the difference of their bits as integers. The sign has to be the same.

Inputs: for each channel, `PAPER` is `P`, and `WASH` is 1 and then 0.3. For each of these, `V` has 513 values from 0 to 1, evenly spread over the bits (`⌊i · 0x3f800000 / 512⌋` for `i` from 0 to 512, so most of them are very small), and 38 special ones: around the places where `a` reaches −87 and 87 and a little beyond 87 (up to about 90; without the limit, `exp` would overflow from about 88.7), very large numbers, the smallest normal and subnormal numbers of both signs, infinities and NaN.

### pigment.txt

Mixing of colours as pigments, by the Kubelka–Munk theory. Colours are reflectances in linear RGB, from 0 to 1.

| Line | Meaning | Cases |
|---|---|---|
| `pigment pg_ks R RESULT` | absorption divided by scattering, for the reflectance `R` | 21 |
| `pigment pg_km_C AR AG AB BR BG BB T RESULT` | channel `C` (`r`, `g` or `b`) of the mixture of the colours `(AR, AG, AB)` and `(BR, BG, BB)`; `T` is the share of the second, from 0 to 1 | 3 · 757 |
| `pigment pg_body K S RESULT` | the reflectance of a layer so thick that nothing shows through, with the absorption `K` and the scattering `S`, both for the same thickness | 62 |
| `pigment pg_km_stable_C ...` | as `pg_km_C`, with `refl_stable` | 3 · 757 |
| `pigment pg_body_stable K S RESULT` | as `pg_body`, with `refl_stable` | 68 |

```text
c = clamp(r, 0.005, 0.995)
pg_ks(r) = (1 - c) * (1 - c) / (2 * c)

refl(q)        = 1 + q - sqrt(q * q + 2 * q)
refl_stable(q) = sqrt(q)                                if q < 0 (a NaN)
                 1 / ((1 + q) + sqrt(q * (q + 2)))      otherwise

m = max(1, max(max(max(ar, ag), max(ab, br)), max(bg, bb)))
pg_km_r(a, b, t) = refl(mix(pg_ks(ar / m), pg_ks(br / m), t)) * m

pg_body(k, s) = refl(k / max(s, 0.0001))
```

`pg_km_g` and `pg_km_b` are the same with `ag`, `bg` and `ab`, `bb`; `m` is the same for all three. As real numbers, `refl` and `refl_stable` are equal for `q` from 0 up. In `f32`, `refl` loses digits at a large `q` and can even be negative, which the vectors record.

Inputs:

- `pg_ks`: 0, 1/1024, 1/256, 1/128, 1/4, 1/2, 255/256, 1, 2, 4, the two limits of the clamp and their neighbours, −1/4, and then NaN, +∞, −∞ and −0.
- `pg_km` and `pg_km_stable`: both colours with each channel in 0, 1/2, 4, at `T` = 1/4 (729 cases); and the colours (1/2, 1/4, 2) and (1, 3/4, 1/8) at `T` = 1/2, with each of the seven numbers replaced in turn by NaN, +∞, −∞ and −0 (28 cases).
- `pg_body`: `K` in 0, 1/64, 1/4, 1, 4, 10 with `S` in 0, 0.00001, 0.0001 and its two neighbours, 1/1024, 1/4, 1, 10; and NaN, +∞, −∞ and −0 as `K` and as `S`, with 1 as the other.
- `pg_body_stable`: the same, one input where `pg_body` is negative, and `K` of −1/4, −1, −2, −3 and 2¹⁰⁰ with `S` = 1.

### rng.txt

Here all numbers are unsigned integers in decimal, and the first field is the function. There are 210 cases of each, and every value has to be equal.

**Read the numbers as 64-bit integers.** They go up to 2⁶⁴ − 1, and a double, such as the ordinary number of JavaScript, is exact only up to 2⁵³ (use `BigInt` there).

| Line | Meaning |
|---|---|
| `rng SEED S0 S1 S2 S3 OUT1 ... OUT16` | the state after seeding xoshiro128++ with the 64-bit `SEED`, and its first 16 outputs |
| `mix64 X RESULT` | the finalizer of SplitMix64, 64 bits |
| `unit_of KEY N` | a number from 0 to below 1 for a 64-bit key: the function gives `N / 65536` |
| `mix32 X RESULT` | the 32-bit finalizer of MurmurHash3, after adding a constant |
| `xorshift32 X RESULT` | one step of xorshift with a 32-bit state |
| `xorshift64 X RESULT` | one step of xorshift with a 64-bit state |

`+` and `*` wrap around at the size of the word (64 bits in `mix64`, `unit_of`, the seeding and `xorshift64`, 32 bits in the others), `^` is exclusive or, `<<` and `>>` shift in zeros and drop what leaves the word, and `rotl` rotates 32 bits to the left.

```text
mix64(z):       z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9
                z = (z ^ (z >> 27)) * 0x94d049bb133111eb
                result z ^ (z >> 31)

unit_of(key):   N = mix64(key + 0x9e3779b97f4a7c15) >> 48

mix32(z):       z = z + 0x9e3779b9
                z = (z ^ (z >> 16)) * 0x85ebca6b
                z = (z ^ (z >> 13)) * 0xc2b2ae35
                result z ^ (z >> 16)

xorshift32(x):  x = x ^ (x << 13);  x = x ^ (x >> 17);  x = x ^ (x << 5);   result x
xorshift64(x):  x = x ^ (x << 13);  x = x ^ (x >> 7);   x = x ^ (x << 17);  result x

seeding:        a = mix64(seed + 0x9e3779b97f4a7c15)
                b = mix64(seed + 2 * 0x9e3779b97f4a7c15)
                s0, s1 = the low and the high 32 bits of a;  s2, s3 = those of b

each output:    result rotl(s0 + s3, 7) + s0, with the state before the step; then
                t = s1 << 9
                s2 = s2 ^ s0;  s3 = s3 ^ s1;  s1 = s1 ^ s2;  s0 = s0 ^ s3
                s2 = s2 ^ t;   s3 = rotl(s3, 11)
```

The algorithms are the work of others; only the values were calculated here:

- xoshiro128++: David Blackman and Sebastiano Vigna, <https://prng.di.unimi.it/>
- SplitMix64: Guy L. Steele Jr., Doug Lea and Christine H. Flood, "Fast splittable pseudorandom number generators" (2014), with the constants of Vigna's `splitmix64.c`
- xorshift: George Marsaglia, "Xorshift RNGs" (2003)
- MurmurHash3: Austin Appleby

Inputs: 0, 1, 42, 2⁶⁴ − 1, 2⁶³, 2³² − 1, 2³², the two seeds for which `a` or `b` above is 0, and `0xdeadbeefcafef00d`; then `mix64` of 1000 to 1199. `mix32` and `xorshift32` take the low 32 bits of these, so a few of their cases are the same.

## What they do not show

- Any other input. The arguments are a grid, edges and spread seeds, chosen by hand; no range is covered completely.
- That a result is close to the formula over the real numbers. The first four files hold what the `f32` calculation above gives, with its rounding errors.
- That the random numbers are good enough for a purpose. They are not for cryptography.
- The other functions of koukan.

## How they were made

The values were calculated by models of these functions in Lean, which koukan had up to commit [`edc6370`](https://github.com/kamiazya/koukan/tree/edc6370/lean/KoukanEvident/Gen); the generators are the files `Brush.lean`, `Print.lean`, `Sumi.lean`, `Pigment.lean` and `Rng.lean` there. The `f32` arithmetic and the `exp` of the models are those of [takakazu](https://github.com/kamiazya/takakazu), a dependency of koukan at that commit. The inputs were chosen for koukan. No third-party data went into them. The models are no longer in the repository, so the files are fixed data.

The tests that read them: [`vectors.rs`](../crates/koukan-art/tests/vectors.rs) for the first four files, and [`rng.rs`](../crates/koukan-util/tests/rng.rs) for the random numbers.
