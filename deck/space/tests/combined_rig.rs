//! #1226 U2/U3: one carrier with one attached part resolves to one scene – the carrier's own play and the part's play
//! folded (rig/flatten.rs `fold_parts`, the lookup the resolver passes its `Rigs`) – and each part stands at a spot of the
//! carrier's body (scene_resolve.rs, the `Spots` the caller hands in). The document is the headless scenario 47's; the
//! carrier names no track of its own, so the scene is the parts' graph, their audio at the carrier's single `out` and
//! their being at its single `space`.
use deck_catalog::spot::{Hand, Spots};
use deck_space::scene::Scene;
use deck_space::scene_document::SceneDocument;
use deck_space::scene_resolve::{no_sets, resolve, resolve_with, Rigs};
use std::collections::BTreeMap;

const DOCUMENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../headless/documents/combined-rig.json");

const CARRIER: &str = r#"
[rig]
subject = "item.carrier"
track = []
body = { model = "characters/takeyari-drum/takeyari-drum-regular.glb" }
attach = [{ rig = "rig:item.part", spot = "bottom" }]
"#;

const PART: &str = r#"
[[instrument]]
id = "bell_tone"
kind = "texture"
name = { en = "Bell tone" }
out = "osc"
node = [{ id = "osc", kind = "osc", freq = 330.0, gain = 0.3 }]
expose = [{ path = "osc.gain", range = [0.0, 0.3] }]

[rig]
subject = "item.part"
track = [{ id = "tone", instrument = "bell_tone", gain = 0.5 }]
"#;

fn document() -> SceneDocument {
    let text = std::fs::read_to_string(DOCUMENT).unwrap();
    let doc = SceneDocument::parse_json(&text).unwrap();
    assert_eq!(doc.check(), Vec::<String>::new());
    doc
}

fn bundle(text: &str) -> deck_space::rig::Bundle {
    toml::from_str(text).unwrap()
}

#[test]
fn a_placed_carrier_resolves_with_the_part_it_carries_in_one_scene() {
    let carrier = bundle(CARRIER);
    let part = bundle(PART);
    let rigs = |s: &str, _: Option<&str>| match s {
        "item.carrier" => Some(carrier.clone()),
        "item.part" => Some(part.clone()),
        _ => None,
    };
    let r = resolve(&document(), &BTreeMap::new(), false, &rigs as Rigs, &no_sets).unwrap();
    // no body spots at hand (the caller gave none): the part plays, but it does not stand – said, not refused (U3's
    // `resolve_with` hands the spots in and stands it)
    assert_eq!(r.notes.len(), 1, "{:?}", r.notes);
    assert!(r.notes[0].contains("no spots of the body"), "{:?}", r.notes);
    // one scene: the part's graph under the holder and its spot, and the carrier's own shared nodes once
    assert!(r.scene.nodes.iter().any(|n| n.id == "carrier_bottom_tone_osc"), "{:?}", r.scene.nodes.iter().map(|n| &n.id).collect::<Vec<_>>());
    assert_eq!(r.scene.nodes.iter().filter(|n| n.id == "out").count(), 1, "one sink");
    assert_eq!(r.scene.nodes.iter().filter(|n| n.kind == "space").count(), 1, "one being");
    // the part's audio is at the carrier's out; the strip's gain is the part track's
    assert!(r.scene.links.iter().any(|l| l.from == "carrier_bottom_mix1.out" && l.to == "out.in"), "{:?}", r.scene.links.iter().map(|l| (&l.from, &l.to)).collect::<Vec<_>>());
    let mix = r.scene.nodes.iter().find(|n| n.id == "carrier_bottom_mix1").expect("the part's strip");
    assert_eq!(mix.params.get("gain1").and_then(|v| v.as_float()), Some(0.5));
    // the carrier stands (a placed rig with a body); the part's look is U3's, not this unit's
    assert_eq!(r.cast.len(), 1);
    assert!(r.cast[0].slots.as_deref() == Some("carrier_"), "{:?}", r.cast[0].slots);
    assert_eq!(Scene::parse(&toml::to_string(&r.scene).unwrap()).unwrap(), r.scene, "the scene the decks read is the resolved one");
}

const CARRIER_TWO: &str = r#"
[rig]
subject = "item.carrier"
track = []
body = { model = "characters/takeyari-drum/takeyari-drum-regular.glb" }
attach = [{ rig = "rig:item.part", spot = "bottom" }, { rig = "rig:item.voice", spot = "top" }]
"#;

const PART_BODY: &str = r#"
[rig]
subject = "item.part"
track = [{ id = "tone", instrument = "bell_tone", gain = 0.5 }]
body = { model = "characters/takeyari-drum/takeyari-drum-regular.glb" }

[[instrument]]
id = "bell_tone"
kind = "texture"
name = { en = "Bell tone" }
out = "osc"
node = [{ id = "osc", kind = "osc", freq = 330.0, gain = 0.3 }]
expose = [{ path = "osc.gain", range = [0.0, 0.3] }]
"#;

