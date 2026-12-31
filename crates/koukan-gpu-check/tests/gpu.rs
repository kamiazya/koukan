//! Runs the WGSL of the koukan crates as wgpu compute shaders (Vulkan) and compares every result
//! with the Rust of the same crate.
//!
//! * Integer and exact code (random numbers, the Rayleigh bands, the water step): bit for bit.
//! * Floating-point code with built-ins (`exp`, `pow`, `mix`, `smoothstep`, ...): WGSL bounds
//!   their accuracy but does not fix their bits, and lets an implementation assume no NaN or
//!   infinity, so the inputs are in the formulas' ranges and the results are compared within a
//!   tolerance, the largest difference measured on Mesa lavapipe rounded up (printed by each
//!   test). A tolerance is a measurement on one driver, not a bound for other GPUs.
//! * The passes of the feature `gpu` of koukan-nature (the water grid, and the light on the bottom): run as a
//!   whole. The grid is compared with the CPU, and the light with formulas written here from textbooks.
//! * Parts of the sky (WESL), linked as a user links them.
//!
//! Each test prints the adapter. Run with `--release`; the water step takes about a minute on
//! lavapipe.
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::many_single_char_names,
    reason = "64-bit values split into words; small counts as f32; the short names of the WGSL bodies"
)]

use koukan_util::rng::Rng;
use wgpu::util::DeviceExt;

const WORKGROUP: u32 = 64;
const MAX_GROUPS_X: u32 = 1024;

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

fn gpu() -> Gpu {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .expect("no Vulkan adapter");
    let info = adapter.get_info();
    println!(
        "adapter: {:?}, {:?}, driver {:?} {:?}",
        info.name, info.device_type, info.driver, info.driver_info
    );
    let limits = wgpu::Limits {
        max_storage_buffer_binding_size: 1 << 27,
        max_buffer_size: 1 << 27,
        ..wgpu::Limits::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    }))
    .expect("cannot create the device");
    Gpu { device, queue }
}

impl Gpu {
    /// Runs `body` once per item (`i` is the item; `f(k)` reads input word `k` as an f32, `u(k)`
    /// as a u32; `put(k, x)` and `putu(k, x)` write output word `k`) after the WGSL `library`.
    fn run(&self, library: &str, body: &str, input: &[u32], items: usize, out_words: usize) -> Vec<u32> {
        let source = format!(
            "{library}
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;
fn f(k: u32) -> f32 {{ return bitcast<f32>(input[k]); }}
fn u(k: u32) -> u32 {{ return input[k]; }}
fn put(k: u32, x: f32) {{ output[k] = bitcast<u32>(x); }}
fn putu(k: u32, x: u32) {{ output[k] = x; }}
@compute @workgroup_size({WORKGROUP})
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{
    let i = gid.y * groups.x * {WORKGROUP}u + gid.x;
    if i >= {items}u {{ return; }}
    {body}
}}
"
        );
        let device = &self.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let bytes: Vec<u8> = input.iter().flat_map(|w| w.to_le_bytes()).collect();
        let input_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: &bytes,
            usage: wgpu::BufferUsages::STORAGE,
        });
        let size = (out_words * 4) as u64;
        let output_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: output_buf.as_entire_binding(),
                },
            ],
        });
        let groups = u32::try_from(items).unwrap().div_ceil(WORKGROUP);
        let (gx, gy) = if groups <= MAX_GROUPS_X {
            (groups, 1)
        } else {
            (MAX_GROUPS_X, groups.div_ceil(MAX_GROUPS_X))
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups(gx, gy, 1);
        }
        encoder.copy_buffer_to_buffer(&output_buf, 0, &read_buf, 0, size);
        self.queue.submit([encoder.finish()]);
        let slice = read_buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map failed"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll failed");
        slice
            .get_mapped_range()
            .expect("mapped")
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect()
    }
}

fn bits(v: &[f32]) -> Vec<u32> {
    v.iter().map(|x| x.to_bits()).collect()
}

/// The largest absolute difference of two f32 lists, with the count of NaN on one side only.
fn compare(name: &str, gpu: &[u32], cpu: &[f32]) -> f32 {
    assert_eq!(gpu.len(), cpu.len());
    let (mut worst, mut lone_nan, mut equal) = (0.0f32, 0, 0);
    for (&g, &c) in gpu.iter().zip(cpu) {
        let g = f32::from_bits(g);
        if g.is_nan() != c.is_nan() {
            lone_nan += 1;
        } else if !c.is_nan() {
            worst = worst.max((g - c).abs());
        }
        equal += usize::from(g.to_bits() == c.to_bits());
    }
    println!(
        "{name}: {} values, {equal} bit for bit, largest difference {worst:e}, NaN on one side {lone_nan}",
        cpu.len()
    );
    assert_eq!(lone_nan, 0, "{name}: NaN on one side only");
    worst
}

/// `n` items of `k` inputs each, `ranges[j]` the range of input `j`.
fn inputs(seed: u64, n: usize, ranges: &[(f32, f32)]) -> Vec<f32> {
    let mut r = Rng::new(seed);
    (0..n)
        .flat_map(|_| {
            ranges
                .iter()
                .map(|&(lo, hi)| lo + (hi - lo) * r.next_f32())
                .collect::<Vec<_>>()
        })
        .collect()
}

const N: usize = 1 << 16;

#[test]
fn random_numbers_are_the_same_words() {
    use koukan_util::rng::{WGSL, mix32, mix64, unit_of, xorshift32, xorshift64};
    const CALLS: usize = 96;
    let g = gpu();
    let mut seeds: Vec<u64> = vec![0, 1, 42, u64::MAX, 1 << 63, 0xffff_ffff, 1 << 32];
    let mut r = Rng::new(0x6b6f_756b_616e);
    seeds.extend((0..20_000).map(|_| u64::from(r.next_u32()) | (u64::from(r.next_u32()) << 32)));
    let words: Vec<u32> = seeds.iter().flat_map(|&s| [s as u32, (s >> 32) as u32]).collect();
    let body = format!(
        "var s = xoshiro128pp_seed(u(2u * i), u(2u * i + 1u));
    let o = i * ({CALLS}u + 4u);
    for (var k = 0u; k < {CALLS}u; k++) {{
        switch k % 3u {{
            case 0u: {{ putu(o + k, xoshiro128pp_next_u32(&s)); }}
            case 1u: {{ put(o + k, xoshiro128pp_next_f32(&s)); }}
            default: {{ put(o + k, xoshiro128pp_signed(&s)); }}
        }}
    }}
    putu(o + {CALLS}u, s.x); putu(o + {CALLS}u + 1u, s.y); putu(o + {CALLS}u + 2u, s.z); putu(o + {CALLS}u + 3u, s.w);"
    );
    let out = g.run(WGSL, &body, &words, seeds.len(), seeds.len() * (CALLS + 4));
    let mut want = Vec::new();
    for &s in &seeds {
        let mut r = Rng::new(s);
        for k in 0..CALLS {
            want.push(match k % 3 {
                0 => r.next_u32(),
                1 => r.next_f32().to_bits(),
                _ => r.signed().to_bits(),
            });
        }
        want.extend(r.state());
    }
    assert!(out == want, "the sequences differ");
    println!("rng: {} seeds, {} words bit for bit", seeds.len(), want.len());

    let body = "let lo = u(2u * i); let hi = u(2u * i + 1u); let o = 7u * i;
    putu(o, splitmix64_mix_lo(lo, hi)); putu(o + 1u, splitmix64_mix_hi(lo, hi));
    put(o + 2u, unit_of_f32(unit_of_numerator(lo, hi))); putu(o + 3u, mix32(lo)); putu(o + 4u, xorshift32_step(lo));
    putu(o + 5u, xorshift64_lo(lo, hi)); putu(o + 6u, xorshift64_hi(lo, hi));";
    let out = g.run(WGSL, body, &words, seeds.len(), seeds.len() * 7);
    let mut want = Vec::new();
    for &v in &seeds {
        let m = mix64(v);
        let (mut x32, mut x64) = (v as u32, v);
        xorshift32(&mut x32);
        xorshift64(&mut x64);
        want.extend([
            m as u32,
            (m >> 32) as u32,
            unit_of(v).to_bits(),
            mix32(v as u32),
            x32,
            x64 as u32,
            (x64 >> 32) as u32,
        ]);
    }
    assert!(out == want, "the free functions differ");
}

