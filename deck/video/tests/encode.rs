//! The encoder adapter against a real ffmpeg (skipped by name when the machine has none) and the refusals that need
//! none. Frames are a black and white picture with a bar that moves one step a frame, so each frame is its own.
use deck_media::{Clip, Codec};
use deck_video::{Encoder, Ffmpeg, Job, Presets, Search, Version};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

const W: u32 = 64;
const H: u32 = 48;

fn frame(k: usize) -> Vec<u8> {
    let mut rgba = vec![255u8; (W * H * 4) as usize];
    let x0 = (k * 2) % (W as usize - 8);
    for y in 0..H as usize {
        for x in x0..x0 + 8 {
            let at = (y * W as usize + x) * 4;
            rgba[at..at + 3].fill(0);
        }
    }
    rgba
}

fn ffmpeg() -> Option<Ffmpeg> {
    match Ffmpeg::find(&Search::machine(None)) {
        Ok(f) => {
            eprintln!("using {}", f.version.line);
            Some(f)
        }
        Err(why) => {
            eprintln!("skipped: {why}");
            None
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("deck-video-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make(f: &Ffmpeg, preset: &str, output: PathBuf, frames: usize, fps: u32) -> deck_video::Made {
    let mut e = Encoder::start(f, &Presets::builtin(), Job { width: W, height: H, fps, preset: preset.into(), output }).unwrap();
    for k in 0..frames {
        e.push(&frame(k)).unwrap();
    }
    e.finish().unwrap()
}

/// frame `n` of a file decoded by ffmpeg as RGBA
fn decoded(f: &Ffmpeg, file: &Path, n: usize) -> Vec<u8> {
    let out = Command::new(&f.program)
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(file)
        .args(["-vf", &format!("select=eq(n\\,{n}),scale=in_range=tv:out_range=full:in_color_matrix=bt709"), "-vsync", "0", "-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    out.stdout
}

#[test]
fn share_makes_an_mp4_that_reads_back() {
    let Some(f) = ffmpeg() else { return };
    let dir = scratch("share");
    let file = dir.join("clip.mp4");
    let made = make(&f, "share", file.clone(), 24, 12);
    assert_eq!((made.frames, made.fps, made.encoder.as_str(), made.preset.as_str()), (24, 12, "libx264", "share"));
    assert!(made.ffmpeg.starts_with("ffmpeg"));
    let clip = Clip::open(Arc::from(std::fs::read(&file).unwrap())).unwrap();
    let v = clip.video.expect("a video track");
    assert_eq!(v.codec, Codec::H264);
    assert_eq!((v.width, v.height, v.samples.len()), (W, H, 24));
    assert!((v.length() - 2.0).abs() < 1e-6, "duration {}", v.length());
    let step = v.seconds(v.samples[1].pts - v.samples[0].pts);
    assert!((1.0 / step - 12.0).abs() < 1e-6, "fps {}", 1.0 / step);
    // one decoded frame is close to its still: black stays black, white stays white
    let got = decoded(&f, &file, 7);
    let want = frame(7);
    assert_eq!(got.len(), want.len());
    let mean = got.iter().zip(&want).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>() as f64 / got.len() as f64;
    assert!(mean < 6.0, "mean difference {mean}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn master_png_writes_every_frame_exactly() {
    let Some(f) = ffmpeg() else { return };
    let dir = scratch("png");
    let made = make(&f, "master-png", dir.join("seq"), 5, 12);
    assert_eq!(made.frames, 5);
    for k in 0..5 {
        let png = dir.join("seq").join(format!("frame-{k:05}.png"));
        assert_eq!(&std::fs::read(&png).unwrap()[..8], b"\x89PNG\r\n\x1a\n", "{}", png.display());
    }
    assert!(!dir.join("seq").join("frame-00005.png").exists());
    // exact: the decoded picture is the still
    assert_eq!(decoded(&f, &dir.join("seq").join("frame-00003.png"), 0), frame(3));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn prores_makes_a_mov_with_every_frame() {
    let Some(f) = ffmpeg() else { return };
    let dir = scratch("prores");
    let file = dir.join("clip.mov");
    make(&f, "edit-prores", file.clone(), 6, 24);
    // deck-media does not read ProRes (it is an editor's format, not played); ffmpeg reads it back: six frames, no seventh
    assert_eq!(decoded(&f, &file, 5).len(), (W * H * 4) as usize);
    assert!(decoded(&f, &file, 6).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn refusals_are_sentences_by_name() {
    let presets = Presets::builtin();
    assert!(presets.get("nope").unwrap_err().contains("share"));
    // a job naming a preset the file has not is refused by name before anything is found (a fake ffmpeg would not start)
    let nowhere = Ffmpeg { program: "C:/nowhere/ffmpeg.exe".into(), version: Version::parse("ffmpeg version 6.1.1\n").unwrap() };
    let job = Job { width: W, height: H, fps: 12, preset: "nope".into(), output: "x.mp4".into() };
    let why = Encoder::start(&nowhere, &presets, job).err().unwrap();
    assert!(why.contains("No preset named nope") && why.contains("share") && why.contains("edit-prores"), "{why}");
    // a sequence preset is no file: only the file presets are taken, and the refusal names them
    assert_eq!(presets.file("share").unwrap().container, "mp4");
    assert_eq!(presets.file("edit-prores").unwrap().container, "mov");
    let why = presets.file("master-png").unwrap_err();
    assert!(why.contains("master-png") && why.contains("file presets are edit-prores, share"), "{why}");
    // no ffmpeg anywhere: every place looked is named
    let none = Search { settings: Some("C:/nowhere/ffmpeg.exe".into()), beside: Some("C:/nowhere".into()), path: vec!["C:/elsewhere".into()] };
    let why = Ffmpeg::find(&none).unwrap_err();
    assert!(why.contains("ffmpeg 6 or newer") && why.contains("the settings") && why.contains("beside the deck") && why.contains("the PATH"), "{why}");
    // a file that is not ffmpeg
    let dir = scratch("fake");
    let fake = dir.join("ffmpeg.exe");
    std::fs::write(&fake, b"not a program").unwrap();
    let why = Ffmpeg::find(&Search { settings: Some(fake), ..Search::default() }).unwrap_err();
    assert!(why.contains("the settings"), "{why}");
    let _ = std::fs::remove_dir_all(dir);
    // odd sizes, with a real build only for the build's own part
    let Some(f) = ffmpeg() else { return };
    let job = Job { width: 63, height: 48, fps: 12, preset: "share".into(), output: "x.mp4".into() };
    assert!(Encoder::start(&f, &presets, job).err().unwrap().contains("even"));
    // a preset naming an encoder the build lacks is refused by name
    let odd = Presets::parse("[x]\npurpose='x'\nkind='file'\ncontainer='mp4'\nneeds='libnothing'\nvideo=[]\n").unwrap();
    let job = Job { width: 64, height: 48, fps: 12, preset: "x".into(), output: "x.mp4".into() };
    assert!(Encoder::start(&f, &odd, job).err().unwrap().contains("libnothing"));
    // a wrong frame size is refused
    let dir = scratch("size");
    let mut e = Encoder::start(&f, &presets, Job { width: W, height: H, fps: 12, preset: "share".into(), output: dir.join("a.mp4") }).unwrap();
    assert!(e.push(&[0; 10]).unwrap_err().contains("bytes"));
    drop(e);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn version_is_read_from_both_kinds_of_build() {
    let old = Version::parse("ffmpeg version git-2020-04-17-889ad93 Copyright (c) 2000-2020 the FFmpeg developers\n").unwrap();
    assert_eq!((old.major, old.date.as_deref()), (None, Some("2020-04-17")));
    assert_eq!(old.label(), "ffmpeg git build of 2020-04-17");
    let new = Version::parse("ffmpeg version 6.1.1-full_build Copyright (c) 2000-2023\n").unwrap();
    assert_eq!((new.major, new.date), (Some(6), None));
    assert!(Version::parse("hello").is_none());
}
