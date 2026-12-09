//! The space drawn on a real GPU device with WebGL2's downlevel limits (the browser deck's floor): the forward pass of
//! each built-in look, and with the `ink` feature the scene's passes (look.rs `Pass`) beside it. Off-screen, no window.
#![cfg(feature = "gpu")]
#[path = "fixtures/bones.rs"]
mod bones;

use deck_space::{
    graph::{Graph, Kind},
    pick_play::Picked,
    scene_document::SceneDocument,
    scene_resolve::{core_rigs, no_sets, resolve},
    space::{figure::Figure, glb, gpu::SpaceGpu, portrait::Portraits, values::Table, Space},
    story::SceneLook,
    tempo::Now,
};
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const TIME: f32 = 0.5;

/// the rehearsal pick of the editor's looks fixture: its cast as cards, the editor's rig body as a posed figure
fn space() -> Space {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../ui/src/story_editor/fixtures/looks.json")).unwrap();
    let pick = Picked::read(&fixture["chapters"]["chapter:catpope:3"].to_string(), "show:rehearsal", "blocking").unwrap();
    let doc = SceneDocument::from_value(fixture["scenes"][pick.reference.to_string()].clone()).unwrap();
    let mut scene = resolve(&doc, &Default::default(), true, &core_rigs, &no_sets).unwrap().scene;
    pick.apply(&mut scene).unwrap();
    let graph = Graph::build(&scene).unwrap();
    let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, Path::new(""), Portraits::manual());
    space.set_scene(&scene);
    let mesh = bones::glb();
    space.set_editor_body(Some(deck_space::rig::body::Body { model: "fixtures/pose.glb".into(), height: Some(1.7), pores: vec![] }));
    let slot = space.figures.requests().into_iter().find(|(_, ask)| ask.id() == "fixtures/pose.glb").unwrap().0;
    space.figures.deliver(slot, Ok(Figure::of(glb::figure(&mesh, 128).unwrap()).unwrap()));
    assert!(space.figures.poll() && space.figures.ready(slot));
    space.look_through_shot("wide");
    space.camera.land();
    space.update(1.0 / 60.0, TIME, &mut Table::new(&graph), &Now::default(), &|_, _| 0.0);
    space
}

fn device() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("a GPU adapter");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .unwrap()
}

