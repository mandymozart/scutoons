use super::*;
use crate::graph::Graph;
use crate::scene::Scene;

/// A test set in TOML – how the core set would ship in the image: the cathedral's choir voice (seq → fm, an LFO on its
/// index), and the incense (#210's object sound).
const SET: &str = r#"
[[instrument]]
id = "choir"
kind = "voice"
out = "voice"
node = [
  { id = "seq", kind = "seq", notes = [62, 65, 69], rate = 1.0 },
  { id = "voice", kind = "fm", ratio = 1.5, index = 2.0, gain = 0.16 },
  { id = "sway", kind = "lfo", rate = 0.07, depth = 0.6 },
]
link = [
  { from = "seq.cv", to = "voice.cv" },
  { from = "sway", to = "voice.index", scale = 2.0, offset = 1.0 },
]
expose = [{ path = "voice.ratio", label = { en = "FM ratio" } }, { path = "voice.gain" }, { path = "sway.rate" }]

[[instrument]]
id = "incense"
kind = "texture"
out = "hiss"
node = [{ id = "hiss", kind = "noise", cutoff = 1800.0, gain = 0.0 }]

[[preset]]
id = "choir.base"
instrument = "choir"
tags = ["cathedral"]
values = { "voice.ratio" = 1.5, "voice.gain" = 0.16 }

[[preset]]
id = "choir.bright"
instrument = "choir"
parent = "choir.base"
values = { "voice.ratio" = 3.0 }
mapping = [{ source = "face:jawOpen", target = "voice.gain" }]

[[preset]]
id = "choir.bright.free"
instrument = "choir"
parent = "choir.bright"
unlink = ["voice.index"]
values = { "voice.index" = 5.0 }

[[preset]]
id = "choir.sad"
instrument = "choir"
parent = "choir.base"
values = { "voice.ratio" = 0.5, "sway.rate" = 0.02 }

[[preset]]
id = "incense.base"
instrument = "incense"
values = { "hiss.cutoff" = 900.0, "hiss.gain" = 0.05 }

[rig]
subject = "character.catpope"
track = [
  { id = "voice", instrument = "choir", preset = "choir.base" },
  { id = "air", instrument = "incense", preset = "incense.base", gain = 0.5 },
]
route = [{ from = "voice:sway.out", to = "being:glow", scale = 0.5 }]
[rig.personas.vespers]
values = { "air:hiss.gain" = 0.1 }
[rig.moods.sad]
presets = { voice = "choir.sad" }
values = { "air:hiss.cutoff" = 400.0 }
[rig.moods.happy]
presets = { voice = "choir.bright" }
"#;

fn bundle() -> Bundle {
    toml::from_str(SET).unwrap()
}

fn set() -> (Library, Rig) {
    let b = bundle();
    (b.library(), b.rig)
}

fn node<'g>(g: &'g Graph, id: &str) -> &'g crate::graph::Node {
    g.nodes.iter().find(|n| n.id == id).unwrap()
}

#[test]
fn apply_report_builtin_values_stay_raw_and_ignore_expose_narrowing() {
    let mut b = bundle();
    let spec = crate::params::spec(crate::graph::Kind::Fm, "ratio");
    let requested = spec.max * 2.0;
    b.presets.iter_mut().find(|p| p.id == "choir.base").unwrap().values.insert("voice.ratio".into(), requested);
    b.instruments.iter_mut().find(|i| i.id == "choir").unwrap().expose[0].range = Some([1.0, 2.0]);
    let played = b.play_with(None, None, &BTreeMap::new()).unwrap();
    assert_eq!(played.report, [ApplyEntry {
        track: Some("voice".into()), path: "voice.ratio".into(), requested,
        reason: ApplyReason::OutOfRange, used: Some(AppliedValue::Scalar { value: requested }),
        bounds: Some([spec.min, spec.max]),
    }]);
    let scene = Scene::parse(&played.scene).unwrap();
    assert_eq!(param(&scene, "voice_voice.ratio"), Some(f64::from(requested)));
    assert_eq!(node(&Graph::build(&scene).unwrap(), "voice_voice").f32("ratio", 0.0), requested);
    let path = played.report[0].knob_path().unwrap();
    assert_eq!(path, "voice_voice.ratio");
    assert_eq!(played.knobs.iter().find(|k| k.path == path).unwrap().value, requested);
    let mut global = played.report[0].clone();
    global.track = None;
    assert_eq!(global.knob_path(), None);
    let valid = b.play_with(None, Some("sad"), &BTreeMap::new()).unwrap();
    assert!(valid.report.is_empty(), "the selected mood overrides the base preset");
    b.rig.moods.get_mut("sad").unwrap().values.insert("voice:voice.ratio".into(), requested);
    assert_eq!(b.play_with(None, Some("sad"), &BTreeMap::new()).unwrap().report[0].requested, requested);
}

#[test]
fn apply_report_module_parameters_use_the_host_acceptance() {
    let mut b = bundle();
    b.rig.personas.clear();
    b.rig.moods.clear();
    let desc: deck_catalog::Descriptor = serde_json::from_value(serde_json::json!({
        "name": "apply_report_1164", "abi": 2, "domain": "audio",
        "ports": [{ "name": "out", "dir": "out", "type": "audio", "channels": 2 }],
        "params": [
            { "name": "cutoff", "min": 0.0, "max": 10000.0, "default": 1800.0 },
            { "name": "gain", "min": 0.0, "max": 1.0, "default": 0.0 }
        ]
    })).unwrap();
    b.instruments.iter_mut().find(|i| i.id == "incense").unwrap().nodes[0].kind = format!("module:{}", desc.name);
    b.presets.iter_mut().find(|p| p.id == "incense.base").unwrap().values.insert("hiss.gain".into(), 3.0);
    b.modules.push(desc.clone());
    let played = b.play_with(None, None, &BTreeMap::new()).unwrap();
    let p = desc.params.iter().find(|p| p.name == "gain").unwrap();
    let mut table = [p.default.unwrap()];
    deck_module::params::write(&mut table, &mut [0], &[deck_module::params::ParamInfo {
        min: p.min, max: p.max, default: p.default.unwrap(),
    }], 0, 3.0);
    assert_eq!(played.report, [ApplyEntry {
        track: Some("air".into()), path: "hiss.gain".into(), requested: 3.0,
        reason: ApplyReason::OutOfRange, used: Some(AppliedValue::Scalar { value: table[0] }),
        bounds: Some([p.min, p.max]),
    }]);
    assert_eq!(table[0], 1.0);
    assert_eq!(param(&Scene::parse(&played.scene).unwrap(), "air_hiss.gain"), Some(3.0));
}

#[test]
fn apply_report_policy_owned_values_name_the_real_output() {
    let b = policy::tests::code_catpope();
    let chosen = BTreeMap::from([("voice".into(), "cathedral_voice.low".into())]);
    let played = b.play_with(None, None, &chosen).unwrap();
    let lib = b.library();
    let warnings = b.rig.warnings(&lib).unwrap();
    for entry in &played.report {
        assert_eq!(entry.reason, ApplyReason::PolicyOwned);
        let target = b.rig.targets(&lib).unwrap().into_iter().find(|t| {
            t.owns() && Some(&t.track) == entry.track.as_ref() && t.member == policy::Member::Input(entry.path.clone())
        }).unwrap();
        assert_eq!(entry.used, Some(AppliedValue::PolicyOutput { path: format!("policy.{}", target.output) }));
        assert!(warnings.iter().any(|w| w.contains(&entry.path) && w.contains(&target.path) && w.contains("dropped")));
        let (_, port) = address::node_port(&entry.path);
        let track = entry.track.as_ref().unwrap();
        let (n, _) = address::node_port(&entry.path);
        let graph = Graph::build(&Scene::parse(&played.scene).unwrap()).unwrap();
        let to = graph.nodes.iter().position(|n2| n2.id == format!("{track}_{n}")).unwrap();
        let input = graph.nodes[to].kind.input(port).unwrap();
        assert!(graph.links.iter().any(|l| l.to == (to, input) && graph.nodes[l.from.0].id == "policy"));
    }
    assert!(played.report.iter().any(|e| e.path == "voice.index"));
}

