//! The chain from the blocking (U17): a shot is seen through its camera in its story scene's blocking, the scene
//! that slot shows (its picked version, or the scene it names). That is what "This shot" stands for in a shot's picture
//! slot, and what the built-in Frame makes into a still with no driver: `<scene> > shot:<camera>`, the scene's camera
//! word (rig/address.rs `CameraWord`). Before the blocking shows a scene the shot is not blocked and nothing can be framed.
use protocol::spore_network as sp;
use serde_json::Value;

use super::super::{Take, Tool};
use crate::{builtin, inputs};

/// What a shot is seen through: the blocking's representation, the scene it shows, the shot's camera, and the frame's
/// address – the scene through that camera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Framed {
    pub blocking: String,
    pub scene: String,
    pub camera: String,
    pub address: String,
}

/// why a shot cannot be framed: its story scene's blocking shows no scene yet
pub fn not_blocked(shot: &str) -> String {
    format!("Nothing to frame yet: shot {shot} is not blocked. Make the Blocking first.")
}

/// the camera word of a scene: `<scene> > shot:<camera>`
pub fn through(scene: &str, camera: &str) -> String {
    format!("{scene} > {}:{camera}", deck_space::rig::address::SHOT)
}

fn scene_of<'a>(doc: &'a Value, scene: &str) -> Option<&'a Value> {
    doc.get("scenes")?.as_array()?.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(scene))
}

/// The story scene's blocking: its canon when that is a scene, else its first scene representation.
pub fn blocking(doc: &Value, scene: &str) -> Option<String> {
    let scene = scene_of(doc, scene)?;
    let reps = scene.get("representations")?.as_array()?;
    let is_scene = |rep: &&Value| rep.get("kind").and_then(Value::as_str) == Some("scene");
    let canon = scene.get("canon").and_then(Value::as_str);
    reps.iter()
        .filter(is_scene)
        .find(|rep| rep.get("id").and_then(Value::as_str) == canon)
        .or_else(|| reps.iter().find(is_scene))
        .and_then(|rep| rep.get("id")?.as_str())
        .map(str::to_string)
}

/// The shot's camera in the blocking: the one it names, else its own id (a blocking names its cameras by shot, rule 11).
fn camera(shot: &Value) -> Option<String> {
    let id = shot.get("id")?.as_str()?;
    let named = shot.get("camera").and_then(Value::as_str).filter(|c| !c.trim().is_empty());
    Some(named.unwrap_or(id).to_string())
}

/// Shot `shot` of story scene `scene` through its camera in the blocking. Refused, with the sentence that says why, while
/// the blocking shows no scene: none is made, or its canvas has nothing picked yet.
pub fn framed(doc: &Value, chapter: &str, scene: &str, shot: &str) -> Result<Framed, String> {
    let found = scene_of(doc, scene)
        .and_then(|s| s.get("shots")?.as_array()?.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(shot)))
        .ok_or_else(|| format!("The shot {shot} is not in the slot's story scene."))?;
    let camera = camera(found).ok_or_else(|| format!("The shot {shot} is not in the slot's story scene."))?;
    let blocking = blocking(doc, scene).ok_or_else(|| not_blocked(shot))?;
    let shown = super::shown(doc, chapter, scene, &blocking)?
        .filter(|address| address.starts_with("scene:") && !address.contains(" > "))
        .ok_or_else(|| not_blocked(shot))?;
    Ok(Framed { address: through(&shown, &camera), blocking, scene: shown, camera })
}

/// What a Frame spore of `weave` makes: the scene its scene inlet is fed, through a camera – one the fed address names
/// already (a shot's frame), else the slot's shot's. `None` when `spore` is no Frame; an error says why it makes nothing,
/// a look this build does not carry among the reasons.
pub(crate) fn made(doc: &Value, chapter: &str, scene: &str, representation: &str, weave: &sp::Weave, spore: &str) -> Option<Result<String, String>> {
    let frame = weave.spores.iter().find(|s| s.id == spore && s.kind == builtin::FRAME)?;
    if let Err(why) = builtin::frame_look(frame).and_then(|look| deck_space::look::carried(&look, builtin::ink_controls(frame))) {
        return Some(Err(why));
    }
    let fed = inputs::inputs(weave, spore)
        .into_iter()
        .find(|input| input.item == "scene")
        .and_then(|input| input.from.into_iter().next())
        .and_then(|end| weave.spores.iter().find(|s| s.id == end.spore))
        .map(|s| s.address.clone());
    Some(match fed {
        None => Err("Frame: nothing feeds its scene.".into()),
        Some(address) if address.contains(" > shot:") => Ok(address),
        Some(address) if address.starts_with("scene:") => match super::slot_shot(doc, scene, representation) {
            Some(shot) => framed(doc, chapter, scene, &shot).map(|f| through(&address, &f.camera)),
            None => Err("Frame: the slot is for no shot, so there is no camera to look through.".into()),
        },
        Some(address) => Err(format!("Frame: {address} is no scene to look through.")),
    })
}

