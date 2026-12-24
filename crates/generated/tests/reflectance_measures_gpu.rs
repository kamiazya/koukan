//! The reflectances of docs/research/reflectance-error-measures.md on a Vulkan adapter (Mesa
//! lavapipe in that study): the generated default and stable functions of src/pigment.wesl and the
//! two forms written for the study. Written by hand; only with `--features gpu-test`, ignored by
//! default. It evaluates the input files of `research/reflectance-error-measures/measure.rs
//! gpu-inputs` in the directory `REFLECTANCE_MEASURES_DIR` and writes the results beside them, which
//! `measure.rs gpu` compares; it asserts nothing about accuracy.
#![cfg(feature = "gpu-test")]

use wgpu::util::DeviceExt;

/// Entry `q`: 1 word in (q), 4 out (A, C, CF, D). Entry `km`: 7 words in, 9 out (r, g, b with A, C,
/// CF). Entry `body`: 6 words in (k, s per channel), 9 out in the same order.
const KERNELS: &str = "
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;

fn refl_cf(q: f32) -> f32 {
    if q < 16777216.0 { return pg_body_stable(q, 1.0); }
    let r = 1.0 / q;
    let u = 2.0 / q;
    return r / ((1.0 + r) + sqrt(1.0 + u));
}
fn refl_d(q: f32) -> f32 { return 1.0 / ((1.0 + q) + sqrt(q) * sqrt(q + 2.0)); }
fn at(i: u32) -> f32 { return bitcast<f32>(input[i]); }
fn put(i: u32, x: f32) { output[i] = bitcast<u32>(x); }
fn index(gid: vec3<u32>, groups: vec3<u32>) -> u32 { return gid.y * groups.x * 64u + gid.x; }

@compute @workgroup_size(64)
fn q(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = index(gid, groups);
    if i >= arrayLength(&input) { return; }
    let q = at(i);
    put(4u * i, pg_body(q, 1.0));
    put(4u * i + 1u, pg_body_stable(q, 1.0));
    put(4u * i + 2u, refl_cf(q));
    put(4u * i + 3u, refl_d(q));
}

@compute @workgroup_size(64)
fn body(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = index(gid, groups);
    if i >= arrayLength(&input) / 6u { return; }
    for (var j = 0u; j < 3u; j++) {
        let k = at(6u * i + 2u * j);
        let s = at(6u * i + 2u * j + 1u);
        put(9u * i + j, pg_body(k, s));
        put(9u * i + 3u + j, pg_body_stable(k, s));
        put(9u * i + 6u + j, refl_cf(k / select(s, 0.0001, s < 0.0001)));
    }
}

@compute @workgroup_size(64)
fn km(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = index(gid, groups);
    if i >= arrayLength(&input) / 7u { return; }
    let a = vec3(at(7u * i), at(7u * i + 1u), at(7u * i + 2u));
    let b = vec3(at(7u * i + 3u), at(7u * i + 4u), at(7u * i + 5u));
    let t = at(7u * i + 6u);
    put(9u * i, pg_km_r(a.x, a.y, a.z, b.x, b.y, b.z, t));
    put(9u * i + 1u, pg_km_g(a.x, a.y, a.z, b.x, b.y, b.z, t));
    put(9u * i + 2u, pg_km_b(a.x, a.y, a.z, b.x, b.y, b.z, t));
    put(9u * i + 3u, pg_km_stable_r(a.x, a.y, a.z, b.x, b.y, b.z, t));
    put(9u * i + 4u, pg_km_stable_g(a.x, a.y, a.z, b.x, b.y, b.z, t));
    put(9u * i + 5u, pg_km_stable_b(a.x, a.y, a.z, b.x, b.y, b.z, t));
    let w = max(1.0, max(max(max(a.x, a.y), max(a.z, b.x)), max(b.y, b.z)));
    for (var j = 0u; j < 3u; j++) {
        let k = pg_ks(a[j] / w) * (1.0 - t) + pg_ks(b[j] / w) * t;
        put(9u * i + 6u + j, refl_cf(k) * w);
    }
}
";

/// Inputs per dispatch.
const CHUNK: usize = 1 << 16;

fn run(device: &wgpu::Device, queue: &wgpu::Queue, pipeline: &wgpu::ComputePipeline, input: &[u8], n: usize, outs: usize) -> Vec<u8> {
    let input_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: input,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = (n * outs * 4) as u64;
    let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false });
    let output_buf = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read_buf = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: input_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: output_buf.as_entire_binding() },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups((n as u32).div_ceil(64), 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output_buf, 0, &read_buf, 0, size);
    queue.submit([encoder.finish()]);
    let slice = read_buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("mapping the output buffer failed"));
    device
        .poll(wgpu::PollType::Wait { submission_index: None, timeout: None })
        .expect("waiting for the GPU failed");
    let out = slice.get_mapped_range().expect("cannot read the output buffer").to_vec();
    read_buf.unmap();
    out
}

#[test]
#[ignore]
fn reflectance_measures_on_gpu() {
    let dir = std::env::var("REFLECTANCE_MEASURES_DIR").expect("REFLECTANCE_MEASURES_DIR names the directory of the inputs");
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("no Vulkan adapter");
    let info = adapter.get_info();
    println!("adapter: name {:?}, driver {:?}, driver info {:?}", info.name, info.driver, info.driver_info);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).expect("cannot create the device");
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(format!("{}{KERNELS}", include_str!("../src/pigment.wesl")).into()),
    });
    for (file, entry, ins, outs) in [("q", "q", 1, 4), ("q-prime", "q", 1, 4), ("km", "km", 7, 9), ("body", "body", 6, 9)] {
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: None,
        });
        let input = std::fs::read(format!("{dir}/{file}.in")).expect("cannot read the inputs");
        let mut out = Vec::new();
        for chunk in input.chunks(CHUNK * ins * 4) {
            out.extend(run(&device, &queue, &pipeline, chunk, chunk.len() / (ins * 4), outs));
        }
        assert_eq!(out.len() / outs, input.len() / ins);
        std::fs::write(format!("{dir}/{file}.out"), out).expect("cannot write the results");
        println!("{file}: {} inputs", input.len() / (ins * 4));
    }
}
