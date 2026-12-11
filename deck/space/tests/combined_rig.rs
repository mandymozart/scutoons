//! #1226 U4/U5: the combined rig's document and its scene – the crows rave's drum machine as the carrier (its rig file
//! carries `attach` the head at the Takeyari body's `top` spot) and the head a being with Cat Pope's cathedral voice and no
//! body (native/rigs/head.toml). U5 adds the head's two wires: a text line of `item:head` opens `trigger:sing`, which
//! opens the FM voice's gain, and the head's own sum's level (`sound:level`, its one voice) opens the head's look's mouth.
//! The document (deck/headless/documents/combined-rig.json) pins the carrier at [0, 1.6, 0]; resolved with the deck's two
//! rig files and the Takeyari's hand spots it is the sandbox scene (deck/native/scenes/sandbox/combined-rig.toml) –
//! written here, never by hand:
//!   UPDATE_FIXTURES=1 cargo test -p deck-space --test combined_rig
use deck_catalog::spot::{Hand, Spots};
use deck_space::scene::Scene;
use deck_space::scene_document::SceneDocument;
use deck_space::scene_resolve::{no_sets, resolve_with, Rigs};
use std::collections::BTreeMap;

const DOCUMENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../headless/documents/combined-rig.json");
const SANDBOX: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/scenes/sandbox/combined-rig.toml");
const DRUM_MACHINE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/drum_machine.toml");
const HEAD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/head.toml");
const BODY: &str = "characters/takeyari-drum/takeyari-drum-regular.glb";

/// the sandbox's fixed head (the test writes it; the file is never by hand)
const HEAD_TEXT: &str = "\
# The combined rig (#1226 U4/U5, research/redesign/default-scene/DEFAULT-SCENE.md §8, D9's first form): the crows rave's
# drum machine as the carrier – its five tracks (drumseq's groove into four analog drum voices, the Takeyari body),
# carrying the head (`rig:item.head`: Cat Pope's cathedral voice without her drone, no body – its being) at the body's
# `top` spot, 0.45 m over its feet. The document (deck/headless/documents/combined-rig.json) pins the carrier at
# [0, 1.6, 0], hung in the air. U5: a text line of the head opens its `trigger:sing` (which opens the voice's gain) and
# its own sum's level opens its look's mouth.
# Written by deck-space's tests/combined_rig.rs from that document, the two rig files and the Takeyari's hand spots (its
# asset's are not recorded here) – never by hand:
#   UPDATE_FIXTURES=1 cargo test -p deck-space --test combined_rig
# Needs the `modules` build with drumseq and analog in DECK_MODULES:
#   cargo run --release -p deck-native --features modules -- --dev --scene combined-rig
";

fn update() -> bool {
    std::env::var_os("UPDATE_FIXTURES").is_some()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap().replace('\r', "")
}

/// the document, its text the canonical one (`UPDATE_FIXTURES=1` writes it)
fn document() -> SceneDocument {
    let stored = read(DOCUMENT);
    let doc = SceneDocument::parse_json(&stored).unwrap();
    let canonical = doc.to_json().unwrap() + "\n";
    if update() {
        std::fs::write(DOCUMENT, &canonical).unwrap();
    } else {
        assert_eq!(stored, canonical, "combined-rig.json is not canonical: UPDATE_FIXTURES=1 cargo test -p deck-space --test combined_rig");
    }
    assert_eq!(doc.check(), Vec::<String>::new());
    doc
}

fn rig_file(path: &str) -> deck_space::rig::Bundle {
    toml::from_str(&read(path)).unwrap()
}

/// the scene's module kinds, as a deck that loaded them knows them
fn register_modules() {
    use deck_module::Describe;
    for json in [drumseq_module::DrumSeq::DESCRIPTOR, analog_module::Analog::DESCRIPTOR] {
        let d: deck_catalog::Descriptor = serde_json::from_str(json).unwrap();
        deck_space::modreg::register(&d.name, &deck_space::modreg::ModuleDef::of(&d));
    }
}