#[test]
fn apply_report_rig_load_preserves_missing_keys_and_plays_survivors() {
    let mut b = bundle();
    b.rig.tracks.iter_mut().find(|t| t.id == "air").unwrap().preset = None;
    let p = RigPreset::of_values(&b.rig.subject, "lost", BTreeMap::from([
        ("gone:hiss.gain".into(), 0.2), ("air:gone.gain".into(), 0.3), ("air:hiss.gain".into(), 0.1),
    ]), &[]);
    let (loaded, report) = p.load_report(&b);
    let (legacy, missing) = p.load(&b);
    assert_eq!(loaded, legacy);
    assert_eq!(missing, ["air:gone.gain", "gone:hiss.gain"]);
    assert_eq!(report.len(), 2);
    for entry in report {
        assert_eq!(entry.reason, ApplyReason::Missing);
        assert!(entry.used.is_none() && entry.bounds.is_none());
        assert!(missing.contains(&format!("{}:{}", entry.track.unwrap(), entry.path)));
    }
    let played = loaded.play_with(None, None, &BTreeMap::new()).unwrap();
    assert!(played.report.is_empty());
    assert_eq!(param(&Scene::parse(&played.scene).unwrap(), "air_hiss.gain"), Some(f64::from(0.1f32)));
}

#[test]
fn apply_report_valid_presets_have_no_wire_change_and_invalid_values_still_fail() {
    let b = bundle();
    let played = b.play_with(None, None, &BTreeMap::new()).unwrap();
    assert!(played.report.is_empty());
    let json = serde_json::to_value(&played).unwrap();
    assert!(json.get("report").is_none());
    assert_eq!(serde_json::to_string(&played).unwrap(), Bundle::play_json(&serde_json::to_string(&b).unwrap(), "", "").unwrap());
    for (path, value) in [("unknown.gain", 1.0), ("voice.ratio", f32::NAN), ("voice.index", 1.0)] {
        let mut bad = b.clone();
        bad.presets.iter_mut().find(|p| p.id == "choir.base").unwrap().values.insert(path.into(), value);
        assert!(bad.play_with(None, None, &BTreeMap::new()).is_err(), "{path} remains refused");
    }
}

/// #1164, C2: a member's layers – a rig preset's values, then the holder's numbers – play over the variants through the
/// same per-value check the rig's own values meet: an input the policy owns is dropped with `PolicyOwned`, a control
/// the rig lost (or one a link feeds) reports `Missing` – a holder's number naming no node refuses, a rig preset's
/// only reports – and a module's value takes the module's acceptance. `Missing` never writes a zero.
#[test]
fn member_layers_play_through_the_same_check() {
    let (lib, rig) = set();
    let member = |preset: &[(&str, f32)], values: &[(&str, f32)]| MemberLayers {
        preset: preset.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
        values: values.iter().map(|(k, v)| (k.to_string(), *v)).collect(),
    };
    let flat = |rig: &Rig, member: &MemberLayers, mood| rig.flattened(&lib, None, mood, &BTreeMap::new(), member).unwrap();
    // the order: the holder's number over the rig preset's value over the variant's over the track preset's
    let m = member(&[("air:hiss.cutoff", 500.0)], &[("air:hiss.cutoff", 700.0)]);
    assert_eq!(param(&flat(&rig, &m, Some("sad")).scene, "air_hiss.cutoff"), Some(f64::from(700f32)), "the number wins");
    let m = member(&[("air:hiss.cutoff", 500.0)], &[]);
    assert_eq!(param(&flat(&rig, &m, Some("sad")).scene, "air_hiss.cutoff"), Some(f64::from(500f32)), "the rig preset's over the mood's 400");
    assert_eq!(param(&flat(&rig, &MemberLayers::default(), Some("sad")).scene, "air_hiss.cutoff"), Some(f64::from(400f32)), "the mood's over the preset's");
    // Missing: a key naming a control the rig lost (node or port), one a link feeds, or a track that is not the rig's;
    // a holder's number naming no node refuses with the wording the post-flatten writes gave
    let m = member(&[("air:hiss.lost", 1.0), ("air:gone.gain", 1.0), ("gone:x.y", 1.0)], &[("voice:voice.index", 5.0), ("air:hiss.gain", 0.2)]);
    let f = flat(&rig, &m, None);
    let missing: Vec<String> = f.report.iter().filter(|e| e.reason == ApplyReason::Missing).map(|e| format!("{}:{}", e.track.as_deref().unwrap(), e.path)).collect();
    assert_eq!(missing, ["voice:voice.index", "air:gone.gain", "air:hiss.lost", "gone:x.y"], "linked, lost-node, lost-port and no-track keys");
    assert!(f.report.iter().all(|e| e.used.is_none() || e.reason != ApplyReason::Missing));
    assert_eq!(param(&f.scene, "air_hiss.gain"), Some(f64::from(0.2f32)), "the in-range number plays");
    assert_eq!(param(&f.scene, "voice_voice.index"), Some(2.0), "the linked input keeps what plays it, never a member zero");
    let e = flat_err(&rig, &member(&[], &[("air:gone.gain", 1.0)]), &lib);
    assert_eq!(e, "value 'air:gone.gain' names no node of the rig character.catpope");
    let mut muted = rig.clone();
    muted.tracks.iter_mut().find(|t| t.id == "air").unwrap().mute = true;
    assert_eq!(flat_err(&muted, &member(&[], &[("air:hiss.gain", 1.0)]), &lib), "value 'air:hiss.gain' names a muted track of the rig character.catpope");
    // a code rig's owned input: the member's value is dropped with `PolicyOwned`, never played
    let b = policy::tests::code_catpope();
    let lib = b.library();
    let m = member(&[], &[("voice:voice.index", 4.0)]);
    let f = b.rig.flattened(&lib, None, None, &BTreeMap::new(), &m).unwrap();
    let e = f.report.iter().find(|e| e.path == "voice.index").unwrap();
    assert_eq!((e.requested, e.reason, e.used.clone()), (4.0, ApplyReason::PolicyOwned, Some(AppliedValue::PolicyOutput { path: "policy.voice_index".into() })));
    // a module's parameter takes the module's own acceptance, the scene plays the accepted value
    let mut mb = bundle();
    mb.rig.personas.clear();
    mb.rig.moods.clear();
    let desc: deck_catalog::Descriptor = serde_json::from_value(serde_json::json!({
        "name": "member_layers_1164", "abi": 2, "domain": "audio",
        "ports": [{ "name": "out", "dir": "out", "type": "audio", "channels": 2 }],
        "params": [
            { "name": "cutoff", "min": 0.0, "max": 10000.0, "default": 1800.0 },
            { "name": "gain", "min": 0.0, "max": 1.0, "default": 0.0 }
        ]
    })).unwrap();
    mb.instruments.iter_mut().find(|i| i.id == "incense").unwrap().nodes[0].kind = format!("module:{}", desc.name);
    mb.modules.push(desc);
    let lib = mb.library();
    let m = member(&[], &[("air:hiss.gain", 3.0)]);
    let f = mb.rig.flattened(&lib, None, None, &BTreeMap::new(), &m).unwrap();
    let e = f.report.iter().find(|e| e.path == "hiss.gain").unwrap();
    assert_eq!(e.reason, ApplyReason::OutOfRange);
    assert_eq!(e.used, Some(AppliedValue::Scalar { value: 1.0 }), "the module's acceptance clamps");
    assert_eq!(param(&f.scene, "air_hiss.gain"), Some(3.0), "the scene still plays the written value (the deck's reads the report)");
}

fn flat_err(rig: &Rig, member: &MemberLayers, lib: &Library) -> String {
    format!("{:#}", rig.flattened(lib, None, None, &BTreeMap::new(), member).unwrap_err())
}

#[test]
fn instruments_check_as_graphs() {
    let (lib, _) = set();
    for i in lib.instruments.values() {
        i.check().unwrap();
    }
    let mut bad = lib.instrument("incense").unwrap().clone();
    bad.nodes.push(toml::from_str("id = \"out\"\nkind = \"audio_out\"").unwrap());
    assert!(bad.check().unwrap_err().to_string().contains("belongs to the scene"));
    let mut bad = lib.instrument("choir").unwrap().clone();
    bad.out = Some("sway".into());
    assert!(bad.check().unwrap_err().to_string().contains("not an audio output"));
    bad.out = Some("voice".into());
    bad.expose.push(Expose { path: "voice.cv".into(), label: Text::new(), range: None });
    assert!(bad.check().unwrap_err().to_string().contains("not a control input"));
}

