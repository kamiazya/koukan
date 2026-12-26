//! Draws light on the bottom of a sea or stream by adding up the triangles of a mesh laid over the rippled
//! surface. (For a mesh driven by the slopes of a height grid, see [`super::floor_light`].) The ripples are a
//! fixed sum of 14 waves (`shaders/water/caustic_waves.wgsl`, also shipped as part of a WESL package). The light
//! is added to the alpha channel of a texture supplied by the caller, whose shader reads it as brightness on the
//! bottom.

use super::{entry, layout};

/// Shader source. It imports the wave table `caustic_waves`; the build script of this crate assembles it with
/// WESL.
pub const SHADER: &str = include_str!(concat!(env!("OUT_DIR"), "/sea_light.wgsl"));
/// `CORNERS` is the number of mesh corners per side; the shortest wave spans about 5 of them. `MARGIN` is how far
/// the mesh extends beyond the tile on each side, as a fraction of it, to catch light bent sideways. `FLOOR`
/// limits the brightness of triangles whose landed area is close to 0.
const CORNERS: u32 = 160;
const MARGIN: f32 = 0.12;
const FLOOR: f32 = 0.05;
/// Mesh corners per side of the repeating tile, without the margin, and the area limit `FLOOR`. Use them to build
/// the same mesh on the CPU for comparison.
pub const TILE_CORNERS: u32 = CORNERS * 100 / 124;
pub const MESH_FLOOR: f32 = FLOOR;

#[cfg(test)]
mod tests {
    // The corners per tile side are the corners per mesh side divided by the widening of the mesh.
    #[test]
    fn tile_corners_follow_the_margin() {
        let real = |v: u32| f32::from(u16::try_from(v).unwrap_or(u16::MAX));
        let want = real(super::CORNERS) / (1.0 + 2.0 * super::MARGIN);
        assert!((real(super::TILE_CORNERS) - want).abs() < 1.0, "{want}");
    }
}

/// Settings of the mesh for one frame.
#[derive(Clone, Copy, Debug, PartialEq, bon::Builder)]
#[non_exhaustive]
pub struct SeaMesh {
    /// Direction toward the sun (in air), and the depth onto which the mesh is projected (m).
    pub toward: glam::Vec3,
    pub depth: f32,
    /// Side of the tile (m), factor on the ripple strength, and wave clock (s × speed factor).
    pub tile: f32,
    pub gain: f32,
    pub clock: f32,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    toward: [f32; 4],
    waves: [f32; 4],
    misc: [f32; 4],
}

/// Render pass that draws the mesh.
pub struct SeaLightPass {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl SeaLightPass {
    /// Creates the pass for targets of the given `format`, which must be blendable and have an alpha channel.
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = layout(
            device,
            &[entry(
                0,
                wgpu::ShaderStages::VERTEX_FRAGMENT,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            )],
        );
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sea light"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sea light"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sea light"),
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
                    format,
                    blend: Some(wgpu::BlendState { color: add, alpha: add }),
                    write_mask: wgpu::ColorWrites::ALPHA,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sea light"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sea light"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            uniform,
            bind,
        }
    }

    /// Adds `mesh` to the alpha channel of `target`. The existing contents are kept, so draw or clear them first.
    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        mesh: &SeaMesh,
    ) {
        let u = Uniform {
            toward: [mesh.toward.x, mesh.toward.y, mesh.toward.z, mesh.depth],
            waves: [
                mesh.tile,
                mesh.gain,
                mesh.clock,
                f32::from(u16::try_from(CORNERS).unwrap_or(2)),
            ],
            misc: [FLOOR, MARGIN, 0.0, 0.0],
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sea light"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.draw(0..(CORNERS - 1) * (CORNERS - 1) * 6, 0..1);
    }
}