/// the Takeyari body's spots as a deck's asset answer carries them (#1226 U3): the hand's, until the model's file spots are
/// recorded; the head hangs at `top`, 0.45 m over the body's feet
fn body_spots() -> Spots {
    Spots { hand: vec![Hand { name: "top".into(), at: Some([0.0, 0.45, 0.0]), ..Hand::default() }], ..Spots::default() }
}

/// the document resolved with the deck's two rig files, as a deck plays it
fn resolved() -> deck_space::scene_resolve::Resolved {
    register_modules();
    let (carrier, head) = (rig_file(DRUM_MACHINE), rig_file(HEAD));
    let rigs = |s: &str, _: Option<&str>| match s {
        "item.drum-machine" => Some(carrier.clone()),
        "item.head" => Some(head.clone()),
        _ => None,
    };
    let find = |p: &str| (p == BODY).then(body_spots);
    resolve_with(&document(), &BTreeMap::new(), false, &rigs as Rigs, &no_sets, &find).unwrap()
}

fn at(node: &deck_space::scene::NodeDef) -> Vec<f32> {
    node.params.get("at").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_float()).map(|f| f as f32).collect()).unwrap_or_default()
}

fn word<'a>(node: &'a deck_space::scene::NodeDef, k: &str) -> Option<&'a str> {
    node.params.get(k).and_then(|v| v.as_str())
}

#[test]
fn the_sandbox_is_the_core_s_resolve_of_the_document() {
    let scene = resolved().scene;
    let text = format!("{HEAD_TEXT}\n{}", toml::to_string(&scene).unwrap());
    if update() {
        std::fs::write(SANDBOX, &text).unwrap();
        return;
    }
    assert_eq!(read(SANDBOX), text, "combined-rig.toml is stale: UPDATE_FIXTURES=1 cargo test -p deck-space --test combined_rig");
    assert_eq!(Scene::parse(&text).unwrap(), scene, "what the decks read is what the core resolved");
}

/// the carrier's tracks and the head's voice are one scene: the drums' five tracks and the head's voice under one `out`,
/// the head's under its spot's prefix; the carrier is the stage's only member and the two looks stand at the holder's place
/// and 0.45 m above it
#[test]
fn the_combined_rig_stands_one_scene_that_sounds() {
    let r = resolved();
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    let node = |id: &str| r.scene.nodes.iter().find(|n| n.id == id).unwrap_or_else(|| panic!("no {id} among {:?}", r.scene.nodes.iter().map(|n| &n.id).collect::<Vec<_>>()));
    // the drum machine's graph and the head's voice in one scene, under the holder and the part's spot
    for id in ["carrier_seq_seq", "carrier_kick_voice", "carrier_snare_voice", "carrier_hat_closed_voice", "carrier_hat_open_voice", "carrier_top_voice_voice", "carrier_top_voice_melody"] {
        node(id);
    }
    assert_eq!(node("carrier_seq_seq").kind, "module:drumseq");
    assert_eq!(node("carrier_kick_voice").kind, "module:analog");
    // one sink and one being; the drums' lanes and the head's fm voice reach their own graph
    assert_eq!(r.scene.nodes.iter().filter(|n| n.id == "out").count(), 1, "one sink");
    assert_eq!(r.scene.nodes.iter().filter(|n| n.kind == "space").count(), 1, "one being");
    let linked = |from: &str, to: &str| r.scene.links.iter().any(|l| l.from == from && l.to == to);
    for (lane, voice) in [(1, "kick"), (2, "snare"), (3, "hat_closed"), (4, "hat_open")] {
        assert!(linked(&format!("carrier_seq_seq.lane{lane}"), &format!("carrier_{voice}_voice.notes")), "lane {lane} → {voice}");
    }
    assert!(linked("carrier_top_voice_melody.cv", "carrier_top_voice_voice.cv"), "the head's melody drives its voice");
    // #1226 U5: the head's two wires – a text line opens its voice, the head's own sum's level opens its mouth
    assert_eq!(node("carrier_top_trigger_sing").kind, "add");
    assert!(linked("carrier_top_trigger_sing.out", "carrier_top_voice_voice.gain"), "the text line opens the head's voice");
    assert!(linked("carrier_top_fft.level", "carrier_top_look.mouth"), "the head's level opens its mouth");
    // both plays sum into the carrier's one out: the drums' strip and the head's
    assert!(linked("carrier_mix1.out", "out.in"), "the drums' strip into the carrier's out");
    assert!(linked("carrier_top_mix1.out", "out.in"), "the head's strip into the carrier's out");
    // the carrier's own place for the holder, the head one spot above it (1.6 + 0.45); its own body, the head its being
    let carrier = node("carrier_look");
    let head = node("carrier_top_look");
    assert_eq!(at(carrier), [0.0, 1.6, 0.0], "the holder's at");
    assert_eq!(at(head), [0.0, 2.05, 0.0], "the carrier's place plus the spot's rest offset");
    assert_eq!((word(carrier, "who"), word(carrier, "rig"), word(carrier, "body")), (Some("item:drum-machine"), Some("item.drum-machine"), Some(BODY)));
    assert_eq!((word(head, "who"), word(head, "rig"), word(head, "body")), (Some("item:head"), Some("item.head"), None), "no body: its being");
    assert_eq!(word(head, "attach"), Some("top"));
    // the stage has the carrier as its one member; the head is a part look, not a second member
    assert_eq!(r.cast.len(), 1);
    assert_eq!(r.cast[0].slots.as_deref(), Some("carrier_"));
    assert_eq!(Scene::parse(&toml::to_string(&r.scene).unwrap()).unwrap(), r.scene, "the scene the decks read is the resolved one");
}

