//! Runs the generated WESL module (src/rng.wesl, plain WGSL) as wgpu compute shaders and
//! compares every output word with the reference implementation (`koukan_util::rng`).
//! Written by hand. Only with `--features gpu-test`; check.sh runs it on Mesa lavapipe.
//!
//! Three kernels:
//! * sequence: per seed (lo, hi), `xoshiro128pp_seed`, then CALLS calls cycling
//!   `xoshiro128pp_next_u32`, `_next_f32` and `_signed` (f32 as bits), then the 4 state words;
//! * free: per 64-bit input (lo, hi), the words of mix64, the bits of unit_of, mix32,
//!   xorshift32 and xorshift64 of the input;
//! * f32: per word u, the bits of the f32 tails (`xoshiro128pp_unit_f32`,
//!   `xoshiro128pp_signed_f32`, `unit_of_f32(u & 0xffff)`), over all 2^24 values of u >> 8.
//!
//! The environment variable RNG_WESL replaces src/rng.wesl by another file (the negative
//! control of check.sh). Without a Vulkan adapter the test fails.
#![cfg(feature = "gpu-test")]

use koukan_util::rng as reference;
use wgpu::util::DeviceExt;

const CALLS: usize = 512;
const WORKGROUP: u32 = 64;
const MAX_GROUPS_X: u32 = 1024;

const ENTRY_HEADER: &str = "
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;
";

fn entry_sequence() -> String {
    format!(
        "const CALLS: u32 = {CALLS}u;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= arrayLength(&input) / 2u {{ return; }}
    var s = xoshiro128pp_seed(input[2u * i], input[2u * i + 1u]);
    let base = i * (CALLS + 4u);
    for (var k = 0u; k < CALLS; k++) {{
        var w = 0u;
        switch k % 3u {{
            case 0u: {{ w = xoshiro128pp_next_u32(&s); }}
            case 1u: {{ w = bitcast<u32>(xoshiro128pp_next_f32(&s)); }}
            default: {{ w = bitcast<u32>(xoshiro128pp_signed(&s)); }}
        }}
        output[base + k] = w;
    }}
    output[base + CALLS] = s.x;
    output[base + CALLS + 1u] = s.y;
    output[base + CALLS + 2u] = s.z;
    output[base + CALLS + 3u] = s.w;
}}
"
    )
}

const ENTRY_FREE: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= arrayLength(&input) / 2u { return; }
    let lo = input[2u * i];
    let hi = input[2u * i + 1u];
    let o = 7u * i;
    output[o] = splitmix64_mix_lo(lo, hi);
    output[o + 1u] = splitmix64_mix_hi(lo, hi);
    output[o + 2u] = bitcast<u32>(unit_of_f32(unit_of_numerator(lo, hi)));
    output[o + 3u] = mix32(lo);
    output[o + 4u] = xorshift32_step(lo);
    output[o + 5u] = xorshift64_lo(lo, hi);
    output[o + 6u] = xorshift64_hi(lo, hi);
}
";

const ENTRY_F32: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= arrayLength(&input) { return; }
    let u = input[i];
    output[3u * i] = bitcast<u32>(xoshiro128pp_unit_f32(u));
    output[3u * i + 1u] = bitcast<u32>(xoshiro128pp_signed_f32(u));
    output[3u * i + 2u] = bitcast<u32>(unit_of_f32(u & 0xffffu));
}
";

fn spread(seed: u64, count: usize) -> Vec<u64> {
    let mut s = seed;
    (0..count)
        .map(|_| {
            s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        })
        .collect()
}

fn words(v: &[u64]) -> Vec<u32> {
    v.iter().flat_map(|&x| [x as u32, (x >> 32) as u32]).collect()
}

fn fnv1a(words: &[u32]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for w in words {
        for b in w.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Gpu {
    fn new() -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect("no Vulkan adapter");
        let info = adapter.get_info();
        println!(
            "adapter: name {:?}, device type {:?}, driver {:?}, driver info {:?}, backend {:?}",
            info.name, info.device_type, info.driver, info.driver_info, info.backend
        );
        let mut limits = wgpu::Limits::default();
        limits.max_storage_buffer_binding_size = 1 << 27;
        limits.max_buffer_size = 1 << 27;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_limits: limits,
            ..Default::default()
        }))
        .expect("cannot create the device");
        Self { device, queue }
    }

    /// Compiles `main` of `wgsl` and uploads `input`, for `items` items and `out_words` words.
    fn prepare(&self, wgsl: &str, input: &[u32], items: usize, out_words: usize) -> Prepared {
        let device = &self.device;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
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
                wgpu::BindGroupEntry { binding: 0, resource: input_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: output_buf.as_entire_binding() },
            ],
        });
        let groups = (items as u32).div_ceil(WORKGROUP);
        let (gx, gy) = if groups <= MAX_GROUPS_X { (groups, 1) } else { (MAX_GROUPS_X, groups.div_ceil(MAX_GROUPS_X)) };
        Prepared { pipeline, bind, output_buf, read_buf, size, gx, gy }
    }

    /// Dispatches the prepared kernel once (and copies its output to the read buffer if `copy`),
    /// and waits for the GPU.
    fn dispatch(&self, p: &Prepared, copy: bool) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, &p.bind, &[]);
            pass.dispatch_workgroups(p.gx, p.gy, 1);
        }
        if copy {
            encoder.copy_buffer_to_buffer(&p.output_buf, 0, &p.read_buf, 0, p.size);
        }
        self.queue.submit([encoder.finish()]);
        self.device
            .poll(wgpu::PollType::Wait { submission_index: None, timeout: None })
            .expect("waiting for the GPU failed");
    }

    /// Runs `main` of `wgsl` over `items` items and returns `out_words` words.
    fn run(&self, wgsl: &str, input: &[u32], items: usize, out_words: usize) -> Vec<u32> {
        let p = self.prepare(wgsl, input, items, out_words);
        self.dispatch(&p, true);
        let slice = p.read_buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("mapping the output buffer failed"));
        self.device
            .poll(wgpu::PollType::Wait { submission_index: None, timeout: None })
            .expect("waiting for the GPU failed");
        let out: Vec<u32> = slice
            .get_mapped_range()
            .expect("cannot read the output buffer")
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
            .collect();
        p.read_buf.unmap();
        out
    }
}

/// A compiled kernel with its buffers (`Gpu::prepare`).
struct Prepared {
    pipeline: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
    output_buf: wgpu::Buffer,
    read_buf: wgpu::Buffer,
    size: u64,
    gx: u32,
    gy: u32,
}

/// Compares and prints one line; returns the number of mismatched words.
fn report(name: &str, input: &[u32], gpu: &[u32], cpu: &[u32]) -> usize {
    assert_eq!(gpu.len(), cpu.len());
    let bad: Vec<usize> = (0..cpu.len()).filter(|&i| gpu[i] != cpu[i]).collect();
    println!(
        "gpu {name}: {} words, {} mismatched, input fnv1a64 {:016x}, reference fnv1a64 {:016x}, gpu fnv1a64 {:016x}",
        cpu.len(),
        bad.len(),
        fnv1a(input),
        fnv1a(cpu),
        fnv1a(gpu)
    );
    for &i in bad.iter().take(3) {
        println!("  word {i}: gpu {:08x}, reference {:08x}", gpu[i], cpu[i]);
    }
    bad.len()
}

#[test]
fn wesl_on_gpu_equals_reference() {
    let module = match std::env::var("RNG_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read RNG_WESL"),
        Err(_) => include_str!("../src/rng.wesl").to_string(),
    };
    let gpu = Gpu::new();
    let mut mismatched = 0;

    // sequence
    let mut seeds = vec![0, 1, 42, u64::MAX, 1 << 63, 0xffff_ffff, 1 << 32];
    seeds.push(0u64.wrapping_sub(0x9e37_79b9_7f4a_7c15));
    seeds.push(0u64.wrapping_sub(0x9e37_79b9_7f4a_7c15u64.wrapping_mul(2)));
    seeds.extend(spread(0x6770_7573, 16384));
    let input = words(&seeds);
    let wgsl = format!("{module}\n{ENTRY_HEADER}\n{}", entry_sequence());
    let out = gpu.run(&wgsl, &input, seeds.len(), seeds.len() * (CALLS + 4));
    let mut cpu = Vec::with_capacity(out.len());
    for &seed in &seeds {
        let mut r = reference::Rng::new(seed);
        for k in 0..CALLS {
            cpu.push(match k % 3 {
                0 => r.next_u32(),
                1 => r.next_f32().to_bits(),
                _ => r.signed().to_bits(),
            });
        }
        cpu.extend(r.state());
    }
    mismatched += report("sequence", &input, &out, &cpu);

    // free functions
    let inputs = spread(0x6672_6565, 1 << 20);
    let input = words(&inputs);
    let wgsl = format!("{module}\n{ENTRY_HEADER}\n{ENTRY_FREE}");
    let out = gpu.run(&wgsl, &input, inputs.len(), inputs.len() * 7);
    let mut cpu = Vec::with_capacity(out.len());
    for &v in &inputs {
        let m = reference::mix64(v);
        let (mut x32, mut x64) = (v as u32, v);
        reference::xorshift32(&mut x32);
        reference::xorshift64(&mut x64);
        cpu.extend([
            m as u32,
            (m >> 32) as u32,
            reference::unit_of(v).to_bits(),
            reference::mix32(v as u32),
            x32,
            x64 as u32,
            (x64 >> 32) as u32,
        ]);
    }
    mismatched += report("free", &input, &out, &cpu);

    // f32 tails, all 2^24 values of u >> 8, in 4 chunks
    let wgsl = format!("{module}\n{ENTRY_HEADER}\n{ENTRY_F32}");
    let (mut all_in, mut all_gpu, mut all_cpu) = (Vec::new(), Vec::new(), Vec::new());
    for chunk in 0u32..4 {
        let input: Vec<u32> = (chunk << 22..(chunk + 1) << 22)
            .map(|v| (v << 8) | (v.wrapping_mul(0x9e37_79b9) >> 24))
            .collect();
        let out = gpu.run(&wgsl, &input, input.len(), input.len() * 3);
        for &u in &input {
            let unit = (u >> 8) as f32 * (1.0 / 16_777_216.0);
            all_cpu.extend([
                unit.to_bits(),
                (unit * 2.0 - 1.0).to_bits(),
                (f32::from((u & 0xffff) as u16) / 65_536.0).to_bits(),
            ]);
        }
        all_in.extend(input);
        all_gpu.extend(out);
    }
    mismatched += report("f32", &all_in, &all_gpu, &all_cpu);

    assert_eq!(mismatched, 0, "GPU output differs from the reference");
}

const ENTRY_SKY_NM: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= arrayLength(&input) { return; }
    output[i] = bitcast<u32>(rayleigh_nm(bitcast<f32>(input[i])));
}
";

const ENTRY_SKY_BAND: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= arrayLength(&input) { return; }
    output[i] = bitcast<u32>(rayleigh_band(input[i]));
}
";

/// The CPU–GPU tolerance of sky-manifest.json (cpu_gpu_tolerance), in ULP (the bit distance
/// of two positive f32).
const SKY_TOLERANCE_ULP: u32 = 42;

/// Prints one line with the number of differing words and the largest bit distance; returns
/// the largest bit distance.
fn report_ulp(name: &str, input: &[u32], gpu: &[u32], cpu: &[u32]) -> u32 {
    assert_eq!(gpu.len(), cpu.len());
    let d: Vec<u32> = gpu.iter().zip(cpu).map(|(g, c)| g.abs_diff(*c)).collect();
    let max = d.iter().copied().max().unwrap_or(0);
    let mut hist = [0usize; 4];
    for &x in &d {
        hist[(x as usize).min(3)] += 1;
    }
    println!(
        "gpu {name}: {} words, {} mismatched, max {max} ULP (0: {}, 1: {}, 2: {}, 3 or more: {}), input fnv1a64 {:016x}, reference fnv1a64 {:016x}, gpu fnv1a64 {:016x}",
        cpu.len(),
        cpu.len() - hist[0],
        hist[0],
        hist[1],
        hist[2],
        hist[3],
        fnv1a(input),
        fnv1a(cpu),
        fnv1a(gpu)
    );
    max
}

/// The generated sky module (src/sky.wesl) on the GPU against the generated Rust
/// (src/sky.rs): every f32 wavelength in [360, 830] nm and the 10 bands, within the tolerance.
/// SKY_WESL replaces src/sky.wesl by another file (the negative control of check.sh).
#[test]
fn sky_on_gpu_within_tolerance() {
    use koukan_evident_rng::sky::{rayleigh_band, rayleigh_nm};
    let module = match std::env::var("SKY_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read SKY_WESL"),
        Err(_) => include_str!("../src/sky.wesl").to_string(),
    };
    let gpu = Gpu::new();
    let input: Vec<u32> = (360.0f32.to_bits()..=830.0f32.to_bits()).collect();
    let out = gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{ENTRY_SKY_NM}"), &input, input.len(), input.len());
    let cpu: Vec<u32> = input.iter().map(|&b| rayleigh_nm(f32::from_bits(b)).to_bits()).collect();
    let nm = report_ulp("sky-nm", &input, &out, &cpu);

    let input: Vec<u32> = (0..10).collect();
    let out = gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{ENTRY_SKY_BAND}"), &input, input.len(), input.len());
    let cpu: Vec<u32> = input.iter().map(|&k| rayleigh_band(k).to_bits()).collect();
    let band = report_ulp("sky-band", &input, &out, &cpu);
    assert!(nm.max(band) <= SKY_TOLERANCE_ULP, "GPU result beyond the CPU–GPU tolerance");
}

