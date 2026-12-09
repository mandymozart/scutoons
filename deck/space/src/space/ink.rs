//! Ink's picture module on the GPU (look.rs `ink`, shaders/look/ink.wgsl): the scene's passes (prepass.rs) in, one
//! picture out into the target, brought down from the passes' size once. Its table of frames carries, for each thing
//! that has a frame of its own, world → that frame at the held time, so a dot lies on the thing it shades.
use super::object::ObjectId;
use super::prepass::Targets;
use crate::look::{ink::Controls, SCALE};
use glam::{Mat4, Vec3};

/// the most things with a frame of their own one frame carries; the rest keep the world's
pub const FRAMES: usize = 64;

/// the key's shadow pass, square, in pixels (WebGL2's largest texture)
pub const SHADOW: u32 = 2048;

const SHADER: &str = include_str!("../shaders/look/ink.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    inverse: [[f32; 4]; 4],
    eye: [f32; 4],
    tone: [f32; 4],
    size: [u32; 4],
    key: [[f32; 4]; 4],
    /// xyz where the key looks from, w how far a surface may lie behind its shadow pass before it is in shadow
    key_eye: [f32; 4],
    ids: [[u32; 4]; FRAMES / 4],
    frames: [[[f32; 4]; 4]; FRAMES],
}

/// How the key light sees the scene for its shadow: from far along its direction, straight, a square around where the
/// camera looks, wide enough for the stage it sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// a texel of the shadow pass in metres
    pub texel: f32,
}

impl Key {
    /// `toward`: the direction toward the light; `aim`: where the camera looks, `distance` its distance to it
    pub fn of(toward: Vec3, aim: Vec3, distance: f32) -> Key {
        let dir = toward.try_normalize().unwrap_or(Vec3::Y);
        let half = (distance * 1.5).clamp(6.0, 60.0);
        let eye = aim + dir * half * 2.0;
        let up = if dir.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let view = Mat4::look_at_rh(eye, aim, up);
        let proj = Mat4::orthographic_rh(-half, half, -half, half, 0.0, half * 4.0);
        Key { view_proj: proj * view, eye, texel: 2.0 * half / SHADOW as f32 }
    }
}

/// The key's shadow pass: the semantic targets as the key sees the scene (prepass.rs's formats).
pub struct Shadow {
    pub normal: wgpu::TextureView,
    pub depth_object: wgpu::TextureView,
    pub depth: wgpu::TextureView,
}

impl Shadow {
    fn new(device: &wgpu::Device) -> Shadow {
        let size = SHADOW.min(device.limits().max_texture_dimension_2d);
        let view = |label: &str, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let pass = wgpu::TextureUsages::RENDER_ATTACHMENT;
        Shadow {
            normal: view("ink key normal", super::prepass::NORMAL, pass),
            depth_object: view("ink key depth object", super::prepass::DEPTH_OBJECT, pass | wgpu::TextureUsages::TEXTURE_BINDING),
            depth: view("ink key depth", wgpu::TextureFormat::Depth32Float, pass),
        }
    }
}

/// What a frame of Ink is drawn from besides its passes: the camera, the clay's floor, its controls and the things'
/// frames.
pub struct Frame {
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// where the far begins, metres from the eye: past it the key fades (the far floor's dots)
    pub near: f32,
    /// the clay's light where the key does not reach (scene_look.rs `ClayLight`'s fill), as the lit pass draws it
    pub fill: f32,
    pub controls: Controls,
    pub key: Key,
}

/// The things' frames of one picture: world → each thing's own frame, in the order met, the first of an id kept.
#[derive(Default)]
pub struct Frames {
    ids: Vec<ObjectId>,
    frames: Vec<Mat4>,
}

impl Frames {
    pub fn clear(&mut self) {
        self.ids.clear();
        self.frames.clear();
    }

    /// a thing whose frame is `local` → world; once the table is full, or for nothing, it keeps the world's
    pub fn push(&mut self, object: ObjectId, local: Mat4) {
        if object.is_none() || self.ids.len() >= FRAMES || self.ids.contains(&object) {
            return;
        }
        let inverse = local.inverse();
        if inverse.is_finite() {
            self.ids.push(object);
            self.frames.push(inverse);
        }
    }

    /// a flat thing from its middle and two of its edges' directions (a card, a plane); its frame's metres stay metres
    pub fn push_plane(&mut self, object: ObjectId, middle: Vec3, across: Vec3, up: Vec3) {
        let (x, y) = (across.normalize_or_zero(), up.normalize_or_zero());
        let z = x.cross(y).normalize_or_zero();
        if z != Vec3::ZERO {
            self.push(object, Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), middle.extend(1.0)));
        }
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// world → the frame of `object`, the world's where it has none (as the shader finds it)
    pub fn of(&self, object: ObjectId) -> Mat4 {
        self.ids.iter().position(|&id| id == object).map_or(Mat4::IDENTITY, |i| self.frames[i])
    }
}