/// A Frame's run waiting for its still: the run, the scene and the camera it looks through, the look it draws in with
/// the canvas's Line and Hold, and the slot's shot when the slot is a shot's picture. The host's stage draws it
/// (deck-space `story_stage::Frame::still`) and hands it back with `land`.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub run: u32,
    pub scene: String,
    pub camera: String,
    pub look: deck_space::story::Look,
    pub controls: deck_space::look::ink::Controls,
    pub shot: Option<String>,
}

/// The run of the slot's Frame that waits for its still, if one does.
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

/// The still the slot's running Frame waits for, if one does. What it frames is read again from the draft as it is now;
/// a Frame that can no longer frame is an error with why (`land` it as a failure).
pub fn wanted(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Option<Wanted>, String> {
    let Some(results) = super::read(doc, chapter, &super::level(scene, representation))? else {
        return Ok(None);
    };
    let (Some(ticket), Some(spec)) = (results.running(), results.running_spec()) else {
        return Ok(None);
    };
    let weave = super::authored(doc, chapter, scene, representation, &spec.canvas, representation)?;
    let Some(spore) = weave.spores.iter().find(|s| s.id == spec.producer && s.kind == builtin::FRAME) else {
        return Ok(None);
    };
    let look = builtin::frame_look(spore)?;
    let address = made(doc, chapter, scene, representation, &weave, &spec.producer).unwrap_or_else(|| Err("Frame: it is gone from the canvas.".into()))?;
    let (framed, camera) = address
        .split_once(&format!(" > {}:", deck_space::rig::address::SHOT))
        .ok_or_else(|| format!("Frame: {address} names no camera."))?;
    Ok(Some(Wanted {
        run: ticket.number(),
        scene: framed.to_string(),
        camera: camera.to_string(),
        look,
        controls: builtin::ink_controls(spore),
        shot: super::slot_shot(doc, scene, representation),
    }))
}

/// The name a still of run `run` is stored under in the Library: the slot's shot (else its representation) and the run.
pub fn file_name(representation: &str, run: u32) -> String {
    let name = super::shot_slot(representation).unwrap_or(representation);
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    format!("{name}-frame-{run}.png")
}

/// The still of Frame's run `run` lands: `Ok` the Library file it was stored as (`image:<path>`), the slot's new
/// version and the canvas's pick spore picks by its rule; `Err` why it could not be made, a failed version that says
/// so. The canvas's events (succeeded, picked, failed) reach their listeners with the trail that started the run. Refused,
/// the document unchanged, when the slot no longer waits for that run (a newer run took its place). `true` = landed.
pub fn land(doc: &mut Value, chapter: &str, scene: &str, representation: &str, run: u32, still: Result<String, String>) -> Result<bool, String> {
    land_file(doc, chapter, scene, representation, run, still, ("Frame", "image:", "picture"), Vec::new())
}

/// What a host's own spore (Frame, Render) lands: the same for both, by the `(who, prefix, noun)` of the file it makes.
/// `tools` is what the producer ran with (#1225); Frame names none.
#[allow(clippy::too_many_arguments)]
pub(super) fn land_file(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    run: u32,
    made: Result<String, String>,
    (who, prefix, noun): (&str, &str, &str),
    tools: Vec<Tool>,
) -> Result<bool, String> {
    let level = super::level(scene, representation);
    let Some(mut results) = super::read(doc, chapter, &level)? else {
        return Ok(false);
    };
    let Some(ticket) = results.running().filter(|ticket| ticket.number() == run).cloned() else {
        return Ok(false);
    };
    let spec = results.running_spec().cloned().ok_or_else(|| format!("{who}: the run holds no spec."))?;
    let take = match made {
        Ok(file) if file.strip_prefix(prefix).is_some_and(|path| !path.is_empty()) => Take::Passed(super::super::Artifact { work: file.clone(), preview: Some(file) }),
        Ok(file) => return Err(format!("{who}: {file} is no {noun} of the Library.")),
        Err(why) => Take::Failed(why),
    };
    let trail = results.running_trail().cloned().unwrap_or_default();
    let weave = super::authored(doc, chapter, scene, representation, &spec.canvas, representation)?;
    let picker = super::PickSpore::in_weave(&weave, "pick", super::Rule::Latest).unwrap_or_default();
    let finished = results.finish_with(&ticket, vec![take], tools, &picker);
    super::record_based(doc, scene, representation, &results)?;
    super::store(doc, &level, &results)?;
    let mut events = Vec::new();
    match finished {
        super::Finish::Finished { picked, .. } => {
            events.push(protocol::canvas_events::SUCCEEDED);
            if picked.is_some() {
                events.push(protocol::canvas_events::PICKED);
            }
        }
        _ => events.push(protocol::canvas_events::FAILED),
    }
    let slot = super::Slot::new(chapter, scene, representation);
    super::deliver(doc, super::published(&slot, events, &trail))?;
    Ok(true)
}

/// Whether `producer` is a spore the app makes its own result with (the built-in Frame): a driver hands no takes for it.
pub(crate) fn made_here(weave: &sp::Weave, producer: &str) -> bool {
    weave.spores.iter().any(|s| s.id == producer && s.kind == builtin::FRAME)
}
