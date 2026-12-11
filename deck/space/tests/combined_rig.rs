//! #1226 U4/U5/U6: the combined rig's document and its scene – the crows rave's drum machine as the carrier (its rig file
//! carries `attach` the head at the Takeyari body's `top` spot, the four bells, the great bell and the clapper at the spots
//! around and under it) and the parts as beings or voices of their own: the head (native/rigs/head.toml, Cat Pope's
//! cathedral voice and no body), the small and outer bells (native/rigs/small_bell_*.toml, outer_bell_*.toml), the great
//! bell (native/rigs/great_bell.toml: the drone kept, a struck voice) and the clapper (native/rigs/clapper.toml: a clocked
//! walk). U5 adds the head's two wires (a text line into its voice, its own sum's level into its mouth); U6 adds the show
//! network: the carrier's `arp` track (an `events` patch: a clocked walk through the arp) into the four bells at their
//! spots, and the clapper's clocked walk into the great bell's struck voice. The document
//! (deck/headless/documents/combined-rig.json) pins the carrier at [0, 1.6, 0]; resolved with the deck's rig files and the
//! Takeyari's hand spots it is the sandbox scene (deck/native/scenes/sandbox/combined-rig.toml) – written here, never by
//! hand:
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
const SMALL_LEFT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/small_bell_left.toml");
const SMALL_RIGHT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/small_bell_right.toml");
const OUTER_LEFT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/outer_bell_left.toml");
const OUTER_RIGHT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/outer_bell_right.toml");
const GREAT_BELL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/great_bell.toml");
const CLAPPER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../native/rigs/clapper.toml");
const BODY: &str = "characters/takeyari-drum/takeyari-drum-regular.glb";

/// the sandbox's fixed head (the test writes it; the file is never by hand)
const HEAD_TEXT: &str = "\
# The combined rig (#1226 U4/U5/U6/U7, research/redesign/default-scene/DEFAULT-SCENE.md §8, D9's first form): the crows
# rave's drum machine as the carrier – its five drum tracks (drumseq's groove into four analog drum voices, the Takeyari
# body), its `arp` track (a clocked walk through the arp), carrying the head (`rig:item.head`: Cat Pope's cathedral voice
# without her drone, no body – its being) at the body's `top` spot and D9's parts at their spots: the small and outer bells
# (`rig:item.small-bell-*`, `rig:item.outer-bell-*`: a bell voice each), the great bell (`rig:item.great-bell`: Cat Pope's
# drone and a struck voice) and the clapper (`rig:item.clapper`: a clocked walk). The document
# (deck/headless/documents/combined-rig.json) pins the carrier at [0, 1.6, 0], hung in the air. U5: a text line of the head
# opens its `trigger:sing` (which opens the voice's gain) and its own sum's level opens its look's mouth. U6: the arp's
# `cv` strikes the four bells, the clapper's `cv` strikes the great bell, and the drone sounds. U7: the rig's one ear – the
# carrier's sum fft hears every part too (`sound:level` is all sound) and its level opens the carrier's glow, D9's lit red
# joints, until U11 draws the ring; the document carries the picture out (the scene camera's render to `screen.in`), the
# lens's stub until a camera module exists.
# Written by deck-space's tests/combined_rig.rs from that document, the deck's rig files and the Takeyari's hand spots (its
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

/// the Takeyari body's spots as a deck's asset answer carries them (#1226 U3/U6): the hand's, until the model's file spots
/// are recorded – the head at `top`, 0.45 m over the body's feet, D9's bells and clapper around and under it
fn body_spots() -> Spots {
    let hand = |name: &str, at: [f32; 3]| Hand { name: name.into(), at: Some(at), ..Hand::default() };
    Spots {
        hand: vec![
            hand("top", [0.0, 0.45, 0.0]),
            hand("small_left", [-0.28, 0.12, 0.1]),
            hand("small_right", [0.28, 0.12, 0.1]),
            hand("outer_left", [-0.42, 0.3, 0.05]),
            hand("outer_right", [0.42, 0.3, 0.05]),
            hand("bottom", [0.0, -0.125, 0.0]),
            hand("clapper", [0.0, -0.38, 0.0]),
        ],
        ..Spots::default()
    }
}

