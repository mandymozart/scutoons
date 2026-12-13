//! The look Ink on a real GPU device with WebGL2's downlevel limits (the browser deck's floor): the default scene (floor,
//! backdrop, block, the key light, two figures) through its camera, the picture from the scene's passes. Off-screen, no
//! window. `SCUTOONS_LOOK_CAPTURE=<folder>` writes the pictures as PNG; `SCUTOONS_MEDIA` (the owner's media folder) gives
//! the two figures the blocking mannequin, else they are Cat Pope's fixture.
#![cfg(feature = "ink")]
#[path = "fixtures/bones.rs"]
mod bones;

use deck_space::{
    graph::{Graph, Kind},
    look::{ink::Controls, Drawing},
    scene_document::SceneDocument,
    scene_resolve::{core_rigs, no_sets, resolve},
    space::{figure::Figure, glb, gpu::SpaceGpu, portrait::Portraits, values::Table, Space},
    tempo::Now,
};
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: (u32, u32) = (1024, 576);

/// a box of 1 m, its bottom on the origin, as a .glb with normals (the block)
fn block() -> Vec<u8> {
    let mut pos: Vec<f32> = Vec::new();
    let mut nor: Vec<f32> = Vec::new();
    let mut idx: Vec<u16> = Vec::new();
    for axis in 0..3 {
        for sign in [-1.0f32, 1.0] {
            let n = std::array::from_fn::<f32, 3, _>(|i| if i == axis { sign } else { 0.0 });
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let base = (pos.len() / 3) as u16;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut p = [0.0f32; 3];
                p[axis] = 0.5 * sign;
                p[u] = 0.5 * a;
                p[v] = 0.5 * b;
                p[1] += 0.5;
                pos.extend(p);
                nor.extend(n);
            }
            let quad = if sign > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
            idx.extend(quad.map(|k| base + k));
        }
    }
    let f = |v: &[f32]| v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
    let mut bin = f(&pos);
    let n_at = bin.len();
    bin.extend(f(&nor));
    let i_at = bin.len();
    bin.extend(idx.iter().flat_map(|i| i.to_le_bytes()));
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let count = pos.len() / 3;
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"name":"block","mesh":0}}],
        "meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1}},"indices":2}}]}}],
        "accessors":[{{"bufferView":0,"componentType":5126,"count":{count},"type":"VEC3","min":[-0.5,0,-0.5],"max":[0.5,1,0.5]}},
            {{"bufferView":1,"componentType":5126,"count":{count},"type":"VEC3"}},{{"bufferView":2,"componentType":5123,"count":{},"type":"SCALAR"}}],
        "bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":{n_at}}},{{"buffer":0,"byteOffset":{n_at},"byteLength":{}}},
            {{"buffer":0,"byteOffset":{i_at},"byteLength":{}}}],
        "buffers":[{{"byteLength":{}}}]}}"#,
        idx.len(),
        i_at - n_at,
        idx.len() * 2,
        bin.len()
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut out = Vec::new();
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(0x4E4F534Au32.to_le_bytes());
    out.extend(&json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(0x004E4942u32.to_le_bytes());
    out.extend(&bin);
    out
}

/// the two figures' model: the blocking mannequin from the media folder, else Cat Pope's fixture; its file and height
fn figure_model() -> (Vec<u8>, &'static str, f32) {
    match bones::media("scutoons/3d/mannequin.glb") {
        Some(bytes) => (bytes, "mannequin", 1.0),
        // #1243: the production Cat Pope is 1 m tall; at 1.8 it stands as tall as the blocking figures
        None => (include_bytes!("fixtures/catpope.glb").to_vec(), "catpope", 1.8),
    }
}

/// The default scene (DEFAULT-SCENE.md §5) with the whole scene moved by `offset` (its things and its camera alike) and
/// figure B moved by `step` more, through shot 1, in Ink.
fn default_scene(offset: [f32; 3], step: f32) -> Space {
    let (bytes, _, scale) = figure_model();
    let [x, y, z] = offset;
    let at = |p: [f32; 3]| [p[0] + x, p[1] + y, p[2] + z];
    let doc = serde_json::json!({
        "id": "default", "format": 2, "stage": { "name": "Default" },
        "node": [{ "id": "space", "kind": "space" }, { "id": "screen", "kind": "screen" }],
        "link": [{ "from": "space", "to": "screen.in" }],
        "camera": { "shot": [{ "id": "shot-1", "target": at([0.0, 1.0, 0.0]), "yaw": 0, "pitch": 6, "distance": 7.5 }] },
        "item": [
            { "id": "floor", "kind": "surface", "width": 12, "height": 12, "at": at([0.0, 0.0, 0.0]) },
            { "id": "backdrop", "kind": "surface", "width": 4, "height": 3, "at": at([0.0, 1.5, -1.6]), "turn": [90, 0, 0] },
            { "id": "block", "kind": "model", "ref": "model:block.glb", "at": at([1.5, 0.0, 0.9]), "scale": [0.7, 0.45, 0.5] },
            { "id": "key", "kind": "light", "turn": [-41, -58, 0], "colour": [1, 0.96, 0.9], "intensity": 1, "soft": 0.2 },
            { "id": "a", "kind": "model", "ref": "model:figure.glb", "at": at([-0.8, 0.0, 0.0]), "turn": [0, 20, 0], "scale": [scale, scale, scale] },
            { "id": "b", "kind": "model", "ref": "model:figure.glb", "at": at([0.7 + step, 0.0, 0.1]), "turn": [0, -25, 0], "scale": [scale, scale, scale] }
        ]
    });
    let doc = SceneDocument::from_value(doc).unwrap();
    let scene = resolve(&doc, &Default::default(), true, &core_rigs, &no_sets).unwrap().scene;
    let graph = Graph::build(&scene).unwrap();
    let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, Path::new(""), Portraits::manual());
    space.set_scene(&scene);
    space.set_parts(&scene.parts);
    for (slot, ask) in space.figures.requests() {
        let model = if ask.id() == "block.glb" { block() } else { bytes.clone() };
        space.figures.deliver(slot, Ok(Figure::of(glb::figure(&model, 128).unwrap()).unwrap()));
    }
    space.figures.poll();
    space.set_drawing(Drawing::Ink(Controls::default()));
    space.look_through_shot("shot-1");
    space.camera.land();
    space.update(1.0 / 60.0, 0.0, &mut Table::new(&graph), &Now::default(), &|_, _| 0.0);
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

