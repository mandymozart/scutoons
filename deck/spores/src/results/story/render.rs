//! The built-in Render spore (#1225 unit 5): a story scene, or one shot, through its cameras as a video file. Like Frame
//! its run waits: the host's stage draws every frame (deck-space `Clip`, `Frame::clip_frame`), the one ffmpeg adapter
//! (deck-video) makes the file, the host uploads it into the Library and hands it back with `land`, which lands the
//! slot's new version of kind video – or a failed one that says why.
use protocol::spore_network as sp;
use serde_json::Value;

use super::super::Tool;
use crate::{builtin, inputs};

/// frames a second of a rendered video (the animatic's own rate)
pub const FPS: u32 = 24;

/// Whether this process makes Render's file (the native editor's stage and the ffmpeg adapter do). Anywhere else a
/// Render run fails by name instead of waiting for a host that is not there (VIDEO.md: a browser deck refuses first).
static HOSTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local!(pub(crate) static TEST_HOSTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// The native editor calls this once at start: Render runs now wait for its stage.
pub fn host() {
    HOSTED.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn hosted() -> bool {
    #[cfg(test)]
    if TEST_HOSTED.with(std::cell::Cell::get) {
        return true;
    }
    HOSTED.load(std::sync::atomic::Ordering::Relaxed)
}

/// why a Render run here cannot make its file
pub const NOT_HOSTED: &str = "Render makes its file on a native deck; this one cannot.";

/// A Render run waiting for its video: the run, the scene it looks into, the preset its file is made with (a
/// deck-video `presets.toml` name, `share` unless the spore's Interface names another), the look it is drawn in with
/// the canvas's Line and Hold, and the slot's shot when the slot is a shot's picture (the clip is that shot's own
/// stretch; else the whole story scene).
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub run: u32,
    pub scene: String,
    pub preset: String,
    pub look: deck_space::story::Look,
    pub controls: deck_space::look::ink::Controls,
    pub shot: Option<String>,
}

/// What a Render spore of `weave` looks into: the scene its scene inlet is fed (its camera word, if the address has
/// one, is dropped: the clip's cuts choose the cameras). `None` when `spore` is no Render; an error says why it makes
/// nothing, a look this build does not carry among the reasons.
pub(crate) fn made(weave: &sp::Weave, spore: &str) -> Option<Result<String, String>> {
    let render = weave.spores.iter().find(|s| s.id == spore && s.kind == builtin::RENDER_SPORE)?;
    if !hosted() {
        return Some(Err(NOT_HOSTED.into()));
    }
    if let Err(why) = builtin::frame_look(render).and_then(|look| deck_space::look::carried(&look, builtin::ink_controls(render))) {
        return Some(Err(why.replacen("Frame", "Render", 1)));
    }
    let fed = inputs::inputs(weave, spore)
        .into_iter()
        .find(|input| input.item == "scene")
        .and_then(|input| input.from.into_iter().next())
        .and_then(|end| weave.spores.iter().find(|s| s.id == end.spore))
        .map(|s| s.address.clone());
    Some(match fed {
        None => Err("Render: nothing feeds its scene.".into()),
        Some(address) => {
            let scene = address.split(" > ").next().unwrap_or_default().to_string();
            if scene.starts_with("scene:") { Ok(scene) } else { Err(format!("Render: {address} is no scene to look into.")) }
        }
    })
}

/// why a Render feeding a generator has nothing to hand on yet
pub fn not_captured(spore: &str) -> String {
    format!("{spore}: no video yet. Press its event first; its video is what the next spore gets.")
}

/// What a Render spore of `weave` hands on to a spore it feeds (#1121, H3): the captured stretch of the previs, the
/// newest video it made on this slot's canvas – its version, which stays on the canvas whatever the pick names.
/// `None` when `spore` is no Render; an error says it made none yet.
pub(crate) fn captured(doc: &Value, chapter: &str, scene: &str, representation: &str, weave: &sp::Weave, spore: &str) -> Option<Result<String, String>> {
    weave.spores.iter().find(|s| s.id == spore && s.kind == builtin::RENDER_SPORE)?;
    let made = super::read(doc, chapter, &super::level(scene, representation)).ok().flatten().and_then(|results| {
        results
            .items()
            .iter()
            .rev()
            .filter(|item| item.producer == spore)
            .find_map(|item| item.take.artifact().map(|artifact| artifact.work.clone()))
            .filter(|work| work.starts_with("video:"))
    });
    Some(made.ok_or_else(|| not_captured(spore)))
}

/// Whether `producer` is the built-in Render of `weave`.
pub(crate) fn made_here(weave: &sp::Weave, producer: &str) -> bool {
    weave.spores.iter().any(|s| s.id == producer && s.kind == builtin::RENDER_SPORE)
}

/// The run of the slot's Render that waits for its video, if one does.
pub fn waiting(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Option<u32>, String> {
    let Some(results) = super::read(doc, chapter, &super::level(scene, representation))? else {
        return Ok(None);
    };
    let (Some(ticket), Some(spec)) = (results.running(), results.running_spec()) else {
        return Ok(None);
    };
    let weave = super::authored(doc, chapter, scene, representation, &spec.canvas, representation)?;
    Ok(made_here(&weave, &spec.producer).then(|| ticket.number()))
}

/// The video the slot's running Render waits for, if one does. What it looks into is read again from the draft as it is
/// now; a Render that can no longer render is an error with why (`land` it as a failure).
pub fn wanted(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Option<Wanted>, String> {
    let Some(results) = super::read(doc, chapter, &super::level(scene, representation))? else {
        return Ok(None);
    };
    let (Some(ticket), Some(spec)) = (results.running(), results.running_spec()) else {
        return Ok(None);
    };
    let weave = super::authored(doc, chapter, scene, representation, &spec.canvas, representation)?;
    let Some(spore) = weave.spores.iter().find(|s| s.id == spec.producer && s.kind == builtin::RENDER_SPORE) else {
        return Ok(None);
    };
    let look = builtin::frame_look(spore).map_err(|why| why.replacen("Frame", "Render", 1))?;
    let looked_into = made(&weave, &spec.producer).unwrap_or_else(|| Err("Render: it is gone from the canvas.".into()))?;
    Ok(Some(Wanted {
        run: ticket.number(),
        scene: looked_into,
        preset: builtin::render_preset(spore),
        look,
        controls: builtin::ink_controls(spore),
        shot: super::shot_slot(representation).map(str::to_string),
    }))
}

/// The name a Render's file of run `run` is stored under: the slot's shot (else its representation), `render`, the run
/// and the preset's container (deck-video's `presets.toml`: `mp4`, `mov`, a sequence's picture extension).
pub fn file_name(representation: &str, run: u32, container: &str) -> String {
    format!("{}-render-{run}.{container}", slug(representation))
}

/// The name a master-png run's archive of run `run` is stored under: the slot's shot (else its representation), `render`,
/// the run and `master.zip`. A sequence is a folder of pictures, and the Library stores one file, so the host zips the
/// folder and lands the zip as the slot's version – the same `video:` result, its extension naming what it holds.
pub fn master_name(representation: &str, run: u32) -> String {
    format!("{}-render-{run}-master.zip", slug(representation))
}

/// The slot's shot (else its representation) as a file name: letters, digits and dashes.
fn slug(representation: &str) -> String {
    let name = super::shot_slot(representation).unwrap_or(representation);
    name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect()
}

/// The video of Render's run `run` lands: `Ok` the Library file it was stored as (`video:<path>`), the slot's new version
/// of kind video; `Err` why it could not be made, a failed version that says so. Same events as Frame's `land`. Refused,
/// the document unchanged, when the slot no longer waits for that run. `tools` is what the encode ran with (#1225).
/// A master-png run's one zip (`master_name`) lands the same way: the slot's output kind is video, the archive one file of
/// it, and its `.zip` extension tells the Library what it holds.
/// `true` = landed.
pub fn land(doc: &mut Value, chapter: &str, scene: &str, representation: &str, run: u32, video: Result<String, String>, tools: Vec<Tool>) -> Result<bool, String> {
    super::frame::land_file(doc, chapter, scene, representation, run, video, ("Render", "video:", "video"), tools)
}
