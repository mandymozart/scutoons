//! #1226 U2: one carrier with one attached part resolves to one scene – the carrier's own play and the part's play
//! folded (rig/flatten.rs `fold_parts`, the lookup the resolver passes its `Rigs`). The document is the headless
//! scenario 47's; the carrier names no track of its own, so the scene is the part's graph, its audio at the carrier's
//! single `out` and its being at the carrier's single `space`.
use deck_space::scene::Scene;
use deck_space::scene_document::SceneDocument;
use deck_space::scene_resolve::{no_sets, resolve, Rigs};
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
    assert!(r.notes.is_empty(), "{:?}", r.notes);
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