/// The compute entry of the water step: invocation `t` copies cells `now`, `before` and `keep` of
/// triple `t` from `input` into function-scope arrays, calls water_tick, and writes `before`.
const ENTRY_WATER: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let t = gid.y * groups.x * 64u + gid.x;
    if t >= arrayLength(&output) / 16384u { return; }
    var a: array<f32, 16384>;
    var b: array<f32, 16384>;
    var c: array<f32, 16384>;
    for (var k = 0u; k < 16384u; k++) {
        a[k] = bitcast<f32>(input[49152u * t + k]);
        b[k] = bitcast<f32>(input[49152u * t + 16384u + k]);
        c[k] = bitcast<f32>(input[49152u * t + 32768u + k]);
    }
    water_tick(&a, &b, &c);
    for (var k = 0u; k < 16384u; k++) {
        output[16384u * t + k] = bitcast<u32>(b[k]);
    }
}
";

/// The generated water module (src/water.wesl) on the GPU against the generated Rust
/// (src/water.rs), bit for bit, on finite fields: the inputs zero and spike of tests/water.rs and 8
/// triples of values in [-1, 1) or scaled by 2^-30 to 2^30, with the original's per-cell factors.
/// WATER_WESL replaces src/water.wesl by another file (the negative control of check.sh).
#[test]
fn water_on_gpu_equals_cpu() {
    use koukan_evident_rng::water::water_tick;
    const N2: usize = 16384;
    let module = match std::env::var("WATER_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read WATER_WESL"),
        Err(_) => include_str!("../src/water.wesl").to_string(),
    };
    let unit = |w: u32| (w >> 8) as f32 * (1.0 / 8_388_608.0) - 1.0;
    let factor = |w: u32| match w % 4 {
        0 => 0.0f32,
        1 => 0.97,
        2 => 0.97_f32 * 0.6_f32,
        _ => (w >> 8) as f32 * (1.0 / 16_777_216.0),
    };
    let mut triples: Vec<[Vec<f32>; 3]> = Vec::new();
    let mut spike = vec![0.0f32; N2];
    spike[64 * 128 + 64] = 1.0;
    triples.push([vec![0.0; N2], vec![0.0; N2], vec![0.97; N2]]);
    triples.push([spike, vec![0.0; N2], vec![0.97; N2]]);
    for t in 0..8u64 {
        let w = |s: u64| -> Vec<u32> { words(&spread(0x7761_7465_0000 + 16 * t + s, N2 / 2)) };
        let scale = t % 2 == 1;
        let field = |a: u64, b: u64| -> Vec<f32> {
            w(a).into_iter()
                .zip(w(b))
                .map(|(x, y)| if scale { unit(x) * f32::from_bits((127 + y % 61 - 30) << 23) } else { unit(x) })
                .collect()
        };
        triples.push([field(1, 2), field(3, 4), w(5).into_iter().map(factor).collect()]);
    }
    let input: Vec<u32> = triples.iter().flat_map(|t| t.iter().flatten().map(|x| x.to_bits())).collect();
    let gpu = Gpu::new();
    let out = gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{ENTRY_WATER}"), &input, triples.len(), triples.len() * N2);
    let mut cpu = Vec::with_capacity(out.len());
    for [a, b, c] in &triples {
        let mut b = b.clone();
        let bm: &mut [f32; N2] = b.as_mut_slice().try_into().unwrap();
        water_tick(a.as_slice().try_into().unwrap(), bm, c.as_slice().try_into().unwrap());
        cpu.extend(b.iter().map(|x| x.to_bits()));
    }
    let bad = report("water", &input, &out, &cpu);
    assert_eq!(bad, 0, "GPU water step differs from the generated Rust");
}

/// The compute entry of the sumi ink: invocation `t` reads (paper, wash, v) from words 3t .. 3t + 2
/// and writes the red, green and blue results to words 3t .. 3t + 2, with the generated
/// functions (`sumi_ink_r`, `_g`, `_b`) or the original line (`original_ink`).
const ENTRY_SUMI: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if 3u * i + 2u >= arrayLength(&input) { return; }
    let paper = bitcast<f32>(input[3u * i]);
    let wash = bitcast<f32>(input[3u * i + 1u]);
    let v = bitcast<f32>(input[3u * i + 2u]);
    output[3u * i] = bitcast<u32>(sumi_ink_r(paper, wash, v));
    output[3u * i + 1u] = bitcast<u32>(sumi_ink_g(paper, wash, v));
    output[3u * i + 2u] = bitcast<u32>(sumi_ink_b(paper, wash, v));
}
";

const ENTRY_SUMI_ORIGINAL: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if 3u * i + 2u >= arrayLength(&input) { return; }
    let paper = bitcast<f32>(input[3u * i]);
    let wash = bitcast<f32>(input[3u * i + 1u]);
    let v = bitcast<f32>(input[3u * i + 2u]);
    let c = original_ink(vec3(paper), vec3(wash), v);
    output[3u * i] = bitcast<u32>(c.x);
    output[3u * i + 1u] = bitcast<u32>(c.y);
    output[3u * i + 2u] = bitcast<u32>(c.z);
}
";

/// The generated sumi ink (src/sumi.wesl) on the GPU against the generated Rust (src/sumi.rs),
/// and the original line (tests/sumi_original.wgsl) on the GPU against its CPU reference (Rust
/// f32 `exp` and `ln`). Inputs: every 256th f32 bit pattern v in [0, 1] and v = 1 with
/// paper = wash = 1 (4161537 triples), and 2^20 random (paper, wash, v) in [0, 1]^3. Asserts
/// that the generated WESL equals the generated Rust bit for bit; only prints the original's
/// distances. SUMI_WESL replaces src/sumi.wesl by another file (the negative control of check.sh).
#[test]
fn sumi_on_gpu() {
    use koukan_evident_rng::sumi::{sumi_ink_b, sumi_ink_g, sumi_ink_r};
    let module = match std::env::var("SUMI_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read SUMI_WESL"),
        Err(_) => include_str!("../src/sumi.wesl").to_string(),
    };
    let original = include_str!("sumi_original.wgsl");
    let mut triples: Vec<[f32; 3]> = (0..=0x3F80_0000u32 / 256).map(|i| [1.0, 1.0, f32::from_bits(i * 256)]).collect();
    let r = words(&spread(0x7375_6d69, 3 << 19));
    let unit = |w: u32| (w >> 8) as f32 * (1.0 / 16_777_216.0);
    triples.extend(r.chunks_exact(3).map(|c| [unit(c[0]), unit(c[1]), unit(c[2])]));
    let input: Vec<u32> = triples.iter().flatten().map(|x| x.to_bits()).collect();
    let k = [(0.90f32 / 0.035f32).ln(), (0.87f32 / 0.037f32).ln(), (0.80f32 / 0.045f32).ln()];
    let gen_cpu: Vec<u32> = triples
        .iter()
        .flat_map(|&[p, w, v]| [sumi_ink_r(p, w, v), sumi_ink_g(p, w, v), sumi_ink_b(p, w, v)].map(f32::to_bits))
        .collect();
    let orig_cpu: Vec<u32> =
        triples.iter().flat_map(|&[p, w, v]| k.map(|k| (p * w * (-v * k).exp()).to_bits())).collect();
    let gpu = Gpu::new();
    let n = triples.len();
    let gen_gpu = gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{ENTRY_SUMI}"), &input, n, 3 * n);
    let orig_gpu = gpu.run(&format!("{original}\n{ENTRY_HEADER}\n{ENTRY_SUMI_ORIGINAL}"), &input, n, 3 * n);
    let bad = report("sumi", &input, &gen_gpu, &gen_cpu);
    report_ulp("sumi-original-gpu-vs-cpu", &input, &orig_gpu, &orig_cpu);
    report_ulp("sumi-generated-gpu-vs-original-gpu", &input, &gen_gpu, &orig_gpu);
    // On the sweep (paper = wash = 1), the relative error against exp(-v ln(PAPER / INK)) with
    // the decimal constants, in f64, in units of 2^-24.
    let ln_k = [(0.90f64 / 0.035).ln(), (0.87f64 / 0.037).ln(), (0.80f64 / 0.045).ln()];
    let sweep = (0x3F80_0000u32 / 256 + 1) as usize;
    let max_err = |out: &[u32]| -> f64 {
        (0..3 * sweep)
            .map(|j| {
                let r = (-f64::from(triples[j / 3][2]) * ln_k[j % 3]).exp();
                (f64::from(f32::from_bits(out[j])) - r).abs() / r * 16_777_216.0
            })
            .fold(0.0, f64::max)
    };
    println!(
        "gpu sumi-real: on the {sweep} v of the sweep, max relative error against the real number: generated (GPU) {:.4} u, original (GPU) {:.4} u",
        max_err(&gen_gpu),
        max_err(&orig_gpu)
    );
    assert_eq!(bad, 0, "GPU sumi ink differs from the generated Rust");
}

/// Speed of the generated sumi ink (src/sumi.wesl) against the original line
/// (tests/sumi_original.wgsl) on the GPU, on the random inputs of `sumi_on_gpu` (2^20 pixels):
/// the median over 31 dispatches of the time from submitting one dispatch to the end of the
/// wait, after one warm-up dispatch; the shader compilation and the upload are not timed.
/// Prints a Markdown table row. A measurement, not a check: `cargo test ... -- --ignored`.
#[test]
#[ignore = "a speed measurement; run by check.sh speed"]
fn sumi_speed_on_gpu() {
    let r = words(&spread(0x7375_6d69, 3 << 20));
    let unit = |w: u32| (w >> 8) as f32 * (1.0 / 16_777_216.0);
    let input: Vec<u32> = r.iter().map(|&w| unit(w).to_bits()).collect();
    let n = input.len() / 3;
    let gpu = Gpu::new();
    let generated = gpu.prepare(&format!("{}\n{ENTRY_HEADER}\n{ENTRY_SUMI}", include_str!("../src/sumi.wesl")), &input, n, 3 * n);
    let original = gpu.prepare(&format!("{}\n{ENTRY_HEADER}\n{ENTRY_SUMI_ORIGINAL}", include_str!("sumi_original.wgsl")), &input, n, 3 * n);
    gpu.dispatch(&generated, false);
    gpu.dispatch(&original, false);
    let (mut g, mut o) = (Vec::new(), Vec::new());
    for _ in 0..31 {
        let t = std::time::Instant::now();
        gpu.dispatch(&generated, false);
        g.push(t.elapsed());
        let t = std::time::Instant::now();
        gpu.dispatch(&original, false);
        o.push(t.elapsed());
    }
    g.sort();
    o.sort();
    let per = |d: std::time::Duration| d.as_secs_f64() * 1e9 / n as f64;
    let (g, o) = (per(g[g.len() / 2]), per(o[o.len() / 2]));
    println!("gpu speed: | sumi ink (r, g, b), {n} pixels | `fs_sumi` line (tests/sumi_original.wgsl) | {g:.3} | {o:.3} | {:.3} |", g / o);
}

/// The compute entries of the colour helpers. Each reads `IN` words per item from `input` and
/// writes `OUT` words per item to `output`: `rgb` (r, g, b) -> oklab L, a, b and luma; `lab`
/// (L, a, b) -> from_oklab r, g, b; `p` (x, y) -> hash21, value_noise; `cbrt` x -> the cube root
/// line of oklab. `{F}` is replaced by the calls of the generated module or of the original.
fn color_entry(inw: u32, outw: u32, body: &str) -> String {
    format!(
        "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{
    let i = gid.y * groups.x * 64u + gid.x;
    if {inw}u * i + {}u >= arrayLength(&input) {{ return; }}
    let x = bitcast<f32>(input[{inw}u * i]);
    let y = bitcast<f32>(input[{inw}u * i + {}u]);
    let z = bitcast<f32>(input[{inw}u * i + {}u]);
    let o = {outw}u * i;
{body}
}}
",
        inw - 1,
        1.min(inw - 1),
        2.min(inw - 1)
    )
}

const COLOR_RGB: &str = "    output[o] = bitcast<u32>(oklab_l(x, y, z));
    output[o + 1u] = bitcast<u32>(oklab_a(x, y, z));
    output[o + 2u] = bitcast<u32>(oklab_b(x, y, z));
    output[o + 3u] = bitcast<u32>(luma(x, y, z));";
const COLOR_RGB_ORIGINAL: &str = "    let c = oklab(vec3(x, y, z));
    output[o] = bitcast<u32>(c.x);
    output[o + 1u] = bitcast<u32>(c.y);
    output[o + 2u] = bitcast<u32>(c.z);
    output[o + 3u] = bitcast<u32>(luma(vec3(x, y, z)));";
const COLOR_LAB: &str = "    output[o] = bitcast<u32>(from_oklab_r(x, y, z));
    output[o + 1u] = bitcast<u32>(from_oklab_g(x, y, z));
    output[o + 2u] = bitcast<u32>(from_oklab_b(x, y, z));";
const COLOR_LAB_ORIGINAL: &str = "    let c = from_oklab(vec3(x, y, z));
    output[o] = bitcast<u32>(c.x);
    output[o + 1u] = bitcast<u32>(c.y);
    output[o + 2u] = bitcast<u32>(c.z);";
const COLOR_P: &str = "    output[o] = bitcast<u32>(hash21(x, y));
    output[o + 1u] = bitcast<u32>(value_noise(x, y));";
const COLOR_P_ORIGINAL: &str = "    output[o] = bitcast<u32>(hash21(vec2(x, y)));
    output[o + 1u] = bitcast<u32>(value_noise(vec2(x, y)));";
