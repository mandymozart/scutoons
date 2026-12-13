//! The space node on the GPU (#188): its own depth buffer at the render size; per frame the room (one vertex / index
//! buffer, a draw per texture, unlit, depth-written), the being's solid spheres (depth-written), then its tubes and
//! ghost spheres (additive, depth-tested only – the order among them doesn't matter). The sphere and tube buffers are
//! sized from the beings (`Space::capacity`) – again only when one comes or goes (`Space::generation`) – and rewritten
//! per frame from preallocated vectors.
//!
//! The heads (#188 phase 5) come between the solids and the ghosts: per head, far to near, a curved face plate (a grid
//! bulged toward the eye, turned to it around the vertical) drawn twice – the dark machine layer behind, then the
//! portrait (the previous mood fading out under the new one) – alpha-blended, depth-tested and written, so the skin's
//! ghost sphere and the bubbles behind the face sit right. A sprite is a texture per portrait slot, uploaded when its
//! loader has it.
//!
//! The cast's own 3D models (figure.rs) come after the room: a mesh per figure, skinned in the vertex shader by a
//! palette per member in a uniform buffer (WebGL2 has no storage buffers there), lit like a card plus the beings' light.
//!
//! What modules draw (drawn.rs) follows the figures: the placeholder shapes, instanced, a draw per shape.
//!
//! Last, the buttons' labels (label.rs): one quad per character from a glyph atlas made once, a fixed size on the
//! screen beside its button, at its button's depth (premultiplied alpha, depth-tested, not written) – their instances rewritten per frame from
//! preallocated vectors.
use super::being::{Sphere, TubeVertex};
use super::figure::{FigureDraw, FigureVertex, MAX_JOINTS};
use super::label::{self, Atlas, Label, LABELS};
use super::glb::{Image, Model, RoomVertex};
use super::post::Effect;
use super::post_gpu::{Pipes, PostGpu};
use crate::quality::Rung;
use super::scene_look::Plan;
use super::{Space, MAX_LIGHTS};
use glam::Vec3;

/// the face plate's grid (quads per side)
const PLATE: u32 = 16;
/// how far the face plate bulges toward the eye (a fraction of its half width)
const BULGE: f32 = 0.32;

/// one face-plate layer for the GPU (96 bytes): centre + half width, right + bulge, up + alpha, forward + layer
/// (0 = the machine behind, 1 = the portrait), extra = (glow, hue, energy, has a face), more = (strain – the red
/// flush of an overloaded output, #188 –, 0, 0, 0), its being's object id (the forward pass reads none of it)
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct HeadLayer {
    center: [f32; 3],
    size: f32,
    right: [f32; 3],
    bulge: f32,
    up: [f32; 3],
    alpha: f32,
    fwd: [f32; 3],
    layer: f32,
    extra: [f32; 4],
    more: [f32; 4],
    object: u32,
}

/// one card for the GPU (#495): its feet + glow, half its width across + hue, its height up + pulse, more = (has a
/// picture, 0, 0, 0), its member's object id
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CardInst {
    feet: [f32; 3],
    glow: f32,
    right: [f32; 3],
    hue: f32,
    up: [f32; 3],
    pulse: f32,
    more: [f32; 4],
    object: u32,
}

/// a member's figure for the GPU: its palette (model → world per joint), its look's light (glow, hue, pulse, 0) and its
/// object id (x)
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FigureUniform {
    joints: [[f32; 16]; MAX_JOINTS],
    look: [f32; 4],
    object: [u32; 4],
    /// a module's look's knobs (look_shading.rs)
    knobs: [[f32; 4]; 4],
}

/// a module's look compiled (#1140, look_shading.rs): its figure pipeline, and its outline's when it brings one
struct LookPipes {
    shade: wgpu::RenderPipeline,
    hull: Option<wgpu::RenderPipeline>,
}

/// a figure's mesh on the GPU: its vertices and indices, a draw per texture
struct FigureMesh {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    draws: Vec<(u32, u32, usize)>,
    binds: Vec<wgpu::BindGroup>,
}

const SHADER: &str = include_str!("../shaders/space.wgsl");
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// how fast the fog closes in (per metre); its colour is the background's
const FOG_DENSITY: f32 = 0.045;
/// where Ink's far begins (its key fading: the far floor's dots): this many times the camera's distance to its aim
#[cfg(feature = "ink")]
const NEAR: f32 = 1.0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    look: [f32; 4],
    fog: [f32; 4],
    clay_key: [f32; 4],
    clay_rim: [f32; 4],
    /// the target's size in pixels (the labels' fixed screen size), z = how many lights
    screen: [f32; 4],
    /// the beings' cores as point lights in the room (#204): per light (x, y, z, range), (r, g, b, 0)
    lights: [[f32; 8]; MAX_LIGHTS],
}

/// one label quad for the GPU (64 bytes): where its label hangs (world), its box in pixels around that point (x0, y0,
/// x1, y1; y up), the atlas cell (u0, v0, u1, v1), its colour (premultiplied in the shader)
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Glyph {
    anchor: [f32; 3],
    /// 1 = on top of everything (the shader puts it at the near plane), 0 = at its anchor's depth
    top: f32,
    rect: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
}

/// the atlas' font size (px) – drawn a little smaller on the screen
const ATLAS_PX: f32 = 30.0;
/// glyph quads per frame at most: every label's characters + its backing
const GLYPHS: usize = LABELS * (label::CHARS + 1);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct UnitVertex {
    pos: [f32; 3],
}

struct RoomGpu {
    vb: wgpu::Buffer,
    ib: wgpu::Buffer,
    /// (first index, count, its texture's bind group)
    draws: Vec<(u32, u32, usize)>,
    binds: Vec<wgpu::BindGroup>,
}

