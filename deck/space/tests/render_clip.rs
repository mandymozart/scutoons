//! Render's clip in Ink: a stretch of the show clock drawn frame by frame through its shots' cameras, each frame the
//! still of its moment. On a real GPU device with WebGL2's downlevel limits, off-screen. `SCUTOONS_LOOK_CAPTURE=<folder>`
//! writes the frames as a PNG sequence.
#![cfg(all(feature = "story-stage", feature = "ink"))]

use deck_space::space::{figure::Figures, portrait::Portraits};
use deck_space::story::{Look, INK};
use deck_space::story_stage::{Clip, ClipDevice, Cut, Frame, PlayheadTime, Stage, Still, Target};
use std::path::Path;

const SIZE: (u32, u32) = (320, 180);
const GROUND: [f32; 3] = [0.0, 0.0, 0.0];
const FPS: u32 = 12;
const TEMPO: (f64, u32) = (120.0, 4);

/// the default scene's set without models; shot-1 dollies in over its first second, shot-2 holds
fn stage() -> Stage {
    let fixture = serde_json::json!({ "scenes": { "scene:ink-clip": {
        "id": "ink-clip", "format": 2, "stage": { "name": "Ink clip" },
        "node": [{ "id": "space", "kind": "space" }, { "id": "screen", "kind": "screen" }],
        "link": [{ "from": "space", "to": "screen.in" }],
        "camera": { "shot": [
            { "id": "shot-1", "target": [0.0, 1.0, 0.0], "yaw": 0, "pitch": 6, "distance": 7.5 },
            { "id": "shot-2", "target": [0.0, 1.0, 0.0], "yaw": 35, "pitch": 12, "distance": 6 }
        ] },
        "curve": { "camera.shot.shot-1.distance": { "next": 2, "key": [
            { "id": 0, "time": 0.0, "value": 7.5, "mode": "linear" },
            { "id": 1, "time": 1.0, "value": 4.0, "mode": "linear" }
        ] } },
        "item": [
            { "id": "floor", "kind": "surface", "width": 12, "height": 12, "at": [0.0, 0.0, 0.0] },
            { "id": "backdrop", "kind": "surface", "width": 4, "height": 3, "at": [0.0, 1.5, -1.6], "turn": [90, 0, 0] },
            { "id": "flat", "kind": "surface", "width": 1.2, "height": 1.6, "at": [1.3, 0.8, 0.6], "turn": [90, -30, 0] },
            { "id": "key", "kind": "light", "turn": [-41, -58, 0], "colour": [1, 0.96, 0.9], "intensity": 1, "soft": 0.2 }
        ]
    } } });
    let mut stage = Stage::default();
    stage.load_fixture(&fixture.to_string()).unwrap();
    assert_eq!(stage.prepare(Some("scene:ink-clip")), None);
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

/// two seconds: shot-1 for the first, shot-2 from 1 s on
fn clip() -> Clip {
    let cuts = vec![Cut { shot: "shot-1".into(), at: 0.0, bpm: TEMPO.0 }, Cut { shot: "shot-2".into(), at: 1.0, bpm: TEMPO.0 }];
    Clip::new(cuts, (0.0, 2.0), FPS, TEMPO.1).unwrap()
}

/// Frame's still on its own, asked again while it loads
fn still(device: &wgpu::Device, queue: &wgpu::Queue, frame: &mut Frame, shot: &str, look: &Look, seconds: f64) -> Still {
    let moment = PlayheadTime { seconds, bpm: TEMPO.0, per_bar: TEMPO.1, playing: false };
    for _ in 0..20 {
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut target = Target { device, queue, encoder: &mut encoder, scale: 1.0, time: 99.0, ground: GROUND, sets: Path::new("") };
        let made = frame.still(&mut target, shot, look, moment, SIZE, assets);
        queue.submit([encoder.finish()]);
        if let Some(still) = made.unwrap() {
            return still;
        }
    }
    panic!("the still never came")
}

fn rendered(device: &wgpu::Device, queue: &wgpu::Queue, frame: &mut Frame, clip: &Clip, look: &Look) -> Result<Vec<Still>, String> {
    let on = ClipDevice { device, queue, ground: GROUND, sets: Path::new("") };
    let mut frames = Vec::new();
    frame.clip(&on, clip, look, SIZE, assets, |k, still| {
        assert_eq!(k, frames.len(), "the frames come in order");
        frames.push(still);
        Ok(())
    })?;
    Ok(frames)
}

fn capture(frames: &[Still]) {
    let Some(dir) = std::env::var_os("SCUTOONS_LOOK_CAPTURE") else { return };
    let dir = Path::new(&dir).join("clip");
    std::fs::create_dir_all(&dir).unwrap();
    for (k, still) in frames.iter().enumerate() {
        std::fs::write(dir.join(Clip::file_name(k)), still.png().unwrap()).unwrap();
    }
    println!("wrote {} frames to {}", frames.len(), dir.display());
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

#[test]
fn each_frame_of_the_clip_is_the_still_of_its_moment_through_its_shot() {
    let (device, queue) = device();
    let mut stage = stage();
    let frame = stage.frame().unwrap();
    let (look, clip) = (ink(), clip());
    let frames = rendered(&device, &queue, frame, &clip, &look).unwrap();
    capture(&frames);
    assert_eq!(frames.len(), 24);
    assert!(frames.iter().all(|f| f.size == SIZE));
    // frame k is Frame's still at k's moment through k's shot: on the dolly, on both sides of the cut, the last
    for k in [0, 5, 11, 12, 23] {
        let alone = still(&device, &queue, frame, clip.shot(k), &look, clip.moment(k));
        assert!(alone.rgba == frames[k].rgba, "frame {k} is not the still at {} s", clip.moment(k));
    }
    // a moving picture: the dolly moves shot-1's frames, the cut changes the picture, shot-2 holds still
    let hashes: Vec<u64> = frames.iter().map(|f| hash(&f.rgba)).collect();
    println!("frames {hashes:016x?}");
    assert!(hashes[0] != hashes[6] && hashes[6] != hashes[11], "the dolly does not move the picture");
    assert!(hashes[11] != hashes[12], "the cut does not change the picture");
    assert!(hashes[12..].iter().all(|h| *h == hashes[12]), "nothing moves in shot-2, yet its frames differ");
    // Ink: black and white, opaque, neither empty nor all black
    for f in [&frames[0], &frames[12]] {
        assert!(f.rgba.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2] && p[3] == 255));
        let n = (f.rgba.len() / 4) as f32;
        let paper = f.rgba.chunks_exact(4).filter(|p| p[0] >= 224).count() as f32 / n;
        let black = f.rgba.chunks_exact(4).filter(|p| p[0] <= 31).count() as f32 / n;
        assert!(paper > 0.1 && black > 0.1, "paper {paper}, ink {black}");
    }
    // the same stretch again: the same frames
    let again: Vec<u64> = rendered(&device, &queue, frame, &clip, &look).unwrap().iter().map(|f| hash(&f.rgba)).collect();
    assert_eq!(again, hashes, "the same stretch gave another clip");
}

#[test]
fn a_clip_stops_with_why_on_a_refused_look_a_missing_camera_or_its_receiver() {
    let (device, queue) = device();
    let mut stage = stage();
    let frame = stage.frame().unwrap();
    let other = Look::parse("generator:my-look").unwrap();
    assert!(rendered(&device, &queue, frame, &clip(), &other).unwrap_err().contains("not built into this deck"));
    let lost = Clip::new(vec![Cut { shot: "nowhere".into(), at: 0.0, bpm: TEMPO.0 }], (0.0, 0.5), FPS, TEMPO.1).unwrap();
    assert!(rendered(&device, &queue, frame, &lost, &ink()).unwrap_err().contains("has no camera nowhere"));
    let on = ClipDevice { device: &device, queue: &queue, ground: GROUND, sets: Path::new("") };
    let mut taken = 0;
    let stopped = frame.clip(&on, &clip(), &ink(), SIZE, assets, |k, _| {
        taken += 1;
        if k == 2 { Err("the disk is full".into()) } else { Ok(()) }
    });
    assert_eq!((stopped, taken), (Err("the disk is full".into()), 3));
}
