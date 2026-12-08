use deck_space::rig::Bundle;
use protocol::spore_network::Weave;
use protocol::spore_text::Language;

use super::{edit::Command, Results};

fn doc(bundle: &Bundle) -> String {
    format!("rig:{}", bundle.rig.subject)
}

fn owner(bundle: &Bundle, weave: &Weave) -> String {
    format!("{}/{}", doc(bundle), weave.context)
}

fn read(bundle: &Bundle, weave: &Weave) -> Result<Option<Results>, String> {
    let Some(text) = bundle.rig.spore_results.get(&weave.context) else {
        return Ok(None);
    };
    let results: Results = serde_json::from_str(text).map_err(|why| why.to_string())?;
    let stored_here = weave.home.as_ref().is_some_and(|home| home.doc == doc(bundle));
    if !stored_here || results.owner() != owner(bundle, weave) {
        return Err("The results belong to a different canvas use.".into());
    }
    Ok(Some(results))
}

pub fn project(bundle: &Bundle, context: &str, language: Language) -> Result<Weave, String> {
    let mut weave = bundle
        .spores_with_language(context, language)
        .map_err(|why| format!("{why:#}"))?;
    if let Some(results) = read(bundle, &weave)? {
        results.project_picker(&mut weave)?;
        results.project(&mut weave)?;
    }
    Ok(weave)
}

pub fn edit(bundle: &Bundle, context: &str, command: Command) -> Result<Bundle, String> {
    let weave = bundle.spores(context).map_err(|why| format!("{why:#}"))?;
    edit_at(bundle, weave, command)
}

/// Only the rig and level painted when this gesture was emitted may consume it.
pub fn edit_from_view(
    bundle: &Bundle,
    context: &str,
    rig: &str,
    level: &str,
    command: Command,
) -> Result<Bundle, String> {
    let weave = bundle.spores(context).map_err(|why| format!("{why:#}"))?;
    if rig.strip_prefix("rig:") != Some(bundle.rig.subject.as_str()) || level != weave.context {
        return Err("The result gesture belongs to a different rig or level.".into());
    }
    edit_at(bundle, weave, command)
}

