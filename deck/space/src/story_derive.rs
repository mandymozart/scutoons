//! Making a representation from another, and picking one (unification MODEL.md §2.4 and §2.6, E3): the chapter's document
//! and the scene row change together, each checked by the core's own rules before it is handed back. A scene made from a
//! scene is a row based on it (scene_based.rs): it holds nothing of the base, only what it changes, so the base stays as it
//! was; a camera placed in it is an overwrite or a shot of its own.
use crate::scene_based::BasedOn;
use crate::scene_document::{suggest_id, SceneDocument};
use crate::story::{Look, Pick, Representation, SceneLook, StoryChapter};
use serde_json::{json, Value};

/// the chapter with the new representation, and the scene row it points at
#[derive(Debug, Clone, PartialEq)]
pub struct Derived {
    pub chapter: Value,
    pub scene: SceneDocument,
}

/// A scene representation made from the scene representation `from` of story scene `story_scene`: a new row `scene_id`
/// based on `from`'s scene (at `base_version`, the version it last saw) and a representation `rep_id` for it, put after
/// `from` in the story scene's list. Refused with the reason when `from` is not a scene, an id is taken, or the base
/// cannot be read.
pub fn derive_scene(chapter: &Value, story_scene: &str, from: &str, rep_id: &str, scene_id: &str, base: &SceneDocument) -> Result<Derived, String> {
    let read = StoryChapter::read(chapter).map_err(|p| p.join("; "))?;
    let scene = read.scenes.iter().find(|s| s.id == story_scene).ok_or_else(|| format!("story scene {story_scene}: not in this chapter"))?;
    let source = scene.representations.iter().find(|r| r.id() == from).ok_or_else(|| format!("{story_scene}: no representation {from}"))?;
    let Representation::Scene { reference, .. } = source else {
        return Err(format!("{from} is a {}: only a scene is made from a scene here", source.kind()));
    };
    if reference.strip_prefix("scene:") != Some(base.id.as_str()) {
        return Err(format!("{from} is {reference}, not scene:{}", base.id));
    }
    if read.scenes.iter().flat_map(|s| &s.representations).any(|r| r.id() == rep_id) {
        return Err(format!("{rep_id}: a representation of this chapter has that id already"));
    }
    if scene_id == base.id || scene_id.is_empty() {
        return Err(format!("scene:{scene_id}: a new scene needs an id of its own"));
    }
    let mut row = SceneDocument::from_value(json!({ "format": 2, "id": scene_id, "toons": base.toons })).map_err(|e| e.to_string())?;
    row.based = Some(BasedOn { on: base.id.clone(), seen: base.version, made_by: None, follow: Default::default() });
    let problems = row.check();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }

    let mut next = chapter.clone();
    let entry = next["scenes"].as_array_mut().and_then(|all| all.iter_mut().find(|s| s["id"] == story_scene)).ok_or("the chapter lost its story scene")?;
    let list = entry["representations"].as_array_mut().ok_or("the story scene has no representations")?;
    let at = list.iter().position(|r| r["id"] == from).map_or(list.len(), |i| i + 1);
    list.insert(at, json!({ "id": rep_id, "kind": "scene", "ref": format!("scene:{scene_id}") }));
    StoryChapter::read(&next).map_err(|p| p.join("; "))?;
    Ok(Derived { chapter: next, scene: row })
}

/// The id a new scene representation of `story_scene` takes: `<story scene>-scene-<n>`, the first one the chapter does not
/// use (a story scene and a representation never share an id).
pub fn free_representation(chapter: &Value, story_scene: &str) -> String {
    let used = |id: &str| {
        chapter["scenes"].as_array().into_iter().flatten().any(|s| s["id"] == id || s["representations"].as_array().into_iter().flatten().any(|r| r["id"] == id))
    };
    (1..).map(|n| format!("{story_scene}-scene-{n}")).find(|id| !used(id)).expect("a chapter holds fewer ids than there are numbers")
}

/// The `n`th id for the row of a scene made in `story_scene` of `toon`'s chapter `number`, as the blocking's are named:
/// `catpope-3-25-scene-1`. Whether it is free only the server knows.
pub fn scene_row_id(toon: &str, number: u32, story_scene: &str, n: u32) -> String {
    let stem: String = suggest_id(&format!("{toon}-{number}-{}", story_scene.strip_prefix("story-").unwrap_or(story_scene))).chars().take(48).collect();
    format!("{stem}-scene-{n}")
}