const COLOR_CBRT: &str = "    output[o] = bitcast<u32>(oklab_cbrt(x));";
const COLOR_CBRT_ORIGINAL: &str = "    output[o] = bitcast<u32>(pow(max(vec3(x), vec3(0.0)), vec3(1.0 / 3.0)).x);";

/// The inputs of the four colour kernels: the sRGB grid `k / 127` (128^3 colours), the Lab box
/// of tests/color.rs at 128 values per axis, the points `(i / 8, j / 8)` for `i, j` in
/// `-1024 .. 1023`, and every 256th `f32` bit pattern from `+0` below `+inf` with the edges
/// `-0`, `-1`, `+inf`, NaN.
fn color_inputs() -> [Vec<f32>; 4] {
    let rgb: Vec<f32> = (0..1u32 << 21)
        .flat_map(|i| [(i >> 14) as f32 / 127.0, ((i >> 7) & 127) as f32 / 127.0, (i & 127) as f32 / 127.0])
        .collect();
    let t = |k: u32, lo: f64, hi: f64| (lo + (hi - lo) * f64::from(k) / 127.0) as f32;
    let lab: Vec<f32> =
        (0..1u32 << 21).flat_map(|i| [t(i >> 14, 0.0, 1.0), t((i >> 7) & 127, -0.24, 0.28), t(i & 127, -0.32, 0.20)]).collect();
    let p: Vec<f32> =
        (0..1u32 << 22).flat_map(|i| [((i >> 11) as f32 - 1024.0) / 8.0, ((i & 2047) as f32 - 1024.0) / 8.0]).collect();
    let mut cbrt: Vec<f32> = (0..0x7F80_0000u32 / 256).map(|i| f32::from_bits(i * 256)).collect();
    cbrt.extend([-0.0, -1.0, f32::INFINITY, f32::NAN]);
    [rgb, lab, p, cbrt]
}

/// The generated colour helpers on the CPU, in the output layout of the kernels.
fn color_cpu(k: usize, x: &[f32]) -> Vec<f32> {
    use koukan_evident_rng::color::*;
    match k {
        0 => x.chunks_exact(3).flat_map(|c| [oklab_l(c[0], c[1], c[2]), oklab_a(c[0], c[1], c[2]), oklab_b(c[0], c[1], c[2]), luma(c[0], c[1], c[2])]).collect(),
        1 => x.chunks_exact(3).flat_map(|c| [from_oklab_r(c[0], c[1], c[2]), from_oklab_g(c[0], c[1], c[2]), from_oklab_b(c[0], c[1], c[2])]).collect(),
        2 => x.chunks_exact(2).flat_map(|c| [hash21(c[0], c[1]), value_noise(c[0], c[1])]).collect(),
        _ => x.iter().map(|&v| oklab_cbrt(v)).collect(),
    }
}

/// The CPU reading of the original (tests/common/color_reading.rs), in the same layout.
fn color_original_cpu(k: usize, x: &[f32]) -> Vec<f32> {
    match k {
        0 => x.chunks_exact(3).flat_map(|c| { let o = orig::oklab([c[0], c[1], c[2]]); [o[0], o[1], o[2], orig::luma([c[0], c[1], c[2]])] }).collect(),
        1 => x.chunks_exact(3).flat_map(|c| orig::from_oklab([c[0], c[1], c[2]])).collect(),
        2 => x.chunks_exact(2).flat_map(|c| [orig::hash21([c[0], c[1]]), orig::value_noise([c[0], c[1]])]).collect(),
        _ => x.iter().map(|&v| orig::pow_third(v)).collect(),
    }
}

#[path = "common/color_reading.rs"]
mod orig;

const COLOR_KERNELS: [(&str, u32, u32, &str, &str, [&str; 4]); 4] = [
    ("rgb", 3, 4, COLOR_RGB, COLOR_RGB_ORIGINAL, ["oklab_l", "oklab_a", "oklab_b", "luma"]),
    ("lab", 3, 3, COLOR_LAB, COLOR_LAB_ORIGINAL, ["from_oklab_r", "from_oklab_g", "from_oklab_b", ""]),
    ("p", 2, 2, COLOR_P, COLOR_P_ORIGINAL, ["hash21", "value_noise", "", ""]),
    ("cbrt", 1, 1, COLOR_CBRT, COLOR_CBRT_ORIGINAL, ["oklab_cbrt", "", "", ""]),
];

/// One comparison of two result arrays, per output function: words, mismatched words (NaN in
/// both counts as equal), the largest ULP distance (`u32::MAX` when a mismatched pair differs in
/// sign or is not finite, so that such a pair fails a ULP tolerance), and the largest absolute
/// difference. Prints one line per function and returns the stats.
fn report_color(what: &str, outw: usize, names: &[&str; 4], a: &[f32], b: &[f32]) -> Vec<(usize, u32, f64)> {
    let mut out = Vec::new();
    for (j, name) in names.iter().enumerate().take(outw) {
        let (mut n, mut bad, mut ulp, mut abs, mut nan) = (0usize, 0usize, 0u32, 0f64, 0usize);
        for (x, y) in a.iter().skip(j).step_by(outw).zip(b.iter().skip(j).step_by(outw)) {
            n += 1;
            if x.is_nan() && y.is_nan() {
                nan += 1;
                continue;
            }
            if x.to_bits() != y.to_bits() {
                bad += 1;
                ulp = ulp.max(if x.is_finite() && y.is_finite() && (x.is_sign_negative() == y.is_sign_negative()) {
                    x.to_bits().abs_diff(y.to_bits())
                } else {
                    u32::MAX
                });
                let d = (f64::from(*x) - f64::from(*y)).abs();
                abs = if d.is_nan() { f64::INFINITY } else { abs.max(d) };
            }
        }
        println!("gpu color {what} {name}: {n} words, {bad} mismatched, max {ulp} ULP, max abs {abs:.3e}, NaN in both {nan}");
        out.push((bad, ulp, abs));
    }
    out
}

/// The largest error against the real numbers (`f64`) of a kernel's results: absolute for the
/// colour kernels, in ULP of the real value for the cube root (finite x > 0 only).
fn color_real_error(k: usize, x: &[f32], out: &[f32]) -> f64 {
    match k {
        0 => x.chunks_exact(3).zip(out.chunks_exact(4)).fold(0f64, |m, (c, o)| {
            let r = orig::oklab_real([c[0], c[1], c[2]]);
            let l = orig::luma_real([c[0], c[1], c[2]]);
            (0..3).map(|j| (f64::from(o[j]) - r[j]).abs()).fold(m.max((f64::from(o[3]) - l).abs()), f64::max)
        }),
        1 => x.chunks_exact(3).zip(out.chunks_exact(3)).fold(0f64, |m, (c, o)| {
            let r = orig::from_oklab_real([c[0], c[1], c[2]]);
            (0..3).map(|j| (f64::from(o[j]) - r[j]).abs()).fold(m, f64::max)
        }),
        3 => x.iter().zip(out).filter(|(v, _)| **v > 0.0 && v.is_finite()).fold(0f64, |m, (v, o)| {
            let r = f64::from(*v).cbrt();
            m.max((f64::from(*o) - r).abs() / 2f64.powi(r.log2().floor() as i32 - 23))
        }),
        _ => 0.0,
    }
}

/// The tolerated distance of the generated WESL from the generated Rust on lavapipe, per kernel
/// (`rgb`, `lab`: absolute; `p`: none; `cbrt`: ULP): the measured maxima. The cause is not
/// tested here; an experiment that is not in this repository found products with a literal
/// reassociated (GAPS.md 33).
const COLOR_GPU_TOLERANCE: [f64; 4] = [2.4e-7, 9.6e-7, 0.0, 1.0];

/// The generated colour helpers (src/color.wesl) on the GPU against the generated Rust
/// (src/color.rs), and the original (tests/color_original.wgsl) on the GPU against its CPU
/// reading, against the generated code and against the real numbers. Asserts that hash21,
/// value_noise and luma of the generated WESL equal the generated Rust bit for bit and that the
/// rest is within `COLOR_GPU_TOLERANCE`. COLOR_WESL replaces src/color.wesl by another file (the
/// negative control of check.sh).
#[test]
fn color_on_gpu() {
    let module = match std::env::var("COLOR_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read COLOR_WESL"),
        Err(_) => include_str!("../src/color.wesl").to_string(),
    };
    let original = include_str!("color_original.wgsl");
    let gpu = Gpu::new();
    let inputs = color_inputs();
    let mut failed = Vec::new();
    for (k, (name, inw, outw, body, body_orig, names)) in COLOR_KERNELS.iter().enumerate() {
        let x = &inputs[k];
        let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
        let n = x.len() / *inw as usize;
        let words = n * *outw as usize;
        let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
        let gen_gpu = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{}", color_entry(*inw, *outw, body)), &input, n, words));
        let orig_gpu = f(gpu.run(&format!("{original}\n{ENTRY_HEADER}\n{}", color_entry(*inw, *outw, body_orig)), &input, n, words));
        let gen_cpu = color_cpu(k, x);
        let orig_cpu = color_original_cpu(k, x);
        let o = *outw as usize;
        let stats = report_color(&format!("{name} generated-gpu-vs-cpu"), o, names, &gen_gpu, &gen_cpu);
        let bad: usize = stats.iter().map(|s| s.0).sum();
        println!("gpu color-{name}: {words} words, {bad} mismatched");
        report_color(&format!("{name} original-gpu-vs-cpu"), o, names, &orig_gpu, &orig_cpu);
        report_color(&format!("{name} generated-gpu-vs-original-gpu"), o, names, &gen_gpu, &orig_gpu);
        if k != 2 {
            println!(
                "gpu color {name} real: max error against the real numbers ({}): generated GPU {:.4e}, original GPU {:.4e}, generated CPU {:.4e}, original CPU {:.4e}",
                if k == 3 { "ULP, finite x > 0" } else { "absolute" },
                color_real_error(k, x, &gen_gpu),
                color_real_error(k, x, &orig_gpu),
                color_real_error(k, x, &gen_cpu),
                color_real_error(k, x, &orig_cpu)
            );
        }
        if k == 3 {
            let normal: Vec<usize> = (0..x.len()).filter(|&j| x[j].is_normal() && x[j] > 0.0).collect();
            let pick = |v: &[f32]| -> Vec<f32> { normal.iter().map(|&j| v[j]).collect() };
            let xs = pick(x);
            println!(
                "gpu color cbrt real normal: on the {} normal x > 0: generated GPU {:.4} ULP, original GPU {:.4} ULP, original CPU {:.4} ULP",
                xs.len(),
                color_real_error(3, &xs, &pick(&gen_gpu)),
                color_real_error(3, &xs, &pick(&orig_gpu)),
                color_real_error(3, &xs, &pick(&orig_cpu))
            );
            let sub = x.iter().zip(&orig_gpu).filter(|(v, o)| **v > 0.0 && !v.is_normal() && **o == 0.0).count();
            println!("gpu color cbrt subnormal: original GPU returns 0 on {sub} of the {} subnormal x > 0", x.iter().filter(|v| **v > 0.0 && !v.is_normal()).count());
            for (j, v) in x.iter().enumerate().skip(x.len() - 4) {
                println!("gpu color cbrt edge: x = {v:?}: generated GPU {:?}, CPU {:?}; original GPU {:?}, CPU {:?}", gen_gpu[j], gen_cpu[j], orig_gpu[j], orig_cpu[j]);
            }
        }
        let tol = COLOR_GPU_TOLERANCE[k];
        for (j, (b, ulp, abs)) in stats.iter().enumerate() {
            let exact = k == 2 || (k == 0 && j == 3);
            let ok = if exact { *b == 0 } else if k == 3 { f64::from(*ulp) <= tol } else { *abs <= tol };
            if !ok {
                failed.push(names[j]);
            }
        }
    }
    assert!(failed.is_empty(), "GPU colour helpers beyond the tolerance from the generated Rust: {failed:?}");
}

/// Speed of the generated colour helpers against the original on the GPU, per kernel of
/// `color_on_gpu` (its inputs), as for `sumi_speed_on_gpu`. Prints Markdown table rows.
#[test]
#[ignore = "a speed measurement; run by check.sh speed"]
fn color_speed_on_gpu() {
    let gpu = Gpu::new();
    let inputs = color_inputs();
    for (k, (name, inw, outw, body, body_orig, names)) in COLOR_KERNELS.iter().enumerate() {
        let input: Vec<u32> = inputs[k].iter().map(|v| v.to_bits()).collect();
        let n = input.len() / *inw as usize;
        let words = n * *outw as usize;
        let generated = gpu.prepare(&format!("{}\n{ENTRY_HEADER}\n{}", include_str!("../src/color.wesl"), color_entry(*inw, *outw, body)), &input, n, words);
        let original = gpu.prepare(&format!("{}\n{ENTRY_HEADER}\n{}", include_str!("color_original.wgsl"), color_entry(*inw, *outw, body_orig)), &input, n, words);
        gpu.dispatch(&generated, false);
        gpu.dispatch(&original, false);
        let (mut g, mut o) = (Vec::new(), Vec::new());
        for _ in 0..31 {
            let t = std::time::Instant::now();
            gpu.dispatch(&generated, false);
            g.push(t.elapsed());
            let t = std::time::Instant::now();
            gpu.dispatch(&original, false);
            o.push(t.elapsed());
        }
        g.sort();
        o.sort();
        let per = |d: std::time::Duration| d.as_secs_f64() * 1e9 / n as f64;
        let (g, o) = (per(g[g.len() / 2]), per(o[o.len() / 2]));
        let what = names.iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
        println!("gpu speed: | colour `{name}` ({what}), {n} items | tests/color_original.wgsl | {g:.3} | {o:.3} | {:.3} |", g / o);
    }
}