pub struct SpaceGpu {
    room_pipe: wgpu::RenderPipeline,
    solid_pipe: wgpu::RenderPipeline,
    ghost_pipe: wgpu::RenderPipeline,
    tube_pipe: wgpu::RenderPipeline,
    frame_buf: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    room: Option<RoomGpu>,
    backdrop: super::backdrop::BackdropGpu,
    planes_gpu: super::layers::PlanesGpu,
    planes: Vec<super::layers::Plane>,
    unit_vb: wgpu::Buffer,
    unit_ib: wgpu::Buffer,
    unit_count: u32,
    inst_buf: wgpu::Buffer,
    tube_vb: wgpu::Buffer,
    tube_ib: wgpu::Buffer,
    tube_count: u32,
    depth: wgpu::TextureView,
    spheres: Vec<Sphere>,
    tubes: Vec<TubeVertex>,
    /// the Space generation the buffers are sized for
    generation: u64,
    head_pipe: wgpu::RenderPipeline,
    plate_vb: wgpu::Buffer,
    plate_ib: wgpu::Buffer,
    plate_count: u32,
    head_buf: wgpu::Buffer,
    head_sampler: wgpu::Sampler,
    /// a texture per portrait slot (None until its sprite came), and the blank one for a head without a face
    sprites: Vec<Option<wgpu::BindGroup>>,
    /// a video slot's texture, its frames written into it
    #[cfg(feature = "media")]
    videos: Vec<Option<crate::video::Texture>>,
    /// the video frames' passes (planes → RGB, FSR), made with the first frame
    #[cfg(feature = "media")]
    video_conv: Option<crate::video::Converter>,
    /// the render size (what a video slot is upscaled towards)
    render: (u32, u32),
    blank: wgpu::BindGroup,
    /// this frame's head layers and their textures (slot, or None = blank); the heads far to near
    layers: Vec<HeadLayer>,
    layer_tex: Vec<Option<usize>>,
    order: Vec<(f32, usize)>,
    /// #495: the cards – their pipeline, this frame's cards far to near and their instances, sized by `Space::cards`
    card_pipe: wgpu::RenderPipeline,
    card_buf: wgpu::Buffer,
    cards: Vec<super::Card>,
    card_inst: Vec<CardInst>,
    label_pipe: wgpu::RenderPipeline,
    label_buf: wgpu::Buffer,
    atlas_bind: wgpu::BindGroup,
    atlas: Atlas,
    labels: Vec<Label>,
    glyphs: Vec<Glyph>,
    /// the post stack (#204, post_gpu.rs) – None when the scene lists no pass
    post: Option<PostGpu>,
    /// #220: the quality rung's knobs this deck renders with (quality.rs – the governor sets them)
    quality: Rung,
    /// the cast's figures: their pipeline, a mesh per figure slot, a palette buffer per member drawn as one (sized by
    /// `Space::figures_drawn`), this frame's draws and the posing's scratch
    figure_pipe: wgpu::RenderPipeline,
    figure_layout: wgpu::BindGroupLayout,
    figure_meshes: Vec<Option<FigureMesh>>,
    figure_insts: Vec<(wgpu::Buffer, wgpu::BindGroup)>,
    figure_draws: Vec<FigureDraw>,
    figure_nodes: Vec<glam::Mat4>,
    figure_uniform: Box<FigureUniform>,
    /// #1140: the scene's modules' looks compiled (None: refused or failed – the core's own shading), the version of
    /// `Space::shading` they are of, what a look's pipelines are made with
    looks: Vec<Option<LookPipes>>,
    looks_version: u64,
    /// why a look is not used, per look (empty: it is)
    looks_refused: Vec<String>,
    look_layout: wgpu::PipelineLayout,
    look_color: wgpu::TextureFormat,
    /// what modules draw (drawn.rs)
    drawn: super::drawn::DrawnGpu,
    /// a tracked phone's camera picture behind the space (way_b/picture.rs)
    #[cfg(any(feature = "way-b", test))]
    camera_picture: Option<crate::way_b::picture::CameraPicture>,
    /// the scene's passes while the look asks for them (prepass.rs), the layouts and format they are made with
    #[cfg(feature = "ink")]
    passes: Option<super::prepass::Passes>,
    #[cfg(feature = "ink")]
    layouts: super::prepass::Layouts,
    #[cfg(feature = "ink")]
    color: wgpu::TextureFormat,
    /// Ink's picture module while the look is Ink, and the things' frames of the frame it draws
    #[cfg(feature = "ink")]
    ink: Option<super::ink::InkGpu>,
    #[cfg(feature = "ink")]
    ink_frames: super::ink::Frames,
    /// the frame as the key light sees it (its shadow pass), and its bind group
    #[cfg(feature = "ink")]
    key_frame: (wgpu::Buffer, wgpu::BindGroup),
}