#[test]
fn rayleigh_bands_are_the_same_bits() {
    use koukan_nature::sky::{RAYLEIGH_WGSL, rayleigh_band, rayleigh_nm};
    let g = gpu();
    let out = g.run(
        RAYLEIGH_WGSL,
        "put(i, rayleigh_band(u(i)));",
        &(0..10).collect::<Vec<u32>>(),
        10,
        10,
    );
    assert_eq!(
        out,
        bits(&(0..10).map(rayleigh_band).collect::<Vec<_>>()),
        "the bands differ"
    );
    let nm: Vec<u32> = (360.0f32.to_bits()..=830.0f32.to_bits()).step_by(16).collect();
    let out = g.run(RAYLEIGH_WGSL, "put(i, rayleigh_nm(f(i)));", &nm, nm.len(), nm.len());
    let (mut worst, mut equal) = (0u32, 0);
    for (&got, &x) in out.iter().zip(&nm) {
        let want = rayleigh_nm(f32::from_bits(x)).to_bits();
        worst = worst.max(got.abs_diff(want));
        equal += usize::from(got == want);
    }
    println!(
        "rayleigh_nm: {} wavelengths, {equal} bit for bit, at most {worst} ULP",
        nm.len()
    );
    // The argued bound for any WGSL implementation within the accuracy rules (koukan up to edc6370)
    assert!(worst <= 42, "{worst} ULP");
}

#[test]
fn water_step_is_the_same_bits() {
    use koukan_nature::water::grid::{N as SIDE, TICK_WGSL, elias_step};
    let cells = SIDE * SIDE;
    let g = gpu();
    let mut r = Rng::new(11);
    // Still water, one raised cell, then values in [-1, 1), every other grid scaled by 2^-30 to 2^30
    let still = vec![0.0f32; cells];
    let mut spike = still.clone();
    spike[(SIDE / 2) * SIDE + SIDE / 2] = 1.0;
    let mut triples = vec![
        [still.clone(), still.clone(), vec![0.97; cells]],
        [spike, still, vec![0.97; cells]],
    ];
    for t in 0..8 {
        let mut field = || -> Vec<f32> {
            (0..cells)
                .map(|_| {
                    r.signed()
                        * if t % 2 == 1 {
                            2.0f32.powi(i32::try_from(r.next_int(61)).unwrap() - 30)
                        } else {
                            1.0
                        }
                })
                .collect()
        };
        let (now, before) = (field(), field());
        let keep = (0..cells)
            .map(|_| [0.0, 0.97, 0.97 * 0.6, r.next_f32()][r.index(4)])
            .collect();
        triples.push([now, before, keep]);
    }
    let grids = triples.len();
    let mut input = Vec::new();
    let mut want = Vec::new();
    for [now, mut before, keep] in triples {
        input.extend(bits(&now));
        input.extend(bits(&before));
        input.extend(bits(&keep));
        elias_step(SIDE, &now, &mut before, &keep);
        want.extend(bits(&before));
    }
    let body = format!(
        "var now: array<f32, {cells}>; var before: array<f32, {cells}>; var keep: array<f32, {cells}>;
    let b = i * 3u * {cells}u;
    for (var k = 0u; k < {cells}u; k++) {{ now[k] = f(b + k); before[k] = f(b + {cells}u + k); keep[k] = f(b + 2u * {cells}u + k); }}
    water_tick(&now, &before, &keep);
    for (var k = 0u; k < {cells}u; k++) {{ put(i * {cells}u + k, before[k]); }}"
    );
    let out = g.run(TICK_WGSL, &body, &input, grids, grids * cells);
    assert!(out == want, "the water step differs");
    println!("water: {grids} grids, {} cells bit for bit", want.len());
}

/// Runs `body` on `x` (`k` inputs per item) and compares with `cpu` (`m` outputs per item).
#[expect(clippy::too_many_arguments, reason = "one call per kernel")]
fn art(
    g: &Gpu,
    name: &str,
    shaders: &[koukan_art::wgsl::Shader],
    body: &str,
    x: &[f32],
    k: usize,
    m: usize,
    cpu: impl Fn(&[f32]) -> Vec<f32>,
) -> f32 {
    let n = x.len() / k;
    let out = g.run(&koukan_art::wgsl::compose(shaders), body, &bits(x), n, n * m);
    let want: Vec<f32> = x.chunks_exact(k).flat_map(cpu).collect();
    compare(name, &out, &want)
}

// The largest absolute differences measured on Mesa 25.2.8 lavapipe (LLVM 20.1.2), x86_64, with
// the inputs below, rounded up. `NOISE` is 0: hash21 and value_noise were bit for bit there.
const OKLAB: f32 = 3e-6;
const FROM_OKLAB: f32 = 5e-7;
const NOISE: f32 = 0.0;
const BRUSH: f32 = 2e-7;
const MARKS: f32 = 1e-5;
const PRINT: f32 = 2e-7;
const POND: f32 = 6e-6;
// pg_ks reaches 98 (at the clamp 0.005), so its absolute differences are larger.
const PIGMENT: f32 = 4e-5;
const PIGMENT_PLAIN_BODY: f32 = 2e-3;
const PIGMENT_FLOOR: f32 = 3e-7;
const SUMI: f32 = 2e-7;
// Relative; the exponent reaches 87, so its own rounding shows
const SUMI_FAR: f64 = 5e-6;