/// One comparison of two result arrays laid out `names.len()` words per item, per name: words,
/// mismatched words (NaN in both counts as equal), the largest ULP distance (`u32::MAX` when a
/// mismatched pair differs in sign or is not finite) and the largest absolute difference. Prints
/// one line per name and returns the stats.
fn report_named(what: &str, names: &[&str], a: &[f32], b: &[f32]) -> Vec<(usize, u32, f64)> {
    assert_eq!(a.len(), b.len());
    let k = names.len();
    names
        .iter()
        .enumerate()
        .map(|(j, name)| {
            let (mut n, mut bad, mut ulp, mut abs) = (0usize, 0usize, 0u32, 0f64);
            for (x, y) in a.iter().skip(j).step_by(k).zip(b.iter().skip(j).step_by(k)) {
                n += 1;
                if (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits() {
                    continue;
                }
                bad += 1;
                ulp = ulp.max(if x.is_finite() && y.is_finite() && x.is_sign_negative() == y.is_sign_negative() {
                    x.to_bits().abs_diff(y.to_bits())
                } else {
                    u32::MAX
                });
                let d = (f64::from(*x) - f64::from(*y)).abs();
                abs = if d.is_nan() { f64::INFINITY } else { abs.max(d) };
            }
            println!("gpu {what} {name}: {n} words, {bad} mismatched, max {ulp} ULP, max abs {abs:.3e}");
            (bad, ulp, abs)
        })
        .collect()
}

/// The compute entry of the brush stroke: item `i` reads (t, speed, wide, half_len) from words
/// 4i .. 4i + 3 and writes `cv_stroke_lift(speed)` and `cv_stroke_width(t, speed, wide, half_len)`
/// to words 2i, 2i + 1. The generated module and the original have the same function names.
const BRUSH_ENTRY: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if 4u * i + 3u >= arrayLength(&input) { return; }
    let t = bitcast<f32>(input[4u * i]);
    let speed = bitcast<f32>(input[4u * i + 1u]);
    let wide = bitcast<f32>(input[4u * i + 2u]);
    let half_len = bitcast<f32>(input[4u * i + 3u]);
    output[2u * i] = bitcast<u32>(cv_stroke_lift(speed));
    output[2u * i + 1u] = bitcast<u32>(cv_stroke_width(t, speed, wide, half_len));
}
";

#[path = "common/brush_reading.rs"]
mod brush_orig;

/// The inputs of the brush kernel: the grid t in [-1.5, 1.5] by 1/64, speed by 1/8, five widths
/// and five half lengths (43,425); 2^20 random (t, speed, wide, half_len) in [-1.5, 1.5) x [0, 1)
/// x [0, 4)^2; every 1024th f32 bit pattern of t with (speed, wide, half_len) = (0.5, 1, 2).
fn brush_inputs() -> Vec<f32> {
    let mut v = Vec::new();
    for i in 0..=192 {
        for s in 0..=8 {
            for w in [0.0, 0.1, 1.0, 2.0, 20.0] {
                for h in [0.0, 0.01, 1.0, 4.0, 30.0] {
                    v.extend([(i as f32 - 96.0) / 64.0, s as f32 / 8.0, w, h]);
                }
            }
        }
    }
    let r = spread(0xB5_0D_5EED, 1 << 20);
    for x in r {
        let u = |k: u32| ((x >> (16 * k)) & 0xFFFF) as f32 / 65536.0;
        v.extend([3.0 * u(0) - 1.5, u(1), 4.0 * u(2), 4.0 * u(3)]);
    }
    for b in (0..u64::from(u32::MAX) + 1).step_by(1024) {
        v.extend([f32::from_bits(b as u32), 0.5, 1.0, 2.0]);
    }
    v
}

/// The tolerated distance in ULP of the generated brush WESL from the generated Rust on
/// lavapipe (brush-manifest.json cpu_gpu_measured), per function: the measured maxima (a
/// measurement on these inputs, not a bound).
const BRUSH_GPU_TOLERANCE: [u32; 2] = [0, 0];

/// The generated brush stroke (src/brush.wesl) on the GPU against the generated Rust
/// (src/brush.rs), and the original (tests/brush_original.wgsl) on the GPU against its CPU reading
/// (pow as Rust's powf) and against the generated code. Asserts that the generated WESL is within
/// `BRUSH_GPU_TOLERANCE` of the generated Rust; only prints the rest. BRUSH_WESL replaces
/// src/brush.wesl by another file (the negative control of check.sh).
#[test]
fn brush_on_gpu() {
    let module = match std::env::var("BRUSH_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read BRUSH_WESL"),
        Err(_) => include_str!("../src/brush.wesl").to_string(),
    };
    let gpu = Gpu::new();
    let x = brush_inputs();
    let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
    let n = x.len() / 4;
    let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
    let gen_gpu = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{BRUSH_ENTRY}"), &input, n, 2 * n));
    let orig_gpu = f(gpu.run(&format!("{}\n{ENTRY_HEADER}\n{BRUSH_ENTRY}", include_str!("brush_original.wgsl")), &input, n, 2 * n));
    let gen_cpu: Vec<f32> = x
        .chunks_exact(4)
        .flat_map(|c| [koukan_evident_rng::brush::cv_stroke_lift(c[1]), koukan_evident_rng::brush::cv_stroke_width(c[0], c[1], c[2], c[3])])
        .collect();
    let orig_cpu: Vec<f32> =
        x.chunks_exact(4).flat_map(|c| [brush_orig::cv_stroke_lift(c[1]), brush_orig::cv_stroke_width(c[0], c[1], c[2], c[3])]).collect();
    let names = ["cv_stroke_lift", "cv_stroke_width"];
    let stats = report_named("brush generated-gpu-vs-cpu", &names, &gen_gpu, &gen_cpu);
    report_named("brush original-gpu-vs-cpu", &names, &orig_gpu, &orig_cpu);
    report_named("brush generated-gpu-vs-original-gpu", &names, &gen_gpu, &orig_gpu);
    let failed: Vec<&str> = stats.iter().zip(BRUSH_GPU_TOLERANCE).zip(names).filter(|((s, t), _)| s.1 > *t).map(|(_, j)| j).collect();
    assert!(failed.is_empty(), "GPU brush beyond the tolerance from the generated Rust: {failed:?}");
}

/// Speed of the generated brush stroke against the original on the GPU, on the inputs of
/// `brush_on_gpu`, as for `sumi_speed_on_gpu`. Prints a Markdown table row.
#[test]
#[ignore = "a speed measurement; run by check.sh speed"]
fn brush_speed_on_gpu() {
    let gpu = Gpu::new();
    let input: Vec<u32> = brush_inputs().iter().map(|v| v.to_bits()).collect();
    let n = input.len() / 4;
    let generated = gpu.prepare(&format!("{}\n{ENTRY_HEADER}\n{BRUSH_ENTRY}", include_str!("../src/brush.wesl")), &input, n, 2 * n);
    let original = gpu.prepare(&format!("{}\n{ENTRY_HEADER}\n{BRUSH_ENTRY}", include_str!("brush_original.wgsl")), &input, n, 2 * n);
    gpu.dispatch(&generated, false);
    gpu.dispatch(&original, false);
    let (mut g, mut o) = (Vec::new(), Vec::new());
    for _ in 0..31 {
        let t = std::time::Instant::now();
        gpu.dispatch(&generated, false);
        g.push(t.elapsed());
        let t = std::time::Instant::now();
        gpu.dispatch(&original, false);
        o.push(t.elapsed());
    }
    g.sort();
    o.sort();
    let per = |d: std::time::Duration| d.as_secs_f64() * 1e9 / n as f64;
    let (g, o) = (per(g[g.len() / 2]), per(o[o.len() / 2]));
    println!("gpu speed: | brush stroke (cv_stroke_lift, cv_stroke_width), {n} items | tests/brush_original.wgsl | {g:.3} | {o:.3} | {:.3} |", g / o);
}

/// The compute entries of the colour grading: `t` -> the 9 entries of grading_in, white_balance
/// and grading_out (27 words, row by row); and (mid_point, roundness, feather, width, height) -> the
/// three vignette parameters.
fn grading_entry() -> String {
    let mut body = String::new();
    for (k, f) in ["grading_in", "white_balance", "grading_out"].iter().enumerate() {
        for i in 0..3 {
            for j in 0..3 {
                let arg = if *f == "grading_out" { "" } else { "t" };
                body += &format!("    output[27u * i + {}u] = bitcast<u32>({f}_{i}{j}({arg}));\n", 9 * k + 3 * i + j);
            }
        }
    }
    format!(
        "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= arrayLength(&input) {{ return; }}
    let t = bitcast<f32>(input[i]);
{body}}}
"
    )
}

const VIGNETTE_ENTRY: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if 5u * i + 4u >= arrayLength(&input) { return; }
    let m = bitcast<f32>(input[5u * i]);
    let r = bitcast<f32>(input[5u * i + 1u]);
    let f = bitcast<f32>(input[5u * i + 2u]);
    output[3u * i] = bitcast<u32>(vignette_mid_point(m, r, f));
    output[3u * i + 1u] = bitcast<u32>(vignette_radius(r, f));
    output[3u * i + 2u] = bitcast<u32>(vignette_aspect(r, input[5u * i + 3u], input[5u * i + 4u]));
}
";

/// The temperatures of `grading_on_gpu`: every 4096th f32 bit pattern in [-1, 1] (both signs), every
/// 2^20-th bit pattern of all 2^32, and the edges.
fn grading_temperatures() -> Vec<f32> {
    let mut v = Vec::new();
    for b in (0..=0x3F80_0000u32).step_by(4096) {
        v.extend([f32::from_bits(b), f32::from_bits(b | 0x8000_0000)]);
    }
    v.extend((0..4096u32).map(|i| f32::from_bits(i << 20 | 0x5678)));
    v.extend([1.0, -1.0, f32::INFINITY, f32::NEG_INFINITY, f32::NAN]);
    v
}

/// 2^20 random vignette inputs: mid_point, roundness, feather in [-0.5, 1.5), width and height in
/// [0, 16384).
fn vignette_inputs() -> Vec<u32> {
    spread(0x7161_E77E, 1 << 20)
        .into_iter()
        .flat_map(|x| {
            let u = |k: u32| (((x >> (16 * k)) & 0xFFFF) as f32 / 65536.0 * 2.0 - 0.5).to_bits();
            [u(0), u(1), u(2), ((x >> 48) & 0x3FFF) as u32, ((x >> 34) & 0x3FFF) as u32]
        })
        .collect()
}

/// The tolerated distance of the generated grading WESL from the generated Rust on lavapipe
/// (grading-manifest.json cpu_gpu_measured), the measured maxima rounded up: the absolute
/// difference of a matrix entry (1.606e-6 measured), the absolute difference of
/// `vignette_aspect` (1.953e-3 measured, one ULP of 16384) and the ULP distance of
/// `vignette_mid_point` and `vignette_radius` (0 measured: no mismatch, since a mismatch of
/// two finite values of one sign is at least 1 ULP and any other mismatch counts as `u32::MAX`).
/// The entries of `grading_out` must also have no mismatch. A measurement on these inputs, not a
/// bound. Where lavapipe departs from one rounding per operation is not isolated (fused
/// multiply-add or reassociation of the sums of products, GAPS.md).
const GRADING_GPU_TOLERANCE: (f64, f64, u32) = (1.7e-6, 2.0e-3, 0);

