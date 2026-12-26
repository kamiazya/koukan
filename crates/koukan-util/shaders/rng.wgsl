// xoshiro128++ seeded by SplitMix64, and the free functions on words, for the GPU: the same
// sequences as koukan_util::rng (compared word for word by koukan-gpu-check). WGSL has no 64-bit
// integers, so a 64-bit value is passed as two words (lo, hi) and the 64-bit multiply is spelled
// out on 16-bit halves. Plain WGSL, no imports; prepend it to the shader that uses it.
//
// Written by the code generator of koukan up to commit edc6370 and edited by hand since.

fn xoshiro128pp_next_s0(s0: u32, s1: u32, s3: u32) -> u32 {
    return s0 ^ (s3 ^ s1);
}

fn xoshiro128pp_next_s1(s0: u32, s1: u32, s2: u32) -> u32 {
    return s1 ^ (s2 ^ s0);
}

fn xoshiro128pp_next_s2(s0: u32, s1: u32, s2: u32) -> u32 {
    return (s2 ^ s0) ^ (s1 << 9u);
}

fn xoshiro128pp_next_s3(s1: u32, s3: u32) -> u32 {
    return ((s3 ^ s1) << 11u) ^ ((s3 ^ s1) >> 21u);
}

fn xorshift32_step(state: u32) -> u32 {
    var x = state;
    x = x ^ (x << 13u);
    x = x ^ (x >> 17u);
    x = x ^ (x << 5u);
    return x;
}

fn xorshift64_step(state_lo: u32, state_hi: u32) -> array<u32, 2> {
    let a_hi = state_hi ^ ((state_hi << 13u) ^ (state_lo >> 19u));
    let a_lo = state_lo ^ (state_lo << 13u);
    let cse_0 = a_lo ^ ((a_lo >> 7u) ^ (a_hi << 25u));
    let cse_1 = a_hi ^ (a_hi >> 7u);
    return array<u32, 2>(cse_0 ^ (cse_0 << 17u), cse_1 ^ ((cse_1 << 17u) ^ (cse_0 >> 15u)));
}

fn xoshiro128pp_output(s0: u32, s3: u32) -> u32 {
    return (((s0 + s3) << 7u) ^ ((s0 + s3) >> 25u)) + s0;
}

fn xoshiro128pp_seed_words(seed_lo: u32, seed_hi: u32) -> array<u32, 4> {
    let cse_14 = seed_lo + 2135587861u;
    let x_hi = (seed_hi + 2654435769u) + select(0u, 1u, cse_14 < seed_lo);
    let x_lo = cse_14;
    let a_hi = x_hi ^ (x_hi >> 30u);
    let a_lo = x_lo ^ ((x_lo >> 30u) ^ (x_hi << 2u));
    let cse_6 = (a_lo << 16u) >> 16u;
    let cse_2 = cse_6 * 7396u;
    let cse_15 = a_lo >> 16u;
    let cse_7 = cse_15 * 58809u;
    let b_hi = (((((cse_15 * 7396u) + (cse_2 >> 16u)) + (cse_7 >> 16u)) + (((((cse_6 * 58809u) >> 16u) + ((cse_2 << 16u) >> 16u)) + ((cse_7 << 16u) >> 16u)) >> 16u)) + (a_hi * 484763065u)) + (a_lo * 3210233709u);
    let b_lo = a_lo * 484763065u;
    let c_hi = b_hi ^ (b_hi >> 27u);
    let c_lo = b_lo ^ ((b_lo >> 27u) ^ (b_hi << 5u));
    let cse_16 = seed_lo + 4271175722u;
    let x2_hi = (seed_hi + 1013904242u) + select(0u, 1u, cse_16 < seed_lo);
    let x2_lo = cse_16;
    let a2_hi = x2_hi ^ (x2_hi >> 30u);
    let a2_lo = x2_lo ^ ((x2_lo >> 30u) ^ (x2_hi << 2u));
    let cse_8 = (a2_lo << 16u) >> 16u;
    let cse_3 = cse_8 * 7396u;
    let cse_17 = a2_lo >> 16u;
    let cse_9 = cse_17 * 58809u;
    let b2_hi = (((((cse_17 * 7396u) + (cse_3 >> 16u)) + (cse_9 >> 16u)) + (((((cse_8 * 58809u) >> 16u) + ((cse_3 << 16u) >> 16u)) + ((cse_9 << 16u) >> 16u)) >> 16u)) + (a2_hi * 484763065u)) + (a2_lo * 3210233709u);
    let b2_lo = a2_lo * 484763065u;
    let c2_hi = b2_hi ^ (b2_hi >> 27u);
    let c2_lo = b2_lo ^ ((b2_lo >> 27u) ^ (b2_hi << 5u));
    let cse_10 = (c_lo << 16u) >> 16u;
    let cse_4 = cse_10 * 4913u;
    let cse_18 = c_lo >> 16u;
    let cse_11 = cse_18 * 4587u;
    let cse_0 = (((((cse_18 * 4913u) + (cse_4 >> 16u)) + (cse_11 >> 16u)) + (((((cse_10 * 4587u) >> 16u) + ((cse_4 << 16u) >> 16u)) + ((cse_11 << 16u) >> 16u)) >> 16u)) + (c_hi * 321982955u)) + (c_lo * 2496678331u);
    let cse_12 = (c2_lo << 16u) >> 16u;
    let cse_5 = cse_12 * 4913u;
    let cse_19 = c2_lo >> 16u;
    let cse_13 = cse_19 * 4587u;
    let cse_1 = (((((cse_19 * 4913u) + (cse_5 >> 16u)) + (cse_13 >> 16u)) + (((((cse_12 * 4587u) >> 16u) + ((cse_5 << 16u) >> 16u)) + ((cse_13 << 16u) >> 16u)) >> 16u)) + (c2_hi * 321982955u)) + (c2_lo * 2496678331u);
    let cse_20 = c_lo * 321982955u;
    let cse_21 = c2_lo * 321982955u;
    return array<u32, 4>(cse_20 ^ ((cse_20 >> 31u) ^ (cse_0 << 1u)), cse_0 ^ (cse_0 >> 31u), cse_21 ^ ((cse_21 >> 31u) ^ (cse_1 << 1u)), cse_1 ^ (cse_1 >> 31u));
}

