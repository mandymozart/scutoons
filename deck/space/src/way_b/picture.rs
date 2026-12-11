//! The phone camera's pictures on the GPU (ring.rs says which goes where) and the one shown, drawn as the first thing of the
//! space's pass: it fills the stage (cover, as the tracker crops it) and writes no depth.
use super::ring::SLOTS;

const SHADER: &str = r"
struct U { rect: vec4<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
struct V { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var o: V;
    o.pos = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2<f32>(p.x, 1.0 - p.y);
    return o;
}
@fragment fn fs(v: V) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSample(tex, smp, u.rect.xy + v.uv * u.rect.zw).rgb, 1.0);
}
";

pub struct CameraPicture {
    /// the camera's picture, pixels
    pub size: (u32, u32),
    pipe: wgpu::RenderPipeline,
    buf: wgpu::Buffer,
    slots: Vec<(wgpu::Texture, wgpu::BindGroup)>,
    shown: Option<usize>,
}

impl CameraPicture {
    /// `color`, `depth`: the space pass's formats
    pub fn new(device: &wgpu::Device, color: wgpu::TextureFormat, depth: wgpu::TextureFormat, size: (u32, u32)) -> CameraPicture {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("camera picture"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("camera picture"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: color, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("camera picture"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("camera picture"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let slots = (0..SLOTS)
            .map(|_| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("camera picture"),
                    size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    // display values, as the space's target holds them
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    // a browser copies a video into a texture it can draw to
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("camera picture"),
                    layout: &pipe.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                });
                (texture, bind)
            })
            .collect();
        CameraPicture { size, pipe, buf, slots, shown: None }
    }

    /// the slot's texture: the host copies the camera's picture into it
    pub fn texture(&self, slot: usize) -> &wgpu::Texture {
        &self.slots[slot].0
    }

    pub fn show(&mut self, slot: usize) {
        self.shown = Some(slot);
    }

    pub fn draw(&self, queue: &wgpu::Queue, rp: &mut wgpu::RenderPass<'_>, stage: (u32, u32)) {
        let Some((_, bind)) = self.shown.and_then(|s| self.slots.get(s)) else { return };
        let rect = deck_core::fit::cover((self.size.0 as f32, self.size.1 as f32), (stage.0 as f32, stage.1 as f32));
        queue.write_buffer(&self.buf, 0, bytemuck::cast_slice(&rect));
        rp.set_pipeline(&self.pipe);
        rp.set_bind_group(0, bind, &[]);
        rp.draw(0..3, 0..1);
    }
}