/// The module's pipeline, its uniform and its bind group over the passes of one size.
pub struct InkGpu {
    pipe: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    buf: wgpu::Buffer,
    bind: Option<((u32, u32), wgpu::BindGroup)>,
    uniform: Box<Uniform>,
    shadow: Shadow,
}

impl InkGpu {
    pub fn new(device: &wgpu::Device, color: wgpu::TextureFormat) -> InkGpu {
        let source = format!("const SCALE: u32 = {SCALE}u;\n{SHADER}");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ink"), source: wgpu::ShaderSource::Wgsl(source.into()) });
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let float = wgpu::TextureSampleType::Float { filterable: false };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ink"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                texture(1, float),
                texture(2, float),
                texture(3, wgpu::TextureSampleType::Uint),
                texture(4, wgpu::TextureSampleType::Uint),
            ],
        });
        let pipe_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ink"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ink"),
            layout: Some(&pipe_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_ink"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_ink"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format: color, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ink"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        InkGpu { pipe, layout, buf, bind: None, uniform: Box::new(bytemuck::Zeroable::zeroed()), shadow: Shadow::new(device) }
    }

    /// the key's shadow pass the frame draws before the picture
    pub fn shadow(&self) -> &Shadow {
        &self.shadow
    }

    /// the bind group over `targets`, made anew only when their size changed
    pub fn bind(&mut self, device: &wgpu::Device, targets: &Targets) {
        if self.bind.as_ref().is_some_and(|(size, _)| *size == targets.size) {
            return;
        }
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ink"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.lit_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&targets.normal_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&targets.depth_object_view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&self.shadow.depth_object) },
            ],
        });
        self.bind = Some((targets.size, bind));
    }

    /// The picture into `target` (its size) from the passes (theirs) as the last frame drew them.
    pub fn draw(&mut self, queue: &wgpu::Queue, enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, (size, pass): ((u32, u32), (u32, u32)), frame: &Frame, frames: &Frames) {
        let Some((made, bind)) = self.bind.as_ref() else { return };
        if *made != pass {
            return;
        }
        let u = &mut *self.uniform;
        u.inverse = frame.view_proj.inverse().to_cols_array_2d();
        u.eye = frame.eye.extend(1.0).to_array();
        u.tone = [frame.fill, frame.near.max(0.01), frame.controls.line * SCALE as f32 * 0.5, frames.len() as f32];
        u.size = [pass.0, pass.1, size.0, size.1];
        u.key = frame.key.view_proj.to_cols_array_2d();
        u.key_eye = frame.key.eye.extend(frame.key.texel * 3.0).to_array();
        u.ids = [[0; 4]; FRAMES / 4];
        for (i, (id, m)) in frames.ids.iter().zip(&frames.frames).enumerate() {
            u.ids[i / 4][i % 4] = id.0;
            u.frames[i] = m.to_cols_array_2d();
        }
        queue.write_buffer(&self.buf, 0, bytemuck::bytes_of(u));
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ink"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(&self.pipe);
        rp.set_bind_group(0, bind, &[]);
        rp.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::object::Thing;

    #[test]
    fn a_thing_keeps_its_first_frame_and_the_table_holds_its_most() {
        let mut frames = Frames::default();
        let a = ObjectId::of(Thing::Part("a"));
        let moved = Mat4::from_translation(Vec3::new(1.0, 0.0, 0.0));
        frames.push(a, moved);
        frames.push(a, Mat4::IDENTITY);
        frames.push(ObjectId::NONE, moved);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames.of(a).transform_point3(Vec3::new(1.0, 2.0, 3.0)), Vec3::new(0.0, 2.0, 3.0), "world → its frame");
        assert_eq!(frames.of(ObjectId::of(Thing::Part("b"))), Mat4::IDENTITY, "no frame of its own: the world's");
        for k in 0..FRAMES as u32 * 2 {
            frames.push(ObjectId::of(Thing::Layer(k as usize)), moved);
        }
        assert_eq!(frames.len(), FRAMES);
        frames.push(ObjectId::of(Thing::Part("flat")), Mat4::ZERO);
        frames.clear();
        frames.push(ObjectId::of(Thing::Part("flat")), Mat4::ZERO);
        assert!(frames.is_empty(), "a frame with no inverse is the world's");
    }

    #[test]
    fn a_plane_frame_keeps_metres_and_moves_with_the_plane() {
        let mut frames = Frames::default();
        let card = ObjectId::of(Thing::Node("a_look"));
        frames.push_plane(card, Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 3.0), Vec3::new(0.0, 0.5, 0.0));
        let local = frames.of(card).transform_point3(Vec3::new(2.0, 1.0, 1.0));
        assert!((local - Vec3::new(1.0, 1.0, 0.0)).length() < 1e-5, "{local}");
    }
}