/// The generated colour grading (src/grading.wesl) on the GPU against the generated Rust
/// (src/grading.rs), which tests/grading.rs finds equal to the original on the CPU. There is no
/// GPU original. Asserts the tolerance `GRADING_GPU_TOLERANCE`, and that `grading_out` equals the
/// generated Rust bit for bit. GRADING_WESL replaces
/// src/grading.wesl by another file (the negative control of check.sh).
#[test]
fn grading_on_gpu() {
    use koukan_evident_rng::grading as g;
    let module = match std::env::var("GRADING_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read GRADING_WESL"),
        Err(_) => include_str!("../src/grading.wesl").to_string(),
    };
    let gpu = Gpu::new();
    let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
    let ts = grading_temperatures();
    let input: Vec<u32> = ts.iter().map(|v| v.to_bits()).collect();
    let gpu_m = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{}", grading_entry()), &input, ts.len(), 27 * ts.len()));
    let gi: [[fn(f32) -> f32; 3]; 3] = [
        [g::grading_in_00, g::grading_in_01, g::grading_in_02],
        [g::grading_in_10, g::grading_in_11, g::grading_in_12],
        [g::grading_in_20, g::grading_in_21, g::grading_in_22],
    ];
    let wb: [[fn(f32) -> f32; 3]; 3] = [
        [g::white_balance_00, g::white_balance_01, g::white_balance_02],
        [g::white_balance_10, g::white_balance_11, g::white_balance_12],
        [g::white_balance_20, g::white_balance_21, g::white_balance_22],
    ];
    let go: [[fn() -> f32; 3]; 3] = [
        [g::grading_out_00, g::grading_out_01, g::grading_out_02],
        [g::grading_out_10, g::grading_out_11, g::grading_out_12],
        [g::grading_out_20, g::grading_out_21, g::grading_out_22],
    ];
    let cpu_m: Vec<f32> = ts
        .iter()
        .flat_map(|&t| {
            let mut o = Vec::with_capacity(27);
            for i in 0..3 {
                for j in 0..3 {
                    o.push(gi[i][j](t));
                }
            }
            for i in 0..3 {
                for j in 0..3 {
                    o.push(wb[i][j](t));
                }
            }
            for row in &go {
                for h in row {
                    o.push(h());
                }
            }
            o
        })
        .collect();
    let names: Vec<String> = ["grading_in", "white_balance", "grading_out"]
        .iter()
        .flat_map(|f| (0..9).map(move |k| format!("{f}_{}{}", k / 3, k % 3)))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let stats = report_named("grading generated-gpu-vs-cpu", &names, &gpu_m, &cpu_m);
    let vin = vignette_inputs();
    let n = vin.len() / 5;
    let gpu_v = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{VIGNETTE_ENTRY}"), &vin, n, 3 * n));
    let cpu_v: Vec<f32> = vin
        .chunks_exact(5)
        .flat_map(|c| {
            let (m, r, fe) = (f32::from_bits(c[0]), f32::from_bits(c[1]), f32::from_bits(c[2]));
            [g::vignette_mid_point(m, r, fe), g::vignette_radius(r, fe), g::vignette_aspect(r, c[3], c[4])]
        })
        .collect();
    let vstats = report_named("grading generated-gpu-vs-cpu", &["vignette_mid_point", "vignette_radius", "vignette_aspect"], &gpu_v, &cpu_v);
    let bad: usize = stats.iter().chain(&vstats).map(|s| s.0).sum();
    println!("gpu grading: {} words, {bad} mismatched", gpu_m.len() + gpu_v.len());
    let mut failed: Vec<&str> = stats
        .iter()
        .zip(&names)
        .filter(|(s, n)| s.2 > GRADING_GPU_TOLERANCE.0 || (n.starts_with("grading_out_") && s.0 > 0))
        .map(|(_, n)| *n)
        .collect();
    if vstats[0].1 > GRADING_GPU_TOLERANCE.2 {
        failed.push("vignette_mid_point");
    }
    if vstats[1].1 > GRADING_GPU_TOLERANCE.2 {
        failed.push("vignette_radius");
    }
    if vstats[2].2 > GRADING_GPU_TOLERANCE.1 {
        failed.push("vignette_aspect");
    }
    assert!(failed.is_empty(), "GPU grading beyond the tolerance from the generated Rust: {failed:?}");
}

/// The compute entry of a stroke-mark kernel: item `i` reads `inw` arguments `a0, a1, ...` from
/// words `inw i ..` and writes `outw` words from word `outw i` (`o`); `body` calls the functions.
fn marks_entry(inw: u32, outw: u32, body: &str) -> String {
    let args: String = (0..inw).map(|j| format!("    let a{j} = bitcast<f32>(input[{inw}u * i + {j}u]);\n")).collect();
    format!(
        "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{
    let i = gid.y * groups.x * 64u + gid.x;
    if {inw}u * i + {}u >= arrayLength(&input) {{ return; }}
{args}    let o = {outw}u * i;
{body}
}}
",
        inw - 1
    )
}

/// `cv_stroke_paint` of the generated parts in WGSL, with the GPU's `pow` and `sin`.
const MARKS_PAINT_WGSL: &str = "cv_stroke_paint_compose(a0, cv_stroke_paint_along(a1), a2, a4, a5, a7, pow(cv_stroke_paint_along(a1), cv_stroke_paint_exponent(a2)), sin(cv_stroke_paint_phase(a3, a5, a6)), cv_stroke_paint_start_heap(cv_stroke_paint_along(a1)), cv_stroke_paint_end_heap(cv_stroke_paint_along(a1), a2))";

/// The stroke-mark kernels: name, words in, generated body and names of its outputs, original
/// body and names of its outputs. The paint kernel reads (a, t, speed, v, u, wide, h2, h3) and,
/// as a8 and a9, `rise` and `wave` computed on the CPU from the generated Rust, so that its
/// `cv_stroke_paint_compose` is compared without the GPU's `pow` and `sin`; `paint_gpu_builtins`
/// is the whole composition with the GPU's `pow` and `sin`.
const MARKS_KERNELS: [(&str, u32, &str, &[&str], &str); 4] = [
    ("bend", 4, "    output[o] = bitcast<u32>(cv_stroke_bend(a0, a1, a2, a3));", &["cv_stroke_bend"], "    output[o] = bitcast<u32>(cv_stroke_bend(a0, a1, a2, a3));"),
    ("split", 6, "    output[o] = bitcast<u32>(cv_stroke_split(a0, a1, a2, a3, a4, a5));", &["cv_stroke_split"], "    output[o] = bitcast<u32>(cv_stroke_split(a0, a1, a2, a3, a4, a5));"),
    (
        "outline",
        8,
        "    output[o] = bitcast<u32>(cv_stroke_outline(a0, a1, a2, a3, a4, a5, a6, a7));",
        &["cv_stroke_outline"],
        "    output[o] = bitcast<u32>(cv_stroke_outline(a0, a1, a2, a3, a4, a5, a6, a7));",
    ),
    (
        "paint",
        10,
        "    let along = cv_stroke_paint_along(a1);
    output[o] = bitcast<u32>(along);
    output[o + 1u] = bitcast<u32>(cv_stroke_paint_exponent(a2));
    output[o + 2u] = bitcast<u32>(cv_stroke_paint_start_heap(along));
    output[o + 3u] = bitcast<u32>(cv_stroke_paint_end_heap(along, a2));
    output[o + 4u] = bitcast<u32>(cv_stroke_paint_phase(a3, a5, a6));
    output[o + 5u] = bitcast<u32>(cv_stroke_paint_compose(a0, along, a2, a4, a5, a7, a8, a9, cv_stroke_paint_start_heap(along), cv_stroke_paint_end_heap(along, a2)));
    output[o + 6u] = bitcast<u32>(PAINT);",
        &[
            "cv_stroke_paint_along",
            "cv_stroke_paint_exponent",
            "cv_stroke_paint_start_heap",
            "cv_stroke_paint_end_heap",
            "cv_stroke_paint_phase",
            "cv_stroke_paint_compose",
            "paint_gpu_builtins",
        ],
        "    output[o] = bitcast<u32>(cv_stroke_paint(a0, a1, a2, a3, a4, a5, a6, a7));",
    ),
];

/// The hand copy of the original with what it imports: tests/brush_original.wgsl
/// (`cv_stroke_lift`) and tests/color_original.wgsl (`value_noise`).
fn marks_original() -> String {
    format!("{}\n{}\n{}", include_str!("brush_original.wgsl"), include_str!("color_original.wgsl"), include_str!("marks_original.wgsl"))
}

#[path = "common/marks_reading.rs"]
mod marks_orig;
use orig as color_orig;

/// 2^20 random inputs of kernel `k`, every argument random: the ranges of tests/marks.rs (or
/// `[-64, 64)` for every 8th input), and for the paint kernel `rise` and `wave` from the generated
/// Rust.
fn marks_inputs(k: usize) -> Vec<f32> {
    const R: [&[(f32, f32)]; 4] = [
        &[(-4.0, 4.0), (-1.5, 1.5), (-4.0, 4.0), (0.0, 8.0)],
        &[(-1.5, 1.5), (-8.0, 8.0), (0.0, 8.0), (0.0, 1.0), (0.0, 1.0), (0.0, 1.0)],
        &[(-8.0, 8.0), (-8.0, 8.0), (0.0, 4.0), (-1.0, 8.0), (0.0, 1.0), (0.0, 2.0), (-2.0, 2.0), (0.0, 1.0)],
        &[(-0.5, 1.5), (-1.5, 1.5), (-0.5, 1.5), (-8.0, 8.0), (-8.0, 8.0), (0.0, 8.0), (0.0, 1.0), (0.0, 1.0)],
    ];
    let ranges = R[k];
    let words = spread(0x3A2C_5EED ^ k as u64, (1 << 20) * ranges.len());
    let mut v = Vec::new();
    for (i, w) in words.chunks_exact(ranges.len()).enumerate() {
        let a: Vec<f32> = w
            .iter()
            .zip(ranges)
            .map(|(&x, &(lo, hi))| {
                let (lo, hi) = if i % 8 == 7 { (-64.0, 64.0) } else { (lo, hi) };
                lo + (hi - lo) * ((x >> 40) as f32 / (1u64 << 24) as f32)
            })
            .collect();
        v.extend(&a);
        if k == 3 {
            use koukan_evident_rng::marks::*;
            let along = cv_stroke_paint_along(a[1]);
            v.extend([along.powf(cv_stroke_paint_exponent(a[2])), cv_stroke_paint_phase(a[3], a[5], a[6]).sin()]);
        }
    }
    v
}

/// The generated stroke marks on the CPU, in the output layout of the generated kernel `k`.
fn marks_cpu(k: usize, x: &[f32], inw: usize) -> Vec<f32> {
    use koukan_evident_rng::marks::*;
    x.chunks_exact(inw)
        .flat_map(|a| match k {
            0 => vec![cv_stroke_bend(a[0], a[1], a[2], a[3])],
            1 => vec![cv_stroke_split(a[0], a[1], a[2], a[3], a[4], a[5])],
            2 => vec![cv_stroke_outline(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7])],
            _ => {
                let along = cv_stroke_paint_along(a[1]);
                let (s, e) = (cv_stroke_paint_start_heap(along), cv_stroke_paint_end_heap(along, a[2]));
                let c = cv_stroke_paint_compose(a[0], along, a[2], a[4], a[5], a[7], a[8], a[9], s, e);
                vec![along, cv_stroke_paint_exponent(a[2]), s, e, cv_stroke_paint_phase(a[3], a[5], a[6]), c, c]
            }
        })
        .collect()
}

/// The CPU reading of the original (tests/common/marks_reading.rs, Rust's libm), one word per item.
fn marks_original_cpu(k: usize, x: &[f32], inw: usize) -> Vec<f32> {
    x.chunks_exact(inw)
        .map(|a| match k {
            0 => marks_orig::cv_stroke_bend(a[0], a[1], a[2], a[3]),
            1 => marks_orig::cv_stroke_split(a[0], a[1], a[2], a[3], a[4], a[5]),
            2 => marks_orig::cv_stroke_outline(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]),
            _ => marks_orig::cv_stroke_paint(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]),
        })
        .collect()
}

/// The tolerated distance in ULP of the generated marks WESL from the generated Rust on lavapipe
/// (marks-manifest.json cpu_gpu_measured), per generated function in the order of the kernels
/// (`paint_gpu_builtins` is not asserted): the measured maxima (a measurement on these inputs, not
/// a bound).
const MARKS_GPU_TOLERANCE: [(&str, u32); 9] = [
    ("cv_stroke_bend", 0),
    ("cv_stroke_split", 571),
    ("cv_stroke_outline", 65536),
    ("cv_stroke_paint_along", 0),
    ("cv_stroke_paint_exponent", 0),
    ("cv_stroke_paint_start_heap", 0),
    ("cv_stroke_paint_end_heap", 0),
    ("cv_stroke_paint_phase", 0),
    ("cv_stroke_paint_compose", 0),
];

/// The generated stroke marks (src/marks.wesl) on the GPU against the generated Rust
/// (src/marks.rs), and the original (tests/marks_original.wgsl) on the GPU against its CPU
/// reading and against the generated code. Asserts that every generated function is within
/// `MARKS_GPU_TOLERANCE` of the generated Rust; only prints the rest. MARKS_WESL replaces
/// src/marks.wesl by another file (the negative control of check.sh).
#[test]
fn marks_on_gpu() {
    let module = match std::env::var("MARKS_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read MARKS_WESL"),
        Err(_) => include_str!("../src/marks.wesl").to_string(),
    };
    let original = marks_original();
    let gpu = Gpu::new();
    let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
    let mut failed = Vec::new();
    for (k, (_, inw, body, names, body_orig)) in MARKS_KERNELS.iter().enumerate() {
        let x = marks_inputs(k);
        let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
        let n = x.len() / *inw as usize;
        let outw = names.len() as u32;
        let body = body.replace("PAINT", MARKS_PAINT_WGSL);
        let gen_gpu = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{}", marks_entry(*inw, outw, &body)), &input, n, n * outw as usize));
        let orig_gpu = f(gpu.run(&format!("{original}\n{ENTRY_HEADER}\n{}", marks_entry(*inw, 1, body_orig)), &input, n, n));
        let gen_cpu = marks_cpu(k, &x, *inw as usize);
        let orig_cpu = marks_original_cpu(k, &x, *inw as usize);
        let stats = report_named("marks generated-gpu-vs-cpu", names, &gen_gpu, &gen_cpu);
        report_named("marks original-gpu-vs-cpu", &[if k == 3 { "cv_stroke_paint" } else { names[0] }], &orig_gpu, &orig_cpu);
        let last = |v: &[f32]| -> Vec<f32> { v.iter().skip(outw as usize - 1).step_by(outw as usize).copied().collect() };
        report_named("marks generated-gpu-vs-original-gpu", &[names[names.len() - 1]], &last(&gen_gpu), &orig_gpu);
        report_named("marks generated-cpu-vs-original-cpu", &[names[names.len() - 1]], &last(&gen_cpu), &orig_cpu);
        for (s, fname) in stats.iter().zip(names.iter()) {
            if let Some((_, tol)) = MARKS_GPU_TOLERANCE.iter().find(|(n, _)| n == fname) {
                if s.1 > *tol {
                    failed.push(*fname);
                }
            }
        }
    }
    assert!(failed.is_empty(), "GPU marks beyond the tolerance from the generated Rust: {failed:?}");
}