#[test]
fn lineage_runs_root_first_and_folds_to_the_leaf() {
    let (lib, _) = set();
    let ids: Vec<&str> = lib.presets.lineage("choir.bright.free").unwrap().iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["choir.base", "choir.bright", "choir.bright.free"]);
    let r = lib.presets.resolve("choir.bright.free").unwrap();
    assert_eq!(r.values["voice.ratio"], 3.0, "the child's value wins");
    assert_eq!(r.values["voice.gain"], 0.16, "the root's value is inherited");
    assert_eq!(r.values["voice.index"], 5.0);
    assert!(r.unlink.contains("voice.index"));
    assert_eq!(r.mappings.len(), 1, "the parent's mapping is inherited");
}

#[test]
fn lineage_refuses_loops_strangers_and_orphans() {
    let (lib, _) = set();
    let mut book = lib.presets.clone();
    book.presets.get_mut("choir.base").unwrap().parent = Some("choir.bright".into());
    assert!(book.lineage("choir.bright").unwrap_err().to_string().contains("loops"));
    let mut book = lib.presets.clone();
    book.presets.get_mut("choir.base").unwrap().parent = Some("incense.base".into());
    assert!(book.lineage("choir.bright").unwrap_err().to_string().contains("another instrument"));
    let mut book = lib.presets.clone();
    book.presets.get_mut("choir.base").unwrap().parent = Some("gone".into());
    assert_eq!(format!("{:#}", book.lineage("choir.bright").unwrap_err()), "preset choir.base: unknown preset \"gone\" (its parent)");
}

#[test]
fn a_preset_patches_the_graph() {
    let (lib, _) = set();
    let choir = lib.instrument("choir").unwrap();
    let patch = choir.patch(&lib.presets.resolve("choir.bright").unwrap()).unwrap();
    let g = patch.graph().unwrap();
    assert_eq!(node(&g, "voice").f32("ratio", 0.0), 3.0);
    assert_eq!(node(&g, "voice").f32("gain", 0.0), 0.16);
    assert_eq!(g.links.len(), 2, "no routing change");
    assert_eq!(patch.mappings[0].source, "face:jawOpen");
    // unlinking the LFO frees the index for a value
    let free = choir.patch(&lib.presets.resolve("choir.bright.free").unwrap()).unwrap();
    assert_eq!(free.links.len(), 1);
    assert_eq!(free.value("voice.index"), Some(5.0));
    // the instrument itself is untouched
    assert_eq!(choir.nodes[1].params["ratio"].as_float(), Some(1.5));
}

#[test]
fn a_preset_cannot_set_a_linked_input_or_a_missing_one() {
    let (lib, _) = set();
    let choir = lib.instrument("choir").unwrap();
    let mut r = Resolved::bare("choir");
    r.values.insert("voice.index".into(), 4.0);
    assert!(choir.patch(&r).unwrap_err().to_string().contains("is linked"));
    let mut r = Resolved::bare("choir");
    r.values.insert("voice.wobble".into(), 1.0);
    assert!(choir.patch(&r).is_err());
    assert!(choir.patch(&Resolved::bare("incense")).unwrap_err().to_string().contains("applied to"));
}

#[test]
fn an_added_link_replaces_the_inputs_link() {
    let (lib, _) = set();
    let choir = lib.instrument("choir").unwrap();
    let mut r = Resolved::bare("choir");
    let l: crate::scene::LinkDef = toml::from_str("from = \"sway\"\nto = \"voice.ratio\"").unwrap();
    r.links.insert("voice.ratio".into(), l);
    r.unlink.insert("voice.index".into());
    let g = choir.patch(&r).unwrap().graph().unwrap();
    assert_eq!(g.links.len(), 2, "seq → cv stays, sway moved from the index to the ratio");
}

#[test]
fn a_mood_switches_presets_and_values() {
    let (lib, rig) = set();
    rig.check(&lib).unwrap();
    let base = rig.play(&lib, None, None).unwrap();
    assert_eq!(base.len(), 2);
    assert_eq!(base[0].preset.as_deref(), Some("choir.base"));
    assert_eq!(base[0].patch.value("voice.ratio"), Some(1.5));
    assert_eq!(base[1].patch.value("hiss.cutoff"), Some(900.0));

    let sad = rig.play(&lib, None, Some("sad")).unwrap();
    assert_eq!(sad[0].preset.as_deref(), Some("choir.sad"));
    assert_eq!(sad[0].patch.value("voice.ratio"), Some(0.5));
    assert_eq!(sad[0].patch.value("voice.gain"), Some(0.16), "folded through choir.base");
    assert_eq!(sad[1].patch.value("hiss.cutoff"), Some(400.0), "the mood's single value");

    // a mood the rig doesn't name plays the defaults
    assert_eq!(rig.play(&lib, None, Some("dizzy")).unwrap(), base);
}

#[test]
fn the_mood_goes_over_the_persona() {
    let (lib, mut rig) = set();
    rig.personas.get_mut("vespers").unwrap().values.insert("air:hiss.cutoff".into(), 2000.0);
    let v = rig.play(&lib, Some("vespers"), None).unwrap();
    assert_eq!(v[1].patch.value("hiss.gain"), Some(0.1));
    assert_eq!(v[1].patch.value("hiss.cutoff"), Some(2000.0));
    let vs = rig.play(&lib, Some("vespers"), Some("sad")).unwrap();
    assert_eq!(vs[1].patch.value("hiss.gain"), Some(0.1), "the persona's value stays");
    assert_eq!(vs[1].patch.value("hiss.cutoff"), Some(400.0), "the mood's wins");
    rig.tracks[1].mute = true;
    assert_eq!(rig.play(&lib, None, None).unwrap().len(), 1, "a muted track isn't built");
}

#[test]
fn a_rig_naming_the_wrong_things_is_refused() {
    let (lib, rig) = set();
    let mut r = rig.clone();
    r.tracks[0].preset = Some("incense.base".into());
    assert!(r.check(&lib).unwrap_err().to_string().contains("is for 'incense'"));
    let mut r = rig.clone();
    r.moods.get_mut("sad").unwrap().presets.insert("drums".into(), "choir.sad".into());
    assert!(format!("{:#}", r.check(&lib).unwrap_err()).contains("no track 'drums'"));
    let mut r = rig.clone();
    r.routes[0].to = "glow".into();
    assert!(r.check(&lib).is_err());
}

/// #1226 U6: a carrier's route reaches a port of a rig it carries, at one of its body's spots; a spot it does not carry,
/// and a place that names no part port, are refused
#[test]
fn a_route_into_a_carried_part_names_its_spot() {
    let (lib, mut r) = set();
    r.body = Some(crate::rig::body::Body { model: "characters/takeyari-drum/takeyari-drum-regular.glb".into(), height: Some(1.0), pores: Vec::new() });
    r.attached = vec![crate::rig::body::Attached { rig: "rig:item.bell".into(), spot: "bottom".into() }];
    r.routes.push(super::Route { from: "voice:voice.out".into(), to: "spot:bottom/voice:voice.cv".into(), scale: 1.0, offset: 0.0 });
    r.routes.push(super::Route { from: "spot:bottom/voice:voice.out".into(), to: "being:glow".into(), scale: 0.5, offset: 0.0 });
    r.check(&lib).unwrap();
    r.routes.last_mut().unwrap().from = "spot:top/voice:voice.out".into();
    let e = r.check(&lib).unwrap_err().to_string();
    assert!(e.contains("no rig is carried at 'top'"), "{e}");
    r.routes.last_mut().unwrap().from = "spot:bottom/being:glow".into();
    let e = r.check(&lib).unwrap_err().to_string();
    assert!(e.contains("a route into a part is spot:<spot>/<track>:<node>.<port>"), "{e}");
}