fn target(device: &wgpu::Device, (w, h): (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("space test target"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

/// a texture's bytes, row after row (4 bytes a texel; `w` a multiple of 64)
fn read(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture) -> Vec<u8> {
    let (w, h) = (tex.width(), tex.height());
    let texel = tex.format().block_copy_size(None).unwrap();
    let stride = w * texel;
    assert_eq!(stride % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT, 0);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(stride * h), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None } },
        tex.size(),
    );
    queue.submit([enc.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range().unwrap().to_vec();
    bytes
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// the forward pass of `look` at `size`, as the stage draws it
fn forward(device: &wgpu::Device, queue: &wgpu::Queue, gpu: &mut SpaceGpu, space: &mut Space, look: SceneLook, size: (u32, u32)) -> Vec<u8> {
    space.scene_look = look;
    let tex = target(device, size);
    let view = tex.create_view(&Default::default());
    let mut enc = device.create_command_encoder(&Default::default());
    gpu.draw(queue, &mut enc, &view, size, space, TIME);
    queue.submit([enc.finish()]);
    read(device, queue, &tex)
}

/// the space's GPU side at `size`, its set, figures and pictures on it (`sync` takes them from the space once)
fn gpu(device: &wgpu::Device, queue: &wgpu::Queue, space: &mut Space, size: (u32, u32)) -> SpaceGpu {
    space.fit_screen(size.0 as f32, size.1 as f32);
    let mut gpu = SpaceGpu::new(device, queue, space, FORMAT, size);
    gpu.sync(device, queue, space);
    gpu
}

/// Each built-in look's forward pass, its bytes' hash printed (`--nocapture`): the same before and after a change to the
/// renderer that must leave it as it is, on this machine's GPU.
#[test]
fn the_forward_pass_draws_each_look_the_same_twice() {
    let (device, queue) = device();
    let mut space = space();
    let size = (320, 192);
    let mut gpu = gpu(&device, &queue, &mut space, size);
    for look in [SceneLook::Blocking, SceneLook::Previs, SceneLook::Detail] {
        let a = forward(&device, &queue, &mut gpu, &mut space, look, size);
        let b = forward(&device, &queue, &mut gpu, &mut space, look, size);
        assert!(a == b, "{look:?} drew two pictures");
        let drawn = a.chunks_exact(4).filter(|p| p[..3] != a[..3]).count();
        assert!(drawn > 500, "{look:?}: {drawn} pixels differ from the corner");
        println!("forward {look:?} {}x{} fnv {:016x}", size.0, size.1, fnv(&a));
    }
}

#[cfg(feature = "ink")]
mod passes {
    use super::*;
    use deck_space::quality::Rung;
    use deck_space::space::object::ObjectId;
    use deck_space::space::scene_look::Plan;

    fn asking(space: &Space) -> Plan {
        Plan { passes: true, ..space.render_plan(Rung::default()) }
    }

    /// the passes of one frame drawn with `plan` at the render size `size`: lit's bytes, normal's, depth + object's
    fn passes(device: &wgpu::Device, queue: &wgpu::Queue, gpu: &mut SpaceGpu, space: &mut Space, plan: Plan, size: (u32, u32)) -> [Vec<u8>; 3] {
        gpu.sync_with(device, queue, space, plan);
        let tex = target(device, size);
        let view = tex.create_view(&Default::default());
        let mut enc = device.create_command_encoder(&Default::default());
        gpu.draw_with(queue, &mut enc, &view, size, space, TIME, plan);
        queue.submit([enc.finish()]);
        let t = gpu.pass_textures().expect("the passes");
        [read(device, queue, &t.lit), read(device, queue, &t.normal), read(device, queue, &t.depth_object)]
    }

    #[test]
    fn the_passes_exist_while_the_look_asks_and_follow_the_render_size() {
        let (device, queue) = device();
        let mut space = space();
        let mut gpu = gpu(&device, &queue, &mut space, (320, 192));
        assert!(gpu.passes().is_none(), "no built-in look asks for them");
        let plan = asking(&space);
        gpu.sync_with(&device, &queue, &mut space, plan);
        assert_eq!(gpu.passes().map(|p| p.size), Some((640, 384)));
        gpu.resize(&device, (256, 128));
        assert_eq!(gpu.passes().map(|p| p.size), Some((512, 256)));
        gpu.sync(&device, &queue, &mut space);
        assert!(gpu.passes().is_none() && gpu.refused().is_none(), "dropped when the look no longer asks");
    }

    /// Lit is the look's forward pass as it is (its post stack not run), at twice the size; the passes draw the same
    /// bytes frame after frame.
    #[test]
    fn lit_is_the_forward_pass_at_the_passes_size() {
        let (device, queue) = device();
        let mut space = space();
        let size = (320, 192);
        let mut gpu = gpu(&device, &queue, &mut space, size);
        for look in [SceneLook::Previs, SceneLook::Detail] {
            space.scene_look = look;
            let plan = asking(&space);
            gpu.resize(&device, (640, 384));
            let forward = {
                let tex = target(&device, (640, 384));
                let view = tex.create_view(&Default::default());
                let mut enc = device.create_command_encoder(&Default::default());
                let plain = Plan { passes: false, post: Default::default(), ..plan };
                gpu.draw_with(&queue, &mut enc, &view, (640, 384), &space, TIME, plain);
                queue.submit([enc.finish()]);
                read(&device, &queue, &tex)
            };
            gpu.resize(&device, size);
            let a = passes(&device, &queue, &mut gpu, &mut space, plan, size);
            assert!(a[0] == forward, "{look:?}: lit is not the forward pass");
            let b = passes(&device, &queue, &mut gpu, &mut space, plan, size);
            assert!(a == b, "{look:?}: two frames, two pictures");
            println!("passes {look:?} lit {:016x} normal {:016x} depth+object {:016x}", fnv(&a[0]), fnv(&a[1]), fnv(&a[2]));
        }
    }

    /// Every pixel names the thing it shows by its id, with its distance and a unit normal; nothing is 0.
    #[test]
    fn the_object_pass_names_the_things_with_their_depth_and_normal() {
        let (device, queue) = device();
        let mut space = space();
        space.scene_look = SceneLook::Detail;
        let size = (320, 192);
        let mut gpu = gpu(&device, &queue, &mut space, size);
        let plan = asking(&space);
        let [_, normal, depth_object] = passes(&device, &queue, &mut gpu, &mut space, plan, size);
        let known: Vec<ObjectId> = space.cast.iter().map(|c| c.being.object).chain([space.being.object, ObjectId::EDITOR]).collect();
        let mut seen: Vec<u32> = Vec::new();
        for (n, d) in normal.chunks_exact(4).zip(depth_object.chunks_exact(8)) {
            let packed = u32::from_le_bytes([n[0], n[1], n[2], n[3]]);
            let depth = f32::from_bits(u32::from_le_bytes([d[0], d[1], d[2], d[3]]));
            let object = u32::from_le_bytes([d[4], d[5], d[6], d[7]]);
            if object == ObjectId::NONE.0 {
                assert!(packed == 0 && depth == 0.0, "nothing has no normal and no depth");
                continue;
            }
            assert!(known.contains(&ObjectId(object)), "an id no thing of the scene has: {object:#x}");
            assert!(depth.is_finite() && depth > 0.05 && depth < 200.0, "depth {depth}");
            let unit = |shift: u32| ((packed >> shift) & 0x3ff) as f32 / 1023.0 * 2.0 - 1.0;
            let length = (unit(0).powi(2) + unit(10).powi(2) + unit(20).powi(2)).sqrt();
            assert!((length - 1.0).abs() < 0.02 && packed >> 30 == 3, "normal {length}");
            if !seen.contains(&object) {
                seen.push(object);
            }
        }
        println!("ids drawn: {seen:x?}");
        assert!(seen.contains(&space.being.object.0), "the editor's rig body, the space node's: {seen:x?}");
    }

    /// A GPU that cannot hold the passes at their size refuses them with its numbers and draws nothing smaller.
    #[test]
    fn a_gpu_too_small_for_the_passes_refuses_them() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("a GPU adapter");
        let limits = wgpu::Limits { max_texture_dimension_2d: 1024, ..wgpu::Limits::downlevel_webgl2_defaults() };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits, ..Default::default() })).unwrap();
        let mut space = space();
        let size = (640, 384);
        let mut gpu = gpu(&device, &queue, &mut space, size);
        let plan = asking(&space);
        gpu.sync_with(&device, &queue, &mut space, plan);
        assert_eq!(gpu.refused(), Some("The look's passes need 1280 × 768 pixels; this GPU draws at most 1024 × 1024."));
        assert!(gpu.passes().is_none());
        let tex = target(&device, size);
        let view = tex.create_view(&Default::default());
        let mut enc = device.create_command_encoder(&Default::default());
        gpu.draw_with(&queue, &mut enc, &view, size, &space, TIME, plan);
        queue.submit([enc.finish()]);
        assert!(read(&device, &queue, &tex).iter().all(|&b| b == 0), "nothing drawn in place of the passes");
    }
}