/// the document resolved with the deck's rig files, as a deck plays it
fn resolved() -> deck_space::scene_resolve::Resolved {
    register_modules();
    let (carrier, head) = (rig_file(DRUM_MACHINE), rig_file(HEAD));
    let (small_left, small_right) = (rig_file(SMALL_LEFT), rig_file(SMALL_RIGHT));
    let (outer_left, outer_right) = (rig_file(OUTER_LEFT), rig_file(OUTER_RIGHT));
    let (great_bell, clapper) = (rig_file(GREAT_BELL), rig_file(CLAPPER));
    let rigs = |s: &str, _: Option<&str>| match s {
        "item.drum-machine" => Some(carrier.clone()),
        "item.head" => Some(head.clone()),
        "item.small-bell-left" => Some(small_left.clone()),
        "item.small-bell-right" => Some(small_right.clone()),
        "item.outer-bell-left" => Some(outer_left.clone()),
        "item.outer-bell-right" => Some(outer_right.clone()),
        "item.great-bell" => Some(great_bell.clone()),
        "item.clapper" => Some(clapper.clone()),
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

/// the carrier's tracks, the arp and the parts' voices are one scene: the drums' five tracks, the arp and every part under
/// one `out`, the parts' under their spots' prefixes; the carrier is the stage's only member and the eight looks stand at
/// the holder's place and at the parts' spots; the arp's cv reaches the four bells and the clapper's cv the great bell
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
    // #1226 U6: the arp track's patch, the four bell voices, the great bell's strike and drone, the clapper's walk
    assert_eq!(node("carrier_arp_events").kind, "events");
    for spot in ["small_left", "small_right", "outer_left", "outer_right"] {
        let voice = node(&format!("carrier_{spot}_voice_voice"));
        assert!(matches!(voice.kind.as_str(), "osc" | "fm"), "{spot}: {}", voice.kind);
    }
    assert_eq!(node("carrier_bottom_struck_voice").kind, "osc");
    assert_eq!(node("carrier_bottom_drone_drone").kind, "osc");
    assert_eq!(node("carrier_clapper_strike_walk").kind, "walk");
    // one sink and one being; the drums' lanes, the head's fm voice and the arp into the bells reach their own graph
    assert_eq!(r.scene.nodes.iter().filter(|n| n.id == "out").count(), 1, "one sink");
    assert_eq!(r.scene.nodes.iter().filter(|n| n.kind == "space").count(), 1, "one being");
    // #1226 U7: the picture out (the lens's stub: the scene camera's render, wired to the window)
    assert_eq!(r.scene.nodes.iter().filter(|n| n.kind == "screen").count(), 1, "one window");
    let linked = |from: &str, to: &str| r.scene.links.iter().any(|l| l.from == from && l.to == to);
    for (lane, voice) in [(1, "kick"), (2, "snare"), (3, "hat_closed"), (4, "hat_open")] {
        assert!(linked(&format!("carrier_seq_seq.lane{lane}"), &format!("carrier_{voice}_voice.notes")), "lane {lane} → {voice}");
    }
    assert!(linked("carrier_top_voice_melody.cv", "carrier_top_voice_voice.cv"), "the head's melody drives its voice");
    // #1226 U6: the arp strikes the four bells (a route into each part at its spot)
    for spot in ["small_left", "small_right", "outer_left", "outer_right"] {
        assert!(linked("carrier_arp_events.cv", &format!("carrier_{spot}_voice_voice.cv")), "the arp → {spot}");
    }
    // ... and the clapper's clocked walk strikes the great bell
    assert!(linked("carrier_clapper_strike_walk.cv", "carrier_bottom_struck_voice.cv"), "the clapper → the great bell");
    // #1226 U5: the head's two wires – a text line opens its voice, the head's own sum's level opens its mouth
    assert_eq!(node("carrier_top_trigger_sing").kind, "add");
    assert!(linked("carrier_top_trigger_sing.out", "carrier_top_voice_voice.gain"), "the text line opens the head's voice");
    assert!(linked("carrier_top_fft.level", "carrier_top_look.mouth"), "the head's level opens its mouth");
    // every play sums into the carrier's one out: the drums' strip, the arp's, the head's, each bell's, the great bell's
    // and the clapper's (the carrier has five sounding tracks after U6, so its last mixer is mix2)
    assert!(r.scene.links.iter().any(|l| l.from.starts_with("carrier_mix") && l.to == "out.in"), "the drums' and arp's strips into the carrier's out");
    assert!(linked("carrier_top_mix1.out", "out.in"), "the head's strip into the carrier's out");
    for spot in ["small_left", "small_right", "outer_left", "outer_right", "bottom", "clapper"] {
        assert!(linked(&format!("carrier_{spot}_mix1.out"), "out.in"), "{spot}'s strip into the carrier's out");
    }
    // #1226 U7: one ear – the carrier's sum fft hears its own tracks and every part, and its level opens the carrier's glow
    // (D9's lit red joints; the ring is U11, the carrier's own look stands in until then)
    assert!(linked("carrier_mix2.out", "carrier_fft.in"), "the drums' own sum into the ear");
    assert!(linked("carrier_top_mix1.out", "carrier_fft.in"), "the head's audio into the ear");
    for spot in ["small_left", "small_right", "outer_left", "outer_right", "bottom", "clapper"] {
        assert!(linked(&format!("carrier_{spot}_mix1.out"), "carrier_fft.in"), "{spot}'s audio into the ear");
    }
    assert!(linked("carrier_fft.level", "carrier_look.glow"), "the ear's level opens the carrier's glow");
    assert!(linked("carrier_top_fft.level", "carrier_top_look.mouth"), "a part keeps its own ear for its mouth (U5)");
    // the picture out (the lens's stub until a camera module exists): the scene camera's render reaches the window
    assert!(linked("space", "screen.in"), "the scene camera's picture reaches the screen");
    // the carrier's own place for the holder, every part one spot from it; its own body, the parts their beings
    let carrier = node("carrier_look");
    assert_eq!(at(carrier), [0.0, 1.6, 0.0], "the holder's at");
    assert_eq!((word(carrier, "who"), word(carrier, "rig"), word(carrier, "body")), (Some("item:drum-machine"), Some("item.drum-machine"), Some(BODY)));
    for (spot, y) in [("top", 2.05f32), ("small_left", 1.72), ("small_right", 1.72), ("outer_left", 1.9), ("outer_right", 1.9), ("bottom", 1.475), ("clapper", 1.22)] {
        let part = node(&format!("carrier_{spot}_look"));
        assert!((at(part)[1] - y).abs() < 1e-3, "{spot}: at {:?}, not {y}", at(part));
        assert_eq!(word(part, "attach"), Some(spot));
        assert_eq!(word(part, "body"), None, "{spot}: no body, its being");
    }
    assert_eq!(word(node("carrier_top_look"), "who"), Some("item:head"));
    assert_eq!(word(node("carrier_bottom_look"), "who"), Some("item:great-bell"));
    // the stage has the carrier as its one member; the eight parts are part looks, not members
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

/// the four bells are beings with a bell voice each, and the clapper a being whose clocked walk is its one track: no body
/// (the bells have no model), the carrier's routes into them at their spots
#[test]
fn the_bells_and_the_clapper_are_beings_with_a_voice_each() {
    let voices = [("item.small-bell-left", SMALL_LEFT, "osc"), ("item.small-bell-right", SMALL_RIGHT, "osc"), ("item.outer-bell-left", OUTER_LEFT, "fm"), ("item.outer-bell-right", OUTER_RIGHT, "fm")];
    for (subject, path, kind) in voices {
        let bundle = rig_file(path);
        assert_eq!(bundle.rig.subject, subject);
        assert!(bundle.rig.body.is_none() && bundle.rig.attached.is_empty(), "{subject}: a being");
        let played = bundle.play(None, None).unwrap();
        assert_eq!(played.tracks.iter().map(|t| t.track.as_str()).collect::<Vec<_>>(), ["voice"], "{subject}");
        let voice = played.nodes.iter().find(|n| n.id == "voice_voice").unwrap_or_else(|| panic!("{subject}: no voice"));
        assert_eq!(voice.kind, kind, "{subject}");
    }
    let clapper = rig_file(CLAPPER);
    assert_eq!(clapper.rig.subject, "item.clapper");
    let played = clapper.play(None, None).unwrap();
    assert_eq!(played.tracks.iter().map(|t| t.track.as_str()).collect::<Vec<_>>(), ["strike"]);
    let walk = played.nodes.iter().find(|n| n.id == "strike_walk").unwrap_or_else(|| panic!("the clapper's walk"));
    assert_eq!(walk.kind, "walk");
    // its strip is at gain 0: a cv is a note signal, not sound; the carrier's route is what strikes the great bell
    let strip = played.nodes.iter().find(|n| n.id == "mix1").expect("the clapper's strip");
    assert_eq!(strip.params["gain1"].as_float(), Some(0.0));
}

/// the great bell is Cat Pope's drone (her voice off) and a struck voice of its own
#[test]
fn the_great_bell_borrows_the_drone_and_is_struck_by_the_clapper() {
    let bell = rig_file(GREAT_BELL);
    assert_eq!(bell.rig.subject, "item.great-bell");
    assert_eq!(bell.rig.extends.as_deref(), Some("character.catpope"));
    assert_eq!(bell.rig.off, ["voice"]);
    assert_eq!(bell.rig.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["struck"]);
    let played = bell.play(None, None).unwrap();
    assert_eq!(played.tracks.iter().map(|t| t.track.as_str()).collect::<Vec<_>>(), ["drone", "struck"], "the drone and the struck voice");
    assert!(played.nodes.iter().any(|n| n.id == "drone_drone" && n.kind == "osc"), "the borrowed drone");
    assert!(played.nodes.iter().any(|n| n.id == "struck_voice" && n.kind == "osc"), "the struck voice");
    assert!(!played.nodes.iter().any(|n| n.id.starts_with("voice_voice")), "Cat Pope's voice is off");
}

/// the carrier the document pins is the drum machine, and its rig file is the one that carries the combined rig's parts
#[test]
fn the_drum_machine_carries_the_instruments_of_d9() {
    let carrier = rig_file(DRUM_MACHINE);
    assert_eq!(carrier.rig.subject, "item.drum-machine");
    let attaches: Vec<(&str, &str)> = carrier.rig.attached.iter().map(|a| (a.rig.as_str(), a.spot.as_str())).collect();
    assert_eq!(attaches, [
        ("rig:item.head", "top"),
        ("rig:item.small-bell-left", "small_left"),
        ("rig:item.small-bell-right", "small_right"),
        ("rig:item.outer-bell-left", "outer_left"),
        ("rig:item.outer-bell-right", "outer_right"),
        ("rig:item.great-bell", "bottom"),
        ("rig:item.clapper", "clapper"),
    ]);
    assert_eq!(carrier.rig.body.as_ref().map(|b| b.model.as_str()), Some(BODY));
    // the show network is the carrier's: the arp track at gain 0 (its cv is no sound) and the routes into the parts
    let arp = carrier.rig.tracks.iter().find(|t| t.id == "arp").expect("the arp track");
    assert_eq!(arp.instrument, "bell_arp");
    assert_eq!(arp.gain, 0.0, "a cv is a note signal, not sound");
    let routes: Vec<(&str, &str)> = carrier.rig.routes.iter().map(|r| (r.from.as_str(), r.to.as_str())).collect();
    for to in ["spot:small_left/voice:voice.cv", "spot:small_right/voice:voice.cv", "spot:outer_left/voice:voice.cv", "spot:outer_right/voice:voice.cv"] {
        assert!(routes.contains(&("arp:events.cv", to)), "the arp → {to}");
    }
    assert!(routes.contains(&("spot:clapper/strike:walk.cv", "spot:bottom/struck:voice.cv")), "the clapper → the great bell");
    // #1226 U7: the rig's one ear, the sum's level into the carrier's glow (D9's red joints)
    assert!(routes.contains(&("sound:level", "being:glow")), "the ear → the carrier's glow");
    assert_eq!(document().holders.iter().find(|h| h.id == "carrier").and_then(|h| h.rig.as_ref().and_then(|r| r.subject())), Some("item.drum-machine"));
}
