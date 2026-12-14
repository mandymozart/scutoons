//! #1255: motion and the camera's face on the rig's canvas. The motion spore comes from the one add list, its values are
//! control outlets wired to a knob like any control; the rig stores the wire as a route from the value's address and the
//! deck reads it as its controls line (`Played::controls`). Its shake is the event outlet a patch start takes.
use super::weave::MOTION_KIND;
use super::Bundle;
use crate::controls::Controls;
use deck_core::sensors::{MotionSample, GRAVITY};
use protocol::spore_checks::SporeAddition;
use protocol::spore_network as sp;

fn end(spore: &str, port: &str) -> sp::End {
    sp::End { spore: spore.into(), port: port.into() }
}

fn add(bundle: &Bundle, kind: &str) -> Bundle {
    bundle.add_spore("drone", &SporeAddition { spore_kind: kind.into(), wire: None }).unwrap()
}

/// the first knob of the drone track as the canvas names it: (node, port) and its compiled path
fn drone_knob(bundle: &Bundle) -> (sp::End, String) {
    let played = bundle.play(None, None).unwrap();
    let path = played.knobs.iter().map(|k| k.path.clone()).find(|p| p.starts_with("drone_")).expect("a drone knob");
    let (node, port) = path.strip_prefix("drone_").unwrap().split_once('.').unwrap();
    (end(node, port), path)
}

#[test]
fn a_motion_spore_from_the_add_list_wires_tilt_to_a_knob_and_the_deck_reads_the_line() {
    let bundle = add(&Bundle::core("character.catpope").unwrap().unwrap(), MOTION_KIND);
    let weave = bundle.spores("drone").unwrap();
    let motion = weave.spores.iter().find(|s| s.label == "Motion").expect("the motion spore on the track");
    let shake = motion.ports.iter().find(|p| p.id == "events").unwrap();
    assert_eq!((shake.label.as_str(), shake.signal), ("Shake", sp::Signal::Event));
    for address in deck_core::sensors::MOTION_VALUE_ORDER {
        let port = motion.ports.iter().find(|p| p.id == address).unwrap_or_else(|| panic!("{address} outlet"));
        assert_eq!((port.signal, port.dir), (sp::Signal::Control, sp::Direction::Out), "{address}");
    }

    let (knob, path) = drone_knob(&bundle);
    let tilt = end(&motion.id, "motion:tilt.x");
    let wired = bundle.connect_spore_wire("drone", &tilt, &knob).unwrap();
    // stored as the rig's route from the value's address, never a graph link
    assert!(wired.rig.routes.iter().any(|r| r.from == "motion:tilt.x" && r.to == format!("drone:{}.{}", knob.spore, knob.port)), "{:?}", wired.rig.routes);
    let played = wired.play(None, None).unwrap();
    assert_eq!(played.controls, format!("motion tilt.x {path}\n"));
    assert!(!played.links.iter().any(|l| l.to == path), "no graph link into the knob");
    // the canvas draws it from the motion spore, with the route as its home
    let weave = wired.spores("drone").unwrap();
    let thread = weave.threads.iter().find(|t| t.from == tilt && t.to == knob).expect("the tilt wire projected");
    let home = thread.home.as_ref().expect("an authored home");
    let index = wired.rig.routes.iter().position(|r| r.from == "motion:tilt.x").unwrap();
    assert_eq!((home.doc.as_str(), home.path.clone()), ("rig:character.catpope", format!("/route/{index}")));
    assert_eq!(thread.signal, sp::Signal::Control);

    // the deck's controls take the line, and a tilt moves the knob
    let mut controls = Controls::new(&[path.as_str()]);
    assert!(controls.load_text(&played.controls).is_empty());
    let tilted = MotionSample::new([GRAVITY * 0.5, 0.0, GRAVITY], [0.0; 3], [0.0, 0.0, 0.0, 1.0], 1_000.0);
    let hits: Vec<(&str, f32)> = controls.motion(&tilted).collect();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].0, path);
    assert!((hits[0].1 - 0.75).abs() < 1e-3, "{:?}", hits[0]);

    // cut from the canvas: the route goes, the line with it
    let cut = wired.cut_spore_wire("drone", thread).unwrap();
    assert!(!cut.rig.routes.iter().any(|r| r.from == "motion:tilt.x"));
    assert_eq!(cut.play(None, None).unwrap().controls, "");
}

#[test]
fn the_motion_shake_starts_a_patch_on_the_canvas() {
    let bundle = add(&add(&Bundle::core("character.catpope").unwrap().unwrap(), "events"), MOTION_KIND);
    let weave = bundle.spores("drone").unwrap();
    let patch = weave.spores.iter().find(|s| s.kind == "events").unwrap().id.clone();
    let motion = weave.spores.iter().find(|s| s.label == "Motion").unwrap().clone();
    let wired = bundle.connect_spore_wire("drone", &end(&motion.id, "events"), &end(&patch, "start")).unwrap();
    let played = wired.play(None, None).unwrap();
    let from = format!("drone_{}.events", motion.id);
    assert!(played.links.iter().any(|l| l.from == from && l.to == format!("drone_{patch}.start")), "{:?}", played.links);
    let node = played.nodes.iter().find(|n| n.id == format!("drone_{}", motion.id)).unwrap();
    assert_eq!(crate::world::sound_events(&node.kind, &node.params), crate::world::MOTION_EVENTS);
}

