//! Advances the water height grid on the GPU, for grids too large for the CPU in real time (such as 512 cells per
//! side). The heights live only on the GPU. The CPU sends pokes and step counts
//! ([`crate::water::grid::GridPlan`]) and the shapes of swimmers' wakes. The equations are those of
//! [`crate::water::grid`] (see `water.wgsl`). The resulting slopes are copied into an `Rg32Float` texture
//! supplied by the caller. Needs the feature `gpu`, which adds a dependency on wgpu.

pub mod floor_light;
pub mod sea_light;

fn layout(device: &wgpu::Device, entries: &[wgpu::BindGroupLayoutEntry]) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries })
}

fn entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

use crate::water::grid::{GridPlan, Kernel};

/// Shader source for the water grid.
pub const SHADER: &str = include_str!("water.wgsl");

/// Limits per frame: pokes, swimmers and runs. The first two match `MAX_POKES` and `MAX_FISH` in `water.wgsl`.
pub const MAX_POKES: usize = crate::water::grid::PLAN_POKES;
pub const MAX_FISH: usize = 16;
const MAX_RUNS: usize = crate::water::grid::PLAN_RUNS;
/// Spacing of the per-run parameters in bytes (dynamic offset alignment).
const RUN_STRIDE: u64 = 256;
const WORKGROUP: u32 = 8;

/// One frame of work for the GPU surface.
#[derive(Clone, Debug, Default, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct WaterFrame {
    /// Counts how often the grid was recreated. A new value resets the heights to still water.
    pub generation: u64,
    pub side: usize,
    pub extent: f32,
    pub cell: f32,
    pub kernel: Option<Kernel>,
    pub plan: GridPlan,
    /// Factor kept per step for each cell, only in frames where it changed (`GridPlan::keep_changed`).
    pub keep: Option<Vec<f32>>,
    /// Wake shapes of swimmers: x, z, cosine and sine of the heading, body length, hump strength, swirl strength,
    /// and reach. Read by `wake_height` in `water.wgsl`.
    pub fish: Vec<[f32; 8]>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    n: u32,
    square: u32,
    poke_from: u32,
    poke_to: u32,
    c2: f32,
    centre: f32,
    back: f32,
    scale: f32,
    local: f32,
    lag: f32,
    extent: f32,
    cell: f32,
    fish: u32,
    pad: [u32; 3],
}

/// Water surface on the GPU. Buffers are recreated when the grid size or generation changes.
pub struct GpuWater {
    poke: wgpu::ComputePipeline,
    tick: wgpu::ComputePipeline,
    slope: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    pokes: wgpu::Buffer,
    fish: wgpu::Buffer,
    state: Option<State>,
}

struct State {
    key: (usize, u64),
    keep: wgpu::Buffer,
    heights: [wgpu::Buffer; 2],
    slopes: wgpu::Buffer,
    /// Bind groups for the two height buffers, and which buffer holds the current heights (0 or 1).
    groups: [wgpu::BindGroup; 2],
    which: usize,
}

