//! Draws an image of the light on the bottom (caustics) by adding up the triangles of a mesh over the water
//! surface. A formula for the spreading of a single beam per point misses the overlap of light from several
//! places on the surface, which occurs beyond the focus; the mesh includes it. Once per frame the mesh reads the
//! slope texture written by [`super::GpuWater`] (`floor_light.wgsl`), and the caller's shader reads the result as
//! brightness on the bottom.

/// Refractive index of water (20 °C, middle of the visible range).
pub const WATER_IOR: f32 = 1.333;

/// Direction `d` (unit vector, pointing down) after refraction from air into water at a surface with unit normal
/// `n` (Snell's law).
#[must_use]
pub fn refract(d: glam::Vec3, n: glam::Vec3) -> glam::Vec3 {
    let eta = 1.0 / WATER_IOR;
    let cosi = (-n.dot(d)).clamp(0.0, 1.0);
    let k = (1.0 - eta * eta * (1.0 - cosi * cosi)).max(0.0);
    eta * d + (eta * cosi - k.sqrt()) * n
}

use super::{entry, layout};

/// Side of the image in pixels, and its format (half precision, because added light can exceed 1). At 1024, the
/// triangles of a mesh over a 512-cell grid are about 2 pixels wide; triangles smaller than a pixel can miss
/// every pixel centre and leave speckles.
pub const SIZE: u32 = 1024;
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// Shader source.
pub const SHADER: &str = include_str!("floor_light.wgsl");

/// Settings of the mesh for one frame.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct FloorMesh {
    /// Direction toward the sun (in air), and the depth of the bottom onto which the mesh is projected (surface
    /// coordinates).
    pub toward: glam::Vec3,
    pub depth: f32,
    /// Radius of the height grid (surface coordinates), its cells per side, and the spacing of mesh corners
    /// (cells).
    pub extent: f32,
    pub side: u32,
    pub stride: u32,
    /// Limit for triangles whose landed area is close to 0; larger values cap the brightness lower.
    pub floor: f32,
    /// Rectangle of the bottom covered by the image (centre x, z and half-size x, z, in surface coordinates). Use
    /// [`visible_floor`] to limit it to the part in view.
    pub region: [f32; 4],
}

impl FloorMesh {
    /// Part of the surface that carries the mesh: first cell x and z, offset by the cells per side, and the
    /// number of cells x and z. It is the surface that lights the bottom rectangle, traced back along light
    /// refracted by flat water, plus a margin for light bent by waves. It can extend beyond the grid by up to one
    /// grid side, where the water counts as flat; otherwise the bottom would be cut off by a dark straight edge
    /// when the sun is low.
    #[must_use]
    pub fn source(&self) -> [u32; 4] {
        let down = -self.toward.normalize_or(glam::Vec3::Y);
        let flat = refract(down, glam::Vec3::Y);
        let drift = glam::Vec2::new(flat.x, flat.z) / (-flat.y).max(1e-4) * self.depth;
        let center = glam::Vec2::new(self.region[0], self.region[1]) - drift;
        let cell = 2.0 * self.extent / f32::from(u16::try_from(self.side.max(1)).unwrap_or(1));
        let half = glam::Vec2::new(self.region[2], self.region[3]) + cell * SOURCE_MARGIN;
        let side = self.side.max(1);
        let span = 3 * side;
        // Convert to a cell number offset by the cells per side (0..=3 × side): the largest number not above the
        // value.
        let to_cell = |v: f32| {
            let c = ((v + self.extent) / cell + real(side)).clamp(0.0, real(span));
            (0..=span).rev().find(|&k| real(k) <= c).unwrap_or(0)
        };
        let (lo, hi) = (center - half, center + half);
        let (x0, z0) = (to_cell(lo.x), to_cell(lo.y));
        let (x1, z1) = (to_cell(hi.x).max(x0), to_cell(hi.y).max(z0));
        [x0, z0, (x1 - x0 + 2).min(span - x0), (z1 - z0 + 2).min(span - z0)]
    }
}

/// Cells added around the traced-back surface, for light bent sideways by waves.
const SOURCE_MARGIN: f32 = 4.0;