/// #432: every problem is listed at its route or variant, not the first alone; a rig's cable stays relative – an
/// absolute address on it is refused and told where it belongs
#[test]
fn a_rig_lists_every_problem_at_its_cable() {
    let (lib, rig) = set();
    let mut r = rig.clone();
    r.routes.push(super::Route { from: "voice:voice.out".into(), to: "nobody:x.y".into(), scale: 1.0, offset: 0.0 });
    r.routes.push(super::Route { from: "/deck:left/scene:nave/character:x/voice:voice.out".into(), to: "being:glow".into(), scale: 1.0, offset: 0.0 });
    r.routes.push(super::Route { from: "voice:@gain".into(), to: "being:glow".into(), scale: 1.0, offset: 0.0 });
    r.moods.get_mut("sad").unwrap().values.insert("air:hiss.nope".into(), 1.0);
    let e = r.check(&lib).unwrap_err();
    let listed = crate::problem::listed(&e);
    let ats: Vec<&str> = listed.iter().map(|p| p.at.as_str()).collect();
    assert_eq!(
        ats,
        ["mood sad", "route voice:voice.out → nobody:x.y", "route /deck:left/scene:nave/character:x/voice:voice.out → being:glow", "route voice:@gain → being:glow"],
        "{listed:?}"
    );
    assert!(listed[0].says.contains("hiss.nope is not a control input"), "{}", listed[0]);
    assert!(listed[1].says.contains("no track 'nobody'"), "{}", listed[1]);
    assert!(listed[2].says.contains("leaves the rig") && listed[2].says.contains("world node"), "{}", listed[2]);
    assert!(listed[3].says.contains("is not a port"), "{}", listed[3]);
    assert_eq!(crate::problem::sentences(&e).len(), 4);
    // the one-problem case reads as it always did
    let mut r = rig.clone();
    r.tracks.push(r.tracks[0].clone());
    assert_eq!(format!("{:#}", r.check(&lib).unwrap_err()), format!("rig {}: track 'voice' twice", r.subject));
}

#[test]
fn a_derivative_keeps_only_what_changed() {
    let (lib, _) = set();
    let edits = BTreeMap::from([("voice.ratio".to_string(), 3.0), ("voice.gain".to_string(), 0.2)]);
    let child = lib.presets.derive("choir.bright", "choir.mine", Hold::Owned, &edits).unwrap();
    assert_eq!(child.parent.as_deref(), Some("choir.bright"));
    assert_eq!(child.values, BTreeMap::from([("voice.gain".to_string(), 0.2)]));
    let mut book = lib.presets.clone();
    book.presets.insert(child.id.clone(), child);
    assert_eq!(book.resolve("choir.mine").unwrap().values["voice.ratio"], 3.0);
    assert!(lib.presets.derive("choir.bright", "x", Hold::Lent, &edits).unwrap_err().to_string().contains("Lent"));
    assert!(lib.presets.derive("choir.bright", "choir.sad", Hold::Owned, &edits).is_err(), "the id is taken");
}

#[test]
fn rights_default_by_hold() {
    let r = Rights::default();
    assert!(r.allows(Hold::Lent, Right::Tweak) && !r.allows(Hold::Lent, Right::Derive));
    assert!(r.allows(Hold::Core, Right::Derive) && !r.allows(Hold::Core, Right::Copy));
    assert!(r.allows(Hold::Owned, Right::Copy));
}

#[test]
fn documents_round_trip_as_json() {
    let (lib, rig) = set();
    let json = serde_json::to_string(&rig).unwrap();
    assert_eq!(serde_json::from_str::<Rig>(&json).unwrap(), rig);
    for i in lib.instruments.values() {
        assert_eq!(&serde_json::from_str::<Instrument>(&serde_json::to_string(i).unwrap()).unwrap(), i);
    }
    let p = lib.presets.get("choir.bright").unwrap();
    let json = serde_json::to_value(p).unwrap();
    assert_eq!(json["parent"], "choir.base");
    assert!(json.get("unlink").is_none(), "empty lists stay out of the document");
    assert_eq!(&serde_json::from_value::<Preset>(json).unwrap(), p);
}

fn param(s: &crate::scene::Scene, path: &str) -> Option<f64> {
    let (n, p) = crate::rig::address::node_port(path);
    s.nodes.iter().find(|x| x.id == n)?.params.get(p)?.as_float()
}

fn has_link(s: &crate::scene::Scene, from: &str, to: &str) -> bool {
    s.links.iter().any(|l| l.from == from && l.to == to)
}

#[test]
fn a_rig_flattens_into_one_scene() {
    let (lib, rig) = set();
    let s = rig.flatten(&lib, None, None).unwrap();
    let g = Graph::build(&s).unwrap();
    for id in ["voice_seq", "voice_voice", "voice_sway", "air_hiss", "mix1", "out", "fft", "space"] {
        assert!(g.nodes.iter().any(|n| n.id == id), "{id}");
    }
    assert!(has_link(&s, "voice_seq.cv", "voice_voice.cv"), "the track's own links, prefixed");
    assert!(has_link(&s, "voice_voice.out", "mix1.in1") && has_link(&s, "air_hiss.out", "mix1.in2"));
    assert_eq!(param(&s, "mix1.gain2"), Some(0.5), "the track's gain is its strip");
    assert!(has_link(&s, "mix1.out", "out.in") && has_link(&s, "mix1.out", "fft.in"));
    let glow = s.links.iter().find(|l| l.to == "space.glow").unwrap();
    assert_eq!((glow.from.as_str(), glow.scale), ("voice_sway.out", 0.5), "being:glow → the space node");
    assert!(!s.links.iter().any(|l| l.to == "space.pulse"), "no default breath: only what the rig wires moves its being (#492)");
    let mut own = rig.clone();
    own.routes[0].to = "being:pulse".into();
    let s2 = own.flatten(&lib, None, None).unwrap();
    assert!(has_link(&s2, "voice_sway.out", "space.pulse"), "a route's pulse");
    own.routes[0].from = "sound:level".into();
    let s3 = own.flatten(&lib, None, None).unwrap();
    assert!(has_link(&s3, "fft.level", "space.pulse"), "breathing with the sum is a wire like any other");
    assert_eq!(param(&s, "voice_voice.ratio"), Some(1.5));
    #[cfg(feature = "being")]
    {
        assert_eq!(s.being.character, "catpope");
        assert_eq!(s.being.expose, ["voice_voice.ratio", "voice_voice.gain", "voice_sway.rate"]);
        // #424: the knobs' hover names come along (the instrument's labels, per locale)
        assert_eq!(s.being.labels["voice_voice.ratio"]["en"], "FM ratio");
    }
    let sad = rig.flatten(&lib, None, Some("sad")).unwrap();
    assert_eq!(param(&sad, "voice_voice.ratio"), Some(0.5), "the mood's preset");
    assert_eq!(param(&sad, "air_hiss.cutoff"), Some(400.0));
}

#[test]
fn more_than_four_tracks_chain_the_mixers() {
    let (lib, mut rig) = set();
    for i in 0..4 {
        rig.tracks.push(Track { id: format!("air{i}"), instrument: "incense".into(), preset: None, instrument_pin: None, preset_pin: None, gain: 1.0, pan: 0.0, mute: false, takes: None });
    }
    let s = rig.flatten(&lib, None, None).unwrap();
    assert!(has_link(&s, "air1_hiss.out", "mix1.in4"), "the first four on mix1");
    assert!(has_link(&s, "mix1.out", "mix2.in1"), "mix1 into the next");
    assert!(has_link(&s, "air2_hiss.out", "mix2.in2") && has_link(&s, "air3_hiss.out", "mix2.in3"));
    assert!(has_link(&s, "mix2.out", "out.in") && !has_link(&s, "mix1.out", "out.in"));
}

#[test]
fn muted_tracks_and_their_routes_stay_out() {
    let (lib, mut rig) = set();
    rig.tracks[0].mute = true;
    let s = rig.flatten(&lib, None, None).unwrap();
    assert!(!s.nodes.iter().any(|n| n.id.starts_with("voice_")), "no voice");
    assert!(!s.links.iter().any(|l| l.to == "space.glow"), "no glow route");
    assert!(has_link(&s, "air_hiss.out", "mix1.in1"));
    rig.tracks[1].mute = true;
    assert!(rig.flatten(&lib, None, None).unwrap_err().to_string().contains("muted"));
}

#[test]
fn routes_go_between_tracks_or_to_the_being_only() {
    let (lib, mut rig) = set();
    rig.routes[0].to = "master:in".into();
    assert!(rig.check(&lib).is_err(), "every track reaches the master through its strip");
    rig.routes[0] = Route { from: "being:glow".into(), to: "air:hiss.gain".into(), scale: 1.0, offset: 0.0 };
    assert!(rig.check(&lib).is_err(), "the being is a target, not a source");
    rig.routes[0] = Route { from: "voice:sway.out".into(), to: "air:hiss.cutoff".into(), scale: 2000.0, offset: 900.0 };
    let s = rig.flatten(&lib, None, None).unwrap();
    assert!(has_link(&s, "voice_sway.out", "air_hiss.cutoff"), "a modulation across tracks");
}