/// Speed of the generated stroke marks against the original on the GPU, per kernel of
/// `marks_on_gpu` (its inputs; the generated paint as the whole composition with the GPU's `pow`
/// and `sin`), as for `sumi_speed_on_gpu`. Prints Markdown table rows.
#[test]
#[ignore = "a speed measurement; run by check.sh speed"]
fn marks_speed_on_gpu() {
    let gpu = Gpu::new();
    let original = marks_original();
    for (k, (name, inw, body, _, body_orig)) in MARKS_KERNELS.iter().enumerate() {
        let input: Vec<u32> = marks_inputs(k).iter().map(|v| v.to_bits()).collect();
        let n = input.len() / *inw as usize;
        let body = if k == 3 { format!("    output[o] = bitcast<u32>({MARKS_PAINT_WGSL});") } else { body.to_string() };
        let generated = gpu.prepare(&format!("{}\n{ENTRY_HEADER}\n{}", include_str!("../src/marks.wesl"), marks_entry(*inw, 1, &body)), &input, n, n);
        let original = gpu.prepare(&format!("{original}\n{ENTRY_HEADER}\n{}", marks_entry(*inw, 1, body_orig)), &input, n, n);
        gpu.dispatch(&generated, false);
        gpu.dispatch(&original, false);
        let (mut g, mut o) = (Vec::new(), Vec::new());
        for _ in 0..31 {
            let t = std::time::Instant::now();
            gpu.dispatch(&generated, false);
            g.push(t.elapsed());
            let t = std::time::Instant::now();
            gpu.dispatch(&original, false);
            o.push(t.elapsed());
        }
        g.sort();
        o.sort();
        let per = |d: std::time::Duration| d.as_secs_f64() * 1e9 / n as f64;
        let (g, o) = (per(g[g.len() / 2]), per(o[o.len() / 2]));
        println!("gpu speed: | stroke mark `{name}`, {n} items | tests/marks_original.wgsl | {g:.3} | {o:.3} | {:.3} |", g / o);
    }
}

/// The compute entry of the tone steps: item `i` reads (l, steps, soft) from words 3i .. 3i + 2 and
/// writes `print_steps(l, steps, soft)` to word i. The generated module and the original have the
/// same function name.
const PRINT_ENTRY: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if 3u * i + 2u >= arrayLength(&input) { return; }
    let l = bitcast<f32>(input[3u * i]);
    let steps = bitcast<f32>(input[3u * i + 1u]);
    let soft = bitcast<f32>(input[3u * i + 2u]);
    output[i] = bitcast<u32>(print_steps(l, steps, soft));
}
";

#[path = "common/print_reading.rs"]
mod print_orig;

/// The inputs of the tone steps (the ranges of tests/print.rs): `l` in [0, 1] by 1/1024 x `steps` in
/// {3, 4, 5, 6, 8} x `soft` in {0, 1/64, ..., 31/64} (164,000); 2^20 random (l, steps, soft) in
/// [0, 1) x {3, 4, 5, 6, 8} x [0, 0.5); every 1024th f32 bit pattern of `l` with (steps, soft) =
/// (5, 1/8).
fn print_inputs() -> Vec<f32> {
    let steps = [3.0f32, 4.0, 5.0, 6.0, 8.0];
    let mut v = Vec::new();
    for i in 0..=1024 {
        for n in steps {
            for k in 0..32 {
                v.extend([i as f32 / 1024.0, n, k as f32 / 64.0]);
            }
        }
    }
    for x in spread(0x7E57_57E9, 1 << 20) {
        let u = |k: u32| ((x >> (16 * k)) & 0xFFFF) as f32 / 65536.0;
        v.extend([u(0), steps[(x >> 48) as usize % 5], 0.5 * u(1)]);
    }
    for b in (0..u64::from(u32::MAX) + 1).step_by(1024) {
        v.extend([f32::from_bits(b as u32), 5.0, 0.125]);
    }
    v
}

/// The tolerated distance in ULP of the generated tone steps on lavapipe from the generated Rust
/// (print-manifest.json cpu_gpu_measured): the measured maximum (a measurement on these inputs, not
/// a bound).
const PRINT_GPU_TOLERANCE: u32 = 0;

/// The generated tone steps (src/print.wesl) on the GPU against the generated Rust (src/print.rs),
/// and the original (tests/print_original.wgsl) on the GPU against its CPU reading and against the
/// generated code. Asserts that the generated WESL is within `PRINT_GPU_TOLERANCE` of the generated
/// Rust; only prints the rest. PRINT_WESL replaces src/print.wesl by another file (the negative
/// control of check.sh).
#[test]
fn print_on_gpu() {
    let module = match std::env::var("PRINT_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read PRINT_WESL"),
        Err(_) => include_str!("../src/print.wesl").to_string(),
    };
    let gpu = Gpu::new();
    let x = print_inputs();
    let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
    let n = x.len() / 3;
    let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
    let gen_gpu = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{PRINT_ENTRY}"), &input, n, n));
    let orig_gpu = f(gpu.run(&format!("{}\n{ENTRY_HEADER}\n{PRINT_ENTRY}", include_str!("print_original.wgsl")), &input, n, n));
    let gen_cpu: Vec<f32> = x.chunks_exact(3).map(|c| koukan_evident_rng::print::print_steps(c[0], c[1], c[2])).collect();
    let orig_cpu: Vec<f32> = x.chunks_exact(3).map(|c| print_orig::print_steps(c[0], c[1], c[2])).collect();
    let names = ["print_steps"];
    let stats = report_named("print generated-gpu-vs-cpu", &names, &gen_gpu, &gen_cpu);
    report_named("print original-gpu-vs-cpu", &names, &orig_gpu, &orig_cpu);
    report_named("print generated-gpu-vs-original-gpu", &names, &gen_gpu, &orig_gpu);
    let failed: Vec<&str> = stats.iter().zip(names).filter(|(s, _)| s.1 > PRINT_GPU_TOLERANCE).map(|(_, j)| j).collect();
    assert!(failed.is_empty(), "GPU print beyond the tolerance from the generated Rust: {failed:?}");
}

/// The tone-step modules of the study docs/research/smoothstep-edges.md, as (name, WGSL): the
/// generated module, the original, and the candidates `a2`, `b` and `c` of
/// tests/smoothstep_edges.rs, each the generated module with one change.
fn print_edge_modules() -> Vec<(&'static str, String)> {
    let generated = include_str!("../src/print.wesl");
    let change = |from: &str, to: &str| {
        assert!(generated.contains(from), "src/print.wesl no longer contains {from:?}");
        generated.replace(from, to)
    };
    let clamp = "    let u: f32 = select(select(q, 0., (q) < (0.)), 1., (1.) < (q));";
    vec![
        ("cur", generated.to_string()),
        ("original", include_str!("print_original.wgsl").to_string()),
        (
            "a2",
            change(
                "fn print_steps(l: f32, steps: f32, soft: f32) -> f32 {",
                "fn print_steps(l: f32, steps: f32, soft_in: f32) -> f32 {\n    let soft: f32 = select(soft_in, bitcast<f32>(0x33000000u), (soft_in) < (bitcast<f32>(0x33000000u)));",
            ),
        ),
        (
            "b",
            change(
                clamp,
                "    let d: f32 = (hi) - (lo);\n    let u: f32 = select(select(select(q, 0., (q) < (0.)), 1., (1.) < (q)), select(1., 0., (f) < (lo)), (d) <= (0.));",
            ),
        ),
        ("c", change(clamp, "    let u: f32 = select(0., select(1., q, (q) < (1.)), (0.) < (q));")),
    ]
}

/// The compute entry of the sweep: input (base, count, l, steps); item `i < count` writes
/// `print_steps(l, steps, bitcast<f32>(base + i))` to word i.
const PRINT_SWEEP_ENTRY: &str = "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= input[1] { return; }
    output[i] = bitcast<u32>(print_steps(bitcast<f32>(input[2]), bitcast<f32>(input[3]), bitcast<f32>(input[0] + i)));
}
";

/// Research, not a claim (docs/research/smoothstep-edges.md, predictions G1 to G3 and C2): on
/// the GPU, the generated tone steps, the original and the candidates `a2`, `b`, `c`
/// 1. at (l, steps) = (1/8, 4), where fract(s) = 1/2, on every `soft` bit pattern from 0 to
///    0x33000001 (just above 2^-25): NaN results, below and above 2^-26; the generated WESL and
///    the original against their CPU readings bit for bit; each candidate against the generated
///    WESL where that is not NaN, and its values where it is;
/// 2. on the boundary inputs of tests/print.rs (`boundary`) and `soft = +0`: the same counts;
/// 3. the median time per item over 31 dispatches on 2^20 random inputs in the tested ranges.
///
/// Asserts nothing about the results; prints `gpu edges ...` lines.
#[test]
#[ignore = "research: docs/research/smoothstep-edges.md"]
fn print_edges_on_gpu() {
    const TOP: u32 = 0x3300_0001;
    const THRESHOLD: u32 = 0x3280_0000;
    const CHUNK: u32 = 1 << 24;
    let gpu = Gpu::new();
    let modules = print_edge_modules();
    let (l, steps) = (0.125f32, 4.0f32);

    // 1. The sweep, chunk by chunk.
    let cpu_cur = |w: u32| koukan_evident_rng::print::print_steps(l, steps, f32::from_bits(w));
    let cpu_orig = |w: u32| print_orig::print_steps(l, steps, f32::from_bits(w));
    // Per module: NaN at or below THRESHOLD, NaN above, differ from the CPU reading (cur and
    // original only), differ from GPU cur where that is not NaN, (min, max) where GPU cur is NaN.
    let mut t: Vec<(u64, u64, u64, u64, f32, f32)> = vec![(0, 0, 0, 0, f32::INFINITY, f32::NEG_INFINITY); modules.len()];
    let mut base = 0u32;
    while base <= TOP {
        let count = CHUNK.min(TOP - base + 1);
        let input = [base, count, l.to_bits(), steps.to_bits()];
        let out: Vec<Vec<u32>> = modules
            .iter()
            .map(|(_, m)| gpu.run(&format!("{m}\n{ENTRY_HEADER}\n{PRINT_SWEEP_ENTRY}"), &input, count as usize, count as usize))
            .collect();
        for i in 0..count as usize {
            let w = base + i as u32;
            let cur = f32::from_bits(out[0][i]);
            for (k, o) in out.iter().enumerate() {
                let v = f32::from_bits(o[i]);
                let tk = &mut t[k];
                if v.is_nan() {
                    if w <= THRESHOLD {
                        tk.0 += 1;
                    } else {
                        tk.1 += 1;
                    }
                }
                let reading = match k {
                    0 => Some(cpu_cur(w)),
                    1 => Some(cpu_orig(w)),
                    _ => None,
                };
                if let Some(r) = reading {
                    tk.2 += u64::from(!(r.to_bits() == v.to_bits() || (r.is_nan() && v.is_nan())));
                }
                if cur.is_nan() {
                    tk.4 = tk.4.min(v);
                    tk.5 = tk.5.max(v);
                } else {
                    tk.3 += u64::from(v.to_bits() != cur.to_bits());
                }
            }
        }
        base += count;
    }
    for (k, ((name, _), x)) in modules.iter().zip(&t).enumerate() {
        println!(
            "gpu edges sweep {name}: (1/8, 4), soft bits 0 to {TOP:08x}: NaN {} at soft <= 2^-26, {} above; differ from the CPU reading {}; differ from GPU cur where cur is not NaN {}; where GPU cur is NaN: {}",
            x.0,
            x.1,
            if k < 2 { x.2.to_string() } else { "n/a".to_string() },
            x.3,
            if k == 0 { "n/a".to_string() } else { format!("[{:?}, {:?}]", x.4, x.5) }
        );
    }

    // 2. The boundary inputs of tests/print.rs, and soft = +0.
    let softs = [0u32, 0x0000_0001, 0x007F_FFFF, 0x0080_0000, THRESHOLD - 1, THRESHOLD, THRESHOLD + 1, 0x32FF_FFFF, 0x3300_0000, 0x3300_0001];
    let mut x = Vec::new();
    for &w in &softs {
        for n in [3.0f32, 4.0, 5.0, 6.0, 8.0] {
            for l in (0..=64).map(|k| k as f32 / 64.0).chain([0.1, 0.3, 0.7]) {
                x.extend([l, n, f32::from_bits(w)]);
            }
        }
    }
    let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
    let n = x.len() / 3;
    let out: Vec<Vec<u32>> = modules.iter().map(|(_, m)| gpu.run(&format!("{m}\n{ENTRY_HEADER}\n{PRINT_ENTRY}"), &input, n, n)).collect();
    for (k, (name, _)) in modules.iter().enumerate() {
        let (mut nan, mut differ_cur, mut differ_reading) = (0u64, 0u64, 0u64);
        for (i, c) in x.chunks_exact(3).enumerate() {
            let v = f32::from_bits(out[k][i]);
            let cur = f32::from_bits(out[0][i]);
            nan += u64::from(v.is_nan());
            if !cur.is_nan() {
                differ_cur += u64::from(v.to_bits() != cur.to_bits());
            }
            let r = match k {
                0 => koukan_evident_rng::print::print_steps(c[0], c[1], c[2]),
                1 => print_orig::print_steps(c[0], c[1], c[2]),
                _ => continue,
            };
            differ_reading += u64::from(!(r.to_bits() == v.to_bits() || (r.is_nan() && v.is_nan())));
        }
        let differ_reading = if k < 2 { differ_reading.to_string() } else { "n/a".to_string() };
        println!("gpu edges boundary {name}: {n} inputs, {nan} NaN, differ from GPU cur where cur is not NaN {differ_cur}, differ from the CPU reading {differ_reading}");
    }

    // 3. Speed: 2^20 random inputs in the tested ranges, as in print_inputs.
    let mut x = Vec::new();
    for v in spread(0x7E57_57E9, 1 << 20) {
        let u = |k: u32| ((v >> (16 * k)) & 0xFFFF) as f32 / 65536.0;
        x.extend([u(0), [3.0f32, 4.0, 5.0, 6.0, 8.0][(v >> 48) as usize % 5], 0.5 * u(1)]);
    }
    let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
    let n = x.len() / 3;
    let prepared: Vec<Prepared> = modules.iter().map(|(_, m)| gpu.prepare(&format!("{m}\n{ENTRY_HEADER}\n{PRINT_ENTRY}"), &input, n, n)).collect();
    for p in &prepared {
        gpu.dispatch(p, false);
    }
    let mut times: Vec<Vec<std::time::Duration>> = vec![Vec::new(); prepared.len()];
    for _ in 0..31 {
        for (p, ts) in prepared.iter().zip(&mut times) {
            let t = std::time::Instant::now();
            gpu.dispatch(p, false);
            ts.push(t.elapsed());
        }
    }
    let per: Vec<f64> = times
        .iter_mut()
        .map(|ts| {
            ts.sort();
            ts[ts.len() / 2].as_secs_f64() * 1e9 / n as f64
        })
        .collect();
    for ((name, _), p) in modules.iter().zip(&per) {
        println!("gpu edges speed {name}: {n} items, median of 31 dispatches {p:.3} ns per item, {:.3} of cur", p / per[0]);
    }
}