/// A storyfront `by` (`webtoon`, `show:<id>`, `experience:<id>`) picks representation `rep` of `story_scene`, a scene with
/// `look` (the blocking when none is given), anything else as it is. The pick is added once; the chapter is checked.
pub fn add_pick(chapter: &Value, story_scene: &str, by: &str, rep: &str, look: Option<Look>) -> Result<Value, String> {
    let read = StoryChapter::read(chapter).map_err(|p| p.join("; "))?;
    let scene = read.scenes.iter().find(|s| s.id == story_scene).ok_or_else(|| format!("story scene {story_scene}: not in this chapter"))?;
    let kind = scene.representations.iter().find(|r| r.id() == rep).ok_or_else(|| format!("{story_scene}: no representation {rep}"))?.kind();
    if scene.picks.iter().any(|p| p.by == by && p.rep == rep) {
        return Err(format!("{by} picks {rep} already"));
    }
    let look = (kind == "scene").then(|| look.unwrap_or(Look::Builtin(SceneLook::Blocking)));
    let pick = Pick { by: by.into(), rep: rep.into(), look };
    let mut next = chapter.clone();
    let entry = next["scenes"].as_array_mut().and_then(|all| all.iter_mut().find(|s| s["id"] == story_scene)).ok_or("the chapter lost its story scene")?;
    let picks = entry.as_object_mut().ok_or("the story scene is not an object")?.entry("picks").or_insert_with(|| json!([]));
    picks.as_array_mut().ok_or("picks is not a list")?.push(serde_json::to_value(pick).map_err(|e| e.to_string())?);
    StoryChapter::read(&next).map_err(|p| p.join("; "))?;
    Ok(next)
}