#[test]
fn the_face_spores_jaw_wires_to_a_knob_as_a_camera_line() {
    let bundle = add(&Bundle::core("character.catpope").unwrap().unwrap(), "event:camera:face");
    let face = bundle.spores("drone").unwrap().spores.into_iter().find(|s| s.label == "Camera · face").unwrap();
    let (knob, path) = drone_knob(&bundle);
    let jaw = end(&face.id, "face:jawOpen");
    let wired = bundle.connect_spore_wire("drone", &jaw, &knob).unwrap();
    let played = wired.play(None, None).unwrap();
    assert_eq!(played.controls, format!("camera jaw.open {path}\n"));
    assert!(wired.spores("drone").unwrap().threads.iter().any(|t| t.from == jaw && t.to == knob), "the jaw wire projected");
    // the camera's frame values are not the face's: a frame outlet is not on the face spore
    let frame = end(&face.id, "frame:luma");
    assert!(wired.connect_spore_wire("drone", &frame, &knob).is_err());
}

#[test]
fn a_sensor_address_is_a_source_only() {
    use super::address::{Address, Leaf};
    assert_eq!(Address::leaf("motion:tilt.x").unwrap(), Leaf::Source("motion".into(), "tilt.x".into()));
    assert_eq!(Address::leaf("face:jawOpen").unwrap(), Leaf::Source("face".into(), "jawOpen".into()));
    assert_eq!(Address::leaf("frame:luma").unwrap(), Leaf::Source("frame".into(), "luma".into()));
    assert!(Address::leaf("motion:wobble").unwrap_err().contains("motion has no 'wobble'"));
    assert_eq!(crate::controls::sensor_line("motion:turn", "a_b.c").as_deref(), Some("motion turn a_b.c"));
    assert_eq!(crate::controls::sensor_line("frame:luma", "a_b.c").as_deref(), Some("camera luma a_b.c"));
    assert_eq!(crate::controls::sensor_line("sound:level", "a_b.c"), None);
}

/// #1255 review 1: the motion spore removed takes its sensor routes along – no line, no motion asked at Start
#[test]
fn removing_the_motion_spore_drops_its_sensor_routes() {
    let bundle = add(&Bundle::core("character.catpope").unwrap().unwrap(), MOTION_KIND);
    let motion = bundle.spores("drone").unwrap().spores.iter().find(|s| s.label == "Motion").unwrap().id.clone();
    let (knob, _) = drone_knob(&bundle);
    let wired = bundle.connect_spore_wire("drone", &end(&motion, "motion:tilt.x"), &knob).unwrap();
    let gone = wired.node_removed("drone", &motion).unwrap();
    assert!(!gone.rig.routes.iter().any(|r| r.from == "motion:tilt.x"), "{:?}", gone.rig.routes);
    assert_eq!(gone.play(None, None).unwrap().controls, "");
    // a route without a reader (an older document) is left out by the flatten and said in its notes
    let mut stale = gone.clone();
    stale.rig.routes.push(super::Route { from: "motion:tilt.x".into(), to: format!("drone:{}.{}", knob.spore, knob.port), scale: 1.0, offset: 0.0 });
    let flat = stale.play(None, None).unwrap();
    assert_eq!(flat.controls, "");
    assert!(flat.notes.iter().any(|n| n.contains("no node reading motion:tilt.x")), "{:?}", flat.notes);
}

/// #1255 review 5: a sensor route's scale and offset are not carried by the controls line – said, not dropped silently
#[test]
fn a_sensor_routes_scale_is_named_in_the_notes() {
    let bundle = add(&Bundle::core("character.catpope").unwrap().unwrap(), MOTION_KIND);
    let motion = bundle.spores("drone").unwrap().spores.iter().find(|s| s.label == "Motion").unwrap().id.clone();
    let (knob, _) = drone_knob(&bundle);
    let mut wired = bundle.connect_spore_wire("drone", &end(&motion, "motion:tilt.x"), &knob).unwrap();
    wired.rig.routes.iter_mut().filter(|r| r.from == "motion:tilt.x").for_each(|r| r.scale = 0.5);
    let flat = wired.play(None, None).unwrap();
    assert!(flat.controls.starts_with("motion tilt.x "), "{}", flat.controls);
    assert!(flat.notes.iter().any(|n| n.contains("scale 0.5")), "{:?}", flat.notes);
}

/// #1255 review 4: a new track never takes a reserved scope's name
#[test]
fn a_new_track_skips_the_reserved_scopes() {
    let bundle = Bundle::core("character.catpope").unwrap().unwrap();
    let mut motion = bundle.instruments[0].clone();
    motion.id = "motion".into();
    let (_, id) = bundle.track_added(&motion).unwrap();
    assert_eq!(id, "motion2");
}
