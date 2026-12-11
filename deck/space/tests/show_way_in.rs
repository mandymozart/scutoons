//! A show row that goes to a shot, as a deck draws it: the row's camera word (`scene:<id> > shot:<id>`, the relay's
//! address) reaches the stage's Space, and a shot with a way in (way_in.rs) is come onto by its move, from the shot the
//! camera stood on, the light going over with it; a row to a shot without one cuts. Off-screen on a real GPU device with
//! WebGL2's downlevel limits. `SCUTOONS_LOOK_CAPTURE=<folder>` writes the pictures as PNG.
#![cfg(feature = "gpu")]

use deck_space::{
    graph::{Graph, Kind},
    scene_document::SceneDocument,
    scene_resolve::{core_rigs, no_sets, resolve},
    space::{gpu::SpaceGpu, portrait::Portraits, values::Table, Space},
    tempo::Now,
};
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: (u32, u32) = (640, 384);
const DT: f32 = 1.0 / 60.0;
const SCENE: &str = "scene:fixture-main";

/// Story's way-in fixture scene (wide in a warm light, close in a cold one) on a small set, the way into close a glide
/// of two bars, as Story's shot Inspector writes it
fn space() -> (Space, Graph) {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../ui/src/story_editor/fixtures/way-in.json")).unwrap();
    let mut row = fixture["scenes"][SCENE].clone();
    let set = serde_json::json!([
        { "id": "floor", "kind": "surface", "width": 12, "height": 12, "at": [0.0, 0.0, 0.0] },
        { "id": "backdrop", "kind": "surface", "width": 4, "height": 3, "at": [0.0, 1.5, -1.6], "turn": [90, 0, 0] },
        { "id": "flat", "kind": "surface", "width": 1.2, "height": 1.6, "at": [1.3, 0.8, 0.6], "turn": [90, -30, 0] },
        { "id": "block", "kind": "surface", "width": 0.8, "height": 1.8, "at": [-0.9, 0.9, 0.2], "turn": [90, 40, 0] }
    ]);
    row["item"].as_array_mut().unwrap().extend(set.as_array().unwrap().iter().cloned());
    row["camera"]["move"] = serde_json::json!([{ "id": "into-close", "to": "close", "kind": "glide", "length": { "bars": 2.0 } }]);
    let doc = SceneDocument::from_value(row).unwrap();
    let scene = resolve(&doc, &Default::default(), true, &core_rigs, &no_sets).unwrap().scene;
    let graph = Graph::build(&scene).unwrap();
    let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, Path::new(""), Portraits::manual());
    space.set_scene(&scene);
    space.set_view(SIZE.0 as f32, SIZE.1 as f32);
    space.set_camera(Some(SCENE), scene.camera.clone());
    (space, graph)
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

/// the space drawn as it stands, its bytes (4 a texel, row after row)
fn draw(device: &wgpu::Device, queue: &wgpu::Queue, gpu: &mut SpaceGpu, space: &Space, time: f32) -> Vec<u8> {
    let (w, h) = SIZE;
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("show way in"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let mut enc = device.create_command_encoder(&Default::default());
    gpu.draw(queue, &mut enc, &view, SIZE, space, time);
    let stride = w * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(stride * h), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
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

fn save(name: &str, pixels: &[u8]) {
    if let Ok(folder) = std::env::var("SCUTOONS_LOOK_CAPTURE") {
        let path = Path::new(&folder).join(name);
        image::save_buffer(&path, pixels, SIZE.0, SIZE.1, image::ExtendedColorType::Rgba8).unwrap();
        println!("wrote {}", path.display());
    }
}

#[test]
fn a_row_to_a_shot_with_a_way_in_glides_there_in_the_light_between_and_a_cut_row_cuts() {
    let (mut space, graph) = space();
    let mut controls = Table::new(&graph);
    let now = Now { bpm: 120.0, per_bar: 4, ..Now::default() };
    let mut time = 0.0f32;
    let mut run = |space: &mut Space, secs: f32| {
        for _ in 0..(secs / DT).round() as usize {
            time += DT;
            space.update(DT, time, &mut controls, &now, &|_, _| 0.0);
        }
        time
    };
    // the first row goes to wide, which has no way in: a cut
    assert!(space.camera_word(SCENE, "shot:wide"));
    let t = run(&mut space, 0.5);
    assert!(space.dop.lit_shots().is_none() && !space.dop.director.active(), "a cut row cuts");
    let wide = space.camera.eye();
    let (device, queue) = device();
    space.fit_screen(SIZE.0 as f32, SIZE.1 as f32);
    let mut gpu = SpaceGpu::new(&device, &queue, &mut space, FORMAT, SIZE);
    gpu.sync(&device, &queue, &mut space);
    let at_wide = draw(&device, &queue, &mut gpu, &space, t);
    // the next row goes to close: its glide of two bars, 4 s at 120 bpm, from wide
    assert!(space.camera_word(SCENE, "shot:close"));
    let t = run(&mut space, 2.0);
    let lit = space.dop.lit_shots().map(|(from, to, u)| (from.to_string(), to.to_string(), u));
    assert!(lit.as_ref().is_some_and(|(f, to, u)| f == "wide" && to == "close" && (u - 0.5).abs() < 0.1), "half way, in the light between: {lit:?}");
    let half_eye = space.camera.eye();
    let half = draw(&device, &queue, &mut gpu, &space, t);
    save("1-night-half-way.png", &half);
    let t = run(&mut space, 2.5);
    assert!(space.dop.lit_shots().is_none(), "arrived");
    let close = space.camera.eye();
    let arrived = draw(&device, &queue, &mut gpu, &space, t);
    save("2-night-arrived.png", &arrived);
    save("0-night-wide.png", &at_wide);
    assert!(half_eye.distance(wide) > 0.2 && half_eye.distance(close) > 0.2, "the eye half way is between: {half_eye} ({wide} .. {close})");
    let differ = |a: &[u8], b: &[u8]| a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p != q).count();
    assert!(differ(&half, &at_wide) > 1000 && differ(&half, &arrived) > 1000, "the picture half way is neither shot's");
}