#[test]
#[expect(clippy::too_many_lines, reason = "one table of the functions and their tolerances")]
fn art_agrees_within_the_measured_tolerances() {
    use koukan_art::wgsl::Shader::{Brush, Color, Marks, Pigment, Pond, Print, Sumi};
    use koukan_art::{brush, color, marks, pigment, pond, print, sumi};
    let g = gpu();
    let mut worst = Vec::new();

    let x = inputs(1, N, &[(-0.25, 1.25); 3]);
    let w = art(
        &g,
        "oklab, luma",
        &[Color],
        "let c = vec3(f(3u*i), f(3u*i+1u), f(3u*i+2u)); let l = oklab(c); put(4u*i, l.x); put(4u*i+1u, l.y); put(4u*i+2u, l.z); put(4u*i+3u, luma(c));",
        &x,
        3,
        4,
        |c| {
            let l = color::oklab([c[0], c[1], c[2]]);
            vec![l[0], l[1], l[2], color::luma([c[0], c[1], c[2]])]
        },
    );
    worst.push(("oklab", w, OKLAB));
    let x = inputs(2, N, &[(0.0, 1.0), (-0.4, 0.4), (-0.4, 0.4)]);
    let w = art(
        &g,
        "from_oklab",
        &[Color],
        "let c = from_oklab(vec3(f(3u*i), f(3u*i+1u), f(3u*i+2u))); put(3u*i, c.x); put(3u*i+1u, c.y); put(3u*i+2u, c.z);",
        &x,
        3,
        3,
        |c| color::from_oklab([c[0], c[1], c[2]]).to_vec(),
    );
    worst.push(("from_oklab", w, FROM_OKLAB));
    let x = inputs(3, N, &[(-512.0, 512.0); 2]);
    let w = art(
        &g,
        "hash21, value_noise",
        &[Color],
        "let p = vec2(f(2u*i), f(2u*i+1u)); put(2u*i, hash21(p)); put(2u*i+1u, value_noise(p));",
        &x,
        2,
        2,
        |c| vec![color::hash21([c[0], c[1]]), color::value_noise([c[0], c[1]])],
    );
    worst.push(("hash21, value_noise", w, NOISE));

    let x = inputs(4, N, &[(-1.0, 1.0), (0.0, 1.0), (1.0, 32.0), (1.0, 64.0)]);
    let w = art(
        &g,
        "brush",
        &[Brush],
        "let b = 4u*i; put(2u*i, cv_stroke_lift(f(b+1u))); put(2u*i+1u, cv_stroke_width(f(b), f(b+1u), f(b+2u), f(b+3u)));",
        &x,
        4,
        2,
        |c| {
            vec![
                brush::cv_stroke_lift(c[1]),
                brush::cv_stroke_width(c[0], c[1], c[2], c[3]),
            ]
        },
    );
    worst.push(("brush", w, BRUSH));

    // a, t, speed, v, u, wide, h2, h3 / bend, half_w, end_len, soft, round_k, ragged
    let ranges = [
        (0.0, 1.0),
        (-1.0, 1.0),
        (0.0, 1.0),
        (-16.0, 16.0),
        (-64.0, 64.0),
        (1.0, 32.0),
        (0.0, 1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (0.5, 16.0),
        (0.0, 64.0),
        (0.1, 2.0),
        (0.0, 1.0),
        (0.0, 0.3),
    ];
    let x = inputs(5, N, &ranges);
    let body = "let b = 14u*i; let o = 4u*i;
    put(o, cv_stroke_bend(f(b+3u), f(b+1u), f(b+8u), f(b+5u)));
    put(o+1u, cv_stroke_split(f(b+1u), f(b+3u), f(b+5u), f(b+2u), f(b+6u), f(b+7u)));
    put(o+2u, cv_stroke_paint(f(b), f(b+1u), f(b+2u), f(b+3u), f(b+4u), f(b+5u), f(b+6u), f(b+7u)));
    put(o+3u, cv_stroke_outline(f(b+4u), f(b+3u), f(b+9u), f(b+10u), f(b+11u), f(b+12u), f(b+13u), f(b+6u)));";
    let w = art(&g, "marks", &[Marks], body, &x, 14, 4, |c| {
        vec![
            marks::cv_stroke_bend(c[3], c[1], c[8], c[5]),
            marks::cv_stroke_split(c[1], c[3], c[5], c[2], c[6], c[7]),
            marks::cv_stroke_paint(c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]),
            marks::cv_stroke_outline(c[4], c[3], c[9], c[10], c[11], c[12], c[13], c[6]),
        ]
    });
    worst.push(("marks", w, MARKS));

    let mut x = inputs(6, N, &[(0.0, 1.0), (0.0, 5.0), (0.01, 0.5)]);
    for c in x.chunks_exact_mut(3) {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "index in 0..5")]
        let s = [3.0, 4.0, 5.0, 6.0, 8.0][c[1] as usize];
        c[1] = s;
    }
    let w = art(
        &g,
        "print",
        &[Print],
        "put(i, print_steps(f(3u*i), f(3u*i+1u), f(3u*i+2u)));",
        &x,
        3,
        1,
        |c| vec![print::print_steps(c[0], c[1], c[2])],
    );
    worst.push(("print", w, PRINT));

    let x = inputs(
        7,
        N,
        &[
            (-0.25, 1.25),
            (-0.25, 1.25),
            (-0.25, 1.25),
            (0.0, 4096.0),
            (0.0, 4096.0),
            (0.0, 1.0),
            (0.5, 64.0),
            (0.0, 1.0),
        ],
    );
    let w = art(
        &g,
        "pond",
        &[Pond],
        "let b = 8u*i; let c = envelope_pond(vec3(f(b), f(b+1u), f(b+2u)), vec2(f(b+3u), f(b+4u)), vec2(f(b+5u), f(b+6u)), f(b+7u)); put(3u*i, c.x); put(3u*i+1u, c.y); put(3u*i+2u, c.z);",
        &x,
        8,
        3,
        |c| pond::envelope_pond([c[0], c[1], c[2]], [c[3], c[4]], [c[5], c[6]], c[7]).to_vec(),
    );
    worst.push(("pond", w, POND));
    // Around the smallest cloud size, 0.001
    let x = inputs(
        12,
        N,
        &[
            (0.0, 1.0),
            (0.0, 1.0),
            (0.0, 1.0),
            (0.0, 4.0),
            (0.0, 4.0),
            (0.5, 1.0),
            (0.0, 0.002),
        ],
    );
    let w = art(
        &g,
        "pond (floor)",
        &[Pond],
        "let b = 7u*i; let c = envelope_pond(vec3(f(b), f(b+1u), f(b+2u)), vec2(f(b+3u), f(b+4u)), vec2(f(b+5u), f(b+6u)), 0.0); put(3u*i, c.x); put(3u*i+1u, c.y); put(3u*i+2u, c.z);",
        &x,
        7,
        3,
        |c| pond::envelope_pond([c[0], c[1], c[2]], [c[3], c[4]], [c[5], c[6]], 0.0).to_vec(),
    );
    worst.push(("pond floor", w, POND));

    let x = inputs(
        8,
        N,
        &[
            (0.0, 4.0),
            (0.0, 4.0),
            (0.0, 4.0),
            (0.0, 4.0),
            (0.0, 4.0),
            (0.0, 4.0),
            (0.0, 1.0),
        ],
    );
    let body = "let b = 7u*i; let a = vec3(f(b), f(b+1u), f(b+2u)); let c = vec3(f(b+3u), f(b+4u), f(b+5u)); let o = 12u*i;
    let ks = pg_ks(a); let km = pg_km(a, c, f(b+6u)); let kms = pg_km_stable(a, c, f(b+6u)); let bs = pg_body_stable(Pigment(a, c * 0.1, 0.0));
    put(o, ks.x); put(o+1u, ks.y); put(o+2u, ks.z); put(o+3u, km.x); put(o+4u, km.y); put(o+5u, km.z);
    put(o+6u, kms.x); put(o+7u, kms.y); put(o+8u, kms.z); put(o+9u, bs.x); put(o+10u, bs.y); put(o+11u, bs.z);";
    let w = art(
        &g,
        "pigment (ks, km, km_stable, body_stable)",
        &[Pigment],
        body,
        &x,
        7,
        12,
        |c| {
            let (a, b) = ([c[0], c[1], c[2]], [c[3], c[4], c[5]]);
            [
                pigment::pg_ks(a),
                pigment::pg_km(a, b, c[6]),
                pigment::pg_km_stable(a, b, c[6]),
                pigment::pg_body_stable(a, b.map(|x| x * 0.1)),
            ]
            .concat()
        },
    );
    worst.push(("pigment", w, PIGMENT));
    // The plain thick-layer form cancels at large ratios (here up to 4e4): its GPU error is that
    // of the cancellation, which the stable form above does not have.
    let body = "let b = 7u*i; let p = pg_body(Pigment(vec3(f(b), f(b+1u), f(b+2u)), vec3(f(b+3u), f(b+4u), f(b+5u)) * 0.1, 0.0)); put(3u*i, p.x); put(3u*i+1u, p.y); put(3u*i+2u, p.z);";
    let w = art(&g, "pigment body (plain form)", &[Pigment], body, &x, 7, 3, |c| {
        pigment::pg_body([c[0], c[1], c[2]], [c[3], c[4], c[5]].map(|x| x * 0.1)).to_vec()
    });
    worst.push(("pigment body", w, PIGMENT_PLAIN_BODY));
    // Around the smallest scattering, 1e-4, where the ratio stops growing
    let x = inputs(
        11,
        N,
        &[
            (0.0, 2e-4),
            (0.0, 2e-4),
            (0.0, 2e-4),
            (0.0, 3e-4),
            (0.0, 3e-4),
            (0.0, 3e-4),
        ],
    );
    let body = "let b = 6u*i; let o = 6u*i; let q = Pigment(vec3(f(b), f(b+1u), f(b+2u)), vec3(f(b+3u), f(b+4u), f(b+5u)), 0.0); let p = pg_body(q); let r = pg_body_stable(q);
    put(o, p.x); put(o+1u, p.y); put(o+2u, p.z); put(o+3u, r.x); put(o+4u, r.y); put(o+5u, r.z);";
    let w = art(&g, "pigment body (floor)", &[Pigment], body, &x, 6, 6, |c| {
        let (k, s) = ([c[0], c[1], c[2]], [c[3], c[4], c[5]]);
        [pigment::pg_body(k, s), pigment::pg_body_stable(k, s)].concat()
    });
    worst.push(("pigment body floor", w, PIGMENT_FLOOR));

    let x = inputs(
        9,
        N,
        &[
            (0.0, 1.0),
            (0.0, 1.0),
            (0.0, 1.0),
            (0.0, 1.0),
            (0.0, 1.0),
            (0.0, 1.0),
            (0.0, 1.0),
        ],
    );
    let w = art(
        &g,
        "sumi",
        &[Sumi],
        "let b = 7u*i; let c = sumi_ink(vec3(f(b), f(b+1u), f(b+2u)), vec3(f(b+3u), f(b+4u), f(b+5u)), f(b+6u)); put(3u*i, c.x); put(3u*i+1u, c.y); put(3u*i+2u, c.z);",
        &x,
        7,
        3,
        |c| sumi::sumi_ink([c[0], c[1], c[2]], [c[3], c[4], c[5]], c[6]).to_vec(),
    );
    worst.push(("sumi", w, SUMI));

    let beyond: Vec<&str> = worst.iter().filter(|(_, w, t)| w > t).map(|&(name, ..)| name).collect();
    assert!(beyond.is_empty(), "beyond the tolerance: {beyond:?}, of {worst:?}");
}