/// The compute entry of the pond reflection: item `i` reads (c.r, c.g, c.b, p.x, p.y, pond.x,
/// pond.y, night) from words 8i .. 8i + 7 and writes the three components to words 3i .. 3i + 2.
/// `body` holds the calls of the generated module or of the original.
fn pond_entry(body: &str) -> String {
    format!(
        "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{
    let i = gid.y * groups.x * 64u + gid.x;
    if 8u * i + 7u >= arrayLength(&input) {{ return; }}
    var a: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {{ a[k] = bitcast<f32>(input[8u * i + k]); }}
{body}
}}
"
    )
}

const POND_BODY: &str = "    output[3u * i] = bitcast<u32>(envelope_pond_r(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]));
    output[3u * i + 1u] = bitcast<u32>(envelope_pond_g(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]));
    output[3u * i + 2u] = bitcast<u32>(envelope_pond_b(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]));";
const POND_BODY_ORIGINAL: &str = "    let c = envelope_pond(vec3(a[0], a[1], a[2]), vec2(a[3], a[4]), vec2(a[5], a[6]), a[7]);
    output[3u * i] = bitcast<u32>(c.x);
    output[3u * i + 1u] = bitcast<u32>(c.y);
    output[3u * i + 2u] = bitcast<u32>(c.z);";

#[path = "common/pond_reading.rs"]
mod pond_orig;

/// The inputs of the pond reflection (the ranges of tests/pond.rs): colours on `k / 15` (16^3),
/// each with 16 combinations of p in {(0, 0), (517.25, 1033.5)}, pond.x in {0.5, 1}, pond.y in
/// {1, 24}, night in {0, 1} (65,536); and 2^20 random inputs with c in [-0.25, 1.25]^3, p in
/// [0, 4096)^2, pond.x in [0, 1], pond.y in [0.5, 64], night in [0, 1].
fn pond_inputs() -> Vec<f32> {
    let mut v = Vec::new();
    for i in 0..1u64 << 16 {
        let c = |k: u64| (k & 15) as f32 / 15.0;
        let b = |k: u32| (i >> (12 + k)) & 1 == 1;
        let (px, py) = if b(0) { (517.25, 1033.5) } else { (0.0, 0.0) };
        v.extend([
            c(i >> 8),
            c(i >> 4),
            c(i),
            px,
            py,
            if b(1) { 1.0 } else { 0.5 },
            if b(2) { 24.0 } else { 1.0 },
            if b(3) { 1.0 } else { 0.0 },
        ]);
    }
    let words = spread(0x90D_5EED, 1 << 21);
    for w in words.chunks_exact(2) {
        let u = |x: u64, k: u32| ((x >> (16 * k)) & 0xFFFF) as f32 / 65536.0;
        let (x, y) = (w[0], w[1]);
        v.extend([
            1.5 * u(x, 0) - 0.25,
            1.5 * u(x, 1) - 0.25,
            1.5 * u(x, 2) - 0.25,
            4096.0 * u(x, 3),
            4096.0 * u(y, 0),
            u(y, 1),
            0.5 + 63.5 * u(y, 2),
            u(y, 3),
        ]);
    }
    v
}

/// The tolerated absolute distance of the generated pond reflection on lavapipe from the
/// generated Rust, per component (pond-manifest.json cpu_gpu_measured): the measured maxima,
/// rounded up (a measurement on these inputs, not a bound).
const POND_GPU_TOLERANCE: f64 = 1.5e-6;

/// The generated pond reflection (src/pond.wesl) on the GPU against the generated Rust
/// (src/pond.rs), and the original (tests/pond_original.wgsl after tests/color_original.wgsl) on
/// the GPU against its CPU reading and against the generated code. Asserts that the generated
/// WESL is within `POND_GPU_TOLERANCE` of the generated Rust, with no NaN in one alone; only
/// prints the rest. POND_WESL replaces src/pond.wesl by another file (the negative control of
/// check.sh).
#[test]
fn pond_on_gpu() {
    let module = match std::env::var("POND_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read POND_WESL"),
        Err(_) => include_str!("../src/pond.wesl").to_string(),
    };
    let original = format!("{}\n{}", include_str!("color_original.wgsl"), include_str!("pond_original.wgsl"));
    let gpu = Gpu::new();
    let x = pond_inputs();
    let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
    let n = x.len() / 8;
    let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
    let gen_gpu = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{}", pond_entry(POND_BODY)), &input, n, 3 * n));
    let orig_gpu = f(gpu.run(&format!("{original}\n{ENTRY_HEADER}\n{}", pond_entry(POND_BODY_ORIGINAL)), &input, n, 3 * n));
    use koukan_evident_rng::pond::{envelope_pond_b, envelope_pond_g, envelope_pond_r};
    let gen_cpu: Vec<f32> = x
        .chunks_exact(8)
        .flat_map(|a| {
            [
                envelope_pond_r(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]),
                envelope_pond_g(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]),
                envelope_pond_b(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7]),
            ]
        })
        .collect();
    let orig_cpu: Vec<f32> =
        x.chunks_exact(8).flat_map(|a| pond_orig::envelope_pond([a[0], a[1], a[2]], [a[3], a[4]], [a[5], a[6]], a[7])).collect();
    let names = ["envelope_pond_r", "envelope_pond_g", "envelope_pond_b"];
    let stats = report_named("pond generated-gpu-vs-cpu", &names, &gen_gpu, &gen_cpu);
    report_named("pond original-gpu-vs-cpu", &names, &orig_gpu, &orig_cpu);
    report_named("pond generated-gpu-vs-original-gpu", &names, &gen_gpu, &orig_gpu);
    let failed: Vec<&str> = stats.iter().zip(names).filter(|(s, _)| !(s.2 <= POND_GPU_TOLERANCE)).map(|(_, j)| j).collect();
    assert!(failed.is_empty(), "GPU pond beyond the tolerance from the generated Rust: {failed:?}");
}

/// The compute entry of the pigment mixing: item `i` reads `inw` words from words `inw · i ..` into
/// `a` and writes `outw` words from word `outw · i`. `body` holds the calls of the generated module
/// or of the original.
fn pigment_entry(inw: u32, outw: u32, body: &str) -> String {
    format!(
        "
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{
    let i = gid.y * groups.x * 64u + gid.x;
    if {inw}u * i + {}u >= arrayLength(&input) {{ return; }}
    var a: array<f32, 7>;
    for (var k = 0u; k < {inw}u; k++) {{ a[k] = bitcast<f32>(input[{inw}u * i + k]); }}
    let o = {outw}u * i;
{body}
}}
",
        inw - 1
    )
}

const PIGMENT_KM: &str = "    output[o] = bitcast<u32>(pg_km_r(a[0], a[1], a[2], a[3], a[4], a[5], a[6]));
    output[o + 1u] = bitcast<u32>(pg_km_g(a[0], a[1], a[2], a[3], a[4], a[5], a[6]));
    output[o + 2u] = bitcast<u32>(pg_km_b(a[0], a[1], a[2], a[3], a[4], a[5], a[6]));";
const PIGMENT_KM_ORIGINAL: &str = "    let c = pg_km(vec3(a[0], a[1], a[2]), vec3(a[3], a[4], a[5]), a[6]);
    output[o] = bitcast<u32>(c.x);
    output[o + 1u] = bitcast<u32>(c.y);
    output[o + 2u] = bitcast<u32>(c.z);";
const PIGMENT_KS: &str = "    output[o] = bitcast<u32>(pg_ks(a[0]));
    output[o + 1u] = bitcast<u32>(pg_ks(a[1]));
    output[o + 2u] = bitcast<u32>(pg_ks(a[2]));";
const PIGMENT_KS_ORIGINAL: &str = "    let c = pg_ks(vec3(a[0], a[1], a[2]));
    output[o] = bitcast<u32>(c.x);
    output[o + 1u] = bitcast<u32>(c.y);
    output[o + 2u] = bitcast<u32>(c.z);";
const PIGMENT_BODY: &str = "    output[o] = bitcast<u32>(pg_body(a[0], a[3]));
    output[o + 1u] = bitcast<u32>(pg_body(a[1], a[4]));
    output[o + 2u] = bitcast<u32>(pg_body(a[2], a[5]));";
const PIGMENT_BODY_ORIGINAL: &str = "    let c = pg_body(Pigment(vec3(a[0], a[1], a[2]), vec3(a[3], a[4], a[5]), 0.0));
    output[o] = bitcast<u32>(c.x);
    output[o + 1u] = bitcast<u32>(c.y);
    output[o + 2u] = bitcast<u32>(c.z);";

#[path = "common/pigment_reading.rs"]
mod pigment_orig;

/// The inputs of the three pigment kernels (the ranges of tests/pigment.rs), each as an in-range
/// set and an edge set of NaN, ±0 and ±inf:
/// * `pg_km` (a.r, a.g, a.b, b.r, b.g, b.b, t): in range, every channel in {0, 1/2, 1, 2, 4} and `t`
///   in {0, 1/2, 1} (46,875) and 2^20 random inputs with channels in [0, 4) and `t` in [0, 1); edges,
///   every argument in {NaN, +0, -0, +inf, -inf, 1/2} (279,936);
/// * `pg_ks`, three channels per item: in range, every 1024th f32 bit pattern from +0 below +inf and
///   every bit pattern in [0.004, 0.006] and in [0.994, 0.996]; edges, NaN, ±0, ±inf and every
///   1024th negative bit pattern;
/// * `pg_body` (k.r, k.g, k.b, s.r, s.g, s.b): in range, the pairs `k` in {0, 1/64, ..., 10} x `s` in
///   {0, 1e-5}, the 513 bit patterns from 1e-4 - 256 ULP to 1e-4 + 256 ULP, and {1/16, ..., 10}
///   (641 · 675 pairs), and 2^20 random pairs with `k` in [0, 10) and `s = 10^(6 u - 5)`, three
///   pairs per item; edges, every pair of {NaN, +0, -0, +inf, -inf, 1, 1e-4}.
///
/// Returned as (in-range inputs, edge inputs) per kernel, flat, padded to whole items.
fn pigment_inputs() -> [(Vec<f32>, Vec<f32>); 3] {
    let u = |x: u64, k: u32| ((x >> (16 * k)) & 0xFFFF) as f32 / 65536.0;
    let edge6 = [f32::NAN, 0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY];
    let mut km = Vec::new();
    let cs = [0.0f32, 0.5, 1.0, 2.0, 4.0];
    for i in 0..5u32.pow(6) * 3 {
        let mut r = i;
        for _ in 0..6 {
            km.push(cs[(r % 5) as usize]);
            r /= 5;
        }
        km.push(r as f32 / 2.0);
    }
    for w in spread(0x9161_5EED, 1 << 21).chunks_exact(2) {
        km.extend([4.0 * u(w[0], 0), 4.0 * u(w[0], 1), 4.0 * u(w[0], 2), 4.0 * u(w[0], 3), 4.0 * u(w[1], 0), 4.0 * u(w[1], 1), u(w[1], 2)]);
    }
    let mut km_edge = Vec::new();
    let vals = [f32::NAN, 0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, 0.5];
    for i in 0..6u32.pow(7) {
        let mut r = i;
        for _ in 0..7 {
            km_edge.push(vals[(r % 6) as usize]);
            r /= 6;
        }
    }
    let mut ks: Vec<f32> = (0..0x7F80_0000u32 / 1024).map(|i| f32::from_bits(i * 1024)).collect();
    ks.extend((0.004f32.to_bits()..=0.006f32.to_bits()).map(f32::from_bits));
    ks.extend((0.994f32.to_bits()..=0.996f32.to_bits()).map(f32::from_bits));
    let mut ks_edge: Vec<f32> = edge6.to_vec();
    ks_edge.extend((0..0x7F80_0000u32 / 1024).map(|i| f32::from_bits(0x8000_0000 | (i * 1024))));
    let e4 = 1e-4f32.to_bits();
    let mut ss = vec![0.0f32, 1e-5];
    ss.extend((e4 - 256..=e4 + 256).map(f32::from_bits));
    ss.extend((1..=160).map(|j| j as f32 / 16.0));
    let mut pairs: Vec<[f32; 2]> = (0..=640).flat_map(|i| ss.iter().map(move |&s| [i as f32 / 64.0, s])).collect();
    pairs.extend(spread(0xB0D1_5EED, 1 << 20).into_iter().map(|x| [10.0 * u(x, 0), 10f32.powf(6.0 * u(x, 1) - 5.0)]));
    let vals_b = [f32::NAN, 0.0, -0.0, f32::INFINITY, f32::NEG_INFINITY, 1.0, 1e-4];
    let pairs_edge: Vec<[f32; 2]> = vals_b.iter().flat_map(|&k| vals_b.iter().map(move |&s| [k, s])).collect();
    let items = |p: &[[f32; 2]]| -> Vec<f32> {
        p.chunks(3).flat_map(|c| {
            let g = |j: usize, s: usize| c.get(j).map_or(1.0, |x| x[s]);
            [g(0, 0), g(1, 0), g(2, 0), g(0, 1), g(1, 1), g(2, 1)]
        }).collect()
    };
    let pad3 = |mut v: Vec<f32>| {
        while v.len() % 3 != 0 {
            v.push(0.5);
        }
        v
    };
    [(km, km_edge), (pad3(ks), pad3(ks_edge)), (items(&pairs), items(&pairs_edge))]
}