impl SpaceGpu {
    /// the phone camera's picture from now on: `size` pixels, made when it is asked for or the camera's size changed
    #[cfg(any(feature = "way-b", test))]
    pub fn camera_picture(&mut self, device: &wgpu::Device, size: (u32, u32)) -> &mut crate::way_b::picture::CameraPicture {
        if self.camera_picture.as_ref().is_none_or(|p| p.size != size) {
            self.camera_picture = Some(crate::way_b::picture::CameraPicture::new(device, crate::stage::OFFSCREEN, DEPTH, size));
        }
        self.camera_picture.as_mut().expect("made above")
    }

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, space: &Space, color: wgpu::TextureFormat, size: (u32, u32)) -> SpaceGpu {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("space"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("space frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("space room texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("space frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("space frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() }],
        });
        let room_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("space room"),
            bind_group_layouts: &[Some(&frame_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let being_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("space being"),
            bind_group_layouts: &[Some(&frame_layout)],
            immediate_size: 0,
        });
        let room_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x2];
        let unit_attrs = wgpu::vertex_attr_array![0 => Float32x3];
        let inst_attrs = wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32, 3 => Float32x4, 4 => Float32x4];
        let tube_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        };
        let pipe = |label: &str, layout: &wgpu::PipelineLayout, vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], blend: Option<wgpu::BlendState>, depth_write: bool, cull: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: color, blend, write_mask: wgpu::ColorWrites::COLOR })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let room_vbl = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<RoomVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &room_attrs })];
        let sphere_vbl = [
            Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &unit_attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Sphere>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &inst_attrs }),
        ];
        let tube_vbl = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<TubeVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &tube_attrs })];
        // scans have no reliable winding: no culling in the room; spheres cull their back (a ghost shows its near rim)
        let room_pipe = pipe("space room", &room_layout, "vs_room", "fs_room", &room_vbl, None, true, None);
        let solid_pipe = pipe("space solid", &being_layout, "vs_sphere", "fs_solid", &sphere_vbl, None, true, Some(wgpu::Face::Back));
        let ghost_pipe = pipe("space ghost", &being_layout, "vs_sphere", "fs_ghost", &sphere_vbl, Some(additive), false, Some(wgpu::Face::Back));
        let tube_pipe = pipe("space tube", &being_layout, "vs_tube", "fs_tube", &tube_vbl, Some(additive), false, None);
        // the heads: premultiplied alpha over, depth written; LessEqual – the mood fading in lies on the old one
        let plate_attrs = wgpu::vertex_attr_array![0 => Float32x2];
        let layer_attrs = wgpu::vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4];
        let head_vbl = [
            Some(wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &plate_attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<HeadLayer>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &layer_attrs }),
        ];
        let head_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("space head"),
            layout: Some(&room_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_head"), compilation_options: Default::default(), buffers: &head_vbl },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_head"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: color, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::COLOR })],
            }),
            multiview_mask: None,
            cache: None,
        });
        // #495: the cards – the plate's grid as a flat quad, premultiplied alpha over, depth tested and written (a cut-out:
        // what is clear is discarded)
        let card_attrs = wgpu::vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4];
        let card_vbl = [
            Some(wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &plate_attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<CardInst>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &card_attrs }),
        ];
        let card_pipe = pipe("space card", &room_layout, "vs_card", "fs_card", &card_vbl, Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), true, None);
        let figure_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("space figure"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let figure_pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("space figure"),
            bind_group_layouts: &[Some(&frame_layout), Some(&tex_layout), Some(&figure_layout)],
            immediate_size: 0,
        });
        let figure_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint8x4, 4 => Unorm8x4, 5 => Unorm8x4];
        let figure_vbl = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<FigureVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &figure_attrs })];
        // a character's file may be double sided: no culling, the shader turns the normal to the eye
        let figure_pipe = pipe("space figure", &figure_pipe_layout, "vs_figure", "fs_figure", &figure_vbl, None, true, None);

        // the labels: a quad per character (six vertices from the vertex index) at its button's depth – a pillar in
        // front hides it, the being's own tubes and ghosts don't (they write no depth)
        let glyph_attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4];
        let label_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("space label"),
            layout: Some(&room_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_label"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Glyph>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &glyph_attrs })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_label"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: color, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::COLOR })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let (unit_v, unit_i) = unit_sphere(14, 9);
        let buffer = |label: &str, size: usize, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size.max(16) as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
        };
        let unit_vb = buffer("space unit sphere", unit_v.len() * 12, wgpu::BufferUsages::VERTEX);
        let unit_ib = buffer("space unit sphere idx", unit_i.len() * 4, wgpu::BufferUsages::INDEX);
        let (plate_v, plate_i) = plate(PLATE);
        let plate_vb = buffer("space face plate", plate_v.len() * 8, wgpu::BufferUsages::VERTEX);
        let plate_ib = buffer("space face plate idx", plate_i.len() * 4, wgpu::BufferUsages::INDEX);
        queue.write_buffer(&plate_vb, 0, bytemuck::cast_slice(&plate_v));
        queue.write_buffer(&plate_ib, 0, bytemuck::cast_slice(&plate_i));
        let (ns, nv) = space.capacity();
        let inst_buf = buffer("space spheres", ns * std::mem::size_of::<Sphere>(), wgpu::BufferUsages::VERTEX);
        let tube_vb = buffer("space tubes", nv * std::mem::size_of::<TubeVertex>(), wgpu::BufferUsages::VERTEX);
        let tube_idx = super::being::tube_indices(space.tubes());
        let tube_ib = buffer("space tube idx", tube_idx.len() * 4, wgpu::BufferUsages::INDEX);
        let heads = space.beings().count();
        let head_buf = buffer("space heads", heads * 3 * std::mem::size_of::<HeadLayer>(), wgpu::BufferUsages::VERTEX);
        let cards = space.cards();
        let card_buf = buffer("space cards", cards * std::mem::size_of::<CardInst>(), wgpu::BufferUsages::VERTEX);
        let head_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("space head"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let atlas = Atlas::new(ATLAS_PX);
        let atlas_view = texture(device, queue, &Image { levels: vec![(atlas.w, atlas.h, atlas.pixels.clone())] });
        let atlas_bind = tex_bind(device, &tex_layout, &atlas_view, &head_sampler);
        let label_buf = buffer("space labels", GLYPHS * std::mem::size_of::<Glyph>(), wgpu::BufferUsages::VERTEX);
        let blank_view = texture(device, queue, &Image { levels: vec![(1, 1, vec![255; 4])] });
        let blank = tex_bind(device, &tex_layout, &blank_view, &head_sampler);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("space room"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        queue.write_buffer(&unit_vb, 0, bytemuck::cast_slice(&unit_v));
        queue.write_buffer(&unit_ib, 0, bytemuck::cast_slice(&unit_i));
        queue.write_buffer(&tube_ib, 0, bytemuck::cast_slice(&tube_idx));
        let backdrop = super::backdrop::BackdropGpu::new(device, &tex_layout, color);
        let planes_gpu = super::layers::PlanesGpu::new(device, &room_layout, color, DEPTH);
        let mut drawn = super::drawn::DrawnGpu::new(device, queue, &module, &being_layout, color, DEPTH);
        drawn.size(device, space.drawn_capacity());
        let mut gpu = SpaceGpu {
            room_pipe,
            solid_pipe,
            ghost_pipe,
            tube_pipe,
            frame_buf,
            frame_bind,
            tex_layout,
            sampler,
            room: None,
            backdrop,
            planes_gpu,
            planes: Vec::with_capacity(deck_catalog::layer::MOST),
            unit_vb,
            unit_ib,
            unit_count: unit_i.len() as u32,
            inst_buf,
            tube_vb,
            tube_ib,
            tube_count: tube_idx.len() as u32,
            depth: depth_view(device, size),
            spheres: Vec::with_capacity(ns),
            tubes: Vec::with_capacity(nv),
            generation: space.generation,
            head_pipe,
            plate_vb,
            plate_ib,
            plate_count: plate_i.len() as u32,
            head_buf,
            head_sampler,
            sprites: Vec::new(),
            #[cfg(feature = "media")]
            videos: Vec::new(),
            #[cfg(feature = "media")]
            video_conv: None,
            render: size,
            blank,
            layers: Vec::with_capacity(heads * 3),
            layer_tex: Vec::with_capacity(heads * 3),
            order: Vec::with_capacity(heads),
            card_pipe,
            card_buf,
            cards: Vec::with_capacity(cards),
            card_inst: Vec::with_capacity(cards),
            label_pipe,
            label_buf,
            atlas_bind,
            atlas,
            labels: Vec::with_capacity(LABELS),
            glyphs: Vec::with_capacity(GLYPHS),
            post: (!space.post.is_empty()).then(|| {
                let mut p = PostGpu::new(device, &space.post, color);
                p.resize(device, size);
                p
            }),
            quality: Rung::default(),
            figure_pipe,
            figure_layout,
            figure_meshes: Vec::new(),
            figure_insts: Vec::new(),
            figure_draws: Vec::new(),
            figure_nodes: Vec::new(),
            figure_uniform: Box::new(bytemuck::Zeroable::zeroed()),
            looks: Vec::new(),
            looks_version: 0,
            looks_refused: Vec::new(),
            look_layout: figure_pipe_layout.clone(),
            look_color: color,
            drawn,
            #[cfg(any(feature = "way-b", test))]
            camera_picture: None,
            #[cfg(feature = "ink")]
            passes: None,
            #[cfg(feature = "ink")]
            ink: None,
            #[cfg(feature = "ink")]
            ink_frames: super::ink::Frames::default(),
            #[cfg(feature = "ink")]
            key_frame: {
                let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("space key frame"), size: std::mem::size_of::<FrameUniform>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("space key frame"), layout: &frame_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
                (buf, bind)
            },
            #[cfg(feature = "ink")]
            layouts: super::prepass::Layouts { being: being_layout, room: room_layout, figure: figure_pipe_layout },
            #[cfg(feature = "ink")]
            color,
        };
        gpu.size_figures(device, space.figures_drawn());
        gpu
    }

    /// a palette buffer per member drawn as its figure
    fn size_figures(&mut self, device: &wgpu::Device, n: usize) {
        self.figure_insts = (0..n)
            .map(|_| {
                let buf = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("space figure palette"),
                    size: std::mem::size_of::<FigureUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("space figure"), layout: &self.figure_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
                (buf, bind)
            })
            .collect();
        self.figure_draws = Vec::with_capacity(n);
    }

    /// a figure's mesh on the GPU (its images sRGB, mipmapped on the CPU; a white one for the untextured draws)
    fn upload_figure(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, slot: usize, f: &super::figure::Figure) {
        let vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("figure vertices"),
            size: (f.vertices.len() * std::mem::size_of::<FigureVertex>()).max(16) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vb, 0, bytemuck::cast_slice(&f.vertices));
        let ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("figure indices"),
            size: (f.indices.len() * 4).max(16) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&ib, 0, bytemuck::cast_slice(&f.indices));
        let mut views: Vec<wgpu::TextureView> = f.images.iter().map(|i| texture(device, queue, i)).collect();
        views.push(texture(device, queue, &Image { levels: vec![(1, 1, vec![255; 4])] }));
        let white = views.len() - 1;
        let binds = views.iter().map(|v| tex_bind(device, &self.tex_layout, v, &self.sampler)).collect();
        let draws = f.draws.iter().map(|d| (d.first, d.count, d.image.unwrap_or(white))).collect();
        if self.figure_meshes.len() <= slot {
            self.figure_meshes.resize_with(slot + 1, || None);
        }
        self.figure_meshes[slot] = Some(FigureMesh { vb, ib, draws, binds });
    }

    /// The post pass `effect` from new WGSL – its prelude `common` and its `source` (the dev mode's hot reload, #204):
    /// its pipelines, or None when the scene doesn't list it. Validation errors go to the device's error handler – the
    /// caller scopes them and installs only what compiled (`install_post`).
    pub fn compile_post(&self, device: &wgpu::Device, effect: Effect, common: &str, source: &str) -> Option<Pipes> {
        self.post.as_ref().map(|p| p.compile(device, effect, common, source))
    }

    pub fn install_post(&mut self, effect: Effect, pipes: Pipes) {
        if let Some(p) = self.post.as_mut() {
            p.install(effect, pipes);
        }
    }

    /// The labels' quads this frame (into the preallocated vectors – no allocation): each label beside its button
    /// toward the camera's right, a backing behind its text, the characters a fixed size on the screen (2.6 % of its
    /// height, at least 14 px).
    fn label_glyphs(&mut self, space: &Space, eye: Vec3, height: f32) {
        space.write_labels(&mut self.labels);
        self.glyphs.clear();
        let (cw, ch) = (self.atlas.cell.0 as f32, self.atlas.cell.1 as f32);
        let solid = self.atlas.uv(label::SOLID);
        for l in &self.labels {
            let pos = Vec3::from(l.pos);
            let right = (pos - eye).cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
            // beside the button, a little toward the eye: its own chain's beads don't cut into it
            let toward = (eye - pos).try_normalize().unwrap_or(Vec3::Z);
            let anchor: [f32; 3] = (pos + right * l.offset + toward * l.offset * 1.5).into();
            let h = (height * 0.026).max(14.0) * l.scale;
            let w = h * cw / ch;
            let y = -l.line * h * 1.05;
            let n = l.text.len as f32;
            let a = l.color[3];
            if self.glyphs.len() + l.text.len + 1 > GLYPHS {
                break;
            }
            let top = if l.top { 1.0 } else { 0.0 };
            let back = if l.top { 0.85 } else { 0.6 };
            self.glyphs.push(Glyph { anchor, top, rect: [-0.3 * w, y - 0.5 * h, (n + 0.3) * w, y + 0.5 * h], uv: solid, color: [0.01, 0.012, 0.03, back * a] });
            for (k, &b) in l.text.bytes[..l.text.len].iter().enumerate() {
                if b == b' ' {
                    continue;
                }
                let x = k as f32 * w;
                self.glyphs.push(Glyph { anchor, top, rect: [x, y - 0.5 * h, x + w, y + 0.5 * h], uv: self.atlas.uv(label::glyph(b)), color: l.color });
            }
        }
    }

    /// Before a frame: the room once it arrived, the sprites the loader finished, and buffers sized anew when beings
    /// came or went (a join – not a frame's work).
    pub fn sync(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, space: &mut Space) {
        let plan = space.render_plan(self.quality);
        self.sync_with(device, queue, space, plan);
    }

    /// `sync` for the plan `draw_with` will draw: the scene's passes made when it asks for them, dropped when not.
    pub fn sync_with(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, space: &mut Space, plan: Plan) {
        #[cfg(feature = "ink")]
        if !plan.passes {
            self.passes = None;
            self.ink = None;
        } else {
            if self.passes.is_none() {
                let pipes = self.passes_pipes(device);
                self.passes = Some(super::prepass::Passes::new(device, pipes, self.color, self.render));
            }
            if space.ink.is_some() {
                let color = self.color;
                let ink = self.ink.get_or_insert_with(|| super::ink::InkGpu::new(device, color));
                if let Some(Ok(t)) = self.passes.as_ref().map(|p| p.targets.as_ref()) {
                    ink.bind(device, t);
                }
            } else {
                self.ink = None;
            }
        }
        #[cfg(not(feature = "ink"))]
        let _ = plan;
        if let Some(room) = space.take_set() {
            #[cfg(not(target_arch = "wasm32"))]
            let t = std::time::Instant::now();
            self.upload_room(device, queue, &room);
            #[cfg(not(target_arch = "wasm32"))]
            tracing::info!("room on the GPU in {:.0} ms", t.elapsed().as_secs_f32() * 1000.0);
        }
        self.planes_gpu.reserve(device, space.layers.list.len() + space.parts.len());
        for slot in space.figures.take_fresh() {
            if let Some(f) = space.figures.get(slot) {
                self.upload_figure(device, queue, slot, f);
            }
        }
        self.compile_looks(device, space);
        for (slot, img) in space.portraits.take() {
            let view = texture(device, queue, &img);
            if self.sprites.len() <= slot {
                self.sprites.resize_with(slot + 1, || None);
            }
            self.sprites[slot] = Some(tex_bind(device, &self.tex_layout, &view, &self.head_sampler));
        }
        #[cfg(feature = "media")]
        for (slot, pic) in space.portraits.take_frames() {
            if self.videos.len() <= slot {
                self.videos.resize_with(slot + 1, || None);
                self.sprites.resize_with(self.sprites.len().max(slot + 1), || None);
            }
            // a slot's picture covers the screen at most (a background): FSR up to that, by the rung
            let conv = self.video_conv.get_or_insert_with(|| crate::video::Converter::new(device));
            let up = crate::video::upscale_to(pic.width, pic.height, self.render, self.quality.fsr());
            if crate::video::upload(device, queue, conv, &pic, true, up, &mut self.videos[slot]) {
                let view = &self.videos[slot].as_ref().expect("uploaded").view;
                self.sprites[slot] = Some(tex_bind(device, &self.tex_layout, view, &self.head_sampler));
            }
        }
        if space.generation != self.generation {
            self.generation = space.generation;
            let buffer = |label: &str, size: usize, usage: wgpu::BufferUsages| {
                device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: size.max(16) as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
            };
            let (ns, nv) = space.capacity();
            self.inst_buf = buffer("space spheres", ns * std::mem::size_of::<Sphere>(), wgpu::BufferUsages::VERTEX);
            self.tube_vb = buffer("space tubes", nv * std::mem::size_of::<TubeVertex>(), wgpu::BufferUsages::VERTEX);
            let idx = super::being::tube_indices(space.tubes());
            self.tube_ib = buffer("space tube idx", idx.len() * 4, wgpu::BufferUsages::INDEX);
            queue.write_buffer(&self.tube_ib, 0, bytemuck::cast_slice(&idx));
            self.tube_count = idx.len() as u32;
            let heads = space.beings().count();
            self.head_buf = buffer("space heads", heads * 3 * std::mem::size_of::<HeadLayer>(), wgpu::BufferUsages::VERTEX);
            self.spheres = Vec::with_capacity(ns);
            self.tubes = Vec::with_capacity(nv);
            self.layers = Vec::with_capacity(heads * 3);
            self.layer_tex = Vec::with_capacity(heads * 3);
            self.order = Vec::with_capacity(heads);
            let cards = space.cards();
            self.card_buf = buffer("space cards", cards * std::mem::size_of::<CardInst>(), wgpu::BufferUsages::VERTEX);
            self.cards = Vec::with_capacity(cards);
            self.card_inst = Vec::with_capacity(cards);
            self.size_figures(device, space.figures_drawn());
            self.drawn.size(device, space.drawn_capacity());
            self.drawn.models(device, queue, space.drawn());
        }
    }

    /// this frame's figures: each member's palette posed (its clip at the show's time) into its buffer – no allocation
    /// once the scratch has grown to the largest figure
    fn figures(&mut self, queue: &wgpu::Queue, space: &Space, time: f32) {
        space.write_figures(&mut self.figure_draws);
        self.figure_draws.truncate(self.figure_insts.len());
        for (d, (buf, _)) in self.figure_draws.iter().zip(&self.figure_insts) {
            let Some(f) = space.figures.get(d.slot) else { continue };
            let n = f.anatomy.nodes.len();
            if self.figure_nodes.len() < n {
                self.figure_nodes.resize(n, glam::Mat4::IDENTITY);
            }
            let u = &mut *self.figure_uniform;
            f.pose_clip(d.clip, time, d.world, &mut self.figure_nodes[..n], &mut u.joints);
            u.look = [d.glow, d.hue, d.pulse, 0.0];
            u.object = [d.object.0, 0, 0, 0];
            u.knobs = match usize::from(d.look).checked_sub(1).and_then(|k| space.shading.list.get(k)) {
                Some((_, look)) => super::look_shading::knob_rows(&look.knobs),
                None => [[0.0; 4]; 4],
            };
            queue.write_buffer(buf, 0, bytemuck::bytes_of(u));
        }
    }

    /// #495: this frame's cards, far to near (they blend over each other), as GPU instances – no allocation
    fn cards(&mut self, space: &Space, eye: Vec3) {
        space.write_cards(eye, &mut self.cards);
        self.cards.sort_unstable_by(|a, b| (b.feet - eye).length_squared().total_cmp(&(a.feet - eye).length_squared()));
        self.card_inst.clear();
        for c in &self.cards {
            let shown = c.picture.filter(|&s| self.sprites.get(s).is_some_and(Option::is_some));
            self.card_inst.push(CardInst {
                feet: c.feet.into(),
                glow: c.glow,
                right: c.right.into(),
                hue: c.hue,
                up: c.up.into(),
                pulse: c.pulse,
                more: [if shown.is_some() { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
                object: c.object.0,
            });
        }
    }

    /// the heads' layers this frame, far to near (into the preallocated vectors – no allocation)
    fn heads(&mut self, space: &Space, eye: Vec3) {
        self.layers.clear();
        self.layer_tex.clear();
        self.order.clear();
        for (i, b) in space.beings().enumerate() {
            self.order.push(((b.head.pos - eye).length_squared(), i));
        }
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for k in 0..self.order.len() {
            let Some(b) = space.beings().nth(self.order[k].1) else { continue };
            let h = &b.head;
            let flat = Vec3::new(eye.x - h.pos.x, 0.0, eye.z - h.pos.z);
            let fwd = flat.try_normalize().unwrap_or(Vec3::Z);
            let right = Vec3::Y.cross(fwd);
            let have = |s: Option<usize>| s.filter(|&s| self.sprites.get(s).is_some_and(Option::is_some));
            let now = have(space.portraits.pick_near(&h.sprites, h.near.get(h.mood), h.mood));
            let before = have(space.portraits.pick_near(&h.sprites, h.near.get(h.prev), h.prev));
            let layer = |alpha: f32, layer: f32, face: bool| HeadLayer {
                center: h.pos.into(),
                size: h.radius * 1.35,
                right: right.into(),
                bulge: BULGE,
                up: [0.0, 1.0, 0.0],
                alpha,
                fwd: fwd.into(),
                layer,
                extra: [b.glow, b.hue, h.walk.energy, if face { 1.0 } else { 0.0 }],
                more: [b.strain, 0.0, 0.0, 0.0],
                object: b.object.0,
            };
            // the machine behind (the silhouette of the face it carries), then the portrait: the old mood under the new
            self.layers.push(layer(1.0, 0.0, now.is_some()));
            self.layer_tex.push(now);
            if h.fade < 1.0 && before.is_some() && before != now {
                self.layers.push(layer(1.0, 1.0, true));
                self.layer_tex.push(before);
            }
            self.layers.push(layer(if before.is_some() && before != now { h.fade } else { 1.0 }, 1.0, now.is_some()));
            self.layer_tex.push(now);
        }
    }

    /// #220: the knobs of a quality rung from the next frame on (the render size is the caller's: `resize`)
    pub fn set_quality(&mut self, rung: Rung) {
        self.quality = rung;
    }

    /// the depth buffer follows the render size
    pub fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        self.render = size;
        self.depth = depth_view(device, size);
        if let Some(p) = self.post.as_mut() {
            p.resize(device, size);
        }
        #[cfg(feature = "ink")]
        if let Some(p) = self.passes.as_mut() {
            p.resize(device, size);
            if let (Some(ink), Ok(t)) = (self.ink.as_mut(), p.targets.as_ref()) {
                ink.bind(device, t);
            }
        }
    }

    /// The room on the GPU: one vertex / index buffer, a texture per image (sRGB, mipmapped on the CPU), a white one
    /// for the untextured draws.
    pub fn upload_room(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, room: &Model) {
        let vb = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("room vertices"),
            size: (room.vertices.len() * std::mem::size_of::<RoomVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vb, 0, bytemuck::cast_slice(&room.vertices));
        let ib = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("room indices"),
            size: (room.indices.len() * 4) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&ib, 0, bytemuck::cast_slice(&room.indices));
        let mut views: Vec<wgpu::TextureView> = room.images.iter().map(|i| texture(device, queue, i)).collect();
        views.push(texture(device, queue, &Image { levels: vec![(1, 1, vec![255; 4])] }));
        let white = views.len() - 1;
        let binds = views.iter().map(|v| tex_bind(device, &self.tex_layout, v, &self.sampler)).collect();
        let draws = room.draws.iter().map(|d| (d.first, d.count, d.image.unwrap_or(white))).collect();
        self.room = Some(RoomGpu { vb, ib, draws, binds });
    }

    /// One frame of the space into `target` (the node's texture, `size` = its size). `time` drives the shimmer.
    pub fn draw(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, size: (u32, u32), space: &Space, time: f32) {
        let plan = space.render_plan(self.quality);
        self.draw_with(queue, enc, target, size, space, time, plan);
    }

    /// `draw` in the render plan `draw` (the look's, `sync_with` saw it). With `draw.passes` the scene goes into the
    /// passes (`passes`, at `look::SCALE` times the render size, the post stack not run) and `target` is the look's
    /// picture module's; passes this GPU refused (`refused`) draw nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_with(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, size: (u32, u32), space: &Space, time: f32, draw: Plan) {
        // Ink holds line and tone on the show clock: the frame drawn at the start of the held stretch (look.rs `held`)
        let time = space.ink.filter(|_| draw.passes).map_or(time, |c| c.held(f64::from(time)) as f32);
        let target_size = size;
        // the size the scene is drawn at: the target's, or its passes'
        let size = if draw.passes {
            #[cfg(feature = "ink")]
            match self.passes.as_ref().map(|p| p.targets.as_ref()) {
                Some(Ok(t)) => t.size,
                _ => return,
            }
            // a build without a look that has passes never plans them: look.rs `carried` refuses the look by its name
            #[cfg(not(feature = "ink"))]
            return;
        } else {
            size
        };
        let solid = space.write(&mut self.spheres, &mut self.tubes) as u32;
        // the background's colour is what the space clears to and fades into (display values; the fog's are linear)
        let clear = if draw.clay { space.backdrop.ground } else { space.backdrop.clear() };
        let lin = |c: f32| c.powf(2.2);
        let all = self.spheres.len() as u32;
        queue.write_buffer(&self.inst_buf, 0, bytemuck::cast_slice(&self.spheres));
        queue.write_buffer(&self.tube_vb, 0, bytemuck::cast_slice(&self.tubes));
        let cam = &space.camera;
        space.layer_planes(false, &mut self.planes);
        let eye: Vec3 = cam.eye();
        let layers = self.planes.len();
        space.part_planes(&mut self.planes);
        if self.planes.len() > layers {
            self.planes.sort_by(|a, b| b.middle.distance_squared(eye).total_cmp(&a.middle.distance_squared(eye)));
        }
        self.planes_gpu.write(queue, &self.planes);
        self.heads(space, eye);
        queue.write_buffer(&self.head_buf, 0, bytemuck::cast_slice(&self.layers));
        self.cards(space, eye);
        queue.write_buffer(&self.card_buf, 0, bytemuck::cast_slice(&self.card_inst));
        self.figures(queue, space, if draw.clips { time } else { space.clip_time });
        self.drawn.write(queue, space);
        self.label_glyphs(space, eye, size.1 as f32);
        queue.write_buffer(&self.label_buf, 0, bytemuck::cast_slice(&self.glyphs));
        let mut lights = [[0.0; 8]; MAX_LIGHTS];
        // the light objects light every look; the beings' glow only within the look's budget
        let lit = if draw.lights > 0 { space.write_lights(eye, &mut lights[..draw.lights]) } else { space.part_lights(&mut lights) };
        let light = space.clay_light();
        let u = FrameUniform {
            view_proj: cam.view_proj(size.0 as f32 / size.1.max(1) as f32).to_cols_array_2d(),
            // w: the core's own key lights what has no baked light (1), or a light object does (0)
            eye: [eye.x, eye.y, eye.z, if draw.key { 1.0 } else { 0.0 }],
            look: [time, space.light, space.being.glow, space.being.hue],
            fog: [lin(clear[0]), lin(clear[1]), lin(clear[2]), if draw.fog { FOG_DENSITY } else { 0.0 }],
            clay_key: light.key,
            clay_rim: light.rim,
            screen: [size.0 as f32, size.1 as f32, lit as f32, if draw.clay { 2.0 } else if draw.glow { 0.0 } else { 1.0 }],
            lights,
        };
        queue.write_buffer(&self.frame_buf, 0, bytemuck::bytes_of(&u));
        #[cfg(feature = "ink")]
        if draw.passes {
            self.draw_passes(queue, enc, space, &draw, (solid, all), clear);
            if let Some(controls) = space.ink {
                let key = super::ink::Key::of(glam::Vec3::from_slice(&light.key[..3]), cam.target, cam.eye().distance(cam.target));
                let seen = FrameUniform { view_proj: key.view_proj.to_cols_array_2d(), eye: key.eye.extend(1.0).to_array(), ..u };
                queue.write_buffer(&self.key_frame.0, 0, bytemuck::bytes_of(&seen));
                if let Some(s) = self.ink.as_ref().map(super::ink::InkGpu::shadow) {
                    self.draw_semantic(enc, &self.key_frame.1, (&s.normal, &s.depth_object, &s.depth), &draw, solid);
                }
                self.draw_ink(queue, enc, target, (target_size, size), space, controls, u.view_proj, light.rim[3], &key);
            }
            return;
        }
        let _ = target_size;
        // the post stack (#204): the space into its first texture when a pass runs this frame, else into the target
        let plan = draw.post;
        let post = self.post.as_ref().filter(|_| !plan.is_empty()).and_then(|p| p.scene().map(|s| (p, s)));
        let final_target = target;
        let target = post.map_or(target, |(_, s)| s);
        let mut rp = space_pass(enc, target, &self.depth, clear);
        #[cfg(any(feature = "way-b", test))]
        if let Some(p) = &self.camera_picture {
            p.draw(queue, &mut rp, size);
        }
        self.forward(&mut rp, &draw, solid, all);
        drop(rp);
        if let Some((p, _)) = post {
            p.run(queue, enc, &plan, &space.post_knobs, &space.post, final_target);
        }
        if let Some((slot, rect)) = space.backdrop.image(&space.portraits, size).filter(|_| !draw.clay) {
            if let Some(Some(bind)) = self.sprites.get(slot) {
                self.backdrop.draw(queue, enc, final_target, bind, rect);
            }
        }
    }

    /// the forward pass's draws: the opaque 3D, the heads, the cards, the planes, then what glows and the labels
    fn forward(&self, rp: &mut wgpu::RenderPass<'_>, draw: &Plan, solid: u32, all: u32) {
        rp.set_bind_group(0, &self.frame_bind, &[]);
        if let Some(room) = &self.room {
            rp.set_pipeline(&self.room_pipe);
            rp.set_vertex_buffer(0, room.vb.slice(..));
            rp.set_index_buffer(room.ib.slice(..), wgpu::IndexFormat::Uint32);
            for &(first, count, bind) in &room.draws {
                rp.set_bind_group(1, &room.binds[bind], &[]);
                rp.draw_indexed(first..first + count, 0, 0..1);
            }
        }
        self.draw_figures_looked(rp);
        self.drawn.draw(rp);
        rp.set_pipeline(&self.solid_pipe);
        rp.set_vertex_buffer(0, self.unit_vb.slice(..));
        rp.set_vertex_buffer(1, self.inst_buf.slice(..));
        rp.set_index_buffer(self.unit_ib.slice(..), wgpu::IndexFormat::Uint32);
        rp.draw_indexed(0..self.unit_count, 0, 0..solid);
        self.draw_heads(rp, &self.head_pipe);
        // #495: the cards, far to near, each with its picture (or the blank: a standee)
        self.draw_cards(rp, &self.card_pipe);
        // the planes as they are; in the lit pass opaque where they cover, a sheet without a picture plain paper there
        #[cfg(feature = "ink")]
        if let Some(passes) = self.passes.as_ref().filter(|_| draw.passes) {
            self.planes_gpu.draw_with(rp, &passes.pipes.plane_lit, self.planes.iter().map(|p| self.plane_picture(p, draw)));
        }
        if !draw.clay {
            self.planes_gpu.draw(rp, self.planes.iter().map(|p| self.plane_picture(p, draw)));
        }
        rp.set_pipeline(&self.tube_pipe);
        rp.set_vertex_buffer(0, self.tube_vb.slice(..));
        rp.set_index_buffer(self.tube_ib.slice(..), wgpu::IndexFormat::Uint32);
        rp.draw_indexed(0..self.tube_count, 0, 0..1);
        rp.set_pipeline(&self.ghost_pipe);
        rp.set_vertex_buffer(0, self.unit_vb.slice(..));
        rp.set_vertex_buffer(1, self.inst_buf.slice(..));
        rp.set_index_buffer(self.unit_ib.slice(..), wgpu::IndexFormat::Uint32);
        if draw.glow {
            rp.draw_indexed(0..self.unit_count, 0, solid..all);
        }
        if !draw.clay && !self.glyphs.is_empty() {
            rp.set_pipeline(&self.label_pipe);
            rp.set_bind_group(1, &self.atlas_bind, &[]);
            rp.set_vertex_buffer(0, self.label_buf.slice(..));
            rp.draw(0..6, 0..self.glyphs.len() as u32);
        }
    }

    /// a plane's picture as drawn: its own once here; with the passes a sheet that has none is plain paper
    fn plane_picture(&self, p: &super::layers::Plane, draw: &Plan) -> Option<&wgpu::BindGroup> {
        match p.picture {
            Some(slot) => self.sprites.get(slot).and_then(Option::as_ref),
            None => draw.passes.then_some(&self.blank),
        }
    }

    /// #1140: the figures in the forward pass, each with its look's pipeline (the core's own without one), then the
    /// outlines of those whose look brings one
    fn draw_figures_looked(&self, rp: &mut wgpu::RenderPass<'_>) {
        if self.looks.iter().all(Option::is_none) {
            return self.draw_figures(rp, &self.figure_pipe);
        }
        let pipes = |d: &FigureDraw| usize::from(d.look).checked_sub(1).and_then(|k| self.looks.get(k)?.as_ref());
        for hull in [false, true] {
            for (d, (_, inst)) in self.figure_draws.iter().zip(&self.figure_insts) {
                let Some(Some(mesh)) = self.figure_meshes.get(d.slot) else { continue };
                let pipe = match (hull, pipes(d)) {
                    (false, Some(p)) => &p.shade,
                    (false, None) => &self.figure_pipe,
                    (true, Some(LookPipes { hull: Some(h), .. })) => h,
                    (true, _) => continue,
                };
                rp.set_pipeline(pipe);
                rp.set_bind_group(2, inst, &[]);
                rp.set_vertex_buffer(0, mesh.vb.slice(..));
                rp.set_index_buffer(mesh.ib.slice(..), wgpu::IndexFormat::Uint32);
                for &(first, count, bind) in &mesh.draws {
                    rp.set_bind_group(1, &mesh.binds[bind], &[]);
                    rp.draw_indexed(first..first + count, 0, 0..1);
                }
            }
        }
    }

    /// #1140: the scene's looks compiled anew when they changed; one the check refuses or that does not compile stays
    /// None (the core's own shading), said once in the log
    fn compile_looks(&mut self, device: &wgpu::Device, space: &Space) {
        if space.shading.version == self.looks_version {
            return;
        }
        self.looks_version = space.shading.version;
        self.looks_refused.clear();
        self.looks = space.shading.list.iter().map(|(node, look)| match self.compile_look(device, &look.text) {
            Ok(p) => Some(p),
            Err(why) => {
                tracing::warn!("node '{node}': its look is not used ({why}) – the parts keep the core's shading");
                self.looks_refused.push(format!("{node}: {why}"));
                None
            }
        }).collect();
    }

    /// #1140: the scene's looks that are not used and why (`<node>: <reason>`), for the HUD and the tests
    pub fn looks_refused(&self) -> &[String] {
        &self.looks_refused
    }

    fn compile_look(&self, device: &wgpu::Device, text: &str) -> Result<LookPipes, String> {
        use std::future::Future;
        use std::task::{Context, Poll, Waker};
        if let Some(why) = super::look_shading::problem(text) {
            return Err(why);
        }
        let hull = super::look_shading::has_outline(text);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("space look"), source: wgpu::ShaderSource::Wgsl(super::look_shading::composed(SHADER, text).into()) });
        let figure_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint8x4, 4 => Unorm8x4, 5 => Unorm8x4];
        let figure_vbl = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<FigureVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &figure_attrs })];
        let pipe = |label: &str, vs: &str, fs: &str, cull: Option<wgpu::Face>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&self.look_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &figure_vbl },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fs),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format: self.look_color, blend: None, write_mask: wgpu::ColorWrites::COLOR })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shade = pipe("space look", "vs_figure", "fs_figure_look", None);
        // the outline: the model pushed out, its sides facing away only (the fragment keeps those by their normal – a
        // model's winding may be mirrored); the model itself hides the rest
        let hull = hull.then(|| pipe("space look outline", "vs_figure_hull", "fs_figure_hull", None));
        // the native and WebGL devices answer at once; a browser's WebGPU later (then the pipeline is used as made)
        let mut popped = std::pin::pin!(scope.pop());
        if let Poll::Ready(Some(e)) = popped.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return Err(format!("it does not compile: {e}"));
        }
        Ok(LookPipes { shade, hull })
    }

    fn draw_figures(&self, rp: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline) {
        if self.figure_draws.is_empty() {
            return;
        }
        rp.set_pipeline(pipe);
        for (d, (_, inst)) in self.figure_draws.iter().zip(&self.figure_insts) {
            let Some(Some(mesh)) = self.figure_meshes.get(d.slot) else { continue };
            rp.set_bind_group(2, inst, &[]);
            rp.set_vertex_buffer(0, mesh.vb.slice(..));
            rp.set_index_buffer(mesh.ib.slice(..), wgpu::IndexFormat::Uint32);
            for &(first, count, bind) in &mesh.draws {
                rp.set_bind_group(1, &mesh.binds[bind], &[]);
                rp.draw_indexed(first..first + count, 0, 0..1);
            }
        }
    }

    fn draw_heads(&self, rp: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline) {
        rp.set_pipeline(pipe);
        rp.set_vertex_buffer(0, self.plate_vb.slice(..));
        rp.set_vertex_buffer(1, self.head_buf.slice(..));
        rp.set_index_buffer(self.plate_ib.slice(..), wgpu::IndexFormat::Uint32);
        for (i, tex) in self.layer_tex.iter().enumerate() {
            let bind = tex.and_then(|s| self.sprites[s].as_ref()).unwrap_or(&self.blank);
            rp.set_bind_group(1, bind, &[]);
            rp.draw_indexed(0..self.plate_count, 0, i as u32..i as u32 + 1);
        }
    }

    fn draw_cards(&self, rp: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline) {
        rp.set_pipeline(pipe);
        rp.set_vertex_buffer(0, self.plate_vb.slice(..));
        rp.set_vertex_buffer(1, self.card_buf.slice(..));
        rp.set_index_buffer(self.plate_ib.slice(..), wgpu::IndexFormat::Uint32);
        for (i, c) in self.cards.iter().enumerate() {
            let bind = c.picture.and_then(|s| self.sprites.get(s)).and_then(Option::as_ref).unwrap_or(&self.blank);
            rp.set_bind_group(1, bind, &[]);
            rp.draw_indexed(0..self.plate_count, 0, i as u32..i as u32 + 1);
        }
    }
}

