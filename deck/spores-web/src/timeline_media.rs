use super::surface::err;
use deck_kit::base::screen::Pictures;
use deck_kit::editor::timeline::{waveform_peaks, Media, MediaLane, VideoFrame};
use deck_kit::egui::{pos2, Rect};
use deck_media::{Clip, Frames, Player, Software};
use std::collections::HashMap;
use std::sync::Arc;
use wasm_bindgen::JsValue;

const SOUND: &[u8] = include_bytes!("../../media/tests/fixtures/audio/tone.wav");
const VIDEO: &[u8] = include_bytes!("../../media/tests/fixtures/derivatives/source.mov");

pub(super) fn sound() -> Result<MediaLane, JsValue> {
    let pcm = deck_media::audio::decode(SOUND.to_vec())
        .map_err(err)?
        .ok_or_else(|| err("the fixture has no sound"))?;
    let peaks = waveform_peaks(&pcm.samples, usize::from(pcm.channels), 512);
    MediaLane::new("tone.wav".into(), 0.0, pcm.seconds(), Media::Audio(peaks))
        .ok_or_else(|| err("invalid sound duration"))
}

pub(super) fn video() -> Result<(MediaLane, Pictures, f32), JsValue> {
    let clip = Clip::open(Arc::from(VIDEO)).map_err(err)?;
    let mut player = Player::new(&clip, Box::<Software>::default()).map_err(err)?;
    player.looping = false;
    let track = player.track();
    let (w, h) = (track.width as usize, track.height as usize);
    let times: Vec<_> = track.samples.iter().map(|s| track.seconds(s.pts)).collect();
    let atlas_h = h * times.len();
    let mut pictures = Pictures {
        size: [w, atlas_h],
        rgba: Vec::with_capacity(w * atlas_h * 4),
        icons: HashMap::new(),
        frames: Vec::new(),
        thumbs: HashMap::new(),
    };
    let mut frames = Frames::new(4);
    let mut strip = Vec::with_capacity(times.len());
    for (i, time) in times.into_iter().enumerate() {
        let frame = player
            .frame_for(time, &mut frames)
            .map_err(err)?
            .ok_or_else(|| err("the fixture has no decoded frame"))?;
        let picture = frame.picture.to_rgba();
        pictures.rgba.extend_from_slice(&picture.data);
        let (top, bottom) = ((i * h) as f32 + 0.5, ((i + 1) * h) as f32 - 0.5);
        let key = i as u64;
        pictures.thumbs.insert(
            key,
            Rect::from_min_max(
                pos2(0.5 / w as f32, top / atlas_h as f32),
                pos2(1.0 - 0.5 / w as f32, bottom / atlas_h as f32),
            ),
        );
        strip.push(VideoFrame { time, picture: key });
    }
    let aspect = w as f32 / h as f32;
    let lane = MediaLane::new(
        "source.mov".into(),
        0.0,
        player.length(),
        Media::Video {
            aspect,
            frames: strip,
        },
    )
    .ok_or_else(|| err("invalid video duration"))?;
    Ok((lane, pictures, aspect))
}
