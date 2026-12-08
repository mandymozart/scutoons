//! Event cables, silent tracks and world nodes in a rig (#430, research/EVENTS-VS-PARAMS.md §5): what the rig's flatten and
//! the wiring view answer – the engine's side is deck-engine's module_tests, the real modules deck-native's tests/modules.rs.
use super::instrument::Instrument;
use super::wiring::Wiring;
use super::{Bundle, Library};
use crate::modreg::{self, ModuleDef};
use crate::scene::Scene;
use deck_catalog::Descriptor;

const SEQ: &str = r#"{"abi":2,"name":"ev_seq","version":"1","domain":"control","params":[],"ports":[{"name":"notes","dir":"out","type":"event","names":["music.note"]}]}"#;
const SYNTH: &str = r#"{"abi":2,"name":"ev_synth","version":"1","params":[{"name":"volume","min":0,"max":1,"default":0.5}],"ports":[{"name":"notes","dir":"in","type":"event","names":["music.note"]},{"name":"cues","dir":"in","type":"event","names":["story.cue"]},{"name":"out","dir":"out","type":"audio","channels":2}]}"#;

fn descriptors() -> Vec<Descriptor> {
    [SEQ, SYNTH].iter().map(|j| serde_json::from_str(j).unwrap()).collect()
}

fn register() {
    for d in descriptors() {
        modreg::register(&d.name, &ModuleDef::of(&d));
    }
}

const INSTRUMENTS: &str = r#"
    [[instrument]]
    id = "seq"
    kind = "pad"
    expose = [{path="seq.notes"}]
    node = [{ id = "seq", kind = "module:ev_seq" }]
    [[instrument]]
    id = "synth"
    kind = "pad"
    out = "synth.out"
    expose = [{path="synth.notes"}]
    node = [{ id = "synth", kind = "module:ev_synth" }]
"#;

/// a bundle of `rig` (its `[rig]` table's text) over the two instruments
fn bundle(rig: &str, extra: &str) -> Bundle {
    register();
    toml::from_str(&format!("{rig}\n{INSTRUMENTS}\n{extra}")).unwrap()
}

fn lib_of(b: &Bundle) -> Library {
    b.library()
}

fn flat(b: &Bundle) -> Scene {
    b.rig.flatten(&lib_of(b), None, None).unwrap()
}

const TWO_PAIRS: &str = r#"
    [rig]
    subject = "character.two"
    track = [{ id = "a_seq", instrument = "seq" }, { id = "a_synth", instrument = "synth" }, { id = "b_seq", instrument = "seq" }, { id = "b_synth", instrument = "synth" }]
    route = [{ from = "a_seq:seq.notes", to = "a_synth:synth.notes" }, { from = "b_seq:seq.notes", to = "b_synth:synth.notes" }]
"#;

fn event_cables(w: &Wiring) -> Vec<String> {
    w.links.iter().filter(|l| l.ty == "event").map(|l| format!("{}.{} → {}.{}", w.nodes[l.from].id, l.out, w.nodes[l.to].id, l.input)).collect()
}

#[test]
fn an_audition_plays_the_module_alone_on_the_subjects_being() {
    register();
    let synth = &descriptors()[1];
    let b = super::assign::audition("character.catpope", synth).unwrap();
    assert_eq!((b.rig.subject.as_str(), b.rig.tracks.len(), b.modules.len()), ("character.catpope", 1, 1));
    let played = b.play(None, None).unwrap();
    let w = played.wiring().unwrap();
    assert!(w.nodes.iter().any(|n| n.id == "module_module"), "{:?}", w.nodes.iter().map(|n| &n.id).collect::<Vec<_>>());
    assert!(played.knobs.iter().any(|k| k.path == "module_module.volume" || k.path.ends_with("module.volume")), "the volume is a knob");
}

#[test]
fn a_module_node_without_its_module_is_left_out_with_its_links() {
    register();
    let scene = Scene::parse("[[node]]\nid = \"a\"\nkind = \"module:ev_synth\"\n[[node]]\nid = \"b\"\nkind = \"module:never_loaded\"\n[[node]]\nid = \"o\"\nkind = \"osc\"\n[[link]]\nfrom = \"b.out\"\nto = \"a.notes\"\n").unwrap();
    let part = scene.loaded_part();
    assert_eq!(part.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["a", "o"]);
    assert!(part.links.is_empty());
}