/// the space's pass into `target` over `depth`, both cleared
fn space_pass<'e>(enc: &'e mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, clear: [f32; 3]) -> wgpu::RenderPass<'e> {
    enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some("space"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color { r: f64::from(clear[0]), g: f64::from(clear[1]), b: f64::from(clear[2]), a: 1.0 }),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
    })
}

/// The scene's passes (prepass.rs): the views a look's picture module samples, at `size`.
#[cfg(feature = "ink")]
pub struct PassViews<'a> {
    pub size: (u32, u32),
    /// `Pass::Lit`, the target's format
    pub lit: &'a wgpu::TextureView,
    /// `Pass::Normal`, `prepass::NORMAL`
    pub normal: &'a wgpu::TextureView,
    /// `Pass::Depth` and `Pass::Object`, `prepass::DEPTH_OBJECT`
    pub depth_object: &'a wgpu::TextureView,
}

#[cfg(feature = "ink")]
impl SpaceGpu {
    /// the scene's passes as the last `draw_with` left them, while the look asks for them and this GPU holds them
    pub fn passes(&self) -> Option<PassViews<'_>> {
        let t = self.passes.as_ref()?.targets.as_ref().ok()?;
        Some(PassViews { size: t.size, lit: &t.lit_view, normal: &t.normal_view, depth_object: &t.depth_object_view })
    }

    /// the passes' textures, for a copy (a still, a test)
    pub fn pass_textures(&self) -> Option<&super::prepass::Targets> {
        self.passes.as_ref()?.targets.as_ref().ok()
    }

    /// why this GPU does not draw the passes the look asks for (`prepass::fits`), with its numbers
    pub fn refused(&self) -> Option<&str> {
        self.passes.as_ref()?.targets.as_ref().err().map(String::as_str)
    }

    /// the frame in the passes: the forward pass into `lit`, then every thing that writes depth into the semantic
    /// targets, over one depth buffer cleared for each; the background picture over `lit`
    fn draw_passes(&self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, space: &Space, draw: &Plan, (solid, all): (u32, u32), clear: [f32; 3]) {
        let Some(passes) = self.passes.as_ref() else { return };
        let Ok(t) = passes.targets.as_ref() else { return };
        let mut rp = space_pass(enc, &t.lit_view, &t.depth, clear);
        self.forward(&mut rp, draw, solid, all);
        drop(rp);
        self.draw_semantic(enc, &self.frame_bind, (&t.normal_view, &t.depth_object_view, &t.depth), draw, solid);
        if let Some((slot, rect)) = space.backdrop.image(&space.portraits, t.size).filter(|_| !draw.clay) {
            if let Some(Some(bind)) = self.sprites.get(slot) {
                self.backdrop.draw(queue, enc, &t.lit_view, bind, rect);
            }
        }
    }

    /// every thing that writes depth into the semantic targets (normal, depth + object), seen as `frame` says
    fn draw_semantic(&self, enc: &mut wgpu::CommandEncoder, frame: &wgpu::BindGroup, (normal, depth_object, depth): (&wgpu::TextureView, &wgpu::TextureView, &wgpu::TextureView), draw: &Plan, solid: u32) {
        let Some(passes) = self.passes.as_ref() else { return };
        let target = |view| Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } });
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("space passes"),
            color_attachments: &[target(normal), target(depth_object)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let pipes = &passes.pipes;
        rp.set_bind_group(0, frame, &[]);
        if let Some(room) = &self.room {
            rp.set_pipeline(&pipes.room);
            rp.set_vertex_buffer(0, room.vb.slice(..));
            rp.set_index_buffer(room.ib.slice(..), wgpu::IndexFormat::Uint32);
            for &(first, count, _) in &room.draws {
                rp.draw_indexed(first..first + count, 0, 0..1);
            }
        }
        self.draw_figures(&mut rp, &pipes.figure);
        self.drawn.draw_with(&mut rp, &pipes.drawn);
        rp.set_pipeline(&pipes.solid);
        rp.set_vertex_buffer(0, self.unit_vb.slice(..));
        rp.set_vertex_buffer(1, self.inst_buf.slice(..));
        rp.set_index_buffer(self.unit_ib.slice(..), wgpu::IndexFormat::Uint32);
        rp.draw_indexed(0..self.unit_count, 0, 0..solid);
        self.draw_heads(&mut rp, &pipes.head);
        self.draw_cards(&mut rp, &pipes.card);
        self.planes_gpu.draw_with(&mut rp, &pipes.plane, self.planes.iter().map(|p| self.plane_picture(p, draw)));
    }

    /// Ink's picture from the passes into `target`: the things' frames at the held time (figures, cards, planes), then
    /// the module (space/ink.rs)
    #[allow(clippy::too_many_arguments)]
    fn draw_ink(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, (size, pass): ((u32, u32), (u32, u32)), space: &Space, controls: crate::look::ink::Controls, view_proj: [[f32; 4]; 4], fill: f32, key: &super::ink::Key) {
        let frames = &mut self.ink_frames;
        frames.clear();
        for d in &self.figure_draws {
            frames.push(d.object, d.world);
        }
        for c in &self.cards {
            frames.push_plane(c.object, c.feet, c.right, c.up);
        }
        for p in &self.planes {
            frames.push_plane(p.object, p.middle, p.across, p.up);
        }
        let cam = &space.camera;
        let frame = super::ink::Frame {
            view_proj: glam::Mat4::from_cols_array_2d(&view_proj),
            eye: cam.eye(),
            near: cam.eye().distance(cam.target) * NEAR,
            fill: 0.08 + 0.24 * fill,
            controls,
            key: *key,
        };
        if let Some(ink) = self.ink.as_mut() {
            ink.draw(queue, enc, target, (size, pass), &frame, &self.ink_frames);
        }
    }

    /// the semantic pass's pipelines: each kind's forward vertex and coverage with its object id (shaders/passes)
    fn passes_pipes(&self, device: &wgpu::Device) -> super::prepass::Pipes {
        use super::prepass::{pipeline, OUT, SPACE};
        let source = [SHADER, OUT, SPACE].concat();
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("space passes"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let l = &self.layouts;
        let less = wgpu::CompareFunction::Less;
        let room_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4, 2 => Float32x2, 3 => Uint32];
        let room = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<RoomVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &room_attrs })];
        let figure_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Uint8x4, 4 => Unorm8x4, 5 => Unorm8x4];
        let figure = [Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<FigureVertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &figure_attrs })];
        let unit_attrs = wgpu::vertex_attr_array![0 => Float32x3];
        let sphere_attrs = wgpu::vertex_attr_array![1 => Float32x3, 2 => Float32, 3 => Float32x4, 4 => Float32x4, 5 => Uint32];
        let sphere = [
            Some(wgpu::VertexBufferLayout { array_stride: 12, step_mode: wgpu::VertexStepMode::Vertex, attributes: &unit_attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Sphere>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &sphere_attrs }),
        ];
        let plate_attrs = wgpu::vertex_attr_array![0 => Float32x2];
        let head_attrs = wgpu::vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Uint32];
        let head = [
            Some(wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &plate_attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<HeadLayer>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &head_attrs }),
        ];
        let card_attrs = wgpu::vertex_attr_array![1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Uint32];
        let card = [
            Some(wgpu::VertexBufferLayout { array_stride: 8, step_mode: wgpu::VertexStepMode::Vertex, attributes: &plate_attrs }),
            Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<CardInst>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &card_attrs }),
        ];
        super::prepass::Pipes {
            room: pipeline(device, "space room passes", &module, &l.being, ("vs_room_pass", "fs_room_pass"), &room, less),
            figure: pipeline(device, "space figure passes", &module, &l.figure, ("vs_figure", "fs_figure_pass"), &figure, less),
            drawn: super::drawn::DrawnGpu::passes_pipe(device, &module, &l.being),
            solid: pipeline(device, "space solid passes", &module, &l.being, ("vs_sphere_pass", "fs_shape_pass"), &sphere, less),
            head: pipeline(device, "space head passes", &module, &l.room, ("vs_head_pass", "fs_head_pass"), &head, wgpu::CompareFunction::LessEqual),
            card: pipeline(device, "space card passes", &module, &l.room, ("vs_card_pass", "fs_card_pass"), &card, less),
            plane: super::layers::PlanesGpu::passes_pipe(device, &l.room),
            plane_lit: super::layers::PlanesGpu::lit_pipe(device, &l.room, self.color),
        }
    }
}

