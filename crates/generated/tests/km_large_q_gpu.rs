//! The research candidates of docs/research/km-large-q.md as WGSL on a Vulkan adapter (Mesa
//! lavapipe in that study), against the same candidates in Rust `f32` (tests/common/km_large_q.rs).
//! Written by hand; only with `--features gpu-test`, ignored by default, and run with
//! `KM_LARGE_Q_VECTORS=FILE cargo test --release --features gpu-test --test km_large_q_gpu --
//! --ignored --nocapture` on the vectors of `research/km-large-q/measure.py OUTDIR vectors FILE`.
//! Each range-switched candidate is written twice, with `select` (both forms evaluated) and with
//! `if` / `else`. Reports the results that differ from the CPU (counts per column and domain, and
//! the records for measure.py crosscheck); asserts nothing about accuracy.
#![cfg(feature = "gpu-test")]

use wgpu::util::DeviceExt;

#[path = "common/km_large_q.rs"]
mod km;

use km::*;

const FUNCTIONS: &str = "
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;

fn ca(q: f32) -> f32 { return (1.0 + q) - sqrt(q * q + 2.0 * q); }
fn cc(q: f32) -> f32 { return 1.0 / ((1.0 + q) + sqrt(q * (q + 2.0))); }
fn cd(q: f32) -> f32 { return 1.0 / ((1.0 + q) + sqrt(q) * sqrt(q + 2.0)); }
fn cf(q: f32) -> f32 { let r = 1.0 / q; let u = 2.0 / q; return r / ((1.0 + r) + sqrt(1.0 + u)); }
fn cf2(q: f32) -> f32 { let r = 1.0 / q; return r / ((1.0 + r) + sqrt(1.0 + 2.0 * r)); }
fn cp(q: f32) -> f32 { return 0.5 / (1.0 + q); }
fn cnc(q: f32) -> f32 { return 1.0 / ((1.0 + q) - sqrt(q * (q + 2.0))); }
fn guard(q: f32, y: f32) -> f32 { return select(y, sqrt(q), q < 0.0); }
";

/// The WGSL module: the functions above, one `if` and one `select` function per range-switched
/// candidate, and the kernel writing every column (column_names) of one input.
fn shader() -> String {
    let mut s = String::from(FUNCTIONS);
    let seconds = ["cf", "cf2", "cd", "cp"];
    for sec in seconds {
        s.push_str(&format!(
            "fn h_if_{sec}(q: f32, t: f32) -> f32 {{ if q < t {{ return cc(q); }} else {{ return {sec}(q); }} }}\n\
             fn h_sel_{sec}(q: f32, t: f32) -> f32 {{ return select({sec}(q), cc(q), q < t); }}\n\
             fn g_if_{sec}(q: f32, t: f32) -> f32 {{ if q < 0.0 {{ return sqrt(q); }} return h_if_{sec}(q, t); }}\n\
             fn g_sel_{sec}(q: f32, t: f32) -> f32 {{ return select(h_sel_{sec}(q, t), sqrt(q), q < 0.0); }}\n"
        ));
    }
    let ncols = column_names().len();
    s.push_str(&format!(
        "@compute @workgroup_size(64)\n\
         fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {{\n\
         let i = gid.y * groups.x * 64u + gid.x;\n\
         if i >= arrayLength(&input) {{ return; }}\n\
         let q = bitcast<f32>(input[i]);\n\
         let o = {ncols}u * i;\n"
    ));
    let mut c = 0;
    let mut put = |s: &mut String, e: &str| {
        s.push_str(&format!("output[o + {c}u] = bitcast<u32>({e});\n"));
        c += 1;
    };
    for f in ["ca", "cc", "cd", "cf", "cf2", "cp", "cnc"] {
        put(&mut s, &format!("{f}(q)"));
    }
    for f in ["cc", "cd", "cf", "cf2", "cp"] {
        put(&mut s, &format!("guard(q, {f}(q))"));
    }
    for sec in seconds {
        for e in TAU_EXP {
            let t = format!("bitcast<f32>({}u)", tau(e).to_bits());
            put(&mut s, &format!("h_if_{sec}(q, {t})"));
            put(&mut s, &format!("h_sel_{sec}(q, {t})"));
            put(&mut s, &format!("g_if_{sec}(q, {t})"));
            put(&mut s, &format!("g_sel_{sec}(q, {t})"));
        }
    }
    put(&mut s, "q * 2.0");
    put(&mut s, "q * 0.5");
    assert_eq!(c, ncols);
    s.push_str("}\n");
    s
}

const CHUNK: usize = 1 << 16;
const MAX_GROUPS_X: u32 = 1024;

fn run(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    pipeline: &wgpu::ComputePipeline,
    input: &[u32],
    ncols: usize,
) -> Vec<u32> {
    let bytes: Vec<u8> = input.iter().flat_map(|w| w.to_le_bytes()).collect();
    let input_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = (input.len() * ncols * 4) as u64;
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
    let groups = (input.len() as u32).div_ceil(64);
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
    device
        .poll(wgpu::PollType::Wait { submission_index: None, timeout: None })
        .expect("waiting for the GPU failed");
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
fn km_large_q_on_gpu() {
    let path = std::env::var("KM_LARGE_Q_VECTORS").expect("KM_LARGE_Q_VECTORS names the vectors file");
    let w = read_vectors(&path);
    let inputs: Vec<u32> = w.chunks_exact(14).map(|r| r[0]).collect();
    let tags: Vec<usize> = w.chunks_exact(14).map(|r| r[1] as usize).collect();
    let names = column_names();
    let ncols = names.len();

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("no Vulkan adapter");
    let info = adapter.get_info();
    println!("adapter: name {:?}, driver {:?}, driver info {:?}", info.name, info.driver, info.driver_info);
    let mut limits = wgpu::Limits::default();
    limits.max_storage_buffer_binding_size = 1 << 27;
    limits.max_buffer_size = 1 << 27;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: limits,
        ..Default::default()
    }))
    .expect("cannot create the device");
    let src = shader();
    if let Ok(p) = std::env::var("KM_LARGE_Q_WGSL") {
        std::fs::write(p, &src).expect("cannot write the shader");
    }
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

    let mut d = Diffs::new(ncols);
    for (c, chunk) in inputs.chunks(CHUNK).enumerate() {
        let out = run(&device, &queue, &pipeline, chunk, ncols);
        for (j, &x) in chunk.iter().enumerate() {
            let row = c * CHUNK + j;
            let q = f32::from_bits(x);
            let mut cpu = cpu_row(q);
            cpu.push((q * 2.0).to_bits());
            cpu.push((q * 0.5).to_bits());
            for k in 0..ncols {
                d.compare(row, tags[row], k, out[ncols * j + k], cpu[k]);
            }
        }
    }
    println!("rows: {}", inputs.len());
    d.report("lavapipe vs rust", &names, "KM_LARGE_Q_GPU_COUNTS", "KM_LARGE_Q_GPU_DIFFS");
}
