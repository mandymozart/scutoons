use deck_core::sensors::{MotionSample, GRAVITY};
use deck_space::rig::Bundle;
use live_core::Core;

#[test]
fn addressed_and_manual_sources_stay_separate() {
    let end = |spore: &str, port: &str| serde_json::from_value(serde_json::json!({ "spore": spore, "port": port })).unwrap();
    let mut bundle: Bundle = serde_json::from_str(include_str!("fixtures/event-spores.json")).unwrap();
    for kind in ["event:hand", "event:hand", "events", "event:midi:7"] {
        bundle = bundle.add_spore("lead", &serde_json::from_value(serde_json::json!({ "spore_kind": kind })).unwrap()).unwrap();
    }
    let from = end("hand", "events");
    let to = end("events", "start");
    let midi = end("midi", "events");
    assert!(bundle.connect_spore_wire("lead", &midi, &to).is_ok());
    let mut remote = bundle.clone();
    let node = remote.instruments[0].nodes.iter_mut().find(|node| node.id == "midi").unwrap();
    node.params.remove("channel");
    node.params.insert("source".into(), "far".into());
    node.params.insert("address".into(), "/deck:other/character:test/lead:voice.notes".into());
    assert!(remote.connect_spore_wire("lead", &midi, &to).is_err());

    let bundle = bundle.connect_spore_wire("lead", &from, &to).unwrap()
        .connect_spore_wire("lead", &end("events", "cv"), &end("voice", "cv")).unwrap();
    let scene = bundle.play(None, None).unwrap().engine.scene;
    let mut core = Core::load(&scene, 48000.0, 2).unwrap();
    let active = |core: &mut Core| (0..100).any(|_| core.render(128).iter().any(|v| v.abs() > 0.001));
    assert!(!active(&mut core));
    assert!(core.fire_spore(&bundle.event_button("lead", &end("hand2", "events")).unwrap()).is_err());
    assert_eq!(core.fire_spore(&bundle.event_button("lead", &from).unwrap()), Ok(1));
    assert!(active(&mut core), "the patched FM voice must sound after the local press");
}

/// #1214: a motion sample fed into the live deck's device input path becomes one rate-capped `motion.shake`; routed
/// synchronously, it starts the event spore cabled to the motion world node. No phone or sensor is involved.
#[test]
fn a_motion_sample_shake_starts_the_cabled_event_spore() {
    const SCENE: &str = r#"
[[node]]
id = "move"
kind = "world"
source = "motion"
listen = ["motion.shake"]

[[node]]
id = "patch"
kind = "events"
start = "notes.notes"
out = "notes.notes"
generator = [{ id = "notes", kind = "arp", rate = 8.0 }]

[[node]]
id = "voice"
kind = "fm"
gain = 0.2

[[node]]
id = "out"
kind = "audio_out"

[[link]]
from = "move.events"
to = "patch.start"

[[link]]
from = "patch.cv"
to = "voice.cv"

[[link]]
from = "voice"
to = "out.in"
"#;
    let spike = |at_ms| MotionSample::new([0.0, 0.0, GRAVITY + 9.0], [0.0; 3], [0.0, 0.0, 0.0, 1.0], at_ms);
    let mut core = Core::load(SCENE, 48_000.0, 2).unwrap();
    let active = |core: &mut Core| (0..100).any(|_| core.render(128).iter().any(|v| v.abs() > 0.001));
    assert!(!active(&mut core));
    assert_eq!(core.motion_input(&spike(100.0)), 1);
    assert_eq!(core.motion_input(&spike(200.0)), 0, "inside deck-core's cap the burst is still one shake");
    assert!(active(&mut core), "the routed shake starts the event spore and its voice sounds");
}

/// #1213: the spore network can add a DMX input spore by channel; its value outlet is a control port and its event
/// outlet is the threshold crossing. The universe is absent unless an authored spore suggests one to the device layer.
#[test]
fn a_dmx_spore_is_added_with_its_channel_value_and_threshold_ports() {
    let bundle: Bundle = serde_json::from_str(include_str!("fixtures/event-spores.json")).unwrap();
    let bundle = bundle.add_spore("lead", &serde_json::from_value(serde_json::json!({ "spore_kind": "event:dmx:12" })).unwrap()).unwrap();
    let node = bundle.instruments[0].nodes.iter().find(|node| node.id == "dmx").unwrap();
    assert_eq!(node.params.get("source").and_then(|v| v.as_str()), Some("dmx"));
    assert_eq!(node.params.get("channel").and_then(|v| v.as_integer()), Some(12));
    assert_eq!(node.params.get("threshold").and_then(|v| v.as_integer()), Some(128));
    assert!(node.params.get("universe").is_none());
    let weave = bundle.spores("lead").unwrap();
    let spore = weave.spores.iter().find(|spore| spore.id == "dmx").unwrap();
    assert_eq!(spore.label, "dmx · channel 12");
    assert!(spore.ports.iter().any(|port| port.id == "value" && port.signal == protocol::spore_network::Signal::Control));
    let threshold = spore.ports.iter().find(|port| port.id == "events").unwrap();
    assert_eq!((threshold.label.as_str(), threshold.signal), ("threshold", protocol::spore_network::Signal::Event));
    assert!(bundle.add_spore("lead", &serde_json::from_value(serde_json::json!({ "spore_kind": "event:dmx:513" })).unwrap()).is_err());
}

#[test]
fn sound_lifecycle_is_local_and_tracks_actual_admission() {
    let source = include_str!("fixtures/canvas-lifecycle.json");
    for (name, trigger, audible) in [
        ("canvas.started", "pulse_hand.events", true),
        ("canvas.started", "pulse_hand2.events", false),
        ("canvas.refused", "pulse_hand2.events", true),
        ("canvas.refused", "pulse_hand.events", false),
        ("canvas.refused", "unknown.events", false),
        ("canvas.succeeded", "pulse_hand.events", false),
        ("canvas.failed", "pulse_hand.events", false),
        ("canvas.picked", "pulse_hand.events", false),
    ] {
        let bundle: Bundle = serde_json::from_str(&source.replace("canvas.started", name)).unwrap();
        let scene = bundle.play(None, None).unwrap().engine.scene;
        let mut core = Core::load(&scene, 48000.0, 2).unwrap();
        let sounds = |core: &mut Core| (0..100).any(|_| core.render(128).iter().any(|v| v.abs() > 0.001));
        assert!(!sounds(&mut core));
        let fired = core.fire_spore(trigger);
        assert_eq!(fired.is_ok(), trigger == "pulse_hand.events");
        assert_eq!(sounds(&mut core), audible, "{name} from {trigger}");
        assert!(!sounds(&mut Core::load(&scene, 48000.0, 2).unwrap()), "a new graph starts empty");
    }
    for (old, new) in [
        ("track:pulse", "track:echo"),
        ("track:pulse", "/deck:other/track:pulse"),
        ("track:pulse", "track:missing"),
        ("canvas.started", "canvas.unknown"),
    ] {
        let bundle: Bundle = serde_json::from_str(&source.replace(old, new)).unwrap();
        assert!(bundle.play(None, None).is_err(), "{new}");
    }
}
