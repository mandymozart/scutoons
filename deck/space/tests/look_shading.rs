//! #1140: a module's look on the GPU – the poster's toon (deck/modules/toon/look.wgsl, OSCT's `toon` moved over) shading
//! a model part that names the module's node, on a real device with WebGL2's downlevel limits, off-screen. The same part
//! without a look is the core's own shading; a look the check refuses, or one that does not compile, leaves it so.
//! `SCUTOONS_LOOK_CAPTURE=<folder>` writes the pictures as PNG.
#![cfg(feature = "gpu")]

use deck_space::{
    graph::{Graph, Kind},
    instances::{Look, Table as Instances, LOOK_KNOBS},
    scene::Scene,
    scene_parts::ScenePart,
    space::{figure::Figure, glb, gpu::SpaceGpu, portrait::Portraits, values::Table, Space},
    story::SceneLook,
    tempo::Now,
};
use glam::Vec3;
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SIZE: (u32, u32) = (384, 448);
const TOON: &str = include_str!("../../modules/toon/look.wgsl");
/// #1243: the production Cat Pope (characters/catpope/catpope-regular.v2.glb), 1 m tall; its human persona beside it
const MODEL: &str = "fixtures/catpope.glb";
const HUMAN: &str = "fixtures/catpope-human.glb";

/// the toon module's defaults (deck/modules/toon/src/lib.rs, OSCT's `toon` defaults): shade #6a5f9e, edge 0.05, soft
/// 0.03, amount 1, bright 1, outline on, line #1b1226, width 0.004 – the line made wider so a small picture shows it
fn toon_knobs(width: f32) -> [f32; LOOK_KNOBS] {
    let mut k = [0.0; LOOK_KNOBS];
    k[..12].copy_from_slice(&[0.4157, 0.3725, 0.6196, 0.05, 0.03, 1.0, 1.0, 1.0, 0.1059, 0.0706, 0.149, width]);
    k
}

/// the poster's overlay as a part: a group naming the module node `toon` in `shading` (or not), the model on it, the
/// key light front upper left (OSCT's: position -0.3 0.4 0.9, rotation -25 -20 0)
fn parts(shading: bool, model: &str) -> Vec<ScenePart> {
    let mut group = serde_json::json!({ "id": "overlay", "kind": "group" });
    if shading {
        group["shading"] = "toon".into();
    }
    serde_json::from_value(serde_json::json!([
        group,
        { "id": "figure", "kind": "model", "ref": format!("model:{model}"), "parent": "overlay" },
        { "id": "key", "kind": "light", "turn": [-25, -20, 0], "colour": [1.0, 0.957, 0.902], "intensity": 1 }
    ]))
    .unwrap()
}

fn space(shading: bool, look: Option<&str>, width: f32) -> Space {
    space_of(MODEL, shading, look, width)
}

fn space_of(model: &str, shading: bool, look: Option<&str>, width: f32) -> Space {
    let scene = Scene::parse("[[node]]\nid = \"space\"\nkind = \"space\"\n").unwrap();
    let graph = Graph::build(&scene).unwrap();
    let mut space = Space::new(&graph, graph.first(Kind::Space).unwrap(), &scene.being, Path::new(""), Portraits::manual());
    space.set_scene(&scene);
    space.set_parts(&parts(shading, model));
    let slot = space.figures.requests().into_iter().find(|(_, ask)| ask.id() == model).expect("the model asked for").0;
    let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(model)).unwrap();
    space.figures.deliver(slot, Ok(Figure::of(glb::figure(&bytes, 128).unwrap()).unwrap()));
    assert!(space.figures.poll() && space.figures.ready(slot));
    if let Some(text) = look {
        space.set_tables(vec![Instances::with_looks("toon", 0, Vec::new(), vec![Look { slot: 0, text: text.into(), knobs: toon_knobs(width) }])]);
    }
    let c = &mut space.camera;
    c.goal = Vec3::new(0.0, 0.5, 0.0);
    c.target = c.goal;
    (c.yaw, c.pitch, c.distance, c.want) = (0.35, 0.08, 1.5, 1.5);
    c.auto = false;
    space.camera.land();
    space.scene_look = SceneLook::Detail;
    space.update(1.0 / 60.0, 0.5, &mut Table::new(&graph), &Now::default(), &|_, _| 0.0);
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

/// the space's forward pass at SIZE, its bytes (rows of 4-byte texels)
fn draw(device: &wgpu::Device, queue: &wgpu::Queue, space: &mut Space) -> Vec<u8> {
    draw_refused(device, queue, space).0
}