fn depth_view(device: &wgpu::Device, (w, h): (u32, u32)) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("space depth"),
            size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

/// an sRGB texture with the mip chain the loader made
fn texture(device: &wgpu::Device, queue: &wgpu::Queue, img: &Image) -> wgpu::TextureView {
    let (w, h, _) = &img.levels[0];
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("room image"),
        size: wgpu::Extent3d { width: *w, height: *h, depth_or_array_layers: 1 },
        mip_level_count: img.levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip, (lw, lh, px)) in img.levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: mip as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            px,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * 4), rows_per_image: None },
            wgpu::Extent3d { width: *lw, height: *lh, depth_or_array_layers: 1 },
        );
    }
    tex.create_view(&Default::default())
}

fn tex_bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, view: &wgpu::TextureView, sampler: &wgpu::Sampler) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("space texture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

/// the face plate: an `n` × `n` grid over [-1, 1]² (the shader bulges it and turns it to the eye)
fn plate(n: u32) -> (Vec<[f32; 2]>, Vec<u32>) {
    let mut v = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            v.push([i as f32 / n as f32 * 2.0 - 1.0, j as f32 / n as f32 * 2.0 - 1.0]);
        }
    }
    let mut idx = Vec::new();
    for j in 0..n {
        for i in 0..n {
            let a = j * (n + 1) + i;
            let b = a + n + 1;
            idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    (v, idx)
}

/// a UV sphere of radius 1: `lon` × `lat` quads (its normals = its positions)
fn unit_sphere(lon: u32, lat: u32) -> (Vec<UnitVertex>, Vec<u32>) {
    let mut v = Vec::new();
    for j in 0..=lat {
        let theta = std::f32::consts::PI * j as f32 / lat as f32;
        for i in 0..=lon {
            let phi = std::f32::consts::TAU * i as f32 / lon as f32;
            v.push(UnitVertex { pos: [theta.sin() * phi.cos(), theta.cos(), theta.sin() * phi.sin()] });
        }
    }
    let mut idx = Vec::new();
    for j in 0..lat {
        for i in 0..lon {
            let a = j * (lon + 1) + i;
            let b = a + lon + 1;
            idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    (v, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_look_modes_keep_detail_and_previs_distinct_from_clay() {
        use deck_story::story::SceneLook::*;
        assert!(!Blocking.clips() && Blocking.clay() && !Blocking.fog() && !Blocking.effects());
        assert!(Previs.clips() && !Previs.clay() && Previs.fog() && !Previs.effects());
        assert!(Detail.clips() && !Detail.clay() && Detail.fog() && Detail.effects());
    }

    #[test]
    fn scene_look_shader_validates() {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("GPU adapter");
        let (device, _) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        let _module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene look validation"), source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
    }

    #[test]
    fn the_unit_sphere_faces_outward() {
        let (v, idx) = unit_sphere(14, 9);
        assert!(v.iter().all(|x| (Vec3::from(x.pos).length() - 1.0).abs() < 1e-5));
        let mut outward = 0;
        for t in idx.chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(v[i as usize].pos));
            let n = (b - a).cross(c - a);
            if n.length() > 1e-6 {
                assert!(n.dot(a + b + c) > 0.0, "a triangle facing in");
                outward += 1;
            }
        }
        assert!(outward > 200);
    }
}