/// the head is Cat Pope's voice without her drone, as a being: it extends the core character rig, carries no body, and its
/// one track is the cathedral voice
#[test]
fn the_head_is_catpopes_voice_without_her_drone() {
    let head = rig_file(HEAD);
    assert_eq!(head.rig.subject, "item.head");
    assert_eq!(head.rig.extends.as_deref(), Some("character.catpope"));
    assert_eq!(head.rig.off, ["drone"]);
    assert!(head.rig.tracks.is_empty(), "no own track: the extended rig's are the head's");
    assert!(head.rig.body.is_none() && head.rig.attached.is_empty(), "no body: its being");
    let played = head.play(None, None).unwrap();
    assert_eq!(played.tracks.iter().map(|t| t.track.as_str()).collect::<Vec<_>>(), ["voice"], "the voice, not the drone");
    assert!(played.nodes.iter().any(|n| n.id == "voice_voice" && n.kind == "fm"));
    assert!(!played.nodes.iter().any(|n| n.id.starts_with("drone_")), "the drone is off");
    // #1226 U5: the line opens the voice's gain (0 = silent before it), and the head's own sum's level opens its mouth
    let linked = |from: &str, to: &str| played.links.iter().any(|l| l.from == from && l.to == to);
    assert!(played.nodes.iter().any(|n| n.id == "trigger_sing" && n.kind == "add"), "the part's trigger is the rig's own");
    assert!(linked("trigger_sing.out", "voice_voice.gain"), "the text line opens the head's voice");
    let sang = played.links.iter().find(|l| l.from == "trigger_sing.out").expect("the line's link");
    assert!((sang.scale - 0.16).abs() < 1e-6, "the voice's own gain, not full scale: {}", sang.scale);
    assert!(linked("fft.level", "space.mouth"), "the head's own sum's level opens its mouth");
}

/// the carrier the document pins is the drum machine, and its rig file is the one that carries the head
#[test]
fn the_drum_machine_carries_the_head_at_its_top_spot() {
    let carrier = rig_file(DRUM_MACHINE);
    assert_eq!(carrier.rig.subject, "item.drum-machine");
    assert_eq!(carrier.rig.attached.iter().map(|a| (a.rig.as_str(), a.spot.as_str())).collect::<Vec<_>>(), [("rig:item.head", "top")]);
    assert_eq!(carrier.rig.body.as_ref().map(|b| b.model.as_str()), Some(BODY));
    assert_eq!(document().holders.iter().find(|h| h.id == "carrier").and_then(|h| h.rig.as_ref().and_then(|r| r.subject())), Some("item.drum-machine"));
}