#[test]
fn a_bundle_plays_into_a_scene_and_knobs() {
    let p = bundle().play(None, None).unwrap();
    assert_eq!(p.character, "catpope");
    let paths: Vec<&str> = p.knobs.iter().map(|k| k.path.as_str()).collect();
    assert_eq!(paths, ["voice_voice.ratio", "voice_voice.gain", "voice_sway.rate"]);
    let ratio = &p.knobs[0];
    assert_eq!((ratio.min, ratio.max, ratio.value, ratio.log), (0.25, 8.0, 1.5, true), "params.rs's range, the preset's value");
    assert_eq!(ratio.label["en"], "FM ratio");
    assert_eq!(p.tracks[0].preset.as_deref(), Some("choir.base"));
    // the scene text is a stage scene that builds the same graph
    let scene = crate::scene::Scene::parse(&p.scene).unwrap();
    assert_eq!(scene.nodes, p.nodes);
    assert_eq!(scene.links.len(), p.links.len());
    Graph::build(&scene).unwrap();
    #[cfg(feature = "being")]
    assert_eq!(scene.being.expose, paths);
}

/// #191: the phone deck's corner sticks – the rig's own pairs, else its first four knobs in order
#[test]
fn a_rig_names_its_sticks_or_they_come_from_its_first_knobs() {
    let mut b = bundle();
    // three knobs: left (x, y), right x; no fourth
    let p = b.play(None, None).unwrap();
    assert_eq!(p.sticks, [["voice_voice.ratio", "voice_voice.gain"], ["voice_sway.rate", ""]]);
    // named, as addresses (#432: `<track>:<node>.<port>`); the page gets the compiled slots
    b.rig.sticks = Some([["voice:sway.rate".into(), "voice:voice.ratio".into()], ["".into(), "voice:voice.gain".into()]]);
    let p = b.play(None, None).unwrap();
    assert_eq!(p.sticks, [["voice_sway.rate", "voice_voice.ratio"], ["", "voice_voice.gain"]]);
    // a stick that is no knob of the rig is an error, not a silent dead stick
    b.rig.sticks = Some([["voice:voice.nope".into(), "".into()], ["".into(), "".into()]]);
    assert!(b.play(None, None).unwrap_err().to_string().contains("voice:voice.nope"));
    // the compiled form the documents held before the 2026-11-09 migration is no address of the rig
    b.rig.sticks = Some([["voice_voice.ratio".into(), "".into()], ["".into(), "".into()]]);
    let e = b.play(None, None).unwrap_err().to_string();
    assert!(e.contains("names no track") && e.contains("<track>:<node>.<port>"), "{e}");
    // the answer carries them to the page; a rig without `sticks` stays out of its document
    b.rig.sticks = None;
    let json = serde_json::to_string(&b).unwrap();
    assert!(!json.contains("\"sticks\""));
    let out: serde_json::Value = serde_json::from_str(&Bundle::play_json(&json, "", "").unwrap()).unwrap();
    assert_eq!(out["sticks"][0][0], "voice_voice.ratio");
}

/// #433: a preset's re-route is a cable whose home is the preset – shown at the track level, marked read-only
#[test]
fn a_presets_link_has_the_preset_as_its_home() {
    use super::wiring::Home;
    let mut b = bundle();
    b.presets.push(toml::from_str("id = \"choir.swayed\"\ninstrument = \"choir\"\nparent = \"choir.base\"\nlink = [{ from = \"sway\", to = \"seq.rate\", scale = 2.0 }]").unwrap());
    b.rig.tracks[0].preset = Some("choir.swayed".into());
    let p = b.play(None, None).unwrap();
    let v = p.wire_view("voice").unwrap();
    let swayed = v.links.iter().find(|l| v.nodes[l.to].id == "seq" && l.input == "rate").expect("the preset's cable");
    assert_eq!((&swayed.home, swayed.readonly, swayed.scale), (&Home::Preset { track: "voice".into(), preset: "choir.swayed".into() }, Some("preset"), 2.0));
    let own = v.links.iter().find(|l| l.input == "cv").expect("the instrument's cable");
    assert_eq!((&own.home, own.readonly), (&Home::Instrument { track: "voice".into() }, None));
}

/// catpope's core rig: left = the voice's ratio / index, right = the melody's spread / the drone's pitch
#[test]
fn catpopes_core_rig_has_sensible_sticks() {
    let p = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
    assert_eq!(p.sticks, [["voice_voice.ratio", "voice_voice.index"], ["voice_melody.spread", "drone_drone.freq"]]);
    let burner = Bundle::core("item.incense_burner").unwrap().unwrap().play(None, None).unwrap();
    assert!(burner.sticks[0][0].starts_with(|c: char| c.is_alphabetic()), "derived from its knobs: {:?}", burner.sticks);
}

#[test]
fn a_mood_changes_what_the_page_gets() {
    let b = bundle();
    let sad = b.play(None, Some("sad")).unwrap();
    assert_eq!(sad.knobs[0].value, 0.5);
    assert_eq!(sad.knobs[2].value, 0.02, "sway.rate from choir.sad");
    assert_eq!(sad.tracks[0].preset.as_deref(), Some("choir.sad"));
}

#[test]
fn the_wasm_boundary_speaks_json() {
    let json = serde_json::to_string(&bundle()).unwrap();
    let out: serde_json::Value = serde_json::from_str(&Bundle::play_json(&json, "", "happy").unwrap()).unwrap();
    assert_eq!(out["tracks"][0]["preset"], "choir.bright");
    assert_eq!(out["knobs"][0]["value"], 3.0);
    assert!(out["knobs"][1].get("log").is_none(), "a linear knob says nothing");
    assert!(Bundle::play_json("{}", "", "").is_err());
    assert!(Bundle::play_json(&json, "", "dizzy").is_ok(), "an unknown mood plays the defaults");
}

#[test]
fn the_core_rigs_play_in_every_mood() {
    for (subject, _) in bundle::CORE {
        let b = Bundle::core(subject).unwrap().unwrap();
        assert_eq!(b.rig.subject, subject);
        b.rig.check(&b.library()).unwrap();
        for mood in [None, Some("neutral"), Some("thinking"), Some("happy"), Some("laughing"), Some("surprised"), Some("sad")] {
            b.play(None, mood).unwrap_or_else(|e| panic!("{subject} {mood:?}: {e:#}"));
        }
    }
    assert!(Bundle::core("character.nobody").is_none());
    assert_eq!(Bundle::core_json("character.nobody").unwrap(), "");
    let json = Bundle::core_json("character.catpope").unwrap();
    assert_eq!(Bundle::parse_json(&json).unwrap().rig.tracks.len(), 2);
}

#[test]
fn catpope_keeps_the_phone_patchs_values() {
    let p = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
    let v = |path: &str| p.knobs.iter().find(|k| k.path == path).unwrap().value;
    assert_eq!((v("voice_voice.ratio"), v("voice_voice.index"), v("voice_voice.gain")), (1.5, 2.0, 0.16));
    assert_eq!((v("drone_drone.freq"), v("drone_drone.gain")), (55.0, 0.1));
    let happy = Bundle::core("character.catpope").unwrap().unwrap().play(None, Some("laughing")).unwrap();
    let hv = |path: &str| happy.knobs.iter().find(|k| k.path == path).unwrap().value;
    assert_eq!((hv("voice_voice.ratio"), hv("voice_voice.index")), (3.0, 4.0), "the preset and the mood's value");
}

