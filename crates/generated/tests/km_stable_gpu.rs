//! The research candidates B and C of the Kubelka–Munk reflectance (tests/common/km_stable.rs) as
//! WGSL on a Vulkan adapter, against the same candidates in Rust `f32`. Written by hand; only with
//! `--features gpu-test`, and not run by check.sh (docs/research/km-stability.md runs it on Mesa
//! lavapipe). Inputs: every 64th `f32` from 0 to 2^17, then exceptional values. Prints the number
//! of results that differ from the CPU and writes every result to the file named by KM_GPU_DUMP
//! (only when it is set: per input five little-endian words, q, GPU B, GPU C, CPU B, CPU C),
//! which research/km-stability/measure.py --gpu compares with its exact oracle. Asserts nothing
//! about accuracy.
#![cfg(feature = "gpu-test")]

use wgpu::util::DeviceExt;

#[path = "common/km_stable.rs"]
mod km;

const SHADER: &str = "
@group(0) @binding(0) var<storage, read> input: array<u32>;
@group(0) @binding(1) var<storage, read_write> output: array<u32>;

fn refl_b(q: f32) -> f32 {
    return 1.0 / ((1.0 + q) + sqrt(q * q + 2.0 * q));
}

fn refl_c(q: f32) -> f32 {
    return 1.0 / ((1.0 + q) + sqrt(q * (q + 2.0)));
}

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
    let i = gid.y * groups.x * 64u + gid.x;
    if i >= arrayLength(&input) { return; }
    let q = bitcast<f32>(input[i]);
    output[2u * i] = bitcast<u32>(refl_b(q));
    output[2u * i + 1u] = bitcast<u32>(refl_c(q));
}
";

const CHUNK: usize = 1 << 22;
const MAX_GROUPS_X: u32 = 1024;

fn run(device: &wgpu::Device, queue: &wgpu::Queue, pipeline: &wgpu::ComputePipeline, input: &[u32]) -> Vec<u32> {
    let bytes: Vec<u8> = input.iter().flat_map(|w| w.to_le_bytes()).collect();
    let input_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: wgpu::BufferUsages::STORAGE,
    });
    let size = (input.len() * 2 * 4) as u64;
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
fn km_stable_on_gpu() {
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
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    });

    let mut inputs: Vec<u32> = (0..=0x4800_0000_u32).step_by(64).collect();
    let in_range = inputs.len();
    inputs.extend([
        0x8000_0000, 0x7f80_0000, 0xff80_0000, 0x7fc0_0000, 0x0000_0001, 0x5f80_0000, 0x7e80_0000, 0x7f7f_ffff,
        0xbf80_0000, 0xc000_0000, 0xc040_0000,
    ]);
    let mut dump: Vec<u8> = Vec::with_capacity(inputs.len() * 20);
    let mut differ = [[0usize; 2]; 2];
    for (c, chunk) in inputs.chunks(CHUNK).enumerate() {
        let out = run(&device, &queue, &pipeline, chunk);
        for (j, &w) in chunk.iter().enumerate() {
            let q = f32::from_bits(w);
            let cpu = [km::refl_b(q).to_bits(), km::refl_c(q).to_bits()];
            let gpu = [out[2 * j], out[2 * j + 1]];
            let part = usize::from(c * CHUNK + j >= in_range);
            for k in 0..2 {
                if gpu[k] != cpu[k] {
                    differ[part][k] += 1;
                }
            }
            for x in [w, gpu[0], gpu[1], cpu[0], cpu[1]] {
                dump.extend_from_slice(&x.to_le_bytes());
            }
        }
    }
    println!(
        "km stable gpu: {in_range} inputs in [0, 2^17]: B differs from the CPU on {}, C on {}; {} exceptional inputs: B {}, C {}",
        differ[0][0],
        differ[0][1],
        inputs.len() - in_range,
        differ[1][0],
        differ[1][1]
    );
    if let Ok(path) = std::env::var("KM_GPU_DUMP") {
        std::fs::write(&path, dump).expect("cannot write the dump");
    }
}