impl GpuWater {
    #[must_use]
    pub fn new(device: &wgpu::Device) -> Self {
        let uniform = |binding: u32, dynamic: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: None,
            },
            count: None,
        };
        let storage = |binding: u32, read_only: bool| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water"),
            entries: &[
                uniform(0, true),
                uniform(1, false),
                uniform(2, false),
                storage(3, true),
                storage(4, false),
                storage(5, false),
                storage(6, false),
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("water"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let make = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("water"),
                layout: Some(&pipeline_layout),
                module: &shader,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let buffer = |label: &str, size: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            poke: make("poke"),
            tick: make("tick"),
            slope: make("slope"),
            params: buffer("water params", RUN_STRIDE * as_u64(MAX_RUNS)),
            pokes: buffer("water pokes", 16 * as_u64(MAX_POKES)),
            fish: buffer("water fish", 32 * as_u64(MAX_FISH)),
            layout,
            state: None,
        }
    }

    /// Records one frame into `encoder`: advances the grid and copies the slopes to the top left of `grid`, an
    /// `Rg32Float` texture at least `frame.side` texels on each side. Using the frame's own encoder avoids the
    /// cost of a separate submission. Does nothing if `frame.kernel` is `None`, or if `frame.side` is not a
    /// multiple of 32 or is above [`crate::water::grid::MAX_N`].
    pub fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        frame: &WaterFrame,
        grid: &wgpu::Texture,
    ) {
        let Some(kernel) = frame.kernel else { return };
        let n = frame.side;
        // The bytes per row of the copy (side × 8) must be a multiple of 256, so the side must be a multiple of
        // 32.
        if !(3..=crate::water::grid::MAX_N).contains(&n) || !n.is_multiple_of(32) {
            return;
        }
        if self.state.as_ref().is_none_or(|s| s.key != (n, frame.generation)) {
            self.state = Some(self.make_state(device, n, frame.generation));
        }
        let Some(state) = &mut self.state else { return };
        if frame.plan.restart {
            for b in &state.heights {
                encoder.clear_buffer(b, 0, None);
            }
        }
        if let Some(keep) = &frame.keep {
            queue.write_buffer(&state.keep, 0, bytemuck::cast_slice(keep));
        }
        let pokes: Vec<[f32; 4]> = frame.plan.pokes.iter().take(MAX_POKES).copied().collect();
        if !pokes.is_empty() {
            queue.write_buffer(&self.pokes, 0, bytemuck::cast_slice(&pokes));
        }
        let fish: Vec<[f32; 8]> = frame.fish.iter().take(MAX_FISH).copied().collect();
        if !fish.is_empty() {
            queue.write_buffer(&self.fish, 0, bytemuck::cast_slice(&fish));
        }
        let side = u32::try_from(n).unwrap_or(0);
        let runs = runs(frame, kernel, side, u32::try_from(fish.len()).unwrap_or(0));
        queue.write_buffer(&self.params, 0, &packed(&runs));
        let groups = side.div_ceil(WORKGROUP);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("water"),
                timestamp_writes: None,
            });
            for (k, (p, ticks)) in runs.iter().enumerate() {
                let offset = u32::try_from(as_u64(k) * RUN_STRIDE).unwrap_or(0);
                if p.poke_to > p.poke_from {
                    pass.set_pipeline(&self.poke);
                    pass.set_bind_group(0, &state.groups[state.which], &[offset]);
                    pass.dispatch_workgroups(groups, groups, 1);
                }
                pass.set_pipeline(&self.tick);
                for _ in 0..*ticks {
                    pass.set_bind_group(0, &state.groups[state.which], &[offset]);
                    pass.dispatch_workgroups(groups, groups, 1);
                    // The new heights were written over the previous ones, so swap the roles.
                    state.which = 1 - state.which;
                }
            }
            pass.set_pipeline(&self.slope);
            pass.set_bind_group(0, &state.groups[state.which], &[0]);
            pass.dispatch_workgroups(groups, groups, 1);
        }
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &state.slopes,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(side * 8),
                    rows_per_image: Some(side),
                },
            },
            wgpu::TexelCopyTextureInfo {
                texture: grid,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
        );
    }

    fn make_state(&self, device: &wgpu::Device, n: usize, generation: u64) -> State {
        let cells = as_u64(n * n);
        let storage = |label: &str, size: u64, extra: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | extra,
                mapped_at_creation: false,
            })
        };
        let keep = storage("water keep", cells * 4, wgpu::BufferUsages::COPY_DST);
        let heights = [
            storage("water heights a", cells * 4, wgpu::BufferUsages::COPY_DST),
            storage("water heights b", cells * 4, wgpu::BufferUsages::COPY_DST),
        ];
        let slopes = storage("water slopes", cells * 8, wgpu::BufferUsages::COPY_SRC);
        let group = |now: &wgpu::Buffer, before: &wgpu::Buffer| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.params,
                            offset: 0,
                            size: wgpu::BufferSize::new(as_u64(size_of::<Params>())),
                        }),
                    },
                    whole(1, &self.pokes),
                    whole(2, &self.fish),
                    whole(3, &keep),
                    whole(4, now),
                    whole(5, before),
                    whole(6, &slopes),
                ],
            })
        };
        let groups = [group(&heights[0], &heights[1]), group(&heights[1], &heights[0])];
        State {
            key: (n, generation),
            keep,
            heights,
            slopes,
            groups,
            which: 0,
        }
    }

    /// Reads the slope buffer back, for tests. Blocks until the GPU is done.
    #[must_use]
    pub fn read_slopes(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<f32> {
        let Some(state) = &self.state else { return Vec::new() };
        let size = state.slopes.size();
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water read"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("water read"),
        });
        encoder.copy_buffer_to_buffer(&state.slopes, 0, &staging, 0, size);
        queue.submit([encoder.finish()]);
        let slice = staging.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let out = slice
            .get_mapped_range()
            .map(|bytes| bytemuck::cast_slice::<u8, f32>(&bytes).to_vec())
            .unwrap_or_default();
        staging.unmap();
        out
    }
}

// Parameters of each run (only the poke range differs) and its step count. Without runs, one entry to write the
// slopes.
fn runs(frame: &WaterFrame, kernel: Kernel, side: u32, fish: u32) -> Vec<(Params, u32)> {
    let base = Params {
        n: side,
        square: u32::from(kernel.square),
        c2: kernel.c2,
        centre: kernel.centre,
        back: kernel.back,
        scale: kernel.scale,
        local: kernel.local,
        lag: kernel.lag,
        extent: frame.extent,
        cell: frame.cell,
        fish,
        ..Params::default()
    };
    let mut from = 0_u32;
    let limit = u32::try_from(MAX_POKES).unwrap_or(u32::MAX);
    let mut out: Vec<(Params, u32)> = frame
        .plan
        .runs
        .iter()
        .take(MAX_RUNS)
        .map(|&(to, ticks)| {
            let to = to.min(limit);
            let p = Params {
                poke_from: from,
                poke_to: to,
                ..base
            };
            from = to;
            (p, ticks)
        })
        .collect();
    if out.is_empty() {
        out.push((base, 0));
    }
    out
}

// Bytes of the run parameters, spaced for dynamic offsets.
fn packed(runs: &[(Params, u32)]) -> Vec<u8> {
    let stride = usize::try_from(RUN_STRIDE).unwrap_or(256);
    let mut bytes = vec![0_u8; stride * runs.len()];
    for (k, (p, _)) in runs.iter().enumerate() {
        bytes[k * stride..k * stride + size_of::<Params>()].copy_from_slice(bytemuck::bytes_of(p));
    }
    bytes
}

// Binding of a whole buffer.
fn whole(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}

fn as_u64(v: usize) -> u64 {
    u64::try_from(v).unwrap_or(u64::MAX)
}