/// The row's camera value at `at` (`["camera", "shot", "wide", "yaw"]`) set to `value` as an overwrite of its base: the row
/// stores the new value and the base's one it saw, so the base is never written to. The same place set again keeps the
/// first `seen`; a value equal to the base's takes the overwrite away.
pub fn overwrite_camera(row: &mut SceneDocument, base: &SceneDocument, at: &[&str], value: Value) -> Result<(), String> {
    if at.first() != Some(&"camera") || at.len() < 2 {
        return Err("a camera overwrite starts at camera".into());
    }
    let base_json: Value = serde_json::from_str(&base.to_json().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let seen = lookup(&base_json, at).ok_or_else(|| format!("the base has nothing at {}", at.join(".")))?;
    let path: Vec<String> = at.iter().map(|s| s.to_string()).collect();
    let was = row.overwrites.iter().position(|o| o.at == path);
    if seen == value {
        if let Some(i) = was {
            row.overwrites.remove(i);
        }
        return Ok(());
    }
    match was {
        Some(i) => row.overwrites[i].value = value,
        None => row.overwrites.push(crate::scene_based::Overwrite { at: path, value, seen: Some(seen) }),
    }
    let problems = row.check();
    if problems.is_empty() { Ok(()) } else { Err(problems.join("; ")) }
}

/// a value at a path through objects and through lists of entities named by their `id`
fn lookup(doc: &Value, at: &[&str]) -> Option<Value> {
    let mut now = doc;
    for key in at {
        now = match now {
            Value::Array(list) => list.iter().find(|e| e["id"] == *key)?,
            other => other.get(*key)?,
        };
    }
    Some(now.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene_based::resolve;
    use std::collections::BTreeMap;

    fn blocking() -> SceneDocument {
        SceneDocument::from_value(json!({
            "format": 2, "id": "blocking", "version": 4, "toons": ["catpope"],
            "holder": [{ "id": "nun", "ref": "character:nun", "spot": "spot_right" }],
            "node": [{ "id": "space", "kind": "space", "set": "cathedral" }],
            "camera": { "shot": [{ "id": "wide", "target": [0.0, 1.0, 0.0], "yaw": 0.0, "pitch": 5.0, "distance": 6.1 }] }
        }))
        .unwrap()
    }

    fn chapter() -> Value {
        json!({ "number": 3, "scenes": [{
            "id": "story-25", "canon": "blocking",
            "representations": [
                { "id": "script", "kind": "script", "ref": "season-script:catpope:3", "scene": 25 },
                { "id": "blocking", "kind": "scene", "ref": "scene:blocking" },
                { "id": "sketch", "kind": "sketch", "ref": "image:sketch25" }
            ],
            "picks": [{ "by": "webtoon", "rep": "blocking", "look": "blocking" }]
        }] })
    }

    #[test]
    fn a_scene_made_from_the_blocking_is_based_on_it_and_its_camera_moves_alone() {
        let base = blocking();
        let made = derive_scene(&chapter(), "story-25", "blocking", "webtoon-scene", "story-25-webtoon", &base).unwrap();
        assert_eq!((made.scene.id.as_str(), made.scene.based.as_ref().map(|b| (b.on.as_str(), b.seen))), ("story-25-webtoon", Some(("blocking", Some(4)))));
        let ids: Vec<&str> = made.chapter["scenes"][0]["representations"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["script", "blocking", "webtoon-scene", "sketch"], "after the one it was made from");
        assert_eq!(made.chapter["scenes"][0]["canon"], "blocking", "the origin stays where it was");

        // its camera is moved: the row keeps an overwrite, the blocking is untouched
        let mut row = made.scene.clone();
        overwrite_camera(&mut row, &base, &["camera", "shot", "wide", "distance"], json!(3.5)).unwrap();
        assert_eq!(row.overwrites.len(), 1);
        assert_eq!(row.overwrites[0].seen, Some(json!(6.1)), "the base's value it saw");
        let by_id: BTreeMap<String, SceneDocument> = [("blocking".to_string(), base.clone())].into();
        let seen = resolve(&row, &|id| by_id.get(id).cloned()).unwrap();
        let near = seen.doc.camera.as_ref().unwrap().shot("wide").unwrap().distance;
        let far = base.camera.as_ref().unwrap().shot("wide").unwrap().distance;
        assert_eq!((near, far), (3.5, 6.1), "the new scene is closer, the blocking's stays");
        assert!(seen.marks.is_empty(), "nothing moved under the overwrite");

        // set to the base's own value again: no overwrite
        overwrite_camera(&mut row, &base, &["camera", "shot", "wide", "distance"], json!(6.1)).unwrap();
        assert!(row.overwrites.is_empty());
    }

    #[test]
    fn a_made_scene_gets_an_id_nothing_else_has() {
        assert_eq!(free_representation(&chapter(), "story-25"), "story-25-scene-1");
        let made = derive_scene(&chapter(), "story-25", "blocking", "story-25-scene-1", "a", &blocking()).unwrap().chapter;
        assert_eq!(free_representation(&made, "story-25"), "story-25-scene-2");
        assert_eq!(scene_row_id("catpope", 3, "story-25", 2), "catpope-3-25-scene-2");
        let long = scene_row_id("catpope", 3, &"Überlang ".repeat(20), 12);
        assert_eq!(crate::scene_document::id_problem(&long), None, "{long}");
        assert!(long.ends_with("-scene-12"));
    }

    #[test]
    fn what_cannot_be_made_from_what_is_refused_with_its_reason() {
        let base = blocking();
        let go = |from: &str, rep: &str, scene: &str| derive_scene(&chapter(), "story-25", from, rep, scene, &base).unwrap_err();
        assert!(go("sketch", "n", "x").contains("only a scene is made from a scene"));
        assert!(go("nothing", "n", "x").contains("no representation nothing"));
        assert!(go("blocking", "script", "x").contains("that id already"));
        assert!(go("blocking", "n", "blocking").contains("an id of its own"));
        assert!(derive_scene(&chapter(), "story-9", "blocking", "n", "x", &base).unwrap_err().contains("not in this chapter"));
        let other = SceneDocument::from_value(json!({ "format": 2, "id": "elsewhere" })).unwrap();
        assert!(derive_scene(&chapter(), "story-25", "blocking", "n", "x", &other).unwrap_err().contains("not scene:elsewhere"));
        let mut row = SceneDocument::from_value(json!({ "format": 2, "id": "x" })).unwrap();
        assert!(overwrite_camera(&mut row, &base, &["holder", "nun", "spot"], json!("a")).unwrap_err().contains("starts at camera"));
        assert!(overwrite_camera(&mut row, &base, &["camera", "shot", "none", "yaw"], json!(1.0)).unwrap_err().contains("nothing at"));
    }

    #[test]
    fn a_show_picks_the_script_and_a_deck_scene_of_one_story_scene() {
        let made = derive_scene(&chapter(), "story-25", "blocking", "deck", "story-25-deck", &blocking()).unwrap().chapter;
        let one = add_pick(&made, "story-25", "show:matinee", "script", None).unwrap();
        let two = add_pick(&one, "story-25", "show:matinee", "deck", Some(SceneLook::Detail.into())).unwrap();
        let picks = StoryChapter::read(&two).unwrap().scenes[0].picks.clone();
        assert_eq!(
            picks.iter().map(|p| (p.by.as_str(), p.rep.as_str(), p.look.as_ref().and_then(Look::builtin))).collect::<Vec<_>>(),
            [("webtoon", "blocking", Some(SceneLook::Blocking)), ("show:matinee", "script", None), ("show:matinee", "deck", Some(SceneLook::Detail))],
            "a script has no look, a scene has one"
        );
        assert!(add_pick(&two, "story-25", "show:matinee", "deck", None).unwrap_err().contains("already"));
        assert!(add_pick(&two, "story-25", "show:matinee", "ghost", None).unwrap_err().contains("no representation ghost"));
        assert_eq!(StoryChapter::read(&add_pick(&one, "story-25", "experience:poster", "blocking", None).unwrap()).unwrap().scenes[0].picks.last().unwrap().look, Some(Look::Builtin(SceneLook::Blocking)), "a scene without a look gets the blocking");
        let inked = add_pick(&one, "story-25", "experience:poster", "blocking", Look::parse(crate::story::INK)).unwrap();
        assert_eq!(inked["scenes"][0]["picks"].as_array().unwrap().last().unwrap()["look"], json!("generator:ink"), "a Library look is stored by its address");
    }
}