/// The ink far outside the range of `v`, where the exponent is limited: finite, zero where the CPU gives zero, and
/// within a measured relative difference elsewhere.
#[test]
fn sumi_far_outside_the_range_is_finite() {
    let g = gpu();
    let mut x = inputs(10, 1 << 12, &[(0.05, 1.0), (0.05, 1.0), (0.05, 1.0), (-200.0, 200.0)]);
    x.extend(
        [-1e30, -1e3, 0.0, 1.0, 1e3, 1e30]
            .into_iter()
            .flat_map(|v| [0.9, 0.8, 0.7, v]),
    );
    let n = x.len() / 4;
    let out = g.run(
        &koukan_art::wgsl::compose(&[koukan_art::wgsl::Shader::Sumi]),
        "let b = 4u*i; let c = sumi_ink(vec3(f(b), f(b+1u), f(b+2u)), vec3(1.0), f(b+3u)); put(3u*i, c.x); put(3u*i+1u, c.y); put(3u*i+2u, c.z);",
        &bits(&x),
        n,
        n * 3,
    );
    let want: Vec<f32> = x
        .chunks_exact(4)
        .flat_map(|c| koukan_art::sumi::sumi_ink([c[0], c[1], c[2]], [1.0; 3], c[3]))
        .collect();
    let mut worst = 0.0f64;
    for (k, (&got, &want)) in out.iter().zip(&want).enumerate() {
        let got = f32::from_bits(got);
        assert!(
            got.is_finite() && want.is_finite(),
            "not finite: item {k}, {got:e}, {want:e}"
        );
        assert_eq!(got == 0.0, want == 0.0, "item {k}: {got:e}, {want:e}");
        if want != 0.0 {
            worst = worst.max(((f64::from(got) - f64::from(want)) / f64::from(want)).abs());
        }
    }
    println!(
        "sumi far outside: {} values, largest relative difference {worst:e}",
        want.len()
    );
    assert!(worst <= SUMI_FAR, "{worst:e}");
}

// Measured as above, against `f64`, and rounded up
const SCREEN_OKLAB: f64 = 1e-6;
const SCREEN_LUMA: f64 = 5e-7;

/// The colours of the screen (every fifth value of each channel): `OKLab` and luma of the WGSL against the `f64` of
/// `kasane`, an implementation of its own. Back from `OKLab` it is the same colour of the screen.
#[test]
fn colors_of_the_screen_agree_with_kasane() {
    use kasane::{Srgb8, f32 as single, f64 as double};
    let g = gpu();
    let steps = || (0..=255u8).step_by(5);
    let colors: Vec<Srgb8> = steps()
        .flat_map(|r| steps().flat_map(move |g| steps().map(move |b| Srgb8 { r, g, b })))
        .collect();
    let input: Vec<f32> = colors
        .iter()
        .map(|&c| single::LinearRgb::from(c))
        .flat_map(|c| [c.r, c.g, c.b])
        .collect();
    let out = g.run(
        &koukan_art::wgsl::compose(&[koukan_art::wgsl::Shader::Color]),
        "let c = vec3(f(3u*i), f(3u*i+1u), f(3u*i+2u)); let l = oklab(c); let d = from_oklab(l);
    put(7u*i, l.x); put(7u*i+1u, l.y); put(7u*i+2u, l.z); put(7u*i+3u, luma(c));
    put(7u*i+4u, d.x); put(7u*i+5u, d.y); put(7u*i+6u, d.z);",
        &bits(&input),
        colors.len(),
        colors.len() * 7,
    );
    let (mut oklab, mut luma, mut others) = (0.0f64, 0.0f64, 0);
    for (&color, got) in colors.iter().zip(out.chunks_exact(7)) {
        let got: Vec<f32> = got.iter().map(|&w| f32::from_bits(w)).collect();
        assert!(got.iter().all(|v| v.is_finite()), "not finite: {color:?}, {got:?}");
        let want = double::Oklab::from(color);
        for (&got, want) in got.iter().zip([want.l, want.a, want.b]) {
            oklab = oklab.max((f64::from(got) - want).abs());
        }
        luma = luma.max((f64::from(got[3]) - double::LinearRgb::from(color).luminance().0).abs());
        let back = single::LinearRgb {
            r: got[4],
            g: got[5],
            b: got[6],
        };
        others += usize::from(back.to_srgb8() != color);
    }
    println!(
        "colors of the screen: {}, largest difference of oklab {oklab:e}, of luma {luma:e}; {others} come back as another",
        colors.len()
    );
    assert!(
        oklab <= SCREEN_OKLAB && luma <= SCREEN_LUMA && others == 0,
        "beyond the tolerance: oklab {oklab:e}, luma {luma:e}, others {others}"
    );
}

/// The WGSL of `root`, a WESL module that imports parts of the sky.
fn sky(root: &str) -> String {
    let mut resolver = wesl::resolver::VirtualResolver::new();
    resolver.add_module("package::check".parse().unwrap(), root.into());
    for module in koukan_nature::koukan_sky::PACKAGE.root.submodules {
        resolver.add_module(
            format!("package::{}", module.name).parse().unwrap(),
            module.source.into(),
        );
    }
    let options = wesl::CompileOptions {
        strip: false,
        ..wesl::CompileOptions::default()
    };
    wesl::Compiler::new(options)
        .with_resolver(resolver)
        .compile("check")
        .unwrap_or_else(|e| panic!("{e}"))
        .syntax
        .to_string()
}

/// `N` directions of length 1, all over the sphere.
fn directions(seed: u64) -> Vec<[f32; 3]> {
    inputs(seed, N, &[(-1.0, 1.0), (0.0, std::f32::consts::TAU)])
        .chunks_exact(2)
        .map(|c| {
            let flat = (1.0 - c[0] * c[0]).sqrt();
            [flat * c[1].cos(), c[0], flat * c[1].sin()]
        })
        .collect()
}

