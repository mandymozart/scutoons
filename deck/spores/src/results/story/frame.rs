//! The chain from the blocking (U17): a shot is seen through its camera in its story scene's blocking, the scene
//! that slot shows (its picked version, or the scene it names). That is what "This shot" stands for in a shot's picture
//! slot, and what the built-in Frame makes into a still with no driver: `<scene> > shot:<camera>`, the scene's camera
//! word (rig/address.rs `CameraWord`). Before the blocking shows a scene the shot is not blocked and nothing can be framed.
use protocol::spore_network as sp;
use serde_json::Value;

use super::super::Take;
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
    if let Err(why) = builtin::frame_look(frame).and_then(|look| deck_space::look::carried(&look)) {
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
        Some(address) if address.starts_with("scene:") => match super::shot_slot(representation) {
            Some(shot) => framed(doc, chapter, scene, shot).map(|f| through(&address, &f.camera)),
            None => Err("Frame: the slot is for no shot, so there is no camera to look through.".into()),
        },
        Some(address) => Err(format!("Frame: {address} is no scene to look through.")),
    })
}

/// The takes a run of `producer` makes in the app: a Frame's still (`None` for any other producer – a driver's result
/// comes by hand, a stub's run is marked as one).
pub(crate) fn takes(doc: &Value, chapter: &str, scene: &str, representation: &str, weave: &sp::Weave, producer: &str) -> Option<Vec<Take>> {
    let made = made(doc, chapter, scene, representation, weave, producer)?;
    Some(vec![match made {
        Ok(work) => Take::Passed(super::super::Artifact { work, preview: None }),
        Err(why) => Take::Failed(why),
    }])
}

/// Whether `producer` is a spore the app makes its own result with (the built-in Frame): a driver hands no takes for it.
pub(crate) fn made_here(weave: &sp::Weave, producer: &str) -> bool {
    weave.spores.iter().any(|s| s.id == producer && s.kind == builtin::FRAME)
}
