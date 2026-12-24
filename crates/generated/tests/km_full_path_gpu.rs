//! The full `pg_body` path `(k, s)` for A, C and CF at τ = 2^24 as WGSL on a Vulkan adapter, against
//! the same expressions in Rust `f32` (research/km-large-q/full-path-prereg.md, H7). Written by hand;
//! only with `--features gpu-test`, ignored by default, and run with
//! `cargo test --release --features gpu-test --test km_full_path_gpu -- --ignored --nocapture`.
//! A is the generated WGSL `pg_body` (src/pigment.wesl, included unchanged); C and CF are written
//! here, CF once with `if` and once with `select` (both arms evaluated). The inputs are generated
//! here (the "GPU set" of the pre-registration). Reports the differences per column and kind of
//! input; asserts only that the planted column differs.
#![cfg(feature = "gpu-test")]

use koukan_evident_rng::pigment::pg_body;
use wgpu::util::DeviceExt;

#[path = "common/km_large_q.rs"]
mod km;

use km::*;

const TAU24: f32 = 16_777_216.0;
const L_BITS: u32 = 0x38d1_b717;

const FUNCTIONS: &str = "
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;

fn qof(k: f32, s: f32) -> f32 { return k / select(s, 0.0001, s < 0.0001); }
fn cc(q: f32) -> f32 { return 1.0 / ((1.0 + q) + sqrt(q * (q + 2.0))); }
fn cf(q: f32) -> f32 { let r = 1.0 / q; let u = 2.0 / q; return r / ((1.0 + r) + sqrt(1.0 + u)); }
fn h_if(q: f32) -> f32 { if q < 16777216.0 { return cc(q); } else { return cf(q); } }
fn h_sel(q: f32) -> f32 { return select(cf(q), cc(q), q < 16777216.0); }
fn cc_planted(q: f32) -> f32 { return 1.0 / ((1.0 + q) + sqrt(q * (q + 2.0001))); }

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if 2u * i >= arrayLength(&input) { return; }
    let k = bitcast<f32>(input[2u * i]);
    let s = bitcast<f32>(input[2u * i + 1u]);
    let q = qof(k, s);
    let o = 8u * i;
    output[o] = bitcast<u32>(q);
    output[o + 1u] = bitcast<u32>(pg_body(k, s));
    output[o + 2u] = bitcast<u32>(cc(q));
    output[o + 3u] = bitcast<u32>(h_if(q));
    output[o + 4u] = bitcast<u32>(h_sel(q));
    output[o + 5u] = bitcast<u32>(cc(q));
    output[o + 6u] = bitcast<u32>(cf(q));
    output[o + 7u] = bitcast<u32>(cc_planted(q));
}
";

const COLS: [&str; 8] = ["q", "A (pg_body)", "C", "CF if", "CF select", "arm C", "arm F", "C planted (control)"];
const KINDS: [&str; 5] = ["G thinned", "near 2^24 s'", "near overflow", "random (R2)", "edge"];

fn cpu(k: f32, s: f32) -> [u32; 8] {
    let q = k / if s < 1e-4 { 1e-4 } else { s };
    [
        q.to_bits(),
        pg_body(k, s).to_bits(),
        refl_c(q).to_bits(),
        hybrid_if(q, TAU24, refl_f).to_bits(),
        hybrid_select(q, TAU24, refl_f).to_bits(),
        refl_c(q).to_bits(),
        refl_f(q).to_bits(),
        refl_c(q).to_bits(),
    ]
}

fn hash(seed: u64, i: u64) -> u64 {
    let mut z = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ i.wrapping_mul(0xd1b5_4a32_d192_ed03);
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// The inputs `(k, s, kind)`.
fn inputs() -> Vec<(f32, f32, usize)> {
    let mut v = Vec::new();
    let (lo, hi) = (1e-5f32.to_bits(), 10f32.to_bits());
    for kb in (0..=0x4120_0000u32).step_by(1 << 18) {
        for sb in (lo..=hi).step_by(1 << 15) {
            v.push((f32::from_bits(kb), f32::from_bits(sb), 0));
        }
    }
    let l = f32::from_bits(L_BITS);
    for s in [1.0f32, 3.0, l, 10.0] {
        let c = (TAU24 * s).to_bits();
        for kb in c - 4096..=c + 4096 {
            v.push((f32::from_bits(kb), s, 1));
        }
    }
    // the largest k with a finite k / L, located by search
    let mut t = 0x7f7f_ffffu32;
    while !(f32::from_bits(t) / l).is_finite() {
        t -= 1;
    }
    for kb in t - 4096..=t + 4096 {
        v.push((f32::from_bits(kb), l, 2));
    }
    for i in 0..(1u64 << 20) {
        let k = f32::from_bits((hash(13, 2 * i) % 0x7f80_0001) as u32);
        let x = hash(13, 2 * i + 1) % (2 * 0x7f80_0001);
        let s = if x <= 0x7f80_0000 { f32::from_bits(x as u32) } else { f32::from_bits(0x8000_0000 | (x - 0x7f80_0001) as u32) };
        v.push((k, s, 3));
    }
    let ks = [f32::NAN, f32::NEG_INFINITY, -1.0, -0.0, 0.0, f32::from_bits(1), 1.0, f32::MAX, f32::INFINITY];
    let ss = [f32::NAN, f32::NEG_INFINITY, -1.0, -0.0, 0.0, f32::from_bits(1), 5e-5, 1e-4, 1.0, f32::MAX, f32::INFINITY];
    for k in ks {
        for s in ss {
            v.push((k, s, 4));
        }
    }
    v
}

const CHUNK: usize = 1 << 16;
const MAX_GROUPS_X: u32 = 1024;

/// One dispatch over `pairs` (k, s interleaved); 8 result words per pair. As in km_large_q_gpu.rs.
fn run(device: &wgpu::Device, queue: &wgpu::Queue, pipeline: &wgpu::ComputePipeline, pairs: &[u32]) -> Vec<u32> {
    let bytes: Vec<u8> = pairs.iter().flat_map(|w| w.to_le_bytes()).collect();
    let input_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let n = pairs.len() / 2;
    let size = (n * 8 * 4) as u64;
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
    let groups = (n as u32).div_ceil(64);
    let (gx, gy) = if groups <= MAX_GROUPS_X { (groups, 1) } else { (MAX_GROUPS_X, groups.div_ceil(MAX_GROUPS_X)) };
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(gx, gy, 1);
    }
    encoder.copy_buffer_to_buffer(&output_buf, 0, &read_buf, 0, size);
    queue.submit([encoder.finish()]);
    let slice = read_buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("mapping the output buffer failed"));
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("waiting for the GPU failed");
    let out: Vec<u32> = slice
        .get_mapped_range()
        .expect("cannot read the output buffer")
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
        .collect();
    read_buf.unmap();
    out
}

