//! Under the desktop driver's GPU lock, compare the PNG from this test across the two deck profiles.
#![cfg(feature = "space")]
#[path = "../../space/tests/fixtures/bones.rs"]
mod bones;

use anyhow::{anyhow, Context, Result};
use deck_space::{
    graph::{Graph, Kind},
    pick_play::Picked,
    scene_document::SceneDocument,
    scene_resolve::{core_rigs, no_sets, resolve},
    space::{figure::Figure, glb, portrait::Portraits, values::Table, Space},
    stage::{Over, Stage, Tick},
    tempo::Now,
};
use std::path::Path;

#[test]
#[ignore = "driver GPU lock and SCUTOONS_LOOK_CAPTURE required"]
fn saved_blocking_pick_draws_set_and_posed_mesh() -> Result<()> {
    let path = std::env::var("SCUTOONS_LOOK_CAPTURE")?;
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../ui/src/story_editor/fixtures/looks.json"
    ))?;
    let pick = Picked::read(
        &fixture["chapters"]["chapter:catpope:3"].to_string(),
        "show:rehearsal",
        "blocking",
    )
    .map_err(anyhow::Error::msg)?;
    let doc = SceneDocument::from_value(fixture["scenes"][pick.reference.to_string()].clone())?;
    let mut scene = resolve(&doc, &Default::default(), true, &core_rigs, &no_sets)
        .map_err(|why| anyhow!(why.join("\n")))?
        .scene;
    pick.apply(&mut scene).map_err(anyhow::Error::msg)?;
    deck_native::modules::check(&scene)?;
    let graph = Graph::build(&scene)?;
    let node = graph.first(Kind::Space).context("space")?;
    let mut space = Space::new(
        &graph,
        node,
        &scene.being,
        Path::new(""),
        Portraits::manual(),
    );
    space.set_scene(&scene);
    let mesh = bones::glb();
    space.set_arrived(Ok(glb::figure(&mesh, 128)?));
    space.set_editor_body(Some(deck_space::rig::body::Body {
        model: "fixtures/pose.glb".into(),
        height: Some(1.7),
        pores: vec![],
    }));
    let slot = space
        .figures
        .requests()
        .into_iter()
        .find(|(_, ask)| ask.id() == "fixtures/pose.glb")
        .context("body request")?
        .0;
    space
        .figures
        .deliver(slot, Ok(Figure::of(glb::figure(&mesh, 128)?)?));
    assert!(space.figures.poll() && space.figures.ready(slot));
    let (w, h) = (640u32, 384u32);
    space.fit_screen(w as f32, h as f32);
    space.look_through_shot("wide");
    space.camera.land();
    let mut controls = Table::new(&graph);
    let now = Now::default();
    let time = 0.5;
    space.update(1.0 / 60.0, time, &mut controls, &now, &|_, _| 0.0);
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
    println!(
        "{}: {}",
        deck_native::modules::summary(),
        adapter.get_info().name
    );
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits:
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))?;
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut stage =
        pollster::block_on(Stage::new(&device, &queue, format, (w, h), 1.0, 1.0, false))?;
    pollster::block_on(stage.load(&device, format, &graph, vec![]))?;
    let size = wgpu::Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("blocking pick"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let input = |_: usize, _: &str, default: f32| default;
    let tick = Tick {
        graph: &graph,
        input: &input,
        tempo: &now,
        time,
        dt: 0.0,
    };
    let mut encoder = device.create_command_encoder(&Default::default());
    stage.frame(
        &device,
        &queue,
        &mut encoder,
        &view,
        &tick,
        &Over {
            hud: None,
            splash: (0.0, false),
            label_centred: false,
            label_hidden: true,
            hud_at: None,
        },
        Some(&mut space),
    );
    let stride = w * 4;
    assert_eq!(stride % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT, 0);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(stride * h),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        size,
    );
    queue.submit([encoder.finish()]);
    buffer
        .slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely())?;
    let pixels = buffer.slice(..).get_mapped_range()?;
    let lit = pixels
        .chunks_exact(4)
        .filter(|p| p[0] > 4 && p[0] == p[1] && p[1] == p[2])
        .count();
    anyhow::ensure!(
        lit > 60,
        "expected visible grey geometry, found {lit} pixels"
    );
    image::save_buffer(path, &pixels, w, h, image::ExtendedColorType::Rgba8)?;
    Ok(())
}