#[test]
#[expect(clippy::too_many_lines, reason = "a list of formulas, each with its inputs")]
fn the_sky_agrees_with_the_library() {
    use koukan_nature::sky::{aerial, clouds, corona, moon_shape, night_sky, rainbow, stars, twilight};
    use koukan_util::units::Degrees;
    let g = gpu();
    let library = sky("import package::corona::{corona_u};
import package::moon_disc::{moon_disc};
import package::moon_sky::{MOON_SKY_HUE};
import package::rain::{shaft_depth, virga_left, SHAFT_WIDTH};
import package::rainbow::{bow_row};
import package::reflection::{fresnel_unpolarized, water_fresnel};
import package::shell::{EARTH_KM, DOME_MID_HEIGHT};
import package::stars::{star_dimmed, star_dir, star_grid, STAR_MAP_FAINT, STAR_MAP_BRIGHT, STAR_MAP_BLUE, STAR_MAP_RED};
import package::twilight::{antitwilight};
fn dusk(d: vec3<f32>, s: vec3<f32>) -> vec2<f32> { return antitwilight(d, s); }
fn dimmed(y: f32) -> f32 { return star_dimmed(y); }
fn hue() -> vec3<f32> { return MOON_SKY_HUE; }
fn earth() -> vec2<f32> { return vec2(EARTH_KM, DOME_MID_HEIGHT); }
fn map() -> vec4<f32> { return vec4(STAR_MAP_FAINT, STAR_MAP_BRIGHT, STAR_MAP_BLUE, STAR_MAP_RED); }
fn curtain(d: f32) -> f32 { return shaft_depth(d) / SHAFT_WIDTH; }
fn left(u: f32, v: vec2<f32>) -> f32 { return virga_left(u, v); }
fn bow(a: f32) -> vec3<f32> { return bow_row(a); }
fn grid(e: vec3<f32>, s: vec2<f32>) -> vec2<f32> { return star_grid(e, s); }
fn back(p: vec2<f32>, s: vec2<f32>) -> vec3<f32> { return star_dir(p, s); }
fn ring(t: f32, d: f32) -> f32 { return corona_u(t, d); }
fn mirror(c: f32) -> vec2<f32> { return vec2(water_fresnel(c), fresnel_unpolarized(c, 1.333)); }
fn from_below(c: f32) -> f32 { return fresnel_unpolarized(c, 1.0 / 1.333); }
fn moon(d: vec3<f32>, r: f32, a: f32) -> f32 { return moon_disc(d, vec4(0.0, 0.0, 1.0, r), vec4(1.0), a, 0.0).a; }
");

    // The Earth's shadow and the Belt of Venus, with the sun from 9 degrees below the horizon to 4 above
    let looks = directions(31);
    let suns = inputs(32, N, &[(-9.0, 4.0), (0.0, std::f32::consts::TAU)]);
    let (mut input, mut want) = (Vec::new(), Vec::new());
    for (d, s) in looks.iter().zip(suns.chunks_exact(2)) {
        let e = s[0].to_radians();
        let sun = [e.cos() * s[1].cos(), e.sin(), e.cos() * s[1].sin()];
        input.extend([d, &sun].into_iter().flatten());
        let opposite = (-sun[2]).atan2(-sun[0]);
        let away = (d[2].atan2(d[0]) - opposite).to_degrees();
        let away = (away + 180.0).rem_euclid(360.0) - 180.0;
        let (shadow, belt) = twilight::weights(Degrees(d[1].asin().to_degrees()), Degrees(away), Degrees(s[0]));
        want.extend([shadow.get(), belt.get()]);
    }
    let body = "let r = dusk(vec3(f(6u*i), f(6u*i+1u), f(6u*i+2u)), vec3(f(6u*i+3u), f(6u*i+4u), f(6u*i+5u)));
    put(2u*i, r.x); put(2u*i+1u, r.y);";
    let twilight = compare("twilight", &g.run(&library, body, &bits(&input), N, 2 * N), &want);

    // How much the air dims a star, down to below the horizon
    let heights: Vec<f32> = looks.iter().map(|d| d[1]).collect();
    let want: Vec<f32> = heights
        .iter()
        .map(|y| stars::dimmed(Degrees(y.asin().to_degrees())))
        .collect();
    let dimmed = compare(
        "dimmed stars",
        &g.run(&library, "put(i, dimmed(f(i)));", &bits(&heights), N, N),
        &want,
    );

    // The place in the rings of a corona
    let input = inputs(33, N, &[(0.0, 0.3), (5.0, 40.0)]);
    let want: Vec<f32> = input
        .chunks_exact(2)
        .map(|c| corona::u_of(c[0].to_degrees(), c[1]))
        .collect();
    let rings = compare(
        "corona",
        &g.run(&library, "put(i, ring(f(2u*i), f(2u*i+1u)));", &bits(&input), N, N),
        &want,
    );

    // The share of light that water reflects, with the light in the air and in the water
    let cosines: Vec<f32> = inputs(34, N, &[(0.01, 1.0)]);
    let below = |c: f32| (1.0 - (1.0 - f64::from(c).powi(2)) / 1.333f64.powi(2)).sqrt();
    let reflected = |c: f32| {
        let c = f64::from(c);
        (1.0 - enter([(1.0 - c * c).sqrt(), -c, 0.0], [0.0, 1.0, 0.0]).1) as f32
    };
    // Light that takes the same way back loses the same share. At flatter angles from below, all light is reflected
    let input: Vec<f32> = cosines.iter().flat_map(|&c| [c, below(c) as f32]).collect();
    let want: Vec<f32> = cosines.iter().flat_map(|&c| [reflected(c); 3]).collect();
    let body = "let r = mirror(f(2u*i)); put(3u*i, r.x); put(3u*i+1u, r.y); put(3u*i+2u, from_below(f(2u*i+1u)));";
    let mirror = compare("water mirror", &g.run(&library, body, &bits(&input), N, 3 * N), &want);
    // Almost along the surface. Only from above: from below, the rounding of the input decides there
    let flat = inputs(38, N, &[(1e-4, 0.01)]);
    let want: Vec<f32> = flat.iter().flat_map(|&c| [reflected(c); 2]).collect();
    let body = "let r = mirror(f(i)); put(2u*i, r.x); put(2u*i+1u, r.y);";
    let along = compare("water mirror, flat", &g.run(&library, body, &bits(&flat), N, 2 * N), &want);
    let steep = inputs(35, N, &[(0.0, 0.66)]);
    let total = g.run(&library, "put(i, from_below(f(i)));", &bits(&steep), N, N);
    assert!(
        total.iter().all(|&v| v == 1.0f32.to_bits()),
        "light leaves the water at a flat angle"
    );

    // Each cell of the map of stars: the shader finds a star of the catalogue there, as bright as the map says
    let size = [1024usize, 512];
    let map = stars::star_map(size[0], size[1]);
    let held: Vec<(usize, &[u8])> = map.chunks_exact(4).enumerate().filter(|(_, c)| c[2] > 0).collect();
    let input: Vec<f32> = held
        .iter()
        .flat_map(|&(at, c)| {
            let place = |cell: usize, part: u8| cell as f32 + f32::from(part) / 255.0;
            [place(at % size[0], c[0]), place(at / size[0], c[1])]
        })
        .collect();
    let body = "let s = vec2(1024.0, 512.0); let p = vec2(f(2u*i), f(2u*i+1u)); let e = back(p, s); let q = grid(e, s);
    put(5u*i, e.x); put(5u*i+1u, e.y); put(5u*i+2u, e.z); put(5u*i+3u, q.x - p.x); put(5u*i+4u, q.y - p.y);";
    let out = g.run(&library, body, &bits(&input), held.len(), 5 * held.len());
    let sky: Vec<(stars::Star, [f32; 3])> = stars::catalogue()
        .map(|s| {
            let ((sr, cr), (sd, cd)) = (s.ra.sin_cos(), s.dec.sin_cos());
            (s, [cd * cr, cd * sr, sd])
        })
        .collect();
    let (mut apart, mut turned) = (0.0f32, 0.0f32);
    for (&(_, cell), out) in held.iter().zip(out.chunks_exact(5)) {
        let out: Vec<f32> = out.iter().map(|&w| f32::from_bits(w)).collect();
        assert!(out.iter().all(|x| x.is_finite()), "no star at {out:?}");
        let nearest = sky
            .iter()
            .filter(|(s, _)| (s.magnitude - stars::map_magnitude(cell[2])).abs() < 0.04)
            .map(|(_, d)| (0..3).map(|k| (d[k] - out[k]).powi(2)).sum::<f32>().sqrt())
            .fold(f32::INFINITY, f32::min);
        apart = apart.max(nearest);
        turned = turned.max(out[3].abs()).max(out[4].abs());
    }
    println!(
        "stars: {} cells, at most {apart:e} from a star, {turned:e} cells after the way back",
        held.len()
    );

    // Rain: the light it takes away, for the size of its drops (0.05 mm at least), and the rows of the table of the rainbow
    let rates = inputs(37, N, &[(0.1, 60.0)]);
    let mut input: Vec<f32> = rates.iter().map(|&r| rainbow::drop_size(r)).collect();
    let mut want: Vec<f32> = rates
        .iter()
        .map(|r| aerial::RAIN_K * r.powf(aerial::RAIN_POWER))
        .collect();
    (input[0], want[0]) = (0.01, aerial::RAIN_K * (0.05 / rainbow::DROP_K).powi(3));
    let rain = compare(
        "rain",
        &g.run(&library, "put(i, curtain(f(i)));", &bits(&input), N, N),
        &want,
    );
    let rows: Vec<f32> = (0..rainbow::GLOW_ROWS).map(|i| i as f32).collect();
    let input: Vec<f32> = rows
        .iter()
        .map(|i| rainbow::GLOW_FROM + rainbow::GLOW_STEP * i)
        .collect();
    let body = "let r = bow(f(i)); put(i, mix(r.x, r.y, r.z));";
    let bow = compare(
        "rows of the rainbow",
        &g.run(&library, body, &bits(&input), rows.len(), rows.len()),
        &rows,
    );
    // Single values: the colour of the sky by moonlight, the Earth and the middle clouds, the magnitudes and colours of the
    // map of stars, outside the table of the rainbow, and virga: below the ground, there, at half the height
    // of the cloud, at the cloud, above it, and between them
    let hue = night_sky::moon_sky_hue().to_array();
    let earth = [clouds::EARTH_RADIUS / 1000.0, clouds::HEIGHTS[1] / 1000.0];
    let map = [stars::MAP_FAINT, stars::MAP_BRIGHT, stars::MAP_BLUE, stars::MAP_RED];
    let end = rainbow::GLOW_FROM + rainbow::GLOW_STEP * (rainbow::GLOW_ROWS - 1) as f32;
    let want: Vec<f32> = [&hue[..], &earth, &map, &[-1.0, -1.0, 0.2, 0.2, 0.4, 0.6, 0.8, 1.0, 1.0]].concat();
    let body = "let h = hue(); let e = earth(); let m = map(); let v = vec2(0.2, 0.6);
    put(0u, h.x); put(1u, h.y); put(2u, h.z); put(3u, e.x); put(4u, e.y);
    put(5u, m.x); put(6u, m.y); put(7u, m.z); put(8u, m.w);
    put(9u, bow(f(0u)).z); put(10u, bow(f(1u)).z);
    for (var k = 0u; k < 7u; k++) { put(11u + k, left(f(2u + k), v)); }";
    let input = [rainbow::GLOW_FROM - 0.1, end + 0.1, -0.5, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5];
    let single = compare(
        "single values",
        &g.run(&library, body, &bits(&input), 1, want.len()),
        &want,
    );

    // The lit part of the moon
    let radius = 0.1f32;
    let input = inputs(36, N, &[(-1.0, 1.0), (-1.0, 1.0), (0.0, 1.0)]);
    let items: Vec<f32> = input
        .chunks_exact(3)
        .flat_map(|c| {
            [
                c[0] * radius,
                c[1] * radius,
                (1.0 - (c[0].powi(2) + c[1].powi(2)) * radius * radius).sqrt(),
                c[2],
            ]
        })
        .collect();
    let body = "put(i, moon(vec3(f(4u*i), f(4u*i+1u), f(4u*i+2u)), 0.1, f(4u*i+3u)));";
    let (mut lit, mut dark) = (0, 0);
    for (c, out) in input.chunks_exact(3).zip(g.run(&library, body, &bits(&items), N, N)) {
        let (from, to) = moon_shape::lit(c[2], c[1]);
        // Not where the edges are softened
        let near = [c[0] - from, c[0] - to, c[0].hypot(c[1]) - 1.0]
            .iter()
            .any(|d| d.abs() < 0.03);
        if near {
            continue;
        }
        assert!(f32::from_bits(out).is_finite(), "no moon at {c:?}");
        let want = c[0].hypot(c[1]) < 1.0 && from < c[0] && c[0] < to;
        assert_eq!(f32::from_bits(out) > 0.5, want, "the moon at {c:?}");
        if want { lit += 1 } else { dark += 1 }
    }
    println!("moon: {lit} points lit, {dark} not");
    assert!(lit > 0 && dark > 0);

    let differ: Vec<&str> = [
        ("twilight", twilight, 2e-3),
        // Magnitudes, 38 times the air above. The largest is at the half degree below the horizon where both stop
        ("dimmed stars", dimmed, 1e-2),
        ("corona", rings, 1e-5),
        ("water mirror", mirror, 1e-4),
        ("water mirror, flat", along, 1e-6),
        ("rain", rain, 1e-5),
        ("rows of the rainbow", bow, 0.0),
        // The colour of the sky by moonlight has 4 digits in the shader
        ("single values", single, 6e-5),
        // The map has steps of 1/256 of a cell: 2.4e-5 radians
        ("places of stars", apart, 5e-5),
        ("way back of stars", turned, 5e-2),
    ]
    .into_iter()
    .filter(|&(_, off, most)| off > most)
    .map(|(name, ..)| name)
    .collect();
    assert!(differ.is_empty(), "the sky differs: {differ:?}");
}

/// Formulas that only the shaders have, compared with laws written here in another form.
#[test]
fn the_sky_follows_its_laws() {
    const EARTH: f64 = 6371.0;
    let g = gpu();
    let library = sky("import package::cloud_light::{cloud_through};
import package::ozone::{ozone_path};
import package::shell::{cloud_shell_px};
fn shell(d: vec3<f32>, h: f32) -> vec4<f32> { let s = cloud_shell_px(d, h, 0.001); return vec4(s.at, s.foot, s.reach); }
fn ozone(y: f32) -> f32 { return ozone_path(y); }
fn through(tau: f32, mu: f32, ground: f32) -> f32 { return cloud_through(tau, mu, ground); }
");

    // A layer of clouds: the ray ends at the height of the layer above a round Earth. One unit of the pattern is the height
    // over 1.8, and a pixel stretches by the slant of the ray to the layer
    let heights = inputs(42, N, &[(0.5, 12.0)]);
    let looks: Vec<[f32; 3]> = directions(41).iter().map(|d| [d[0], d[1].abs(), d[2]]).collect();
    let input: Vec<f32> = looks
        .iter()
        .zip(&heights)
        .flat_map(|(d, &h)| [d[0], d[1], d[2], h])
        .collect();
    let body = "let s = shell(vec3(f(4u*i), f(4u*i+1u), f(4u*i+2u)), f(4u*i+3u));
    put(4u*i, s.x); put(4u*i+1u, s.y); put(4u*i+2u, s.z); put(4u*i+3u, s.w);";
    let out = g.run(&library, body, &bits(&input), N, 4 * N);
    let (mut high, mut wide) = (0.0f64, 0.0f64);
    for ((d, &h), out) in looks.iter().zip(&heights).zip(out.chunks_exact(4)) {
        let [x, y, foot, reach] = [0, 1, 2, 3].map(|k| f64::from(f32::from_bits(out[k])));
        let (d, h) = (d.map(f64::from), f64::from(h));
        let end = [d[0] * reach, EARTH + d[1] * reach, d[2] * reach];
        let radius = end.iter().map(|v| v * v).sum::<f64>().sqrt();
        let slant = (0..3).map(|k| d[k] * end[k]).sum::<f64>() / radius;
        let unit = h / 1.8;
        high = high.max((radius - EARTH - h).abs());
        wide = wide
            .max((x * unit - end[0]).abs() / reach)
            .max((y * unit - end[2]).abs() / reach)
            .max((foot * unit / (reach * 0.001 / slant) - 1.0).abs());
    }
    println!("cloud layer: {high:e} km off in height, {wide:e} in the pattern");

    // Ozone, a thin layer at 22 km: the path is one over the slant there, by the law of sines. With the sun below the
    // horizon, it stays that of the horizon
    let sines: Vec<f32> = directions(44).iter().map(|d| d[1]).collect();
    let want: Vec<f32> = sines
        .iter()
        .map(|&s| {
            let flat = (1.0 - f64::from(s.max(0.0)).powi(2)).sqrt() * EARTH / (EARTH + 22.0);
            flat.asin().cos().recip() as f32
        })
        .collect();
    let ozone = compare(
        "ozone",
        &g.run(&library, "put(i, ozone(f(i)));", &bits(&sines), N, N),
        &want,
    );

    // Light through a cloud: the Eddington case of the two-stream solutions of Meador and Weaver (1980) for scattering
    // without loss, and light that goes back and forth between the cloud and the ground
    let input = inputs(43, N, &[(0.0, 60.0), (0.05, 1.0), (0.0, 0.9)]);
    let want: Vec<f32> = input
        .chunks_exact(3)
        .map(|c| {
            let [tau, mu, ground] = [0, 1, 2].map(|k| f64::from(c[k]));
            let (g1, g3) = (0.75 * (1.0 - 0.85), (2.0 - 3.0 * 0.85 * mu) / 4.0);
            let back = (g1 * tau + (g3 - g1 * mu) * (1.0 - (-tau / mu).exp())) / (1.0 + g1 * tau);
            let back = back.max(0.0);
            (0..400).map(|n| (1.0 - back) * (ground * back).powi(n)).sum::<f64>() as f32
        })
        .collect();
    let body = "put(i, through(f(3u*i), f(3u*i+1u), f(3u*i+2u)));";
    let through = compare(
        "light through a cloud",
        &g.run(&library, body, &bits(&input), N, N),
        &want,
    );

    let differ: Vec<&str> = [
        ("cloud layer", high, 1e-5),
        ("pattern of the cloud layer", wide, 1e-6),
        // The path is up to 12 long, and the shader has 5 digits of the ratio of the heights
        ("ozone", f64::from(ozone), 3e-3),
        ("light through a cloud", f64::from(through), 1e-6),
    ]
    .into_iter()
    .filter(|&(_, off, most)| off > most)
    .map(|(name, ..)| name)
    .collect();
    assert!(differ.is_empty(), "the sky differs: {differ:?}");
}

/// The clear sky overhead, near and away from the sun, and near the horizon, as a Python program written apart from the
/// shader gives it from the coefficients of Preetham et al. (1999). Height and azimuth from the sun of the look, height of
/// the sun (degrees), and turbidity.
#[test]
fn the_clear_sky_is_that_of_preetham() {
    let g = gpu();
    let library = sky("import package::clear::{dome_clear};
fn clear(d: vec3<f32>, s: vec3<f32>, t: f32) -> vec3<f32> { return dome_clear(d, s, t); }
");
    let clear = [
        ([90.0f32, 0.0, 50.0, 2.5], [0.6417, 1.0077, 1.9797]),
        ([20.0, 120.0, 50.0, 2.5], [0.6453, 1.0967, 1.9183]),
        ([30.0, 40.0, 20.0, 3.0], [2.1585, 2.4882, 3.4084]),
        ([5.0, 150.0, 10.0, 4.0], [1.4254, 1.1474, 0.7847]),
    ];
    let input: Vec<f32> = clear
        .iter()
        .flat_map(|([up, side, sun, t], _)| {
            let (up, side, sun) = (up.to_radians(), side.to_radians(), sun.to_radians());
            [
                up.cos() * side.cos(),
                up.sin(),
                up.cos() * side.sin(),
                sun.cos(),
                sun.sin(),
                0.0,
                *t,
            ]
        })
        .collect();
    let want: Vec<f32> = clear.iter().flat_map(|(_, rgb)| *rgb).collect();
    let body =
        "let c = clear(vec3(f(7u*i), f(7u*i+1u), f(7u*i+2u)), vec3(f(7u*i+3u), f(7u*i+4u), f(7u*i+5u)), f(7u*i+6u));
    put(3u*i, c.x); put(3u*i+1u, c.y); put(3u*i+2u, c.z);";
    let clear = compare("clear sky", &g.run(&library, body, &bits(&input), 4, 12), &want);
    assert!(clear <= 1e-3, "the clear sky differs: {clear}");
}

/// Reads channel `channel` of `texture` (`side` x `side`, half precision, `channels` per pixel).
fn read_half(g: &Gpu, texture: &wgpu::Texture, side: u32, channels: usize, channel: usize) -> Vec<f32> {
    // The bytes of a row must be a multiple of 256: `side` is a multiple of 128
    let row = side * u32::try_from(channels).unwrap() * 2;
    let read = g.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * side),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &read,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(side),
            },
        },
        texture.size(),
    );
    g.queue.submit([encoder.finish()]);
    let slice = read.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map failed"));
    g.device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll failed");
    let bytes = slice.get_mapped_range().expect("mapped");
    bytes
        .chunks_exact(2 * channels)
        .map(|pixel| {
            let h = u16::from_le_bytes([pixel[2 * channel], pixel[2 * channel + 1]]);
            let (exponent, fraction) = (i32::from(h >> 10 & 31), f32::from(h & 1023) / 1024.0);
            assert!(exponent < 31, "not finite");
            let value = if exponent == 0 {
                fraction * 2.0f32.powi(-14)
            } else {
                (1.0 + fraction) * 2.0f32.powi(exponent - 15)
            };
            if h >> 15 == 1 { -value } else { value }
        })
        .collect()
}