#[test]
#[ignore]
fn full_path_on_gpu() {
    let inputs = inputs();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("no Vulkan adapter");
    let info = adapter.get_info();
    println!("adapter: name {:?}, driver {:?}, driver info {:?}, backend {:?}", info.name, info.driver, info.driver_info, info.backend);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).expect("cannot create the device");
    let src = format!("{}\n{}", include_str!("../src/pigment.wesl"), FUNCTIONS);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(src.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });
    // [column][kind] = [value differences, NaN-payload differences]
    let mut diff = [[[0u64; 2]; 5]; 8];
    let mut per_kind = [0u64; 5];
    let mut first: Vec<String> = Vec::new();
    let mut a_factored = [0u64; 2];
    let mut arm_nan = [[0u64; 2]; 2]; // [arm C, arm F][cpu, gpu]
    for chunk in inputs.chunks(CHUNK) {
        let pairs: Vec<u32> = chunk.iter().flat_map(|&(k, s, _)| [k.to_bits(), s.to_bits()]).collect();
        let out = run(&device, &queue, &pipeline, &pairs);
        for (j, &(k, s, kind)) in chunk.iter().enumerate() {
            per_kind[kind] += 1;
            let c = cpu(k, s);
            let g = &out[8 * j..8 * j + 8];
            for col in 0..8 {
                if c[col] == g[col] {
                    continue;
                }
                let nan = f32::from_bits(c[col]).is_nan() && f32::from_bits(g[col]).is_nan();
                diff[col][kind][usize::from(nan)] += 1;
                if !nan && col != 7 && first.len() < 40 {
                    first.push(format!(
                        "{} {}: k={:#010x} s={:#010x} cpu={:#010x} gpu={:#010x}",
                        COLS[col], KINDS[kind], k.to_bits(), s.to_bits(), c[col], g[col]
                    ));
                }
            }
            // the A differences, against the factored radicand q * (q + 2)
            if c[1] != g[1] && !(f32::from_bits(c[1]).is_nan() && f32::from_bits(g[1]).is_nan()) {
                let q = f32::from_bits(g[0]);
                let fact = (1.0 + q) - (q * (q + 2.0)).sqrt();
                a_factored[usize::from(fact.to_bits() == g[1] || (fact.is_nan() && f32::from_bits(g[1]).is_nan()))] += 1;
            }
            for (a, col) in [5usize, 6].iter().enumerate() {
                arm_nan[a][0] += u64::from(f32::from_bits(c[*col]).is_nan());
                arm_nan[a][1] += u64::from(f32::from_bits(g[*col]).is_nan());
            }
        }
    }
    println!("inputs per kind: {}", KINDS.iter().zip(per_kind).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    println!("| column | {} |", KINDS.join(" | "));
    println!("|---|---|---|---|---|---|");
    for col in 0..8 {
        println!(
            "| {} | {} |",
            COLS[col],
            (0..5).map(|k| format!("{} ({} NaN payload)", diff[col][k][0], diff[col][k][1])).collect::<Vec<_>>().join(" | ")
        );
    }
    println!("A differences equal to the factored form (1 + q) - sqrt(q*(q + 2)) on the GPU's q: {} of {}", a_factored[1], a_factored[0] + a_factored[1]);
    println!("NaN arms [cpu, gpu]: C {:?}, F {:?}", arm_nan[0], arm_nan[1]);
    for f in &first {
        println!("{f}");
    }
    let planted: u64 = diff[7].iter().map(|d| d[0]).sum();
    assert!(planted > 0, "the planted column must differ");
}