/// P6 (#320): the browser plays the flattened scene as it is – the same engine as the native deck – and only the kinds
/// its wasm build does not carry go to the page
#[test]
fn the_browser_engine_plays_the_flattened_scene_and_hands_the_rest_to_the_page() {
    // the test set: the choir (seq → fm, an LFO on the index) + the incense at strip gain 0.5, the being's route
    let played = bundle().play(None, None).unwrap();
    let e = &played.engine;
    let lowered = Scene::parse(&e.scene).unwrap();
    let flat = Scene::parse(&played.scene).unwrap();
    let ids = |s: &Scene| s.nodes.iter().map(|n| n.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&lowered), ids(&flat), "every kind passes through: seq, noise, mixers, fft, the being");
    assert_eq!(lowered.links, flat.links, "cv links, the mixers' and the being's route too");
    assert!(lowered.links.iter().any(|l| l.from.starts_with("voice_sway") && l.to == "voice_voice.index" && l.scale == 2.0));
    assert!(e.page.is_empty() && e.dropped.is_empty());
    // a kind the wasm build does not carry yet: the page's, with its links
    let mut with_music = flat.clone();
    with_music.nodes.push(toml::from_str("id = \"track\"\nkind = \"chapter_music\"").unwrap());
    with_music.links.push(toml::from_str("from = \"track\"\nto = \"out.in\"").unwrap());
    let e = engine::lower(&with_music).unwrap();
    assert_eq!(e.page.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["track"]);
    assert_eq!(e.dropped.len(), 1);
    assert!(!Scene::parse(&e.scene).unwrap().nodes.iter().any(|n| n.id == "track"));
    assert!(engine::carries("core") && engine::carries("events") && !engine::carries("chapter") && !engine::carries("modules"));
}

/// #360: the cathedral (a sandbox since #427), played through the core – the seq's arp (no page melody), the knobs
/// the being's buttons, live-core's part without the chapter's music and the screen's picture left to the page
#[test]
fn the_cathedral_plays_through_the_core() {
    let p = Played::scene(crate::scene::CATHEDRAL_SCENE).unwrap();
    assert_eq!(p.scene, crate::scene::CATHEDRAL_SCENE);
    assert_eq!(p.character, "catpope");
    let engine = Scene::parse(&p.engine.scene).unwrap();
    let ids: Vec<&str> = engine.nodes.iter().map(|n| n.id.as_str()).collect();
    assert!(ids.contains(&"seq") && ids.contains(&"voice") && ids.contains(&"space") && !ids.contains(&"melody"), "{ids:?}");
    assert_eq!(p.engine.page.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["music"]);
    let knob = |path: &str| p.knobs.iter().find(|k| k.path == path);
    assert_eq!(knob("voice.ratio").map(|k| k.value), Some(1.5));
    assert_eq!(knob("incense.cutoff").map(|k| k.value), Some(600.0), "a linked input's knob turns its base");
    assert!(knob("space.bloom").is_none(), "post knobs only when exposed");
    assert!(knob("music.gain").is_none(), "no knob on a node the browser does not play");
    assert!(p.sticks.iter().flatten().all(|s| knob(s).is_some()));
}

#[test]
fn a_strip_gain_stays_the_mixers_gain() {
    let (_, mut rig) = set();
    let mut b = bundle();
    rig.tracks[0].gain = 0.5;
    b.rig = rig;
    let e = b.play(None, None).unwrap().engine;
    let lowered = Scene::parse(&e.scene).unwrap();
    assert!(!lowered.nodes.iter().any(|n| n.kind == "mul"), "no strip node: the engine has mixers");
    let gains: Vec<f64> = lowered.nodes.iter().filter(|n| n.kind == "mixer").flat_map(|n| n.params.values().filter_map(toml::Value::as_float)).collect();
    assert!(gains.contains(&0.5), "the track's strip gain is its mixer's: {gains:?}");
    // the core drone: its two oscillators through the instrument's own mixer
    let core = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap().engine;
    let lowered = Scene::parse(&core.scene).unwrap();
    for id in ["voice_voice", "voice_melody", "drone_drone", "drone_fifth", "drone_mix", "out", "fft", "space"] {
        assert!(lowered.nodes.iter().any(|n| n.id == id), "{id}");
    }
    assert!(core.page.is_empty());
}

/// shared/live-deck's tests play the core rigs' answers from this file; `UPDATE_FIXTURES=1 cargo test -p deck-space
/// rig_fixture` writes it, a plain run fails when it is stale (like deck/protocol's `--check`)
#[test]
fn rig_fixture_for_the_browser_deck_is_current() {
    let play = |subject: &str, mood: &str| {
        let json = serde_json::to_string(&Bundle::core(subject).unwrap().unwrap()).unwrap();
        serde_json::from_str::<serde_json::Value>(&Bundle::play_json(&json, "", mood).unwrap()).unwrap()
    };
    let fixture = serde_json::json!({
        "catpope": play("character.catpope", ""),
        "catpope_laughing": play("character.catpope", "laughing"),
        "incense_burner": play("item.incense_burner", ""),
        // #360: the cathedral played (a sandbox since #427) – live-deck's tests' scene with knobs and a sound
        "deck": serde_json::from_str::<serde_json::Value>(&serde_json::to_string(&Played::scene(crate::scene::CATHEDRAL_SCENE).unwrap()).unwrap()).unwrap(),
    });
    let text = serde_json::to_string_pretty(&fixture).unwrap() + "\n";
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shared/live-deck/test/fixtures/rigs.json");
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        std::fs::write(path, &text).unwrap();
    }
    // a Windows checkout may turn the file's LF into CRLF (no .gitattributes): compare without the CRs
    let on_disk = std::fs::read_to_string(path).unwrap_or_default().replace('\r', "");
    assert!(on_disk == text, "{path} is stale: UPDATE_FIXTURES=1 cargo test -p deck-space rig_fixture");
}

#[test]
fn a_walk_into_a_voice_stays_a_walk_node_on_its_cv() {
    let p = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
    let e = &p.engine;
    let lowered = Scene::parse(&e.scene).unwrap();
    let walk = lowered.nodes.iter().find(|n| n.id == "voice_melody").expect("the engine plays it, not the page");
    assert_eq!(walk.kind, "walk");
    assert_eq!(walk.params["seed"].as_integer(), Some(84));
    assert!(lowered.links.iter().any(|l| l.from == "voice_melody.cv" && l.to == "voice_voice.cv"), "its cv link passes through");
    let knobs: Vec<&str> = p.knobs.iter().map(|k| k.path.as_str()).collect();
    assert!(knobs.contains(&"voice_melody.spread") && knobs.contains(&"voice_melody.rate"));
    let spread = p.knobs.iter().find(|k| k.path == "voice_melody.spread").unwrap();
    assert_eq!((spread.min, spread.max, spread.value), (0.0, 1.0, 0.0), "the held drone by default");
}

#[test]
fn an_events_node_must_hold_a_patch_that_builds() {
    let inst = |knobs: &str| -> Instrument {
        let text = format!(
            "id = \"arp\"\nkind = \"lead\"\nout = \"voice\"\nnode = [\n  {{ id = \"gen\", kind = \"events\", generator = [{{ id = \"w\", kind = \"random_walk\" }}], out = \"w.notes\", knobs = [{knobs}] }},\n  {{ id = \"voice\", kind = \"fm\" }},\n]\nlink = [{{ from = \"gen.cv\", to = \"voice.cv\" }}]\n"
        );
        toml::from_str(&text).unwrap()
    };
    inst("\"w.spread\"").check().unwrap();
    let five = inst(&["\"w.spread\""; 5].join(", ")).check().unwrap_err().to_string();
    assert!(five.contains("at most 4"), "{five}");
    let unknown = inst("\"w.loudness\"").check().unwrap_err().to_string();
    assert!(unknown.contains("events node 'gen'"), "{unknown}");
}

/// The catalog (deck-catalog) and `Kind` list the same kinds: every `graph` kind of the catalog is a `Kind` in the same order
/// (kinds.json keeps it), and the scene-only ones are the ones instruments refuse. kinds.json is checked by
/// `deck-schema --check` (deck:ci); instruments are checked by the core alone (#313: rig/validate.rs, the API asks deck/build).
#[test]
fn the_catalog_and_the_kind_enum_agree() {
    use crate::graph::Kind;
    use deck_catalog::Scope;
    let catalog: Vec<&str> = deck_catalog::builtin_kinds().iter().filter(|d| d.scope == Scope::Graph).map(|d| d.name.as_ref()).collect();
    let kinds: Vec<&str> = Kind::ALL.iter().map(|k| k.name()).collect();
    assert_eq!(catalog, kinds, "a kind is added to Kind and to deck-catalog's builtin.rs together");
    for k in Kind::ALL {
        let d = k.descriptor().unwrap();
        assert_eq!(k.inputs().len(), d.inputs().count(), "{k:?} inputs");
        assert_eq!(k.outputs().len(), d.outputs().count(), "{k:?} outputs");
        assert_eq!(super::instrument::SCENE_ONLY.contains(&k), d.scene_only, "{k:?}: scene_only");
    }
}