fn texture(g: &Gpu, side: u32, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    g.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

#[test]
fn water_grid_follows_the_cpu() {
    use koukan_nature::water::gpu::{GpuWater, WaterFrame};
    use koukan_nature::water::grid::{COURANT_MAX, Cover, Damping, GridWater, Stencil, Stepping};
    use koukan_nature::water::ripple::Ripples;
    use koukan_util::units::Seconds;
    let g = gpu();
    let fine = Stepping {
        courant: COURANT_MAX / 2.0,
        damping: Damping::Viscous,
        stencil: Stencil::Square,
        ..Stepping::DEVICE
    };
    for (name, stepping) in [("device", Stepping::DEVICE), ("fine", fine)] {
        let mut cpu = GridWater::physical_with(1.0, Ripples::new(0.2), 64, stepping);
        cpu.cover(&[Cover { x: 0.4, z: 0.1, r: 0.2 }]);
        cpu.wall(&[[-0.4, -0.2, 0.15]]);
        let mut queued = cpu.clone();
        queued.defer(true);
        let mut water = GpuWater::new(&g.device);
        let slopes = texture(&g, 64, wgpu::TextureFormat::Rg32Float, wgpu::TextureUsages::COPY_DST);
        let mut draw = |queued: &mut GridWater| {
            let plan = queued.take_plan();
            let keep = plan.keep_changed.then(|| queued.keep().to_vec());
            let work = WaterFrame::builder()
                .generation(1)
                .side(queued.side())
                .extent(queued.extent())
                .cell(queued.cell())
                .kernel(queued.kernel())
                .plan(plan)
                .maybe_keep(keep)
                .fish(Vec::new())
                .build();
            let mut encoder = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            water.run(&g.device, &g.queue, &mut encoder, &work, &slopes);
            g.queue.submit([encoder.finish()]);
            water.read_slopes(&g.device, &g.queue)
        };
        let largest = |slopes: &[f32]| slopes.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        // Next to the four sides, where the circle has cells on the border of the grid
        for w in [&mut cpu, &mut queued] {
            for (x, z) in [(0.97, 0.0), (-0.97, 0.0), (0.0, 0.97), (0.0, -0.97)] {
                w.poke(x, z, 0.01);
            }
        }
        let mut r = Rng::new(17);
        let mut got = Vec::new();
        for frame in 0..20 {
            // Several runs in one plan, each with pokes of its own; the last frames have none
            for _ in 0..3 {
                for w in [&mut cpu, &mut queued] {
                    let mut same = r.clone();
                    if frame < 10 {
                        for _ in 0..2 {
                            w.poke(same.signed(), same.signed(), 0.01 * same.signed());
                        }
                    }
                    w.advance(Seconds(1.0 / 60.0));
                }
                for _ in 0..6 {
                    r.next_u32();
                }
            }
            got = draw(&mut queued);
        }
        let mut want = Vec::new();
        cpu.slopes(&mut want);
        let highest = largest(&want);
        let worst = compare(name, &bits(&got), &want);
        println!("{name}: largest slope {highest:e}, relative {:e}", worst / highest);
        assert!(highest > 1e-3, "{name}: the water is still");
        assert!(worst <= 1e-5 * highest, "the water grid differs: {name}");
        // A minute without drops. A wave keeps about 0.4 of its height each second (the square root of
        // `KEEP_PER_SECOND`), so 1e-24 of it is left. The GPU does not set small heights to 0
        for _ in 0..240 {
            queued.advance(Seconds(0.25));
            got = draw(&mut queued);
        }
        let left = largest(&got);
        println!("{name}: largest slope after a minute {left:e}");
        assert!(left < 1e-20, "the water on the GPU does not come to rest: {name}");
    }
}

/// The function `name` in the text of a shader.
fn function<'a>(shader: &'a str, name: &str) -> &'a str {
    let from = shader.find(&format!("fn {name}(")).expect("the function is there");
    &shader[from..from + shader[from..].find("\n}").expect("it ends") + 2]
}