fn splitmix64_mix(x_lo: u32, x_hi: u32) -> array<u32, 2> {
    let a_hi = x_hi ^ (x_hi >> 30u);
    let a_lo = x_lo ^ ((x_lo >> 30u) ^ (x_hi << 2u));
    let cse_3 = (a_lo << 16u) >> 16u;
    let cse_1 = cse_3 * 7396u;
    let cse_7 = a_lo >> 16u;
    let cse_4 = cse_7 * 58809u;
    let b_hi = (((((cse_7 * 7396u) + (cse_1 >> 16u)) + (cse_4 >> 16u)) + (((((cse_3 * 58809u) >> 16u) + ((cse_1 << 16u) >> 16u)) + ((cse_4 << 16u) >> 16u)) >> 16u)) + (a_hi * 484763065u)) + (a_lo * 3210233709u);
    let b_lo = a_lo * 484763065u;
    let c_hi = b_hi ^ (b_hi >> 27u);
    let c_lo = b_lo ^ ((b_lo >> 27u) ^ (b_hi << 5u));
    let cse_5 = (c_lo << 16u) >> 16u;
    let cse_2 = cse_5 * 4913u;
    let cse_8 = c_lo >> 16u;
    let cse_6 = cse_8 * 4587u;
    let cse_0 = (((((cse_8 * 4913u) + (cse_2 >> 16u)) + (cse_6 >> 16u)) + (((((cse_5 * 4587u) >> 16u) + ((cse_2 << 16u) >> 16u)) + ((cse_6 << 16u) >> 16u)) >> 16u)) + (c_hi * 321982955u)) + (c_lo * 2496678331u);
    let cse_9 = c_lo * 321982955u;
    return array<u32, 2>(cse_9 ^ ((cse_9 >> 31u) ^ (cse_0 << 1u)), cse_0 ^ (cse_0 >> 31u));
}