#[test]
fn two_pairs_are_two_cables_and_the_ports_are_events() {
    let b = bundle(TWO_PAIRS, "");
    let w = b.play(None, None).unwrap().wiring().unwrap();
    assert_eq!(event_cables(&w), ["a_seq_seq.notes → a_synth_synth.notes", "b_seq_seq.notes → b_synth_synth.notes"]);
    let synth = w.nodes.iter().find(|n| n.id == "a_synth_synth").unwrap();
    assert!(synth.inputs.iter().any(|p| p.name == "notes" && p.ty == "event"), "{:?}", synth.inputs);
    let seq = w.nodes.iter().find(|n| n.id == "a_seq_seq").unwrap();
    assert_eq!(seq.outputs.iter().map(|p| (p.name.as_str(), p.ty)).collect::<Vec<_>>(), [("notes", "event")]);
    for l in w.links.iter().filter(|l| l.ty == "event") {
        assert!(w.nodes[l.from].outputs.iter().any(|p| p.name == l.out && p.ty == l.ty));
        assert!(w.nodes[l.to].inputs.iter().any(|p| p.name == l.input && p.ty == l.ty));
    }
}

/// #433: the rig's routes are the rig level's cables (home: the route), and a track level shows the one into it as a
/// stub named by the other end's rig-level leaf
#[test]
fn routes_are_rig_level_cables_and_track_level_stubs() {
    use super::wiring::Home;
    let p = bundle(TWO_PAIRS, "").play(None, None).unwrap();
    let rig = p.wire_view("").unwrap();
    assert_eq!(rig.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["a_seq", "a_synth", "b_seq", "b_synth", "being"]);
    let cables: Vec<(&str, &str, &str, &str)> = rig.links.iter().map(|l| (rig.nodes[l.from].id.as_str(), l.out.as_str(), rig.nodes[l.to].id.as_str(), l.input.as_str())).collect();
    assert_eq!(cables, [("a_seq", "seq.notes", "a_synth", "synth.notes"), ("b_seq", "seq.notes", "b_synth", "synth.notes")]);
    assert_eq!(rig.links.iter().map(|l| (&l.home, l.ty, l.readonly)).collect::<Vec<_>>(), [(&Home::Route { index: 0 }, "event", None), (&Home::Route { index: 1 }, "event", None)]);
    assert!(rig.nodes[0].outputs.iter().any(|p| p.name == "seq.notes" && p.ty == "event"));
    let track = p.wire_view("a_synth").unwrap();
    assert_eq!(track.levels, ["rig", "track:a_synth"]);
    let stubs: Vec<(&str, &str, bool, &str, &Home)> = track.stubs.iter().map(|s| (track.nodes[s.node].id.as_str(), s.port.as_str(), s.input, s.other.as_str(), &s.home)).collect();
    // in the scene's link order: the strip into the sum first, the route after it
    assert_eq!(stubs, [("synth", "out", false, "sum", &Home::Compiled), ("synth", "notes", true, "a_seq:seq.notes", &Home::Route { index: 0 })]);
    let root = super::weave::rig_weave(&rig);
    let border = super::weave::rig_weave(&track);
    let route = root.threads[0].home.as_ref().unwrap();
    assert_eq!(route.path, "/route/0");
    assert_eq!(route.doc, format!("rig:{}", p.rig_subject));
    let authored_stub = border.threads.iter().find(|thread| thread.id == track.stubs[1].id.to_string()).unwrap();
    assert_eq!(authored_stub.home.as_ref(), Some(route));
    assert!(border.threads.iter().all(|thread| thread.id != track.stubs[0].id.to_string()));
    let module = p.wire_view("a_synth:synth").unwrap();
    assert_eq!(module.stubs.iter().map(|s| s.other.as_str()).collect::<Vec<_>>(), ["sum", "a_seq:seq.notes"], "another track's end by its rig-level leaf");
}

#[test]
fn a_silent_track_has_no_strip_and_no_outlet() {
    let b = bundle(TWO_PAIRS, "");
    let s = flat(&b);
    assert!(s.links.iter().all(|l| !(l.from.starts_with("a_seq_") || l.from.starts_with("b_seq_")) || l.to.ends_with(".notes")));
    let strips: Vec<&str> = s.links.iter().filter(|l| l.to.starts_with("mix")).map(|l| l.from.as_str()).collect();
    assert_eq!(strips, ["a_synth_synth.out", "b_synth_synth.out"], "the two synths share the strips, no gap for the silent tracks");
}