/// The light with direction `d` after it enters the water through a face with the normal `n`: its direction, and the
/// share that is not reflected. The lengths of `d` and `n` do not matter.
fn enter(d: [f64; 3], n: [f64; 3]) -> ([f64; 3], f64) {
    let unit = |v: [f64; 3]| v.map(|c| c / v.iter().map(|c| c * c).sum::<f64>().sqrt());
    let (d, n) = (unit(d), unit(n));
    let cos = -(d[0] * n[0] + d[1] * n[1] + d[2] * n[2]);
    // Snell: the part of the ray along the face is divided by the index, and the rest goes into the water
    let along = [0, 1, 2].map(|k| (d[k] + cos * n[k]) / f64::from(koukan_nature::water::gpu::floor_light::WATER_IOR));
    let sin2 = along.iter().map(|c| c * c).sum::<f64>();
    let inside = [0, 1, 2].map(|k| along[k] - (1.0 - sin2).sqrt() * n[k]);
    // Fresnel, in the form with the two angles
    let (i, t) = (cos.min(1.0).acos(), sin2.sqrt().asin());
    let reflected = if i < 1e-3 {
        (0.333f64 / 2.333).powi(2)
    } else {
        0.5 * (((i - t).sin() / (i + t).sin()).powi(2) + ((i - t).tan() / (i + t).tan()).powi(2))
    };
    (inside, 1.0 - reflected)
}

