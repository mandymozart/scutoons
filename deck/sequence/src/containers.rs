//! What the chapter and an experience give the core (unification U4): the chapter its webtoon scenes in reading order,
//! with their chains and authored ends; an experience its picks, in no order, found by their targets. A show's rows are
//! deck-show's to give (`deck_show::sequence`). Each keeps its own rules of play: which chapter is readable next, the
//! random label of an `anyOf`, the hold of an event or the tracker's confidence stay with the container's player.
use crate::{End, Sequence, Step};
use deck_story::story::StoryChapter;
use serde_json::Value;

/// `chapter:<n>`, the address a chapter's steps and story scenes are named under
pub fn chapter_address(chapter: &StoryChapter) -> String {
    chapter.number.map_or_else(|| "chapter".to_string(), |n| format!("chapter:{n}"))
}

/// The chapter as the reader walks it: the webtoon's picks in reading order, a group that `continues` chained to the
/// next, the authored `end` of a chain's last group. The sequence's own end (the next chapter) is the caller's: whether
/// it is readable, for members or coming soon is the reader's rule.
pub fn of_chapter(chapter: &StoryChapter) -> Sequence {
    let mut seq = Sequence::of_picks(chapter_address(chapter), chapter, "webtoon");
    for step in &mut seq.steps {
        let Some(group) = chapter.representation(&step.id).and_then(|r| r.group()) else { continue };
        step.chained = group.get("continues").and_then(Value::as_bool).unwrap_or(false);
        step.end = group.get("end").and_then(group_end);
    }
    seq
}

/// The chapter as the reader is served it (MODEL.md §2.9: per story scene its id, title, picked webtoon scenes and the
/// webtoon's picks, no canon): its number and scenes are read, the rest of the reader's chapter is not. The served
/// projection leaves out the canon, which a sequence never reads, so a story scene without one takes its first
/// representation's id.
pub fn of_served_chapter(chapter: &Value) -> Result<Sequence, serde_json::Error> {
    let mut scenes = chapter.get("scenes").cloned().unwrap_or(Value::Array(Vec::new()));
    for scene in scenes.as_array_mut().into_iter().flatten() {
        let Some(scene) = scene.as_object_mut() else { continue };
        if !scene.contains_key("canon") {
            let first = scene.get("representations").and_then(|r| r.get(0)).and_then(|r| r.get("id")).cloned();
            scene.insert("canon".into(), first.unwrap_or_else(|| Value::String(String::new())));
        }
    }
    let number = chapter.get("number").cloned().unwrap_or(Value::Null);
    let story: StoryChapter = serde_json::from_value(serde_json::json!({ "number": number, "scenes": scenes }))?;
    Ok(of_chapter(&story))
}

/// A group's authored end (`{ target: { type, value, label?, toon? }, auto? }`) as an address, None when unusable. A
/// target's `anyOf` is the reader's to draw: the end names the chapter.
fn group_end(end: &Value) -> Option<End> {
    let target = end.get("target")?;
    let kind = target.get("type")?.as_str()?;
    let value = match target.get("value")? {
        Value::String(s) if !s.is_empty() => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let to = match kind {
        "chapter" => {
            let place = match target.get("toon").and_then(Value::as_str) {
                Some(toon) => format!("chapter:{toon}:{value}"),
                None => format!("chapter:{value}"),
            };
            match target.get("label").and_then(Value::as_str).filter(|l| !l.is_empty()) {
                Some(label) => format!("{place}.{label}"),
                None => place,
            }
        }
        "season" | "toon" | "product" | "xr" => format!("{kind}:{value}"),
        _ => return None,
    };
    Some(End { to, auto: end.get("auto").and_then(Value::as_bool).unwrap_or(false) })
}

/// An experience (`experience:<id>`): every representation the chapters' story scenes pick for it, in no order; a step
/// is named by the representation's address, `chapter:<n>.<id>`, and stands for `chapter:<n>.<story scene>`.
pub fn of_experience(id: &str, chapters: &[StoryChapter]) -> Sequence {
    let by = format!("experience:{id}");
    let steps = chapters
        .iter()
        .flat_map(|chapter| {
            let at = chapter_address(chapter);
            Sequence::of_picks(&at, chapter, &by).steps.into_iter().map(move |s| Step {
                id: format!("{at}.{}", s.id),
                scene: s.scene.map(|scene| format!("{at}.{scene}")),
                ..s
            })
        })
        .collect();
    Sequence { address: by, steps, ordered: false, end: None }
}

/// The step a found target brings: the target lives in an experience scene, so the tracker names the scene that holds
/// it (`scene:<id>`) and the step is the one whose picked representation refers to it.
pub fn found(seq: &Sequence, chapters: &[StoryChapter], holder: &str) -> Option<usize> {
    seq.steps.iter().position(|step| {
        chapters.iter().any(|chapter| {
            let local = step.id.strip_prefix(&chapter_address(chapter)).and_then(|r| r.strip_prefix('.'));
            local.and_then(|id| chapter.representation(id)).and_then(|r| r.reference()) == Some(holder)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_group_end_names_its_target_as_an_address() {
        let end = |v: Value| group_end(&v).map(|e| (e.to, e.auto));
        assert_eq!(end(json!({ "target": { "type": "chapter", "value": "3", "label": "scene-5" }, "auto": true })), Some(("chapter:3.scene-5".into(), true)));
        assert_eq!(end(json!({ "target": { "type": "chapter", "value": 4 } })), Some(("chapter:4".into(), false)));
        assert_eq!(end(json!({ "target": { "type": "chapter", "value": "2", "toon": "toptoy", "label": "a" } })), Some(("chapter:toptoy:2.a".into(), false)));
        assert_eq!(end(json!({ "target": { "type": "chapter", "value": "3", "anyOf": ["a", "b"] } })), Some(("chapter:3".into(), false)));
        assert_eq!(end(json!({ "target": { "type": "product", "value": "poster-1" } })), Some(("product:poster-1".into(), false)));
        assert_eq!(end(json!({ "target": { "type": "chapter", "value": "" } })), None);
        assert_eq!(end(json!({ "target": { "type": "nowhere", "value": "x" } })), None);
        assert_eq!(end(json!({ "auto": true })), None);
    }
}
