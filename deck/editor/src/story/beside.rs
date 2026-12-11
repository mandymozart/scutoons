//! The core behind the Inspector beside a canvas (deck-ui `story_editor::beside`): deck-spores' reads of a prompt
//! spore's values and a version, put in the Inspector's words; lines, parts and problems are the core's.
use deck_spores::results::story as result_story;
use deck_spores::results::{Take, Tool};
use deck_ui::story_editor::{Beside, CanvasCore, CanvasSlot, OwnLine, OwnName, SporeValues, VersionView};
use serde_json::Value;

pub(crate) const CORE: CanvasCore = CanvasCore { beside, own, text };

/// What the Inspector shows for the selected id on the slot's canvas: a prompt spore's values, a version, or nothing.
fn beside(doc: &Value, chapter: &str, slot: &CanvasSlot, selected: &str) -> Result<Option<Beside>, String> {
    let (scene, rep) = (slot.scene.as_str(), slot.representation.as_str());
    if let Some(read) = result_story::spore_values(doc, chapter, scene, rep, selected)? {
        let given = read.given.iter().map(|(name, lines)| OwnName {
            name: name.clone(),
            lines: lines.iter().map(|(part, value)| OwnLine { part: part.clone(), value: value.clone(), missing: value.is_none() }).collect(),
            given: true,
        });
        let names = given
            .chain(read.names.iter().map(|name| OwnName {
                name: name.clone(),
                given: false,
                lines: read
                    .parts
                    .iter()
                    .map(|part| OwnLine {
                        part: part.clone(),
                        value: read.own.value(name, part.as_deref()).map(str::to_string),
                        missing: read.problems.iter().any(|p| {
                            p.part == *part && p.problem.code == "missing-value" && p.problem.name.as_deref() == Some(name.as_str())
                        }),
                    })
                    .collect(),
            }))
            .collect();
        // a wrong expression has no verdict: its problems say what is wrong
        let verdict = (!read.holds.is_empty() && read.holds.iter().all(|(_, held)| held.is_some()))
            .then(|| if read.holds.iter().all(|(_, held)| *held == Some(true)) { "holds" } else { "does not hold" }.to_string());
        let mut problems: Vec<String> = Vec::new();
        for p in &read.problems {
            if !problems.contains(&p.problem.text) {
                problems.push(p.problem.text.clone());
            }
        }
        return Ok(Some(Beside::Values(SporeValues { spore: selected.into(), label: read.label, names, problems, verdict })));
    }
    let Some(read) = result_story::version(doc, chapter, scene, rep, selected)? else {
        return Ok(None);
    };
    let mut rows = Vec::new();
    let mut open = None;
    match &read.item.take {
        Take::Passed(artifact) | Take::Rejected(artifact) => {
            rows.push(("Result".to_string(), artifact.work.clone()));
            if matches!(read.item.take, Take::Rejected(_)) {
                rows.push(("Take".into(), "rejected".into()));
            }
            if artifact.work.starts_with("scene:") {
                open = Some(artifact.work.clone());
            }
        }
        Take::Failed(why) => rows.push(("Failed".into(), why.clone())),
    }
    if let Some(made_with) = read.made_with {
        rows.push(("Made by".into(), made_with));
    }
    if !read.item.tools.is_empty() {
        rows.push(("Tools".into(), tool_words(&read.item.tools)));
    }
    Ok(Some(Beside::Version(VersionView { key: selected.into(), label: read.label, rows, open })))
}