/// The contract with the server (#258): `GET /api/library/scene-content`'s rigs, as the server answers them from its
/// catalog (server/tests/fixtures/rigs/scene-content.json, written by its SceneContentRigsTest from the migrated core
/// rigs), read as `Bundle`s – serde's forms (unknown fields refused), checked, played in every mood – and equal to the
/// core rigs the deck image carries (deck/native/rigs/*.toml), so the server's form and the Rust form cannot drift.
#[test]
fn the_servers_scene_content_reads_as_bundles() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fixtures/rigs/scene-content.json");
    let answer = content::SceneRigs::parse_json(&std::fs::read_to_string(path).unwrap()).unwrap();
    let rigs: Vec<_> = answer.rigs().collect();
    assert!(rigs.len() >= 2, "the fixture names the core rigs");
    assert!(answer.characters.values().any(|h| h.rig.is_none()), "a character without a rig is in the fixture");
    let mut core_seen = 0;
    for (_, name, r) in rigs {
        for id in r.instruments.iter().chain(&r.presets) {
            let e = answer.instruments.get(id).or(answer.presets.get(id)).unwrap();
            assert!(e.version.len() == 16 && e.version.chars().all(|c| c.is_ascii_hexdigit()), "{id}: a version for the cache");
            assert!(content::safe_id(id), "{id}: a cache's file name");
        }
        assert!(content::safe_id(&r.id) && r.version.len() == 16);
        let mut b = answer.bundle(r).unwrap_or_else(|e| panic!("{name}: {e:#}"));
        let lib = b.library();
        for i in &b.instruments {
            i.check().unwrap();
        }
        for p in &b.presets {
            lib.instrument(&p.instrument).unwrap().patch(&lib.presets.resolve(&p.id).unwrap()).unwrap();
        }
        b.rig.check(&lib).unwrap();
        for mood in std::iter::once(None).chain(b.rig.moods.keys().map(|m| Some(m.as_str()))) {
            b.play(None, mood).unwrap_or_else(|e| panic!("{name} {mood:?}: {e:#}"));
        }
        if let Some(core) = Bundle::core(&b.rig.subject) {
            let mut core = core.unwrap();
            for x in [&mut core, &mut b] {
                x.instruments.sort_by(|a, b| a.id.cmp(&b.id));
                x.presets.sort_by(|a, b| a.id.cmp(&b.id));
            }
            assert_eq!(b, core, "{name}: the server's rig = the deck image's core rig");
            core_seen += 1;
        }
    }
    assert_eq!(core_seen, bundle::CORE.len(), "every core rig is in the server's catalog");
}

/// #414: a code rig as the server serves it (server/tests/fixtures/rigs/scene-content-code-rig.json, written by its
/// SceneContentRigsTest from the catalog's rig, its `module:catpope_rig` document and what the rig names): the rig names its
/// policy module, the answer's `modules` holds its descriptor, and the bundle reads, checks and plays like the one the
/// tests build by hand (policy_tests) – the presets the policy chooses from come with it though no mood names them.
#[test]
fn a_code_rig_from_scene_content_reads_as_a_bundle() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fixtures/rigs/scene-content-code-rig.json");
    let text = std::fs::read_to_string(path).unwrap();
    let answer = content::SceneRigs::parse_json(&text).unwrap();
    let entry = answer.character("catpope").unwrap();
    assert_eq!(entry.modules, ["catpope_rig"]);
    assert!(answer.modules["catpope_rig"].version.len() == 16 && content::safe_id("catpope_rig"));
    let b = answer.bundle(entry).unwrap();
    let by_hand = crate::rig::policy::tests::code_catpope();
    assert_eq!(b.modules.len(), 1);
    assert_eq!(b.modules[0].name, "catpope_rig");
    assert_eq!(b.modules[0].ports, by_hand.modules[0].ports, "the served descriptor says what the hand-built one does");
    assert_eq!(b.rig, by_hand.rig, "the same rig document");
    let lib = b.library();
    b.rig.check(&lib).unwrap();
    let (mine, theirs) = (b.play(None, None).unwrap(), by_hand.play(None, None).unwrap());
    assert_eq!(mine.presets, theirs.presets);
    assert_eq!(mine.scene, theirs.scene);
    // a rig that names a module the answer does not hold says so, as for an instrument
    let mut gone = content::SceneRigs::parse_json(&text).unwrap();
    gone.modules.clear();
    assert!(format!("{:#}", gone.bundle(entry).unwrap_err()).contains("names the module 'catpope_rig', which is not there"));
    // the scene-content of declarative rigs holds no `modules`: their bundles carry none
    let plain = content::SceneRigs::parse_json(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fixtures/rigs/scene-content.json")).unwrap()).unwrap();
    assert!(plain.modules.is_empty() && plain.rigs().all(|(_, _, e)| e.modules.is_empty()));
}

/// #271: one holder's bundle from scene-content, as the wasm boundary hands it; what is missing or misfiled is named,
/// a holder without a rig is empty, an unknown group refused – and an id a cache can't use as a file name is spotted.
#[test]
fn scene_content_gives_one_holder_s_bundle_and_names_what_is_wrong() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fixtures/rigs/scene-content.json");
    let text = std::fs::read_to_string(path).unwrap();
    let json = content::scene_rig_json(&text, "characters", "catpope").unwrap();
    let b = Bundle::parse_json(&json).unwrap();
    assert_eq!(b.rig.subject, "character.catpope");
    assert_eq!(Bundle::play_json(&json, "", "").unwrap(), Bundle::core("character.catpope").unwrap().unwrap().play(None, None).map(|p| serde_json::to_string(&p).unwrap()).unwrap());
    assert_eq!(content::scene_rig_json(&text, "items", "incense_burner").map(|j| Bundle::parse_json(&j).unwrap().rig.subject).unwrap(), "item.incense_burner");
    assert_eq!(content::scene_rig_json(&text, "characters", "boy").unwrap(), "", "no rig: empty");
    assert_eq!(content::scene_rig_json(&text, "characters", "nobody").unwrap(), "");
    assert!(content::scene_rig_json(&text, "sets", "cathedral").is_err());

    let mut rigs = content::SceneRigs::parse_json(&text).unwrap();
    let entry = rigs.character("catpope").unwrap().clone();
    rigs.presets.remove("cathedral_voice.low");
    assert!(format!("{:#}", rigs.bundle(&entry).unwrap_err()).contains("names the preset 'cathedral_voice.low'"));
    rigs.instruments.insert("cathedral_voice".into(), rigs.instruments["drone"].clone());
    assert!(format!("{:#}", rigs.bundle(&entry).unwrap_err()).contains("instrument 'cathedral_voice' is filed as 'drone'"));
    let rigs = content::SceneRigs::parse_json(&text).unwrap();
    let mut wrong = entry.clone();
    wrong.id = "character.boy".into();
    assert!(format!("{:#}", rigs.bundle(&wrong).unwrap_err()).contains("carries the subject 'character.catpope'"));
    for bad in ["", ".hidden", "a/b", "..", "a b", "x\\y"] {
        assert!(!content::safe_id(bad), "{bad:?}");
    }
    assert!(content::safe_id("cathedral_voice.base") && content::safe_id("character.catpope"));
}

#[test]
fn a_tracks_pan_goes_through_a_panner_and_centre_through_none() {
    let b = Bundle::core("character.catpope").expect("the core rig").expect("it reads");
    let centre = b.play(None, None).expect("it plays");
    assert!(centre.nodes.iter().all(|n| n.kind != "pan"), "a centred track has no panner");
    let mut left = b.clone();
    left.rig.tracks.iter_mut().find(|t| t.id == "voice").expect("the track").pan = -1.0;
    let played = left.play(None, None).expect("it plays");
    let p = played.nodes.iter().find(|n| n.kind == "pan").expect("a panner");
    assert_eq!(p.id, "voice_strip_pan");
    assert_eq!(p.params.get("azimuth").and_then(|v| v.as_float()), Some(-30.0));
    assert!(played.links.iter().any(|l| l.from == "voice_strip_pan.out" && l.to.starts_with("mix")), "it feeds the strip");
    assert_eq!(played.strips().iter().find(|s| s.track == "voice").expect("the strip").from, "voice_strip_pan.out");
}