/// the picture of `space` at `time`, a fresh GPU side each time (as a still is made), its bytes row after row
fn ink(device: &wgpu::Device, queue: &wgpu::Queue, space: &mut Space, time: f32) -> Vec<u8> {
    space.fit_screen(SIZE.0 as f32, SIZE.1 as f32);
    let mut gpu = SpaceGpu::new(device, queue, space, FORMAT, SIZE);
    gpu.sync(device, queue, space);
    assert_eq!(gpu.refused(), None);
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ink test target"),
        size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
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
    let stride = SIZE.0 * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(stride * SIZE.1), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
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

fn capture(name: &str, bytes: &[u8]) {
    let Some(dir) = std::env::var_os("SCUTOONS_LOOK_CAPTURE") else { return };
    let path = Path::new(&dir).join(name);
    image::RgbaImage::from_raw(SIZE.0, SIZE.1, bytes.to_vec()).unwrap().save(&path).unwrap();
    println!("wrote {}", path.display());
}

/// (paper, ink, between) as shares of the picture
fn shares(bytes: &[u8]) -> (f32, f32, f32) {
    let n = (bytes.len() / 4) as f32;
    let count = |f: &dyn Fn(u8) -> bool| bytes.chunks_exact(4).filter(|p| f(p[0])).count() as f32 / n;
    (count(&|v| v >= 224), count(&|v| v <= 31), count(&|v| (32..224).contains(&v)))
}

#[test]
fn ink_draws_the_default_scene_in_paper_and_ink_the_same_every_time() {
    let (device, queue) = device();
    // a still is made afresh: the same scene at the same moment, on a GPU side of its own each time
    let a = ink(&device, &queue, &mut default_scene([0.0; 3], 0.0), 0.0);
    let b = ink(&device, &queue, &mut default_scene([0.0; 3], 0.0), 0.0);
    assert!(a == b, "the same moment drew two pictures");
    assert!(a.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255), "black and white only, opaque");
    let (paper, black, between) = shares(&a);
    println!("default scene ({}): paper {paper:.3}, ink {black:.3}, between {between:.3}", figure_model().1);
    capture(&format!("ink-default-{}.png", figure_model().1), &a);
    assert!(paper > 0.2 && black > 0.2, "paper {paper}, ink {black}: neither empty nor all black");
    assert!(between < 0.08, "{between} of the picture is grey");
    // the lines: in the paper, a dark pixel beside paper where the floor meets the backdrop's edge and round the figures
    let row = |y: u32| &a[(y * SIZE.0 * 4) as usize..((y + 1) * SIZE.0 * 4) as usize];
    let edges: usize = (0..SIZE.1).map(|y| row(y).chunks_exact(4).collect::<Vec<_>>().windows(2).filter(|w| w[0][0].abs_diff(w[1][0]) > 128).count()).sum();
    assert!(edges > 400, "{edges} ink-paper edges");
}

#[test]
fn a_thing_keeps_its_dots_where_it_goes_and_the_line_keeps_its_width() {
    let (device, queue) = device();
    let here = ink(&device, &queue, &mut default_scene([0.0; 3], 0.0), 0.0);
    // the whole scene and its camera half a metre on: everything on the things stays where it was on the picture (the
    // lower half, under the scene's own being, which keeps its spot)
    let moved = ink(&device, &queue, &mut default_scene([0.5, 0.0, -0.25], 0.0), 0.0);
    let lower = (SIZE.0 * SIZE.1 / 2 * 4) as usize;
    let same = here[lower..].chunks_exact(4).zip(moved[lower..].chunks_exact(4)).filter(|(a, b)| a[0].abs_diff(b[0]) < 64).count();
    let share = same as f32 / (here[lower..].len() / 4) as f32;
    capture("ink-default-moved.png", &moved);
    assert!(share > 0.995, "only {share} of the picture stayed when the scene and its camera moved together");
    // B steps along: its picture moves with it, the rest does not change
    let stepped = ink(&device, &queue, &mut default_scene([0.0; 3], 0.3), 0.0);
    let changed = here.chunks_exact(4).zip(stepped.chunks_exact(4)).filter(|(a, b)| a[0] != b[0]).count();
    assert!(changed > 200, "{changed} pixels changed when B stepped");
    let mut wide = default_scene([0.0; 3], 0.0);
    wide.ink = Some(Controls::new(4.0, 1));
    let wide = ink(&device, &queue, &mut wide, 0.0);
    capture("ink-default-line-4.png", &wide);
    let (_, black, _) = shares(&here);
    let (_, wider, _) = shares(&wide);
    assert!(wider > black + 0.01, "a line of 4 pixels inks more than one of 1: {wider} against {black}");
    let mut none = default_scene([0.0; 3], 0.0);
    none.ink = Some(Controls::new(0.0, 1));
    let (_, bare, _) = shares(&ink(&device, &queue, &mut none, 0.0));
    assert!(bare < black, "no line inks less: {bare} against {black}");
}