fn unit_of_numerator(seed_lo: u32, seed_hi: u32) -> u32 {
    let x_hi = (seed_hi + 2654435769u) + select(0u, 1u, (seed_lo + 2135587861u) < seed_lo);
    let x_lo = seed_lo + 2135587861u;
    let a_hi = x_hi ^ (x_hi >> 30u);
    let a_lo = x_lo ^ ((x_lo >> 30u) ^ (x_hi << 2u));
    let b_hi = ((((((a_lo >> 16u) * 7396u) + ((((a_lo << 16u) >> 16u) * 7396u) >> 16u)) + (((a_lo >> 16u) * 58809u) >> 16u)) + (((((((a_lo << 16u) >> 16u) * 58809u) >> 16u) + (((((a_lo << 16u) >> 16u) * 7396u) << 16u) >> 16u)) + ((((a_lo >> 16u) * 58809u) << 16u) >> 16u)) >> 16u)) + (a_hi * 484763065u)) + (a_lo * 3210233709u);
    let b_lo = a_lo * 484763065u;
    let c_hi = b_hi ^ (b_hi >> 27u);
    let c_lo = b_lo ^ ((b_lo >> 27u) ^ (b_hi << 5u));
    let d_hi = ((((((c_lo >> 16u) * 4913u) + ((((c_lo << 16u) >> 16u) * 4913u) >> 16u)) + (((c_lo >> 16u) * 4587u) >> 16u)) + (((((((c_lo << 16u) >> 16u) * 4587u) >> 16u) + (((((c_lo << 16u) >> 16u) * 4913u) << 16u) >> 16u)) + ((((c_lo >> 16u) * 4587u) << 16u) >> 16u)) >> 16u)) + (c_hi * 321982955u)) + (c_lo * 2496678331u);
    return (d_hi ^ (d_hi >> 31u)) >> 16u;
}

fn mix32(x: u32) -> u32 {
    var z = x + 2654435769u;
    z = (z ^ (z >> 16u)) * 2246822507u;
    z = (z ^ (z >> 13u)) * 3266489909u;
    return z ^ (z >> 16u);
}

fn xoshiro128pp_unit_f32(u: u32) -> f32 {
    return (f32(u >> 8u)) * (0.000000059604644775390625);
}

fn xoshiro128pp_signed_f32(u: u32) -> f32 {
    return (((f32(u >> 8u)) * (0.000000059604644775390625)) * (2.)) - (1.);
}

fn unit_of_f32(n: u32) -> f32 {
    return (f32(n)) * (0.0000152587890625);
}

// The state of the sequence of the seed (seed_lo, seed_hi).
fn xoshiro128pp_seed(seed_lo: u32, seed_hi: u32) -> vec4<u32> {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return vec4<u32>(w[0], w[1], w[2], w[3]);
}

// The next 32 bits; advances the state.
fn xoshiro128pp_next_u32(s: ptr<function, vec4<u32>>) -> u32 {
    let s0 = (*s).x;
    let s1 = (*s).y;
    let s2 = (*s).z;
    let s3 = (*s).w;
    *s = vec4<u32>(
        xoshiro128pp_next_s0(s0, s1, s3),
        xoshiro128pp_next_s1(s0, s1, s2),
        xoshiro128pp_next_s2(s0, s1, s2),
        xoshiro128pp_next_s3(s1, s3));
    return xoshiro128pp_output(s0, s3);
}

// In [0, 1); advances the state.
fn xoshiro128pp_next_f32(s: ptr<function, vec4<u32>>) -> f32 {
    return xoshiro128pp_unit_f32(xoshiro128pp_next_u32(s));
}

// In [-1, 1); advances the state.
fn xoshiro128pp_signed(s: ptr<function, vec4<u32>>) -> f32 {
    return xoshiro128pp_signed_f32(xoshiro128pp_next_u32(s));
}

// One word of the functions that return several (each call computes all of them).
fn xoshiro128pp_seed_s0(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[0];
}

fn xoshiro128pp_seed_s1(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[1];
}

fn xoshiro128pp_seed_s2(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[2];
}

fn xoshiro128pp_seed_s3(seed_lo: u32, seed_hi: u32) -> u32 {
    let w = xoshiro128pp_seed_words(seed_lo, seed_hi);
    return w[3];
}

fn splitmix64_mix_lo(x_lo: u32, x_hi: u32) -> u32 {
    let w = splitmix64_mix(x_lo, x_hi);
    return w[0];
}

fn splitmix64_mix_hi(x_lo: u32, x_hi: u32) -> u32 {
    let w = splitmix64_mix(x_lo, x_hi);
    return w[1];
}

fn xorshift64_lo(state_lo: u32, state_hi: u32) -> u32 {
    let w = xorshift64_step(state_lo, state_hi);
    return w[0];
}

fn xorshift64_hi(state_lo: u32, state_hi: u32) -> u32 {
    let w = xorshift64_step(state_lo, state_hi);
    return w[1];
}
