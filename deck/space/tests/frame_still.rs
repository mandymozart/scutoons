//! Frame's still is the picture the stage shows: the story stage paused at a moment through a shot's camera, in Ink, and
//! Frame's still of the same scene at the same moment, camera, size and look give the same bytes. On a real GPU device
//! with WebGL2's downlevel limits, off-screen. `SCUTOONS_LOOK_CAPTURE=<folder>` writes both pictures as PNG.
#![cfg(all(feature = "story-stage", feature = "ink"))]

use deck_kit::base::draw::Rect;
use deck_space::space::{figure::Figures, portrait::Portraits};
use deck_space::story::{Look, SceneLook, INK};
use deck_space::story_stage::{Frame, PlayheadTime, Stage, Still, Target};
use deck_ui::story_editor::Through;
use std::path::Path;

const SIZE: (u32, u32) = (640, 360);
const SHOT: &str = "shot-1";
const GROUND: [f32; 3] = [0.0, 0.0, 0.0];

/// the default scene's set without models (DEFAULT-SCENE.md §5): floor, backdrop, a standing flat, the key light
fn stage() -> Stage {
    let fixture = serde_json::json!({ "scenes": { "scene:ink-still": {
        "id": "ink-still", "format": 2, "stage": { "name": "Ink still" },
        "node": [{ "id": "space", "kind": "space" }, { "id": "screen", "kind": "screen" }],
        "link": [{ "from": "space", "to": "screen.in" }],
        "camera": { "shot": [
            { "id": SHOT, "target": [0.0, 1.0, 0.0], "yaw": 0, "pitch": 6, "distance": 7.5 },
            { "id": "shot-2", "target": [0.0, 1.0, 0.0], "yaw": 35, "pitch": 12, "distance": 6 }
        ] },
        "item": [
            { "id": "floor", "kind": "surface", "width": 12, "height": 12, "at": [0.0, 0.0, 0.0] },
            { "id": "backdrop", "kind": "surface", "width": 4, "height": 3, "at": [0.0, 1.5, -1.6], "turn": [90, 0, 0] },
            { "id": "flat", "kind": "surface", "width": 1.2, "height": 1.6, "at": [1.3, 0.8, 0.6], "turn": [90, -30, 0] },
            { "id": "key", "kind": "light", "turn": [-41, -58, 0], "colour": [1, 0.96, 0.9], "intensity": 1, "soft": 0.2 }
        ]
    } } });
    let mut stage = Stage::default();
    stage.load_fixture(&fixture.to_string()).unwrap();
    assert_eq!(stage.prepare(Some("scene:ink-still")), None);
    assert_eq!(stage.status(), None);
    stage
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

fn assets(_: &deck_space::story_stage::Files) -> (Portraits, Figures) {
    (Portraits::manual(), Figures::manual())
}

fn ink() -> Look {
    Look::parse(INK).unwrap()
}

fn moment(seconds: f64) -> PlayheadTime {
    PlayheadTime { seconds, bpm: 120.0, per_bar: 4, playing: false }
}

/// the stage as the editor draws it, paused at `at` through the shot's camera, `frames` times; what it shows then
fn shown(device: &wgpu::Device, queue: &wgpu::Queue, frame: &mut Frame, look: &Look, at: f64, frames: usize) -> Still {
    frame.set_playhead(Some(moment(at)));
    for n in 0..frames {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut target = Target { device, queue, encoder: &mut encoder, scale: 1.0, time: n as f32 / 60.0, ground: GROUND, sets: Path::new("") };
        let place = Rect { x: 0.0, y: 0.0, w: SIZE.0 as f32, h: SIZE.1 as f32 };
        frame.draw(&mut target, (None, place), Through::Shot(SHOT), look, assets);
        queue.submit([encoder.finish()]);
    }
    frame.shown(device, queue).expect("the stage drew its camera view")
}

/// Frame's still of the shot at `at`, asked again while it loads
fn still(device: &wgpu::Device, queue: &wgpu::Queue, frame: &mut Frame, shot: &str, look: &Look, at: f64) -> Result<Still, String> {
    for _ in 0..20 {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut target = Target { device, queue, encoder: &mut encoder, scale: 1.0, time: 99.0, ground: GROUND, sets: Path::new("") };
        let made = frame.still(&mut target, shot, (look, Default::default()), moment(at), SIZE, assets);
        queue.submit([encoder.finish()]);
        if let Some(still) = made? {
            return Ok(still);
        }
    }
    Err("the still never came".into())
}

fn capture(name: &str, still: &Still) {
    let Some(dir) = std::env::var_os("SCUTOONS_LOOK_CAPTURE") else { return };
    let path = Path::new(&dir).join(name);
    std::fs::write(&path, still.png().unwrap()).unwrap();
    println!("wrote {}", path.display());
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

/// (paper, ink) as shares of the picture
fn shares(still: &Still) -> (f32, f32) {
    let n = (still.rgba.len() / 4) as f32;
    let count = |f: &dyn Fn(u8) -> bool| still.rgba.chunks_exact(4).filter(|p| f(p[0])).count() as f32 / n;
    (count(&|v| v >= 224), count(&|v| v <= 31))
}

#[test]
fn frames_still_in_ink_is_the_picture_the_stage_shows_at_that_moment() {
    let (device, queue) = device();
    let mut stage = stage();
    let frame = stage.frame().unwrap();
    let look = ink();
    let on_stage = shown(&device, &queue, frame, &look, 1.5, 4);
    let made = still(&device, &queue, frame, SHOT, &look, 1.5).unwrap();
    capture("stage-ink.png", &on_stage);
    capture("frame-ink.png", &made);
    println!("stage {:016x}, frame {:016x}", hash(&on_stage.rgba), hash(&made.rgba));
    assert_eq!(made.size, SIZE);
    assert!(made.rgba == on_stage.rgba, "Frame's still is not the picture the stage shows");
    // Ink, not an empty or a blank picture: paper and black, and lines between them
    let (paper, black) = shares(&made);
    println!("paper {paper:.3}, ink {black:.3}");
    assert!(made.rgba.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255), "black and white only, opaque");
    assert!(paper > 0.1 && black > 0.1, "paper {paper}, ink {black}: neither empty nor all black");
    // made again, on a view of its own: the same bytes
    assert!(still(&device, &queue, frame, SHOT, &look, 1.5).unwrap().rgba == made.rgba, "the same moment made two stills");
    // the still is the PNG of those bytes
    let png = made.png().unwrap();
    assert_eq!(image::load_from_memory(&png).unwrap().to_rgba8().into_raw(), made.rgba);
}

#[test]
fn a_still_follows_its_camera_and_look_and_refuses_a_camera_the_scene_lacks() {
    let (device, queue) = device();
    let mut stage = stage();
    let frame = stage.frame().unwrap();
    let one = still(&device, &queue, frame, SHOT, &ink(), 0.0).unwrap();
    let two = still(&device, &queue, frame, "shot-2", &ink(), 0.0).unwrap();
    assert!(one.rgba != two.rgba, "another camera, another picture");
    let detail = still(&device, &queue, frame, SHOT, &Look::from(SceneLook::Detail), 0.0).unwrap();
    assert!(detail.rgba != one.rgba, "another look, another picture");
    assert!(still(&device, &queue, frame, "nowhere", &ink(), 0.0).unwrap_err().contains("has no camera nowhere"));
    let other = Look::parse("generator:my-look").unwrap();
    assert!(still(&device, &queue, frame, SHOT, &other, 0.0).unwrap_err().contains("not built into this deck"));
}