#[test]
fn the_sound_and_the_clock_can_be_wired() {
    let b = Bundle::core("character.catpope").expect("the core rig").expect("it reads");
    let level = b.connected("sound:level", "being:bounce").expect("a route");
    let played = level.play(None, None).expect("it plays");
    assert!(played.links.iter().any(|l| l.from == "fft.level" && l.to == "space.bounce"));
    assert!(played.nodes.iter().all(|n| n.kind != "tempo"), "no clock unless a route reads it");
    let beat = b.connected("clock:beat", "being:bounce").expect("a route").play(None, None).expect("it plays");
    assert!(beat.nodes.iter().any(|n| n.kind == "tempo"));
    assert!(beat.links.iter().any(|l| l.from == "tempo.beat" && l.to == "space.bounce"));
}

#[test]
fn the_camera_s_focus_and_distance_are_outlets_a_rig_wires() {
    let b = Bundle::core("character.catpope").expect("the core rig").expect("it reads");
    let b = b.connected("camera:focus", "voice:voice.index").expect("in focus drives the voice");
    let b = b.connected("camera:distance", "being:glow").expect("the distance drives the glow");
    let played = b.play(None, None).expect("it plays");
    for (id, slot, to) in [("camera_focus", "camera_focus.out", "voice_voice.index"), ("camera_distance", "camera_distance.out", "space.glow")] {
        assert!(played.nodes.iter().any(|n| n.id == id && n.kind == "add"), "{id}: a node the stage sets");
        assert!(played.links.iter().any(|l| l.from == slot && l.to == to), "{slot} → {to}");
    }
    let plain = Bundle::core("character.catpope").unwrap().unwrap().play(None, None).unwrap();
    assert!(plain.nodes.iter().all(|n| !n.id.starts_with("camera_")), "no outlet node unless a route reads it");
    assert!(b.connected("voice:voice.out", "camera:focus").is_err(), "an outlet is only a source");
    assert!(b.connected("camera:blur", "being:glow").unwrap_err().contains("camera has no 'blur'"));
}

#[test]
fn a_source_is_only_a_source() {
    let b = Bundle::core("character.catpope").expect("the core rig").expect("it reads");
    assert!(b.connected("voice:voice.out", "sound:level").is_err());
    assert!(b.connected("sound:nothing", "being:bounce").is_err());
}

/// #1226 U2: a carrier and the part it carries, the combined rig's first form – the carrier's Takeyari body, one
/// `attach` at its `bottom` spot; the part `item.part`, one sounding track.
const CARRIER: &str = r#"
[[instrument]]
id = "hum"
kind = "texture"
out = "hiss"
node = [{ id = "hiss", kind = "noise", cutoff = 1200.0, gain = 0.05 }]
expose = [{ path = "hiss.cutoff" }]

[rig]
subject = "item.carrier"
track = [{ id = "hum", instrument = "hum", gain = 0.5 }]
body = { model = "characters/takeyari-drum/takeyari-drum-regular.glb" }
attach = [{ rig = "rig:item.part", spot = "bottom" }]
"#;

const PART: &str = r#"
[[instrument]]
id = "tone"
kind = "texture"
out = "osc"
node = [{ id = "osc", kind = "osc", freq = 220.0, gain = 0.2 }]
expose = [{ path = "osc.gain" }]

[rig]
subject = "item.part"
track = [{ id = "tone", instrument = "tone", gain = 0.25 }]
"#;

fn carrier() -> Bundle {
    toml::from_str(CARRIER).unwrap()
}

fn part() -> Bundle {
    toml::from_str(PART).unwrap()
}

#[test]
fn a_carrier_plays_the_part_it_carries_under_its_spots_prefix() {
    let b = carrier();
    let p = part();
    let lib = b.library();
    let parts = |s: &str| (s == "item.part").then(|| p.clone());
    let f = b.rig.flattened_parts(&lib, None, None, &BTreeMap::new(), &MemberLayers::default(), &parts).unwrap();
    // one scene: the carrier's own graph and the part's, the part prefixed by its spot (`<spot>_<track>_<node>`); one sink
    assert!(f.scene.nodes.iter().any(|n| n.id == "bottom_tone_osc"), "{:?}", f.scene.nodes.iter().map(|n| &n.id).collect::<Vec<_>>());
    assert!(f.scene.nodes.iter().any(|n| n.id == "hum_hiss"), "the carrier's own graph plays too");
    assert_eq!(f.scene.nodes.iter().filter(|n| n.id == "out").count(), 1, "one sink");
    // the part's audio is at the carrier's out, its own strip gain heard (the track's 0.25)
    assert!(f.scene.links.iter().any(|l| l.from == "bottom_mix1.out" && l.to == "out.in"), "the part's sum into the carrier's out");
    // #1226 U7: the carrier's sum fft is the rig's ear – the part's audio comes into it too
    assert!(f.scene.links.iter().any(|l| l.from == "bottom_mix1.out" && l.to == "fft.in"), "the part's audio into the carrier's ear");
    let mix = f.scene.nodes.iter().find(|n| n.id == "bottom_mix1").expect("the part's strip");
    assert_eq!(mix.params.get("gain1").and_then(|v| v.as_float()), Some(0.25));
    // its being joins the carrier's, exposed under the prefix; its track is the play's
    assert!(f.scene.being.expose.iter().any(|e| e == "bottom_tone_osc.gain"), "{:?}", f.scene.being.expose);
    assert!(f.tracks.iter().any(|t| t.track == "tone"), "{:?}", f.tracks.iter().map(|t| &t.track).collect::<Vec<_>>());
    assert_eq!(f.homes.len(), f.scene.links.len(), "one home per link");
    assert!(f.notes.is_empty(), "{:?}", f.notes);
}

#[test]
fn a_carrier_with_no_track_of_its_own_plays_its_part() {
    let b = carrier();
    let mut bare = b.clone();
    bare.rig.tracks.clear();
    let p = part();
    let lib = bare.library();
    let parts = |s: &str| (s == "item.part").then(|| p.clone());
    let f = bare.rig.flattened_parts(&lib, None, None, &BTreeMap::new(), &MemberLayers::default(), &parts).unwrap();
    assert!(f.scene.links.iter().any(|l| l.from == "bottom_mix1.out" && l.to == "out.in"), "the part sounds from an empty carrier");
    assert_eq!(f.scene.nodes.iter().filter(|n| n.id == "out").count(), 1, "one sink");
}

#[test]
fn a_part_not_at_hand_is_a_note_not_a_refused_carrier() {
    let b = carrier();
    let lib = b.library();
    let f = b.rig.flattened_parts(&lib, None, None, &BTreeMap::new(), &MemberLayers::default(), &no_parts).unwrap();
    assert!(f.scene.links.iter().all(|l| !l.to.starts_with("bottom_")), "no part's graph");
    assert!(f.notes.iter().any(|n| n.contains("no part item.part at hand")), "{:?}", f.notes);
}

/// #1226 U9: on the carrier's canvas the rig it carries is one card at the spot it hangs at – labelled by the spot and
/// the rig – with the carrier's route into it as a cable to that card; the part's own track is no box of this canvas.
#[test]
fn a_carried_part_is_one_card_on_the_carrier_s_canvas() {
    let mut b = carrier();
    b.rig.routes = vec![Route { from: "clock:beat".into(), to: "spot:bottom/tone:osc.freq".into(), scale: 1.0, offset: 0.0 }];
    let p = part();
    let parts = |s: &str| (s == "item.part").then(|| p.clone());
    let weave = b.spores_with_language_parts("", protocol::spore_text::Language::English, &parts).unwrap();
    let card = weave.spores.iter().find(|spore| spore.id == "part:bottom").expect("the part's card");
    assert_eq!((card.kind.as_str(), card.label.as_str()), ("part", "part"));
    assert_eq!(card.detail.as_deref(), Some("hangs at bottom"));
    assert!(card.ports.iter().any(|port| port.id == "tone_osc.freq"), "{:?}", card.ports);
    let route = weave.threads.iter().find(|thread| thread.to.spore == "part:bottom").expect("the route into the part");
    assert_eq!(route.to.port, "tone_osc.freq");
    assert!(route.home.as_ref().is_some_and(|home| home.path == "/route/0"), "{:?}", route.home);
    assert!(!weave.spores.iter().any(|spore| spore.id == "bottom_tone_osc"), "the part's node is inside its card");
    assert!(!weave.spores.iter().any(|spore| spore.id == "tone" && spore.kind == "track"), "the part's track is no box here");
    assert!(weave.spores.iter().any(|spore| spore.id == "hum" && spore.kind == "track"), "the carrier's own track stays");
}
