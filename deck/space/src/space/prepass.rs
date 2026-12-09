//! The scene's passes on the GPU (look.rs `Pass`, RULES L5): what a look's picture module reads. Made only while the look
//! drawn asks for them (`scene_look::Plan::passes`) and only in a build that carries a look with passes (the `ink`
//! feature, the full tier); dropped when the look changes back.
//!
//! The scene is drawn at `look::SCALE` times the render size each way, twice over one depth buffer: the forward pass as
//! it is into `lit` (the same pipelines, the target's format), then every thing that writes depth into the semantic
//! targets (shaders/passes/out.wgsl: normal, and depth + object id). Two passes, not one pass of three targets: WebGL2
//! has no independent blending, and a blended forward draw cannot share a pass with an integer target there. A GPU that
//! cannot hold the targets at that size is refused with its numbers (`fits`), never drawn smaller or without them.
use crate::look::SCALE;

/// the normal pass's format: 10 bits a component, renderable on WebGL2
pub const NORMAL: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;
/// the depth and object pass's format: x the depth's f32 bits, y the `ObjectId`
pub const DEPTH_OBJECT: wgpu::TextureFormat = wgpu::TextureFormat::Rg32Uint;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// the semantic pass's colour targets: normal, depth + object
const TARGETS: u32 = 2;
/// how a fragment writes the passes, after a module's own declarations
pub(super) const OUT: &str = include_str!("../shaders/passes/out.wgsl");
/// the space's things in the passes, after space.wgsl and `OUT`
pub(super) const SPACE: &str = include_str!("../shaders/passes/space.wgsl");

/// The size the passes are drawn at for a render size, or why this GPU cannot draw them (its limits as the device was
/// made with them, WebGL2's floor included).
pub fn fits(limits: &wgpu::Limits, (w, h): (u32, u32)) -> Result<(u32, u32), String> {
    let size = (w.max(1) * SCALE, h.max(1) * SCALE);
    let most = limits.max_texture_dimension_2d;
    if size.0 > most || size.1 > most {
        return Err(format!("The look's passes need {} × {} pixels; this GPU draws at most {most} × {most}.", size.0, size.1));
    }
    let bytes = NORMAL.target_pixel_byte_cost().unwrap_or(8) + DEPTH_OBJECT.target_pixel_byte_cost().unwrap_or(8);
    if limits.max_color_attachments < TARGETS || limits.max_color_attachment_bytes_per_sample < bytes {
        return Err(format!(
            "The look's passes need {TARGETS} targets of {bytes} bytes a pixel at once; this GPU draws {} of {}.",
            limits.max_color_attachments, limits.max_color_attachment_bytes_per_sample
        ));
    }
    Ok(size)
}

/// The passes' textures at one size, each sampleable by a picture module.
pub struct Targets {
    pub size: (u32, u32),
    pub lit: wgpu::Texture,
    pub normal: wgpu::Texture,
    pub depth_object: wgpu::Texture,
    pub(super) lit_view: wgpu::TextureView,
    pub(super) normal_view: wgpu::TextureView,
    pub(super) depth_object_view: wgpu::TextureView,
    pub(super) depth: wgpu::TextureView,
}

impl Targets {
    fn new(device: &wgpu::Device, color: wgpu::TextureFormat, render: (u32, u32)) -> Result<Targets, String> {
        let size = fits(&device.limits(), render)?;
        let texture = |label: &str, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let read = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC;
        let lit = texture("space pass lit", color, read);
        let normal = texture("space pass normal", NORMAL, read);
        let depth_object = texture("space pass depth object", DEPTH_OBJECT, read);
        let depth = texture("space pass depth buffer", DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let view = |t: &wgpu::Texture| t.create_view(&Default::default());
        Ok(Targets { size, lit_view: view(&lit), normal_view: view(&normal), depth_object_view: view(&depth_object), lit, normal, depth_object, depth })
    }
}

/// the semantic pass's pipelines, one per kind that writes depth
pub(super) struct Pipes {
    pub room: wgpu::RenderPipeline,
    pub figure: wgpu::RenderPipeline,
    pub drawn: wgpu::RenderPipeline,
    pub solid: wgpu::RenderPipeline,
    pub head: wgpu::RenderPipeline,
    pub card: wgpu::RenderPipeline,
    pub plane: wgpu::RenderPipeline,
    /// the planes in the lit pass: opaque where their picture covers half, writing depth like every other thing there
    pub plane_lit: wgpu::RenderPipeline,
}

/// the space's pipeline layouts the passes' pipelines share
pub(super) struct Layouts {
    /// the frame alone
    pub being: wgpu::PipelineLayout,
    /// the frame and a texture
    pub room: wgpu::PipelineLayout,
    /// the frame, a texture and a figure's palette
    pub figure: wgpu::PipelineLayout,
}

/// the semantic targets as a pipeline writes them: one blend (none) and one write mask (all)
pub(super) fn targets() -> [Option<wgpu::ColorTargetState>; 2] {
    [NORMAL, DEPTH_OBJECT].map(|format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL }))
}

/// a semantic pipeline: depth tested and written (`compare`), no culling (a scan's or a card's winding is not reliable)
pub(super) fn pipeline(device: &wgpu::Device, label: &str, module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, (vs, fs): (&str, &str), buffers: &[Option<wgpu::VertexBufferLayout>], compare: wgpu::CompareFunction) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(compare),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module, entry_point: Some(fs), compilation_options: Default::default(), targets: &targets() }),
        multiview_mask: None,
        cache: None,
    })
}

/// The passes while a look asks for them: the pipelines, made once, and the targets at the render size, or the refusal.
pub struct Passes {
    pub(super) pipes: Pipes,
    pub(super) targets: Result<Targets, String>,
    color: wgpu::TextureFormat,
}

impl Passes {
    pub(super) fn new(device: &wgpu::Device, pipes: Pipes, color: wgpu::TextureFormat, render: (u32, u32)) -> Passes {
        let targets = Targets::new(device, color, render);
        if let Err(why) = &targets {
            tracing::warn!("{why}");
        }
        Passes { pipes, targets, color }
    }

    /// the targets follow the render size
    pub(super) fn resize(&mut self, device: &wgpu::Device, render: (u32, u32)) {
        if self.targets.as_ref().is_ok_and(|t| fits(&device.limits(), render) == Ok(t.size)) {
            return;
        }
        self.targets = Targets::new(device, self.color, render);
        if let Err(why) = &self.targets {
            tracing::warn!("{why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_passes_fit_webgl2_or_are_refused_with_the_numbers() {
        let floor = wgpu::Limits::downlevel_webgl2_defaults();
        assert_eq!(fits(&floor, (640, 360)), Ok((1280, 720)));
        assert_eq!(fits(&floor, (1024, 1024)), Ok((2048, 2048)));
        assert_eq!(fits(&floor, (1920, 1080)), Err("The look's passes need 3840 × 2160 pixels; this GPU draws at most 2048 × 2048.".into()));
        let narrow = wgpu::Limits { max_color_attachments: 1, ..floor.clone() };
        assert_eq!(fits(&narrow, (64, 64)), Err("The look's passes need 2 targets of 16 bytes a pixel at once; this GPU draws 1 of 32.".into()));
        assert_eq!(fits(&wgpu::Limits::default(), (1920, 1080)), Ok((3840, 2160)));
        assert_eq!(fits(&floor, (0, 0)), Ok((SCALE, SCALE)), "never an empty texture");
    }
}