/// The generated pigment functions on the CPU, in the output layout of the kernels (`k`: 0 km,
/// 1 ks, 2 body).
fn pigment_cpu(k: usize, x: &[f32]) -> Vec<f32> {
    use koukan_evident_rng::pigment::*;
    match k {
        0 => x.chunks_exact(7).flat_map(|a| [pg_km_r(a[0], a[1], a[2], a[3], a[4], a[5], a[6]), pg_km_g(a[0], a[1], a[2], a[3], a[4], a[5], a[6]), pg_km_b(a[0], a[1], a[2], a[3], a[4], a[5], a[6])]).collect(),
        1 => x.iter().map(|&r| pg_ks(r)).collect(),
        _ => x.chunks_exact(6).flat_map(|a| [pg_body(a[0], a[3]), pg_body(a[1], a[4]), pg_body(a[2], a[5])]).collect(),
    }
}

/// The CPU reading of the original (tests/common/pigment_reading.rs), in the same layout, with
/// `inner` in place of `q * q + 2.0 * q`.
fn pigment_original_cpu(k: usize, x: &[f32], inner: fn(f32) -> f32) -> Vec<f32> {
    match k {
        0 => x.chunks_exact(7).flat_map(|a| pigment_orig::pg_km_with([a[0], a[1], a[2]], [a[3], a[4], a[5]], a[6], inner)).collect(),
        1 => x.chunks_exact(3).flat_map(|a| pigment_orig::pg_ks([a[0], a[1], a[2]])).collect(),
        _ => x.chunks_exact(6).flat_map(|a| pigment_orig::pg_body_with([a[0], a[1], a[2]], [a[3], a[4], a[5]], inner)).collect(),
    }
}

/// (kernel, words in, words out, generated body, original body, the function names of the output
/// words).
const PIGMENT_KERNELS: [(&str, u32, u32, &str, &str, &[&str]); 3] = [
    ("km", 7, 3, PIGMENT_KM, PIGMENT_KM_ORIGINAL, &["pg_km_r", "pg_km_g", "pg_km_b"]),
    ("ks", 3, 3, PIGMENT_KS, PIGMENT_KS_ORIGINAL, &["pg_ks"]),
    ("body", 6, 3, PIGMENT_BODY, PIGMENT_BODY_ORIGINAL, &["pg_body"]),
];

/// Per output word of kernel `k` (in-range inputs only), the unit in which the distance of the GPU
/// from the CPU is measured: one ULP of `1 + q` for `pg_body` (`q = k / max(s, 1e-4)`) and of
/// `1 + k` times `w` for `pg_km`, the size of a change of the subtraction `1 + q - sqrt(...)` by one
/// rounding of its operands; `pg_ks` is compared bit for bit (unit 0).
fn pigment_units(k: usize, x: &[f32]) -> Vec<f64> {
    let ulp = |v: f32| f64::from(f32::from_bits(v.to_bits() + 1) - v);
    match k {
        0 => x
            .chunks_exact(7)
            .flat_map(|a| {
                let (r, w) = pigment_orig::km_ratio([a[0], a[1], a[2]], [a[3], a[4], a[5]], a[6]);
                r.map(|q| ulp(1.0 + q) * f64::from(w))
            })
            .collect(),
        1 => vec![0.0; x.len()],
        _ => x.chunks_exact(6).flat_map(|a| [0, 1, 2].map(|j| ulp(1.0 + a[j] / brush_orig::max(a[3 + j], 1e-4)))).collect(),
    }
}

/// The largest distance of `a` from `b` in the units `u`, per name (laid out as in
/// `report_named`); infinite where a NaN is on one side alone, or where a unit is 0 and the bits
/// differ. Prints one line per name.
fn report_units(what: &str, names: &[&str], a: &[f32], b: &[f32], u: &[f64]) -> Vec<f64> {
    let k = names.len();
    names
        .iter()
        .enumerate()
        .map(|(j, name)| {
            let mut m = 0f64;
            for i in (j..a.len()).step_by(k) {
                let (x, y) = (a[i], b[i]);
                if (x.is_nan() && y.is_nan()) || x.to_bits() == y.to_bits() {
                    continue;
                }
                let d = (f64::from(x) - f64::from(y)).abs() / u[i];
                m = if d.is_nan() || u[i] == 0.0 { f64::INFINITY } else { m.max(d) };
            }
            println!("gpu {what} {name}: max {m:.3} units");
            m
        })
        .collect()
}

/// The tolerated distance of the generated pigment WESL on lavapipe from the generated Rust, on the
/// in-range inputs, per function, in the units of `pigment_units` (pigment-manifest.json
/// cpu_gpu_measured): the measured maxima (a measurement on these inputs, not a bound).
const PIGMENT_GPU_TOLERANCE: [(&str, f64); 5] = [("pg_km_r", 2.1), ("pg_km_g", 2.1), ("pg_km_b", 2.1), ("pg_ks", 0.0), ("pg_body", 2.0)];

/// The generated pigment mixing (src/pigment.wesl) on the GPU against the generated Rust
/// (src/pigment.rs), and the original (tests/pigment_original.wgsl) on the GPU against its CPU
/// reading, against the generated code, and against the CPU reading with `q * (q + 2.0)` in place
/// of `q * q + 2.0 * q`, on the in-range inputs and on the edge inputs. Asserts that on the
/// in-range inputs the generated WESL is within `PIGMENT_GPU_TOLERANCE` of the generated Rust, with
/// no NaN on one side alone; only prints the rest. PIGMENT_WESL replaces src/pigment.wesl by another
/// file (the negative control of check.sh).
#[test]
fn pigment_on_gpu() {
    let module = match std::env::var("PIGMENT_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read PIGMENT_WESL"),
        Err(_) => include_str!("../src/pigment.wesl").to_string(),
    };
    let original = include_str!("pigment_original.wgsl");
    let gpu = Gpu::new();
    let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
    let mut failed = Vec::new();
    for (k, (inputs, (name, inw, outw, body, body_orig, names))) in pigment_inputs().into_iter().zip(PIGMENT_KERNELS).enumerate() {
        for (set, x) in [("in-range", inputs.0), ("edges", inputs.1)] {
            let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
            let n = x.len() / inw as usize;
            let out = n * outw as usize;
            let gen_gpu = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{}", pigment_entry(inw, outw, body)), &input, n, out));
            let orig_gpu = f(gpu.run(&format!("{original}\n{ENTRY_HEADER}\n{}", pigment_entry(inw, outw, body_orig)), &input, n, out));
            let gen_cpu = pigment_cpu(k, &x);
            let orig_cpu = pigment_original_cpu(k, &x, pigment_orig::sum);
            let factored_cpu = pigment_original_cpu(k, &x, pigment_orig::factored);
            report_named(&format!("pigment {name} {set} generated-gpu-vs-cpu"), names, &gen_gpu, &gen_cpu);
            report_named(&format!("pigment {name} {set} original-gpu-vs-cpu"), names, &orig_gpu, &orig_cpu);
            report_named(&format!("pigment {name} {set} generated-gpu-vs-original-gpu"), names, &gen_gpu, &orig_gpu);
            report_named(&format!("pigment {name} {set} generated-gpu-vs-factored-cpu"), names, &gen_gpu, &factored_cpu);
            if set == "in-range" {
                let units = pigment_units(k, &x);
                let d = report_units(&format!("pigment {name} {set} generated-gpu-vs-cpu"), names, &gen_gpu, &gen_cpu, &units);
                for (m, j) in d.iter().zip(names.iter()) {
                    let tol = PIGMENT_GPU_TOLERANCE.iter().find(|t| t.0 == *j).unwrap().1;
                    if !(*m <= tol) {
                        failed.push(*j);
                    }
                }
            }
        }
    }
    assert!(failed.is_empty(), "GPU pigment beyond the tolerance from the generated Rust: {failed:?}");
}

const PIGMENT_KM_STABLE: &str = "    output[o] = bitcast<u32>(pg_km_stable_r(a[0], a[1], a[2], a[3], a[4], a[5], a[6]));
    output[o + 1u] = bitcast<u32>(pg_km_stable_g(a[0], a[1], a[2], a[3], a[4], a[5], a[6]));
    output[o + 2u] = bitcast<u32>(pg_km_stable_b(a[0], a[1], a[2], a[3], a[4], a[5], a[6]));";
const PIGMENT_BODY_STABLE: &str = "    output[o] = bitcast<u32>(pg_body_stable(a[0], a[3]));
    output[o + 1u] = bitcast<u32>(pg_body_stable(a[1], a[4]));
    output[o + 2u] = bitcast<u32>(pg_body_stable(a[2], a[5]));";

/// The stable pigment functions (src/pigment.wesl) on the GPU against the generated Rust, on the
/// inputs of `pigment_on_gpu` for `pg_km` and `pg_body`, and for `pg_body_stable` also on `s = 1`
/// with `k` every 256th f32 from 0 to 2^17 (in range) and every 1024th negative f32 (edges, the
/// guard). Asserts that the in-range results equal the generated Rust bit for bit (the measurement
/// on lavapipe; not a bound); prints the edge results. PIGMENT_WESL replaces src/pigment.wesl.
#[test]
fn pigment_stable_on_gpu() {
    use koukan_evident_rng::pigment::*;
    let module = match std::env::var("PIGMENT_WESL") {
        Ok(path) => std::fs::read_to_string(&path).expect("cannot read PIGMENT_WESL"),
        Err(_) => include_str!("../src/pigment.wesl").to_string(),
    };
    let gpu = Gpu::new();
    let f = |w: Vec<u32>| -> Vec<f32> { w.into_iter().map(f32::from_bits).collect() };
    let [(km, km_edge), _, (mut body, mut body_edge)] = pigment_inputs();
    let with_s1 = |ks: Vec<f32>| -> Vec<f32> {
        ks.chunks(3).flat_map(|c| [c[0], *c.get(1).unwrap_or(&1.0), *c.get(2).unwrap_or(&1.0), 1.0, 1.0, 1.0]).collect()
    };
    body.extend(with_s1((0..=0x4800_0000u32).step_by(256).map(f32::from_bits).collect()));
    body_edge.extend(with_s1((0..0x7F80_0000u32 / 1024).map(|i| f32::from_bits(0x8000_0000 | (i * 1024))).collect()));
    let km_cpu = |x: &[f32]| -> Vec<f32> {
        x.chunks_exact(7).flat_map(|a| [pg_km_stable_r(a[0], a[1], a[2], a[3], a[4], a[5], a[6]), pg_km_stable_g(a[0], a[1], a[2], a[3], a[4], a[5], a[6]), pg_km_stable_b(a[0], a[1], a[2], a[3], a[4], a[5], a[6])]).collect()
    };
    let body_cpu = |x: &[f32]| -> Vec<f32> { x.chunks_exact(6).flat_map(|a| [pg_body_stable(a[0], a[3]), pg_body_stable(a[1], a[4]), pg_body_stable(a[2], a[5])]).collect() };
    let kernels: [(&str, u32, &str, &[&str], Vec<f32>, Vec<f32>, &dyn Fn(&[f32]) -> Vec<f32>); 2] = [
        ("km", 7, PIGMENT_KM_STABLE, &["pg_km_stable_r", "pg_km_stable_g", "pg_km_stable_b"], km, km_edge, &km_cpu),
        ("body", 6, PIGMENT_BODY_STABLE, &["pg_body_stable"], body, body_edge, &body_cpu),
    ];
    let mut failed = Vec::new();
    for (name, inw, call, names, inputs, edges, cpu) in kernels {
        for (set, x) in [("in-range", inputs), ("edges", edges)] {
            let input: Vec<u32> = x.iter().map(|v| v.to_bits()).collect();
            let n = x.len() / inw as usize;
            let gen_gpu = f(gpu.run(&format!("{module}\n{ENTRY_HEADER}\n{}", pigment_entry(inw, 3, call)), &input, n, n * 3));
            let stats = report_named(&format!("pigment stable {name} {set} generated-gpu-vs-cpu"), names, &gen_gpu, &cpu(&x));
            if set == "in-range" {
                failed.extend(stats.iter().zip(names.iter()).filter(|(s, _)| s.0 != 0).map(|(_, j)| *j));
            }
        }
    }
    assert!(failed.is_empty(), "GPU stable pigment differs from the generated Rust: {failed:?}");
}