/// The tools a version was made with (#1225), in the Inspector's words: "ffmpeg 7.0 · libx264". A tool whose build
/// names no version shows its name alone.
fn tool_words(tools: &[Tool]) -> String {
    tools
        .iter()
        .map(|tool| {
            [tool.name.as_str(), tool.version.as_str()]
                .iter()
                .filter(|part| !part.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// One own value of the slot's use set (`Some`) or taken back (`None`).
fn own(doc: &mut Value, slot: &CanvasSlot, name: &str, part: Option<&str>, text: Option<&str>) -> Result<bool, String> {
    match text {
        Some(text) => result_story::set_own(doc, &slot.scene, &slot.representation, name, part, text),
        None => result_story::clear_own(doc, &slot.scene, &slot.representation, name, part),
    }
}

/// A condition's expression written on the slot's canvas (`SetText`), where the core decides what it is there: at home, an
/// overwrite on an instance, a copy on a master.
fn text(doc: &mut Value, chapter: &str, slot: &CanvasSlot, spore: &str, text: &str) -> Result<bool, String> {
    let command = deck_spores::authoring::edit::Command::SetText { spore: spore.into(), text: text.into() };
    result_story::canvas_edit(doc, chapter, &slot.scene, &slot.representation, &command)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../ui/src/story_editor/fixtures/canvas.json");
    const CHAPTER: &str = "chapter:catpope:3";

    fn chapter() -> Value {
        let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
        fixture["chapters"][CHAPTER].clone()
    }

    fn slot() -> CanvasSlot {
        CanvasSlot { scene: "story-25".into(), representation: "render".into() }
    }

    #[test]
    fn the_prompt_spore_of_the_fixture_lists_a_line_for_each_of_its_five_shots() {
        let mut doc = chapter();
        let Some(Beside::Values(values)) = beside(&doc, CHAPTER, &slot(), "prompt").unwrap() else { panic!("no values") };
        assert_eq!(values.names.len(), 1);
        let lines: Vec<_> = values.names[0].lines.iter().map(|l| (l.part.clone().unwrap(), l.value.is_some(), l.missing)).collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines.iter().filter(|l| l.1).count(), 2);
        assert_eq!(lines.iter().filter(|l| l.2).count(), 3);
        assert_eq!(values.problems.len(), 3, "one sentence for each missing shot");
        // a line written through the core: the shot's own value, then taken back
        assert!(own(&mut doc, &slot(), "extra", Some("25-3"), Some("rain")).unwrap());
        assert_eq!(doc["own_values"]["story-25/render"]["extra"]["25-3"], "rain");
        assert!(own(&mut doc, &slot(), "extra", Some("25-3"), None).unwrap());
        assert!(doc["own_values"]["story-25/render"]["extra"].get("25-3").is_none());
        assert!(own(&mut doc, &slot(), "mood", Some("25-3"), Some("x")).is_err(), "the master declares no mood");
        // the canon prompt's mistyped name: no line, did-you-mean in words
        let Some(Beside::Values(canon)) = beside(&doc, CHAPTER, &slot(), "canon-prompt").unwrap() else { panic!() };
        assert!(canon.names.is_empty());
        assert_eq!(canon.problems.len(), 1, "the same words for every shot, said once");
        assert!(canon.problems[0].contains("Did you mean {action}?"), "{}", canon.problems[0]);
        // a spore without values and the empty ground show nothing
        assert_eq!(beside(&doc, CHAPTER, &slot(), "render").unwrap(), None);
        assert_eq!(beside(&doc, CHAPTER, &slot(), "nothing").unwrap(), None);
    }

    #[test]
    fn a_version_shows_its_result_and_what_made_it_and_a_scene_opens_in_the_scene_workspace() {
        let mut doc = chapter();
        let Some(Beside::Version(version)) = beside(&doc, CHAPTER, &slot(), "result.1").unwrap() else { panic!("no version") };
        assert_eq!(version.label, "Version 1");
        assert_eq!(version.rows, [("Result".to_string(), "video:catpope/3/story-25-v1.mp4".to_string()), ("Made by".into(), "Render".into())]);
        assert_eq!(version.open, None, "a video opens in no workspace");
        // the same version made a scene: the way into the Scene workspace
        let level = &mut doc["spore_results"]["story-25/render"];
        let text = level.as_str().unwrap().replace("video:catpope/3/story-25-v1.mp4", "scene:fixture-main");
        *level = Value::String(text);
        let Some(Beside::Version(version)) = beside(&doc, CHAPTER, &slot(), "result.1").unwrap() else { panic!() };
        assert_eq!(version.open.as_deref(), Some("scene:fixture-main"));
    }

    #[test]
    fn a_version_shows_the_tools_it_was_made_with_and_a_tool_without_a_version_keeps_its_name() {
        let mut doc = chapter();
        let level = "story-25/render";
        let mut results: Value = serde_json::from_str(doc["spore_results"][level].as_str().unwrap()).unwrap();
        results["items"][0]["tools"] = serde_json::json!([
            { "name": "ffmpeg", "version": "2020-04-17" },
            { "name": "libx264", "version": "" },
        ]);
        doc["spore_results"][level] = Value::String(results.to_string());
        let Some(Beside::Version(version)) = beside(&doc, CHAPTER, &slot(), "result.1").unwrap() else { panic!("no version") };
        // #1225: the tools follow Result and Made by; an empty version is not shown
        assert_eq!(
            version.rows,
            [
                ("Result".to_string(), "video:catpope/3/story-25-v1.mp4".to_string()),
                ("Made by".into(), "Render".into()),
                ("Tools".into(), "ffmpeg 2020-04-17 · libx264".into()),
            ]
        );
        // a version from before the field shows no Tools row
        let plain: Value = serde_json::from_str(FIXTURE).unwrap();
        let before = plain["chapters"][CHAPTER].clone();
        let Some(Beside::Version(version)) = beside(&before, CHAPTER, &slot(), "result.1").unwrap() else { panic!("no version") };
        assert!(version.rows.iter().all(|(label, _)| label != "Tools"));
    }
}