/// Rectangle of the bottom light needed for the view of a camera with matrix `view_proj` (projection × view,
/// depth 0 to 1): centre x, z and half-size x, z. `plane` is the height of the bottom and `surface` that of the
/// water; the result is clamped to ±`limit` on each axis, then widened slightly. Points above the bottom, such as
/// walls, are assumed to look up the light shifted along sunlight (from `toward`) refracted by flat water, so
/// view rays are cut at the water surface as well and those points are shifted before being included.
#[must_use]
pub fn visible_floor(view_proj: glam::Mat4, (plane, surface): (f32, f32), toward: glam::Vec3, limit: f32) -> [f32; 4] {
    let inverse = view_proj.inverse();
    let down = -toward.normalize_or(glam::Vec3::Y);
    let flat = refract(down, glam::Vec3::Y);
    let drift = glam::Vec2::new(flat.x, flat.z) / (-flat.y).max(1e-4) * (surface - plane).max(0.0);
    let mut lo = glam::Vec2::splat(f32::INFINITY);
    let mut hi = glam::Vec2::splat(f32::NEG_INFINITY);
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let near = inverse.project_point3(glam::Vec3::new(x, y, 0.0));
        let far = inverse.project_point3(glam::Vec3::new(x, y, 1.0));
        // Cut at the heights of the bottom and the surface (at the far end if a ray does not reach them). Shift
        // the surface points to where depth 0 looks up the light.
        for (height, shift) in [(plane, glam::Vec2::ZERO), (surface, drift)] {
            let span = far.y - near.y;
            let t = if span.abs() > 1e-6 {
                ((height - near.y) / span).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let p = near.lerp(far, t);
            let q = glam::Vec2::new(p.x, p.z) + shift;
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    let lo = lo.max(glam::Vec2::splat(-limit));
    let hi = hi.min(glam::Vec2::splat(limit)).max(lo + 1e-3);
    let center = (lo + hi) / 2.0;
    let half = (hi - lo) / 2.0 * REGION_MARGIN;
    [center.x, center.y, half.x, half.y]
}

/// Factor that widens the visible rectangle slightly, so that the light is not cut off at the edge of the view.
const REGION_MARGIN: f32 = 1.05;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    toward: [f32; 4],
    grid: [f32; 4],
    misc: [f32; 4],
    region: [f32; 4],
    source: [f32; 4],
}

/// Render pass that draws the mesh.
pub struct FloorLightPass {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    bind: Option<wgpu::BindGroup>,
}

impl FloorLightPass {
    #[must_use]
    pub fn new(device: &wgpu::Device) -> Self {
        let layout = layout(
            device,
            &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("floor light"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("floor light"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("floor light"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: FORMAT,
                    blend: Some(wgpu::BlendState { color: add, alpha: add }),
                    write_mask: wgpu::ColorWrites::RED,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("floor light"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            layout,
            uniform,
            bind: None,
        }
    }

    /// Draws `mesh` into `target` (format [`FORMAT`]), replacing its contents, with slopes from the texture
    /// `grid`. The first `grid` view is bound for the lifetime of the pass; create a new pass to read another
    /// one. Does nothing, and leaves `target` unchanged, if the mesh has fewer than 2 corners on a side.
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        (target, grid): (&wgpu::TextureView, &wgpu::TextureView),
        mesh: &FloorMesh,
    ) {
        let [sx, sz, cx, cz] = mesh.source();
        if cx < 2 || cz < 2 {
            return;
        }
        let u = Uniform {
            toward: [mesh.toward.x, mesh.toward.y, mesh.toward.z, mesh.depth],
            grid: [mesh.extent, real(mesh.side), real(mesh.stride.max(1)), 0.0],
            misc: [mesh.floor, 0.0, 0.0, 0.0],
            region: mesh.region,
            source: [real(sx), real(sz), real(cx), real(cz)],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let bind = self.bind.get_or_insert_with(|| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("floor light"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(grid),
                    },
                ],
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("floor light"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &*bind, &[]);
        pass.draw(0..(cx - 1) * (cz - 1) * 6, 0..1);
    }
}

fn real(v: u32) -> f32 {
    f32::from(u16::try_from(v).unwrap_or(u16::MAX))
}