fn edit_at(bundle: &Bundle, weave: Weave, command: Command) -> Result<Bundle, String> {
    let Some(mut results) = read(bundle, &weave)? else {
        return Err("There are no owned results for this canvas use.".into());
    };
    if !results.apply_command(command) {
        return Ok(bundle.clone());
    }
    let mut next = bundle.clone();
    // Rig drafts store the result document as text. Keep map order stable across equivalent edits.
    let mut document = serde_json::to_value(&results).map_err(|why| why.to_string())?;
    document.sort_all_objects();
    let text = document.to_string();
    next.rig.spore_results.insert(weave.context, text);
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::results::{canvas, pick::PickSpore, Artifact, Finish, RunSpec, Take};
    use protocol::spore_network::Point;

    #[test]
    fn equivalent_layout_orders_have_identical_result_edits() {
        use crate::results::pick::Policy;
        use serde_json::{json, Value};

        let context = "drone";
        let base = Bundle::core("character.catpope").unwrap().unwrap();
        let weave = base.spores(context).unwrap();
        let level = &weave.context;
        let rig = format!("rig:{}", base.rig.subject);
        let mut results = Results::new(owner(&base, &weave));
        let run = |results: &mut Results, takes| {
            let ticket = results
                .restart(Some(RunSpec {
                    canvas: "generator:proof".into(),
                    version: 1,
                    from: 6,
                    producer: "drone".into(),
                    near: Point { x: 8.0, y: 7.0 },
                }))
                .started
                .unwrap();
            assert!(matches!(
                results.finish(&ticket, takes, &PickSpore::default()),
                Finish::Finished { .. }
            ));
        };
        let artifact = |work: &str| Artifact {
            work: work.into(),
            preview: None,
        };
        run(
            &mut results,
            vec![Take::Passed(artifact("private/version.mp4"))],
        );
        run(
            &mut results,
            vec![
                Take::Passed(artifact("private/take-1.mp4")),
                Take::Rejected(artifact("private/take-2.mp4")),
            ],
        );
        results.pick_by_hand(results.items()[0].id);

        let mut document = serde_json::to_value(&results).unwrap();
        document["layout"]["placed"] = json!("placed-placeholder");
        let template = document.to_string();
        let input = |placed: &str| {
            let mut bundle = base.clone();
            let text = template.replace("\"placed-placeholder\"", placed);
            bundle.rig.spore_results.insert(level.clone(), text);
            bundle
        };
        let mut native = input(
            r#"{"result.1":{"x":0.0,"y":9.0},"result.2.1":{"x":16.0,"y":9.0},"result.2.2":{"x":32.0,"y":9.0}}"#,
        );
        let mut wasm = input(
            r#"{"result.2.2":{"y":9.0,"x":32.0},"result.2.1":{"y":9.0,"x":16.0},"result.1":{"y":9.0,"x":0.0}}"#,
        );
        let mut expected: Value = serde_json::from_str(&native.rig.spore_results[level]).unwrap();
        assert_ne!(
            native.rig.spore_results[level],
            wasm.rig.spore_results[level]
        );
        assert_eq!(
            expected,
            serde_json::from_str::<Value>(&wasm.rig.spore_results[level]).unwrap()
        );

        let wire_edit = |bundle: &Bundle, command: &Command| {
            let decoded = serde_json::from_str(&serde_json::to_string(command).unwrap()).unwrap();
            edit_from_view(bundle, context, &rig, level, decoded).unwrap()
        };
        let same_pick = Command::Pick {
            id: "result.1".into(),
        };
        assert_eq!(edit(&native, context, same_pick.clone()).unwrap(), native);
        assert_eq!(wire_edit(&wasm, &same_pick), wasm);

        // These are the recorded native f32 drag deltas widened into the persisted command.
        let dx = f64::from(2.668_118_7_f32);
        let dy = f64::from(0.667_029_7_f32);
        let mut apply = |command: Command, expected: &mut Value| {
            native = edit(&native, context, command.clone()).unwrap();
            wasm = wire_edit(&wasm, &command);
            expected.sort_all_objects();
            assert_eq!(
                native.rig.spore_results[level],
                expected.to_string(),
                "{command:?}"
            );
            assert_eq!(wasm, native);
        };

        expected["layout"]["placed"]["result.1"] = json!({"x": dx, "y": 9.0 + dy});
        apply(
            Command::Move {
                ids: vec!["result.1".into()],
                dx,
                dy,
            },
            &mut expected,
        );

        let members = vec!["result.2.1".into(), "result.1".into()];
        expected["layout"]["groups"] =
            json!([{"id": "result-group.1", "label": "Group 1", "spores": members}]);
        expected["next_group"] = json!(1);
        apply(Command::Group { ids: members }, &mut expected);

        expected["policy"] = json!("condition");
        apply(
            Command::Policy {
                policy: Policy::Condition,
            },
            &mut expected,
        );
        expected["policy"] = json!("manual");
        apply(
            Command::Policy {
                policy: Policy::Manual,
            },
            &mut expected,
        );

        expected["picked"] = json!({"run": 2, "take": 2});
        expected["pick_revision"] = json!(expected["pick_revision"].as_u64().unwrap() + 1);
        apply(
            Command::Pick {
                id: "result.2.2".into(),
            },
            &mut expected,
        );
    }

    #[test]
    fn result_edit_round_trips_the_existing_rig_document_and_refuses_other_uses() {
        let mut bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let weave = bundle.spores("drone").unwrap();
        let mut results = Results::new(owner(&bundle, &weave));
        let ticket = results
            .restart(Some(RunSpec {
                canvas: "generator:proof".into(),
                version: 1,
                from: 6,
                producer: "drone".into(),
                near: Point { x: 8.0, y: 7.0 },
            }))
            .started
            .unwrap();
        assert!(matches!(
            results.finish(
                &ticket,
                vec![Take::Rejected(Artifact {
                    work: "private/proof.mp4".into(),
                    preview: None,
                })],
                &PickSpore::default()
            ),
            Finish::Finished { .. }
        ));
        let id = canvas::key(results.items()[0].id);
        bundle.rig.spore_results.insert(
            weave.context.clone(),
            serde_json::to_string(&results).unwrap(),
        );
        let next = edit(
            &bundle,
            "drone",
            Command::Move {
                ids: vec![id.clone()],
                dx: 3.0,
                dy: 2.0,
            },
        )
        .unwrap();
        let loaded: Bundle = serde_json::from_slice(&serde_json::to_vec(&next).unwrap()).unwrap();
        assert_eq!(loaded, next);
        let reopened = project(&loaded, "drone", Language::English).unwrap();
        let point = reopened
            .canvas
            .unwrap()
            .placed
            .unwrap()
            .remove(&id)
            .unwrap();
        assert_eq!(point, Point { x: 11.0, y: 11.0 });
        let pick = || Command::Pick { id: id.clone() };
        assert!(edit_from_view(
            &loaded,
            "drone",
            "rig:character.other",
            &weave.context,
            pick()
        )
        .is_err());
        assert!(edit_from_view(&loaded, "drone", "rig:character.catpope", "rig", pick()).is_err());
        assert_eq!(
            edit_from_view(
                &loaded,
                "drone",
                "rig:character.catpope",
                &weave.context,
                pick()
            )
            .unwrap(),
            loaded
        );
        assert!(
            serde_json::from_str::<Command>(r#"{"op":"promote","work":"some/asset.mp4"}"#).is_err()
        );
        assert!(serde_json::from_str::<Command>(
            r#"{"op":"pick","id":"result.1","work":"some/asset.mp4"}"#
        )
        .is_err());
        assert!(edit(&loaded, "", pick()).is_err());
        let mut forged = loaded;
        forged.rig.subject = "character.elsewhere".into();
        assert!(edit(&forged, "drone", Command::Pick { id }).is_err());
    }
}