#[test]
fn a_rig_of_only_silent_tracks_flattens_with_nothing_to_sum() {
    let b = bundle("[rig]\nsubject = \"character.quiet\"\ntrack = [{ id = \"s\", instrument = \"seq\" }]", "");
    let s = flat(&b);
    assert!(s.nodes.iter().any(|n| n.id == "out") && s.nodes.iter().all(|n| !n.id.starts_with("mix")));
}

#[test]
fn a_cable_between_event_and_non_event_is_refused_with_a_sentence_at_the_port() {
    for (from, to, says) in [("a_seq:seq.notes", "a_synth:synth.volume", "'notes' is an event port and 'volume' is a control value"), ("a_synth:synth.out", "b_synth:synth.notes", "'out' is audio and 'notes' is an event port")] {
        let mut b = bundle(TWO_PAIRS, "");
        b.rig.routes[0].from = from.into();
        b.rig.routes[0].to = to.into();
        let e = format!("{:#}", b.rig.flatten(&lib_of(&b), None, None).unwrap_err());
        assert!(e.contains(says) && e.contains("an event cable joins two event ports"), "{e}");
    }
}

#[test]
fn an_event_cable_with_no_name_in_common_or_with_a_scale_is_refused() {
    let mut b = bundle(TWO_PAIRS, "");
    b.rig.routes[0].to = "a_synth:synth.cues".into();
    assert!(format!("{:#}", b.rig.flatten(&lib_of(&b), None, None).unwrap_err()).contains("it sends music.note and the input takes story.cue"));
    let mut b = bundle(TWO_PAIRS, "");
    b.rig.routes[0].scale = 0.5;
    assert!(format!("{:#}", b.rig.flatten(&lib_of(&b), None, None).unwrap_err()).contains("no scale or offset"));
}

#[test]
fn a_silent_instrument_must_have_something_to_send() {
    register();
    let i: Instrument = toml::from_str("id = \"quiet\"\nkind = \"pad\"\nnode = [{ id = \"o\", kind = \"osc\" }]").unwrap();
    assert!(i.check().unwrap_err().to_string().contains("nothing to send"));
    let i: Instrument = toml::from_str("id = \"ok\"\nkind = \"pad\"\nnode = [{ id = \"seq\", kind = \"module:ev_seq\" }]").unwrap();
    i.check().unwrap();
}

#[test]
fn a_world_node_on_a_silent_track_is_cabled_like_a_module_and_shows_its_filter() {
    let b = bundle(
        r#"
        [rig]
        subject = "character.keys"
        track = [{ id = "keys", instrument = "keys" }, { id = "synth", instrument = "synth" }]
        route = [{ from = "keys:midi.events", to = "synth:synth.notes" }]
        "#,
        r#"
        [[instrument]]
        id = "keys"
        kind = "pad"
        node = [{ id = "midi", kind = "world", source = "midi", listen = ["midi.note"] }]
        "#,
    );
    let w = b.play(None, None).unwrap().wiring().unwrap();
    assert_eq!(event_cables(&w), ["keys_midi.events → synth_synth.notes"]);
    let world = w.nodes.iter().find(|n| n.id == "keys_midi").unwrap();
    assert_eq!(world.kind, "world");
    let shown = world.world.as_ref().expect("the world node's source and filter");
    assert_eq!((shown.source, shown.listen.as_slice()), ("midi", &["midi.note".to_string()][..]));
    assert!(w.nodes.iter().all(|n| n.kind == "world" || n.world.is_none()));
}

/// #1213: a literal DMX address is not a universe address. The route finds the rig's DMX world spore by channel and
/// compiles to its `value` control port; the wiring carries the channel, the universe suggestion and the threshold.
#[test]
fn a_dmx_channel_route_compiles_to_the_dmx_spores_value_port() {
    let b = bundle(
        r#"
        [rig]
        subject = "character.dmxlamp"
        track = [{ id = "dmx", instrument = "dmx" }, { id = "synth", instrument = "synth" }]
        route = [{ from = "dmx:ch12", to = "synth:synth.volume" }]
        "#,
        r#"
        [[instrument]]
        id = "dmx"
        kind = "pad"
        node = [{ id = "dmx", kind = "world", source = "dmx", channel = 12, universe = 2, threshold = 128, listen = ["dmx.cross"] }]
        "#,
    );
    let scene = flat(&b);
    assert!(scene.links.iter().any(|l| l.from == "dmx_dmx.value" && l.to == "synth_synth.volume"), "{:?}", scene.links);
    let w = b.play(None, None).unwrap().wiring().unwrap();
    let world = w.nodes.iter().find(|n| n.id == "dmx_dmx").unwrap().world.as_ref().unwrap();
    assert_eq!((world.source, world.dmx_channel, world.universe, world.threshold), ("dmx", Some(12), Some(2), Some(128)));
    assert_eq!(world.listen, ["dmx.cross"]);
}