const PART_BEING: &str = r#"
[rig]
subject = "item.voice"
track = [{ id = "tone", instrument = "small_voice", gain = 0.25 }]
route = [{ from = "tone:ear.level", to = "being:mouth", scale = 2.0 }]

[[instrument]]
id = "small_voice"
kind = "voice"
name = { en = "Small voice" }
out = "voice"
node = [{ id = "voice", kind = "voice", freq = 220.0, gain = 0.15 }, { id = "ear", kind = "fft" }]
link = [{ from = "voice.out", to = "ear.in" }]
"#;

fn body_spots() -> Spots {
    Spots {
        hand: vec![
            Hand { name: "bottom".into(), at: Some([0.0, -0.5, 0.0]), ..Hand::default() },
            Hand { name: "top".into(), at: Some([0.0, 0.45, 0.0]), ..Hand::default() },
        ],
        ..Spots::default()
    }
}

fn at(node: &deck_space::scene::NodeDef) -> Vec<f32> {
    node.params.get("at").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_float()).map(|f| f as f32).collect()).unwrap_or_default()
}

#[test]
fn a_carrier_stands_the_parts_it_carries_at_its_body_s_spots() {
    let carrier = bundle(CARRIER_TWO);
    let part = bundle(PART_BODY);
    let voice = bundle(PART_BEING);
    let rigs = |s: &str, _: Option<&str>| match s {
        "item.carrier" => Some(carrier.clone()),
        "item.part" => Some(part.clone()),
        "item.voice" => Some(voice.clone()),
        _ => None,
    };
    let spots = body_spots();
    let find = |p: &str| (p == "characters/takeyari-drum/takeyari-drum-regular.glb").then(|| spots.clone());
    let r = resolve_with(&document(), &BTreeMap::new(), false, &rigs as Rigs, &no_sets, &find).unwrap();
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    let look = |id: &str| r.scene.nodes.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("no {id} among {:?}", r.scene.nodes.iter().map(|n| &n.id).collect::<Vec<_>>()));
    // #1226 U3: the carrier keeps its place for the holder; the parts stand at its place plus their spot's rest offset
    assert_eq!(at(look("carrier_look")), [0.0, 1.6, 0.0], "the holder's at");
    let bottom = look("carrier_bottom_look");
    assert_eq!(at(bottom), [0.0, 1.1, 0.0], "1.6 - 0.5: the spot's rest offset on the carrier's place");
    let top = look("carrier_top_look");
    assert_eq!(at(top), [0.0, 2.05, 0.0], "1.6 + 0.45");
    // the part with a body draws it; the one without is its being; both name the spot and the rig they are
    assert_eq!((bottom.params.get("rig").and_then(|v| v.as_str()), bottom.params.get("body").and_then(|v| v.as_str())), (Some("item.part"), Some("characters/takeyari-drum/takeyari-drum-regular.glb")));
    assert_eq!(bottom.params.get("attach").and_then(|v| v.as_str()), Some("bottom"));
    assert_eq!((top.params.get("rig").and_then(|v| v.as_str()), top.params.get("body")), (Some("item.voice"), None), "no body: its being");
    assert_eq!(top.params.get("attach").and_then(|v| v.as_str()), Some("top"));
    assert_eq!(top.params.get("being").and_then(|b| b.get("character")).and_then(|v| v.as_str()), Some(""), "an item's being names no character");
    // a part's route to the being lands on its own look, not the carrier's: `top`'s ear level opens its mouth
    assert!(
        r.scene.links.iter().any(|l| l.from == "carrier_top_tone_ear.level" && l.to == "carrier_top_look.mouth"),
        "{:?}",
        r.scene.links.iter().map(|l| (&l.from, &l.to)).collect::<Vec<_>>()
    );
    assert!(!r.scene.links.iter().any(|l| l.from == "carrier_top_tone_ear.level" && l.to == "carrier_look.mouth"), "never the carrier's being");
    // the parts are no members of the stage (the carrier is); their looks are the scene's
    assert_eq!(r.cast.len(), 1);
    assert_eq!(Scene::parse(&toml::to_string(&r.scene).unwrap()).unwrap(), r.scene, "the scene the decks read is the resolved one");
    // without the body's spots at hand nothing stands at them, and the play is still the carrier's one scene
    let r = resolve(&document(), &BTreeMap::new(), false, &rigs as Rigs, &no_sets).unwrap();
    assert!(r.scene.nodes.iter().all(|n| n.id != "carrier_bottom_look" && n.id != "carrier_top_look"), "no spots: no part look");
    assert!(r.notes.iter().any(|n| n.contains("no spots of the body")), "{:?}", r.notes);
    assert!(r.scene.nodes.iter().any(|n| n.id == "carrier_bottom_tone_osc"), "the part still plays (#1226 U2)");
}