#[test]
fn light_enters_the_water_by_the_laws_of_snell_and_fresnel() {
    use koukan_nature::water::gpu::{floor_light, sea_light};
    let g = gpu();
    // Light going down onto a face that leans by up to 63 degrees, where it meets the face from above
    let mut r = Rng::new(23);
    let mut x = Vec::new();
    while x.len() < 6 * N {
        let unit = |v: [f32; 3]| {
            let l = v.iter().map(|c| c * c).sum::<f32>().sqrt();
            v.map(|c| c / l)
        };
        let d = unit([r.signed(), -r.next_f32() - 0.01, r.signed()]);
        let n = unit([1.4 * r.signed(), 1.0, 1.4 * r.signed()]);
        if d[0] * n[0] + d[1] * n[1] + d[2] * n[2] < -0.01 {
            x.extend(d.into_iter().chain(n));
        }
    }
    let mut want = Vec::new();
    for v in x.chunks_exact(6) {
        let v: Vec<f64> = v.iter().map(|&c| f64::from(c)).collect();
        let (inside, share) = enter([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
        want.extend(inside.map(|c| c as f32));
        want.push(share as f32);
    }
    for (name, shader) in [("floor light", floor_light::SHADER), ("sea light", sea_light::SHADER)] {
        let library = format!(
            "const WATER_IOR: f32 = {:?};\n{}\n{}",
            floor_light::WATER_IOR,
            function(shader, "refract_in"),
            function(shader, "transmit")
        );
        assert!(shader.contains(&format!("const WATER_IOR: f32 = {:?};", floor_light::WATER_IOR)));
        let body = "let d = vec3(f(6u * i), f(6u * i + 1u), f(6u * i + 2u));
    let n = vec3(f(6u * i + 3u), f(6u * i + 4u), f(6u * i + 5u));
    let w = refract_in(d, n);
    put(4u * i, w.x); put(4u * i + 1u, w.y); put(4u * i + 2u, w.z); put(4u * i + 3u, transmit(d, n));";
        let out = g.run(&library, body, &bits(&x), N, 4 * N);
        let worst = compare(name, &out, &want);
        assert!(worst <= 1e-6, "the light in the water differs: {name}");
    }
    let cpu: Vec<f32> = x
        .chunks_exact(6)
        .flat_map(|v| <[f32; 3]>::from(floor_light::refract([v[0], v[1], v[2]].into(), [v[3], v[4], v[5]].into())))
        .collect();
    let snell: Vec<f32> = want.chunks_exact(4).flat_map(|w| w[..3].to_vec()).collect();
    let worst = compare("refract", &bits(&cpu), &snell);
    assert!(worst <= 1e-6, "the light in the water differs: refract");
}

#[test]
fn light_on_the_bottom_is_that_of_a_lens() {
    use koukan_nature::water::gpu::floor_light::{FORMAT, FloorLightPass, FloorMesh, WATER_IOR};
    const SIDE: u32 = 256;
    let g = gpu();
    // A surface shaped like a shallow lens, height = -bend / 2 * r^2, moves the light of a sun overhead toward the
    // axis by (1 - 1 / index) * bend * depth * r. So the bottom is brighter by 1 / (1 - that factor)^2. Flat water
    // gives 1, also under a low sun. The depth is not 1, so that a formula without it is noticed. A plane gives the same
    // everywhere, and water that leans lets in another share of the light of a low sun
    for (name, toward, bend, lean) in [
        ("flat", [0.0, 1.0, 0.0], 0.0f32, 0.0f32),
        ("flat, low sun", [0.8, 0.3, -0.5], 0.0, 0.0),
        ("leaning, low sun", [0.8, 0.3, -0.5], 0.0, 0.015),
        ("hill", [0.0, 1.0, 0.0], 0.25, 0.0),
        ("hollow", [0.0, 1.0, 0.0], -0.25, 0.0),
    ] {
        let depth = 1.5;
        let slopes = texture(
            &g,
            SIDE,
            wgpu::TextureFormat::Rg32Float,
            wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let at = |i: u32| -1.0 + (i as f32 + 0.5) * 2.0 / SIDE as f32;
        let values: Vec<u8> = (0..SIDE)
            .flat_map(|j| (0..SIDE).flat_map(move |i| [lean - bend * at(i), -bend * at(j)]))
            .flat_map(f32::to_le_bytes)
            .collect();
        g.queue.write_texture(
            slopes.as_image_copy(),
            &values,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIDE * 8),
                rows_per_image: Some(SIDE),
            },
            slopes.size(),
        );
        let target = texture(
            &g,
            SIDE,
            FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let down = toward.map(|c: f32| -f64::from(c));
        let (still, leaning) = (enter(down, [0.0, 1.0, 0.0]), enter(down, [f64::from(-lean), 1.0, 0.0]));
        // The bottom that the middle of the surface lights, where the slopes are small. At the edge of the image the
        // light comes from 3.3 cells further out, inside the 4 cells that the mesh has as a margin
        let [x, _, z] = leaning.0.map(|c| (c / -leaning.0[1]) as f32 * depth);
        let mesh = FloorMesh::builder()
            .toward(toward.into())
            .depth(depth)
            .extent(1.0)
            .side(SIDE)
            .stride(4)
            .floor(0.0)
            .region([x, z, 0.25, 0.25])
            .build();
        let mut encoder = g.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        FloorLightPass::new(&g.device).draw(
            &g.device,
            &g.queue,
            &mut encoder,
            (
                &target.create_view(&wgpu::TextureViewDescriptor::default()),
                &slopes.create_view(&wgpu::TextureViewDescriptor::default()),
            ),
            &mesh,
        );
        g.queue.submit([encoder.finish()]);
        let light = read_half(&g, &target, SIDE, 1, 0);
        let want = (leaning.1 / still.1) as f32 / (1.0 - (1.0 - 1.0 / WATER_IOR) * bend * depth).powi(2);
        let (lo, hi) = light
            .iter()
            .fold((f32::INFINITY, 0.0f32), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        println!("{name}: {lo} to {hi}, a thin lens gives {want}");
        assert!(
            (lo - want).abs().max((hi - want).abs()) <= 3e-3 * want,
            "the light on the bottom differs: {name}"
        );
    }
}

#[test]
fn light_on_the_sea_floor_is_that_of_its_waves() {
    use koukan_nature::water::gpu::sea_light::{MESH_FLOOR, SHADER, SeaLightPass, SeaMesh};
    const SIDE: u32 = 512;
    const TILE: f64 = 4.0;
    const DEPTH: f64 = 1.5;
    const CLOCK: f64 = 3.0;
    let g = gpu();
    // The waves from the text of the shader: cycles per tile along x and z, height times wavenumber squared, phase
    let table = &SHADER[SHADER.find("CAUSTIC_WAVES = ").expect("the table is there")..];
    let waves: Vec<Vec<f64>> = table[..table.find(");").expect("it ends")]
        .split("vec4(")
        .skip(1)
        .map(|w| {
            let numbers = w.split(')').next().unwrap();
            numbers.split(',').map(|v| v.trim().parse().unwrap()).collect()
        })
        .collect();
    assert_eq!(waves.len(), 14);
    for (name, toward, gain) in [
        ("still", [0.0f32, 1.0, 0.0], 0.0f32),
        ("still, low sun", [0.8, 0.3, -0.5], 0.0),
        ("rippled", [0.0, 1.0, 0.0], 1.0),
        ("rippled, low sun", [0.8, 0.5, -0.4], 1.0),
    ] {
        let format = wgpu::TextureFormat::Rgba16Float;
        let target = texture(
            &g,
            SIDE,
            format,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let mesh = SeaMesh::builder()
            .toward(toward.into())
            .depth(DEPTH as f32)
            .tile(TILE as f32)
            .gain(gain)
            .clock(CLOCK as f32)
            .build();
        let mut encoder = g
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        SeaLightPass::new(&g.device, format).draw(
            &g.queue,
            &mut encoder,
            &target.create_view(&wgpu::TextureViewDescriptor::default()),
            &mesh,
        );
        g.queue.submit([encoder.finish()]);
        let light = read_half(&g, &target, SIDE, 4, 3);
        // The height of the water: waves on deep water under a gravity of 9.81
        let height = |x: f64, z: f64| -> f64 {
            waves
                .iter()
                .map(|w| {
                    let (kx, kz) = (w[0] * std::f64::consts::TAU / TILE, w[1] * std::f64::consts::TAU / TILE);
                    let k = kx.hypot(kz);
                    let phase = kx * x + kz * z - (9.81 * k).sqrt() * CLOCK + w[3];
                    f64::from(gain) * w[2] / (k * k) * phase.sin()
                })
                .sum()
        };
        let down = toward.map(|c| -f64::from(c));
        let still = enter(down, [0.0, 1.0, 0.0]);
        // Where the light that enters at a point lands, less the way it goes in still water, and the share that enters
        let e = 1e-4;
        let land = |x: f64, z: f64| {
            let slope = [
                (height(x + e, z) - height(x - e, z)) / (2.0 * e),
                (height(x, z + e) - height(x, z - e)) / (2.0 * e),
            ];
            let (inside, share) = enter(down, [-slope[0], 1.0, -slope[1]]);
            let way = |k: usize| DEPTH * (still.0[k] / still.0[1] - inside[k] / inside[1]);
            ([x + way(0), z + way(2)], share / still.1)
        };
        let mut r = Rng::new(29);
        let (mut off, mut contrast) = (0.0, 0.0);
        for _ in 0..N {
            let (x, z) = (f64::from(r.next_f32()) * TILE, f64::from(r.next_f32()) * TILE);
            let (at, share) = land(x, z);
            // The area on the bottom that the light of a unit of surface covers
            let [a, b, c, d] = [land(x + e, z).0, land(x - e, z).0, land(x, z + e).0, land(x, z - e).0];
            let area = ((a[0] - b[0]) * (c[1] - d[1]) - (a[1] - b[1]) * (c[0] - d[0])) / (4.0 * e * e);
            assert!(area > 0.3, "{name}: the light crosses, and the sum of several ways is not worked out here");
            let floor = f64::from(MESH_FLOOR);
            let want = share * (1.0 + floor) / (area + floor);
            // x goes to the right in the image and z up, and the image repeats
            let pixel = |v: f64| ((v.rem_euclid(1.0) * f64::from(SIDE)) as usize).min(SIDE as usize - 1);
            let got = f64::from(light[pixel(1.0 - at[1] / TILE) * SIDE as usize + pixel(at[0] / TILE)]);
            off += (got - want).powi(2) / N as f64;
            contrast += (want - 1.0).powi(2) / N as f64;
        }
        let (off, contrast) = (off.sqrt(), contrast.sqrt());
        println!("{name}: contrast {contrast:.4}, difference {off:.4} (root mean square)");
        assert!(gain.to_bits() == 0 || contrast > 0.05, "{name}: no ripples");
        assert!(off <= 1e-3 + 0.2 * contrast, "the light on the sea floor differs: {name}");
    }
}