#[test]
fn a_bad_world_node_is_refused_when_the_rig_is_played() {
    let b = bundle(
        "[rig]\nsubject = \"character.bad\"\ntrack = [{ id = \"k\", instrument = \"k\" }]",
        "[[instrument]]\nid = \"k\"\nkind = \"pad\"\nnode = [{ id = \"w\", kind = \"world\", source = \"carrier_bag\", listen = [\"x.y\"] }]",
    );
    let e = format!("{:#}", b.rig.flatten(&lib_of(&b), None, None).unwrap_err());
    assert!(e.contains("unknown source 'carrier_bag'"), "{e}");
}

/// #432: a far world node names another place (here a deck): the rig builds and plays, the node is drawn with its
/// address, the wiring and the validator list that it plays only while that deck is in the session (a warning, not a
/// refusal; the link carries the events, far.rs #442). Naming the rig itself is a cable's job.
#[test]
fn a_far_world_node_is_accepted_silent_and_listed() {
    let b = bundle(
        r#"
        [rig]
        subject = "character.keys"
        track = [{ id = "far", instrument = "far" }, { id = "synth", instrument = "synth" }]
        route = [{ from = "far:in.events", to = "synth:synth.notes" }]
        "#,
        r#"
        [[instrument]]
        id = "far"
        kind = "pad"
        node = [{ id = "in", kind = "world", source = "far", address = "/deck:left/scene:nave/character:catpope/analog:seq.notes", listen = ["music.note"] }]
        "#,
    );
    let w = b.play(None, None).unwrap().wiring().unwrap();
    assert_eq!(event_cables(&w), ["far_in.events → synth_synth.notes"]);
    let world = w.nodes.iter().find(|n| n.id == "far_in").unwrap().world.as_ref().unwrap();
    assert_eq!((world.source, world.address.as_deref()), ("far", Some("/deck:left/scene:nave/character:catpope/analog:seq.notes")));
    assert_eq!(w.problems.len(), 1, "{:?}", w.problems);
    assert_eq!(w.problems[0].at, "world node 'far_in'");
    assert!(w.problems[0].says.contains("over the relay") && w.problems[0].says.contains("#442"), "{}", w.problems[0]);
    // the validator: no problem, one warning naming the node and its track
    let request = super::validate::Request {
        kind: "rigs".into(),
        id: b.rig.subject.clone(),
        document: serde_json::to_value(&b.rig).unwrap(),
        instruments: b.instruments.iter().map(|i| serde_json::to_value(i).unwrap()).collect(),
        presets: vec![],
        modules: [SEQ, SYNTH].iter().map(|j| serde_json::from_str(j).unwrap()).collect(),
        ..Default::default()
    };
    let a = request.answer().unwrap();
    assert_eq!(a.problems, Vec::<String>::new());
    assert_eq!(a.warnings.len(), 1, "{:?}", a.warnings);
    assert!(a.warnings[0].contains("world node 'in' (track far)") && a.warnings[0].contains("over the relay"), "{:?}", a.warnings);
    // the rig's own place is the rig itself: inside it a cable joins the ports
    let mut own = b.clone();
    own.instruments[2].nodes[0].params.insert("address".into(), toml::Value::String("character:keys/synth:synth.notes".into()));
    let e = format!("{:#}", own.rig.check(&lib_of(&own)).unwrap_err());
    assert!(e.contains("world node 'in' (track far)") && e.contains("names this rig itself"), "{e}");
}