/// … and why a look is not used
fn draw_refused(device: &wgpu::Device, queue: &wgpu::Queue, space: &mut Space) -> (Vec<u8>, Vec<String>) {
    space.fit_screen(SIZE.0 as f32, SIZE.1 as f32);
    let mut gpu = SpaceGpu::new(device, queue, space, FORMAT, SIZE);
    gpu.sync(device, queue, space);
    let refused = gpu.looks_refused().to_vec();
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("look test target"),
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
    gpu.draw(queue, &mut enc, &view, SIZE, space, 0.5);
    queue.submit([enc.finish()]);
    let stride = SIZE.0 * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(stride * SIZE.1), usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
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
    (bytes, refused)
}

fn capture(name: &str, rgba: &[u8]) {
    let Some(dir) = std::env::var_os("SCUTOONS_LOOK_CAPTURE") else { return };
    let path = Path::new(&dir).join(name);
    image::save_buffer(&path, rgba, SIZE.0, SIZE.1, image::ExtendedColorType::Rgba8).unwrap();
    println!("wrote {}", path.display());
}

/// the pixels that are not the background (the corner's colour)
fn drawn(rgba: &[u8]) -> Vec<[u8; 3]> {
    let bg = [rgba[0], rgba[1], rgba[2]];
    rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]]).filter(|p| *p != bg).collect()
}

/// how many pixels are within `tol` of `c` (sRGB bytes)
fn near(px: &[[u8; 3]], c: [u8; 3], tol: i32) -> usize {
    px.iter().filter(|p| p.iter().zip(c).all(|(a, b)| (i32::from(*a) - i32::from(b)).abs() <= tol)).count()
}

#[test]
fn the_toon_module_shades_the_part_that_names_it_in_two_tones_with_an_outline() {
    let (device, queue) = device();
    let plain = draw(&device, &queue, &mut space(true, None, 0.0));
    let (toon, refused) = draw_refused(&device, &queue, &mut space(true, Some(TOON), 0.012));
    assert!(refused.is_empty(), "the toon is used: {refused:?}");
    let unnamed = draw(&device, &queue, &mut space(false, Some(TOON), 0.012));
    capture("1140-core.png", &plain);
    capture("1140-toon.png", &toon);
    let (p, t) = (drawn(&plain), drawn(&toon));
    println!("drawn pixels: core {}, toon {}", p.len(), t.len());
    assert!(p.len() > 2_000, "the model is in the picture: {} pixels", p.len());
    assert!(plain != toon, "the look changed nothing");
    assert!(unnamed == plain, "a part that names no module node keeps the core's own shading");
    // the outline: the line colour #1b1226 around the model, and the model a little larger with it
    let line = near(&t, [0x1b, 0x12, 0x26], 6);
    println!("line pixels {line}");
    assert!(line > 300, "{line} pixels of the line colour");
    assert!(t.len() > p.len(), "the outline adds pixels around the model");
    // without the outline (width 0) the toon covers exactly what the core's shading covers
    let bare = draw(&device, &queue, &mut space(true, Some(TOON), 0.0));
    capture("1140-toon-bare.png", &bare);
    assert_eq!(drawn(&bare).len(), p.len(), "the toon without a line covers the model's own pixels");
}

#[test]
fn a_refused_or_broken_look_leaves_the_core_s_shading() {
    let (device, queue) = device();
    let plain = draw(&device, &queue, &mut space(true, None, 0.0));
    let endless = "fn look_shade(i: LookIn) -> vec3<f32> { var c = i.base; loop { c *= 0.5; } return c; }";
    let (drawn, refused) = draw_refused(&device, &queue, &mut space(true, Some(endless), 0.0));
    assert!(drawn == plain && refused[0].contains("`loop`"), "a loop without a bound is refused: {refused:?}");
    let broken = "fn look_shade(i: LookIn) -> vec3<f32> { return i.nothing; }";
    let (drawn, refused) = draw_refused(&device, &queue, &mut space(true, Some(broken), 0.0));
    println!("broken: {refused:?}");
    assert!(drawn == plain && refused[0].contains("does not compile"), "a look that does not compile is not used: {refused:?}");
}

/// #1243: both production models of the test fixtures drawn by the core's shading – the regular Cat Pope (Tripo, its
/// textures) and the human persona; each fills a good part of the picture
#[test]
fn the_cat_pope_fixtures_draw_the_regular_and_the_human_model() {
    let (device, queue) = device();
    for (model, name) in [(MODEL, "1243-catpope-regular.png"), (HUMAN, "1243-catpope-human.png")] {
        let picture = draw(&device, &queue, &mut space_of(model, true, None, 0.0));
        capture(name, &picture);
        let px = drawn(&picture);
        println!("{model}: {} pixels drawn", px.len());
        assert!(px.len() > 8_000, "{model} is in the picture: {} pixels", px.len());
    }
}
