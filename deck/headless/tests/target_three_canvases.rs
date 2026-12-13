//! #1212, the ticket's done-when: one found by hand on the stage starts a spore on each of the three canvases – the
//! chapter slot's weave, the rig's, the show row's. Each canvas's listener is made from the one add list
//! (`registry::candidates`) as its editor makes it, and the one tracker event is handed to the three runtimes the
//! editor's found-by-hand hands it to (`scene_parts.rs`): `hear_target` on the chapter draft, the playing rig's
//! `target_input`, the show's `Subtree::hear_target` and its next tick.
use deck_headless::deck::Deck;
use deck_show::conductor::Logged;
use deck_show::subtree::{ClockChoice, Subtree};
use deck_space::rig::Bundle;
use deck_space::scene_document::SceneDocument;
use deck_space::scene_targets::{TargetEventKind, TargetInput, Tracking};
use deck_spores::registry::{candidates, Place, SceneTargets, Sources};
use protocol::spore_checks::SporeAddition;
use protocol::spore_network::{End, Point};
use serde_json::Value;

const RIG: &str = r#"
[rig]
subject = "character.poster"
track = [{ id = "lead", instrument = "lead" }]

[[instrument]]
id = "lead"
kind = "pad"
out = "voice"
node = [
  { id = "patch", kind = "events", start = "notes.notes", out = "notes.notes", generator = [{ id = "notes", kind = "arp", rate = 4.0 }] },
  { id = "voice", kind = "osc", gain = 0.12 },
]
link = [{ from = "patch.cv", to = "voice.cv" }]
"#;

const SHOW: &str = r#"{ "id": "poster-show", "version": 1, "toons": ["catpope"],
    "outlets": [{ "id": "wall" }],
    "rows": [
        { "id": "opening", "cells": { "wall": { "mode": "play", "piece": "character:keys" } } },
        { "id": "poster", "fire": { "how": "auto" }, "cells": { "wall": { "mode": "play", "piece": "character:bells" } } }
    ] }"#;

fn document(name: &str) -> String {
    std::fs::read_to_string(format!("{}/documents/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn one_found_by_hand_starts_a_spore_on_the_slot_the_rig_and_the_show_row() {
    let scene = SceneDocument::parse_json(&document("poster-targets.json")).unwrap();
    let scenes = [SceneTargets { scene: scene.id.clone(), targets: deck_spores::results::story::scene_targets(&scene) }];
    assert_eq!(scenes[0].targets, ["catpope", "other"], "the enabled targets, in authored order");
    let sources = Sources { scenes: &scenes, ..Sources::default() };
    let found_id = "event:address:scene:poster-wall/targets/catpope#target.found";
    let offered = |place: Place| candidates(&sources, &place).into_iter().find(|c| c.id == found_id).unwrap_or_else(|| panic!("{found_id} on {place:?}"));

    // the rig: the track's list offers the found; picked, it compiles into a world node wired to the patch's start
    let rig: Bundle = toml::from_str(RIG).unwrap();
    let pick = offered(Place::Rig { track: true });
    let rig = rig.add_spore("lead", &SporeAddition { spore_kind: pick.id.clone(), wire: None }).unwrap();
    let rig = rig.connect_spore_wire("lead", &End { spore: "target".into(), port: "events".into() }, &End { spore: "patch".into(), port: "start".into() }).unwrap();
    let mut deck = Deck::new(48_000.0, 2);
    deck.load(&rig.play(None, None).unwrap().engine.scene).unwrap();

    // the show: the row's list offers the same found; picked, it lands on the row's canvas as the editor's add does
    let show = deck_show::document::open(SHOW).unwrap();
    let pick = offered(Place::Row);
    let place = deck_spores::add::Place { canvas: "show:poster-show/poster", spore_ids: &[] };
    let landing = deck_spores::add::land(&place, &pick, Point { x: 4.0, y: 2.0 }, None);
    let add = deck_show::rows::Edit::AddSpore { row: "poster".into(), spore: landing.spore, at: landing.at, join: None };
    let show = deck_show::rows::edit(&show, &add).unwrap().show;
    let mut sub = Subtree::new(show, ClockChoice::Parent);

    // the chapter: poster/overlay's canvas already listens to catpope's found (scenario 55's document)
    let mut chapter: Value = serde_json::from_str(&document("poster-chapter.json")).unwrap();

    let mut tracking = Tracking::default();
    let mut hear = |input: TargetInput, chapter: &mut Value, deck: &mut Deck, sub: &mut Subtree, ms: u64| {
        let event = tracking.apply(&scene, input).expect("the tracker emits an event");
        let played = deck_spores::results::story::hear_target(chapter, "chapter:catpope:3", &event).unwrap();
        let rig = deck.target_input(&event).unwrap();
        let rows = sub.hear_target(&event);
        sub.tick(ms);
        (event, played, rig, rows)
    };
    let fired = |sub: &Subtree| sub.log().filter(|e| matches!(&e.what, Logged::Fired { row, .. } if row == "poster")).count();

    // another target and a lost stay silent on all three
    let (_, played, rig, rows) = hear(TargetInput::Found { target: "other".into(), pose: None }, &mut chapter, &mut deck, &mut sub, 1_000);
    assert_eq!((played, rig, rows.len(), fired(&sub)), (false, 0, 0, 0), "another target");
    assert!(deck.run(250.0).peak < 1e-4, "the rig stays silent");

    // found by hand: the slot's weave plays, the rig's patch starts, the show's row fires
    let (event, played, rig, rows) = hear(TargetInput::Found { target: "catpope".into(), pose: None }, &mut chapter, &mut deck, &mut sub, 2_000);
    assert_eq!(event.kind, TargetEventKind::Found);
    assert!(played, "the chapter slot's weave played");
    assert_eq!(rig, 1, "the rig's target world node heard it");
    assert!(deck.run(250.0).peak > 1e-4, "the rig's patch sounds");
    assert_eq!(rows, ["poster"], "the row whose canvas listens");
    assert_eq!(fired(&sub), 1, "the row fired: {:?}", sub.log().collect::<Vec<_>>());

    // lost by hand: no canvas listens to it
    let (_, played, rig, rows) = hear(TargetInput::Lost { target: "catpope".into() }, &mut chapter, &mut deck, &mut sub, 3_000);
    assert_eq!((played, rig, rows.len(), fired(&sub)), (false, 0, 0, 1), "a lost");
}