/// an instrument without `out` is a document like any, in JSON too (#430)
#[test]
fn an_instrument_without_out_is_a_document_like_any() {
    let i: Instrument = serde_json::from_str(r#"{"id":"q","kind":"pad","node":[{"id":"s","kind":"module:ev_seq"}]}"#).unwrap();
    assert_eq!(i.out, None);
    assert!(!serde_json::to_string(&i).unwrap().contains("\"out\""), "no `out` key");
}

#[test]
fn spore_cut_removes_only_the_selected_cable_and_connect_checks_the_candidate() {
    use protocol::spore_network::{End, Signal};
    let mut bundle = bundle(TWO_PAIRS, "");
    bundle.rig.routes[1].to = bundle.rig.routes[0].to.clone();
    let root = super::weave::rig_weave(&bundle.play(None, None).unwrap().wire_view("").unwrap());
    let second = root.threads.iter().filter(|thread| thread.signal == Signal::Event).nth(1).unwrap();
    let cut = bundle.cut_spore_wire("", second).unwrap();
    assert_eq!(cut.rig.routes, bundle.rig.routes[..1]);
    assert!(cut.cut_spore_wire("", second).is_err());
    assert!(cut.connect_spore_wire("", &second.from, &End { spore: second.to.spore.clone(), port: "missing".into() }).is_err());
    let restored = cut.connect_spore_wire("", &second.from, &second.to).unwrap();
    assert_eq!(restored.rig.routes, bundle.rig.routes);
}

#[test]
fn spore_reconnect_is_atomic() {
    use protocol::spore_network::{End, Signal};
    let bundle = bundle(TWO_PAIRS, "");
    let original = bundle.rig.routes.clone();
    let root = super::weave::rig_weave(&bundle.play(None, None).unwrap().wire_view("").unwrap());
    let selected = root.threads.iter().filter(|thread| thread.signal == Signal::Event).nth(1).unwrap();
    let moved = bundle.reconnect_spore_wire("", selected, &root.threads[0].to).unwrap();
    assert_eq!(moved.rig.routes[0], original[0]);
    assert_eq!(moved.rig.routes[1].from, original[1].from);
    assert_eq!(moved.rig.routes[1].to, original[0].to);
    assert_eq!(moved.rig.routes[1].scale, original[1].scale);
    assert!(moved.reconnect_spore_wire("", selected, &root.threads[0].to).is_err());
    let bad = End { spore: selected.to.spore.clone(), port: "missing".into() };
    assert!(bundle.reconnect_spore_wire("", selected, &bad).is_err());
    assert_eq!(bundle.rig.routes, original);
}

#[test]
fn track_boundary_hides_internal_event_cables() {
    register();
    let mut rig: Bundle = toml::from_str(r#"
        [rig]
        subject = "character.two"
        track = [{id="both", instrument="pair"}]
        [[instrument]]
        id="pair"
        kind="pad"
        out="synth.out"
        node=[{id="seq",kind="module:ev_seq"},{id="synth",kind="module:ev_synth"}]
        link=[{from="seq.notes",to="synth.notes"}]
    "#).unwrap();
    let projected = |b: &Bundle| b.play(None,None).unwrap().wire_view("").unwrap().nodes.into_iter().find(|n| n.id=="both").unwrap();
    let track = projected(&rig);
    assert!(!track.inputs.iter().chain(&track.outputs).any(|p| p.ty=="event"));
    rig.instruments[0].expose.push(super::instrument::Expose { path:"seq.notes".into(), range:None,label:Default::default() });
    let track = projected(&rig);
    assert!(track.outputs.iter().any(|p|p.name=="seq.notes"));
    assert!(!track.inputs.iter().any(|p|p.name=="synth.notes"));
}

#[test]
fn unfolded_group_outlet_and_move_round_trip_in_the_rig_home() {
    use protocol::spore_network::{Direction, End, Point};
    use protocol::spore_text::Language;
    let mut bundle = bundle(TWO_PAIRS, "");
    let instrument = bundle.instruments.iter_mut().find(|doc| doc.id == "seq").unwrap();
    let mut second = instrument.nodes[0].clone();
    second.id = "second".into();
    instrument.nodes.push(second);
    let mut exposure = instrument.expose[0].clone();
    exposure.path = "second.notes".into();
    instrument.expose.push(exposure);
    let bundle = bundle.group_spores("a_seq", &["seq".into(), "second".into()]).unwrap();
    let parent = bundle.spores("a_seq").unwrap();
    let original = parent.stubs.iter().find(|stub| stub.side == Direction::Out && stub.far.as_deref() == Some("a_synth:synth.notes")).unwrap();
    let from = End { spore: "second".into(), port: "notes".into() };
    let connect = |bundle: &Bundle, group, end, thread| {
        bundle.connect_group_outlet("a_seq", group, end, thread, Language::English)
    };
    assert!(connect(&bundle, "group-1", &from, "unresolved").is_err());
    assert!(connect(&bundle, "other-group", &from, &original.thread).is_err());
    let duplicate = End { spore: "seq".into(), port: "notes".into() };
    assert!(connect(&bundle, "group-1", &duplicate, &original.thread).is_err());
    assert!(bundle.move_spore_in_group("b_seq", "group-1", "second", Point { x: 1.0, y: 1.0 }).is_err());

    let next = connect(&bundle, "group-1", &from, &original.thread).unwrap();
    assert_eq!(next.instruments, bundle.instruments);
    assert_eq!(&next.rig.routes[..bundle.rig.routes.len()], bundle.rig.routes.as_slice());
    let added = next.rig.routes.last().unwrap();
    assert_eq!((&*added.from, &*added.to), ("a_seq:second.notes", "a_synth:synth.notes"));
    assert_eq!(next.play(None, None).unwrap().wiring().unwrap().links.iter().filter(|link| link.ty == "event").count(), 3);

    let point = Point { x: 18.0, y: 4.0 };
    let next = next.move_spore_in_group("a_seq", "group-1", "second", point.clone()).unwrap();
    let reload: Bundle = serde_json::from_str(&serde_json::to_string(&next).unwrap()).unwrap();
    let inside = reload.spores("group:group-1").unwrap();
    assert_eq!(inside.canvas.unwrap().placed.unwrap()["second"], point);
    let folded = reload.spores("a_seq").unwrap();
    let made = folded.threads.iter().find(|edge| edge.home.as_ref().is_some_and(|home|
        home.doc == "rig:character.two" && home.path == "/route/2")).unwrap();
    assert_eq!(made.from.spore, "group-1");
    assert_ne!(made.from.port, parent.threads.iter().find(|edge| edge.id == original.thread).unwrap().from.port);
}

/// #1159: a far world node's `value` output takes a rig route into a control input like any source – the authored
/// depth (scale/offset) rides the flattened link, and the route survives a save/reopen unchanged
#[test]
fn a_remote_control_binds_through_an_authored_route() {
    const FAR: &str = "/deck:left/scene:nave/character:bellissimo/cross:lfo.out";
    let rig = r#"[rig]
        subject = "character.remote"
        track = [{ id = "cross", instrument = "seq" }, { id = "vox", instrument = "synth" }]
        route = [{ from = "cross:far.value", to = "vox:synth.volume", scale = 0.5, offset = -0.1 }]
    "#;
    let instruments = r#"
        [[instrument]]
        id = "seq"
        kind = "pad"
        node = [{ id = "seq", kind = "module:ev_seq" }, { id = "far", kind = "world", source = "far", address = "/deck:left/scene:nave/character:bellissimo/cross:lfo.out" }]
        [[instrument]]
        id = "synth"
        kind = "pad"
        out = "synth.out"
        node = [{ id = "synth", kind = "module:ev_synth" }]
    "#;
    register();
    let b: Bundle = toml::from_str(&format!("{rig}\n{instruments}")).unwrap();
    b.rig.check(&lib_of(&b)).unwrap();
    assert_eq!(
        b.rig.far_world_nodes(&lib_of(&b)).iter().map(|(t, n, a)| (t.as_str(), n.as_str(), a.to_string())).collect::<Vec<_>>(),
        [("cross", "far", FAR.to_string())]
    );
    // flattened: one control link of the authored depth from the far node's `value` output into the synth's input
    let s = flat(&b);
    let links: Vec<(&str, &str, f32, f32)> = s.links.iter().map(|l| (l.from.as_str(), l.to.as_str(), l.scale, l.offset)).collect();
    assert!(links.contains(&("cross_far.value", "vox_synth.volume", 0.5, -0.1)), "{links:?}");
    let g = crate::graph::Graph::build(&s).unwrap();
    let link = g.links.iter().find(|l| l.ty == crate::graph::PortType::Control && g.nodes[l.from.0].id == "cross_far").unwrap();
    assert_eq!((g.nodes[link.to.0].id.as_str(), g.nodes[link.to.0].kind.inputs()[link.to.1].name), ("vox_synth", "volume"));
    // save and reopen: the authored binding comes back unchanged
    let reopened: super::Rig = toml::from_str(&toml::to_string(&b.rig).unwrap()).unwrap();
    assert_eq!(reopened.routes, b.rig.routes);
    assert_eq!((reopened.routes[0].scale, reopened.routes[0].offset), (0.5, -0.1));
}
