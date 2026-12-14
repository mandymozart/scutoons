//! A rig as one playable scene (#191, research/INSTRUMENTS.md §7 step 1): every played track's patch with its node ids
//! prefixed `<track>_<node>`, the tracks that sound (a silent track, #430, has no strip) summed by a chain of four-input mixers (a track's `gain` = its mixer gain) into
//! the scene's `audio_out`, an `fft` on the sum (the being's energy and feelings read it), the rig's routes as links,
//! and a bare `space` node the caller completes (its set, spot, camera) – the being, moved only by the routes the rig
//! wires to it (`being:<input>`; the sum's level is `sound:level`). No default breath (#492, owner 2026-11-12: a demo remain).
//! A code rig (#408, policy.rs) adds its policy: the node `policy` (`module:<id>`, registered from the library's
//! descriptor), its parameters and seed, the context it starts with (character, persona, mood – the live one is #409's),
//! and the strips its `@gain` targets drive; routes reach it as `policy:<port>`.
//! The being's `character` (from the subject) and `expose` (the instruments' shown parameters) come along.
use super::address::{dmx_channel_number, node_port, Address, Leaf, CAMERA, DMX, OPEN, SOURCES, TRIGGER};
use super::instrument::canonical;
use super::policy::{self, Member};
use super::wiring::Home;
use super::{ApplyEntry, Library, Parts, Rig, TrackPatch};
use crate::modreg::{self, ModuleDef};
use crate::scene::{LinkDef, NodeDef, Scene};
use anyhow::{bail, Result};
use std::collections::BTreeMap;

/// a mixer's inputs (graph.rs `Kind::Mixer`)
const MIXER_INPUTS: usize = 4;

/// the nodes a rig's scene has once and its carried parts share (scene_resolve.rs `SHARED`): the sink, the being and
/// the clock – a part's audio sums into the carrier's `out`, its being wires into the carrier's `space`
const SHARED: [&str; 3] = ["out", "space", "tempo"];

/// a track's part of `Flattened::tracks`: which preset the play chose for it (after the variants and `chosen`)
#[derive(Debug)]
pub(crate) struct FlattenedTrack {
    pub track: String,
    pub preset: Option<String>,
}

/// The rig's one `play_with` kept whole (#1166): the scene and its homes plus what the same play reported – the
/// tracks' chosen presets and every apply entry. `flatten`/`flatten_with`/`flatten_homes` are projections of it;
/// bundle.rs `play_with` and scene_resolve.rs read it instead of playing the rig a second time.
#[derive(Debug)]
pub(crate) struct Flattened {
    pub scene: Scene,
    pub homes: Vec<Home>,
    pub report: Vec<ApplyEntry>,
    pub tracks: Vec<FlattenedTrack>,
    /// the tracks of the rigs this one carries (#1226 U9): they play in the same scene, but they are the part's, so the
    /// carrier's canvas draws the part as one card and not one box per carried track
    pub part_tracks: std::collections::BTreeSet<String>,
    /// what plays less than written: a carried part the lookup does not have, a part that does not play, a loop (#1226)
    pub notes: Vec<String>,
    /// the routes from a sensor value to a knob (#1255): the deck's controls carry them, the graph does not
    pub sensor_routes: Vec<SensorRoute>,
}

/// A route from a sensor value (`motion:tilt.x`, `face:jawOpen`, `frame:luma`; address.rs `sensor_source`) to a knob
/// (#1255): the canvas wires it like any control, the rig stores it as a route, the deck reads it as a controls line
/// (`controls::sensor_line`), so a phone's tilt or the camera's jaw moves the knob through the deck's one controls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SensorRoute {
    /// the route's index in the rig's `route` list (its home)
    pub route: usize,
    /// the sensor value's address
    pub source: String,
    /// the knob's compiled path (`lamp_knob.a`)
    pub path: String,
}

/// The play every flatten step shares (#1226 U12): the library, the subject's persona and mood, the presets chosen per
/// track and the scene member's layers (#1164). Bundled so the steps keep short argument lists.
struct PlayContext<'a> {
    lib: &'a Library,
    persona: Option<&'a str>,
    mood: Option<&'a str>,
    chosen: &'a BTreeMap<String, String>,
    member: &'a super::MemberLayers,
}

/// The scene a carrier builds as its carried parts fold into it (#1226 U2): each part's nodes, links, report, tracks and
/// notes join these; `stood` is every spot that played, so a route into a part is live only when it did (#1226 U6).
struct Folding<'a> {
    scene: &'a mut Scene,
    homes: &'a mut Vec<Home>,
    report: &'a mut Vec<ApplyEntry>,
    tracks: &'a mut Vec<FlattenedTrack>,
    part_tracks: &'a mut std::collections::BTreeSet<String>,
    notes: &'a mut Vec<String>,
    stood: &'a mut std::collections::BTreeSet<String>,
}

fn node(id: &str, kind: &str, params: &[(&str, f32)]) -> NodeDef {
    let mut t = toml::Table::new();
    for (k, v) in params {
        t.insert((*k).to_string(), toml::Value::Float(f64::from(*v)));
    }
    NodeDef { id: id.to_string(), kind: kind.to_string(), params: t }
}

fn link(from: String, to: String, scale: f32, offset: f32) -> LinkDef {
    LinkDef { from, to, scale, offset, map: Vec::new() }
}

/// `node.port` inside track `t` → `<t>_<node>.<port>`
pub(crate) fn prefixed(track: &str, r: &str) -> String {
    let (n, p) = node_port(r);
    format!("{track}_{n}.{p}")
}

/// a link end of a carried part under its spot's prefix; the shared nodes (`out`, `space`, `tempo`) stay single (#1226)
fn part_end(end: &str, prefix: &str) -> String {
    match end.split_once('.') {
        Some((n, p)) if !SHARED.contains(&n) => format!("{prefix}{n}.{p}"),
        Some(_) => end.to_string(),
        None if SHARED.contains(&end) => end.to_string(),
        None => format!("{prefix}{end}"),
    }
}

/// an exposed path (`voice_voice.ratio`, a counted group `seq.step1..16 <= seq.steps`) under a part's prefix (#1226)
fn part_being(prefix: &str, e: &str) -> String {
    match e.split_once(" <= ") {
        Some((a, b)) => format!("{prefix}{} <= {prefix}{}", a.trim(), b.trim()),
        None => format!("{prefix}{e}"),
    }
}

impl Rig {
    /// The rig played for `persona` and `mood` (`Rig::play`) as one scene; checked as a graph.
    pub fn flatten(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>) -> Result<Scene> {
        self.flatten_with(lib, persona, mood, &BTreeMap::new())
    }

    /// `flatten` with presets chosen per track (`Rig::play_with`: a code rig's `@preset` outputs, #410)
    pub fn flatten_with(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>) -> Result<Scene> {
        Ok(self.flatten_homes(lib, persona, mood, chosen)?.0)
    }

    /// `flatten_with`, and where each link of the scene is written (#433, wiring.rs `Home`), one per link in order
    pub fn flatten_homes(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>) -> Result<(Scene, Vec<Home>)> {
        let f = self.flattened(lib, persona, mood, chosen, &super::MemberLayers::default())?;
        Ok((f.scene, f.homes))
    }

    /// `flatten` with the rigs it carries (`Parts`): its own play and each part's play folded into one scene (#1226 U2)
    pub fn flatten_parts(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, parts: Parts) -> Result<Scene> {
        Ok(self.flatten_homes_parts(lib, persona, mood, &BTreeMap::new(), parts)?.0)
    }

    /// `flatten_homes` with the carried parts (#1226 U2)
    pub fn flatten_homes_parts(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>, parts: Parts) -> Result<(Scene, Vec<Home>)> {
        let f = self.flattened_parts(lib, persona, mood, chosen, &super::MemberLayers::default(), parts)?;
        Ok((f.scene, f.homes))
    }

    /// `flatten_homes` and the play's own outcome (the tracks' presets and the apply report) of the same play (#1166);
    /// a scene member's layers (#1164) play in it (rig/mod.rs `MemberLayers`, empty for a rig played alone)
    pub(crate) fn flattened(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>, member: &super::MemberLayers) -> Result<Flattened> {
        self.flattened_parts(lib, persona, mood, chosen, member, &super::no_parts)
    }

    /// `flattened` with where the rigs it carries come from (`Parts`, body.rs `Attached`, #1226 U2): the carrier's own
    /// play folds each part's play into one scene (below); `no_parts` leaves a carrier playing alone.
    pub(crate) fn flattened_parts(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>, member: &super::MemberLayers, parts: Parts) -> Result<Flattened> {
        let mut visiting = std::collections::BTreeSet::from([self.subject.clone()]);
        let ctx = PlayContext { lib, persona, mood, chosen, member };
        self.flattened_visiting(&ctx, parts, &mut visiting)
    }

    fn flattened_visiting(&self, ctx: &PlayContext<'_>, parts: Parts, visiting: &mut std::collections::BTreeSet<String>) -> Result<Flattened> {
        match self.extended(ctx.lib)? {
            Some((rig, lib)) => {
                let ctx = PlayContext { lib: &lib, persona: ctx.persona, mood: ctx.mood, chosen: ctx.chosen, member: ctx.member };
                rig.flatten_plain(&ctx, true, parts, visiting)
            }
            None => self.flatten_plain(ctx, false, parts, visiting),
        }
    }

    /// `flattened` of a rig that extends none (`extended`: the rig it extended was folded in)
    fn flatten_plain(&self, ctx: &PlayContext<'_>, extended: bool, parts: Parts, visiting: &mut std::collections::BTreeSet<String>) -> Result<Flattened> {
        let (lib, persona, mood, chosen, member) = (ctx.lib, ctx.persona, ctx.mood, ctx.chosen, ctx.member);
        self.check(lib)?;
        let (played, member_entries, member_problems) = self.play_member(lib, persona, mood, chosen, member)?;
        // an extended rig whose every track is off or taken over leaves the being alone; a carrier with no track of its
        // own plays its parts (#1226); muting every own track is refused
        let bare = self.tracks.is_empty() && (extended || !self.attached.is_empty());
        if played.is_empty() && !bare {
            bail!("rig {}: every track is muted", self.subject);
        }
        member_problems.into_result()?;
        let mut scene = Scene::parse("")?;
        let mut homes = Vec::new();
        scene.stage.name = self.subject.clone();
        for TrackPatch { track, patch, preset, .. } in &played {
            for n in &patch.nodes {
                let mut node = NodeDef { id: format!("{track}_{}", n.id), ..n.clone() };
                if n.kind == "world" || (n.kind == "events" && n.params.contains_key("start")) {
                    node.params.insert(crate::world::CANVAS_TRACK.into(), track.clone().into());
                }
                scene.nodes.push(node);
            }
            for l in &patch.links {
                scene.links.push(LinkDef { map: l.map.clone(), ..link(prefixed(track, &l.from), prefixed(track, &l.to), l.scale, l.offset) });
                homes.push(if patch.preset_links.contains(&canonical(&l.to)) {
                    Home::Preset { track: track.clone(), preset: preset.clone().unwrap_or_default() }
                } else {
                    Home::Instrument { track: track.clone() }
                });
            }
        }
        self.mix(&played, &mut scene, &mut homes);
        self.policy_node(lib, &played, persona, mood, &mut scene)?;
        // #1226 U2: the rig's carried parts play in the same scene – each under its spot's prefix, its audio at the
        // carrier's `out`, its being at the carrier's `space` – so the canvas (`Bundle::spores`, the same play) has them.
        // They fold before the routes: a carrier's route may enter a part at its spot (#1226 U6), and one to a part that
        // did not play is left out, not a refused carrier.
        let mut part_report = Vec::new();
        let mut part_tracks = Vec::new();
        let mut carried_tracks = std::collections::BTreeSet::new();
        let mut notes = Vec::new();
        let mut stood = std::collections::BTreeSet::new();
        if !self.attached.is_empty() {
            let mut fold = Folding {
                scene: &mut scene,
                homes: &mut homes,
                report: &mut part_report,
                tracks: &mut part_tracks,
                part_tracks: &mut carried_tracks,
                notes: &mut notes,
                stood: &mut stood,
            };
            self.fold_parts(&mut fold, parts, visiting);
        }
        let playing = |t: &str| played.iter().any(|p| p.track == t) || (t == policy::NODE && self.policy.is_some());
        let mut clock = false;
        // the camera's outlets and the triggers for the rig's subject: a node each that the stage sets every frame
        // (space/focus.rs, space/sing.rs)
        let mut outlets: Vec<String> = Vec::new();
        // a route end as the compiled slots it lands on, and the track it is off with (`check` refused every other form);
        // `<track>:@open` lands on the `open` of each of the track's sequencers
        let ends = |s: &str| -> Vec<(String, Option<String>)> {
            // #1226 U6: a port of a rig this one carries, at its spot – <spot>_<track>_<node>.<port>
            if let Ok(a) = Address::parse(s) {
                if let Some(spot) = super::part_spot(&a) {
                    if let Leaf::Port { track: Some(t), node, port } = &a.leaf {
                        return vec![(format!("{spot}_{t}_{node}.{port}"), Some(spot.to_string()))];
                    }
                }
            }
            let Ok(leaf) = Address::leaf(s) else { return Vec::new() };
            let one = match leaf {
                Leaf::Port { track: Some(t), node, port } => Some((prefixed(&t, &format!("{node}.{port}")), Some(t))),
                Leaf::Policy(port) => Some((format!("{}.{port}", policy::NODE), Some(policy::NODE.to_string()))),
                Leaf::Being(input) => Some((format!("space.{input}"), None)),
                Leaf::Source(scope, name) if scope == DMX => {
                    let channel = dmx_channel_number(&name);
                    channel.and_then(|channel| {
                        played.iter().flat_map(|p| p.patch.nodes.iter().map(move |n| (p, n)))
                            .find(|(_, n)| n.kind == "world"
                                && n.params.get("source").and_then(|v| v.as_str()) == Some("dmx")
                                && n.params.get("channel").and_then(|v| v.as_integer()) == Some(i64::from(channel)))
                            .map(|(p, n)| (prefixed(&p.track, &format!("{}.value", n.id)), Some(p.track.clone())))
                    })
                }
                Leaf::Source(scope, name) => super::address::source_slot(&scope, &name).map(|slot| (slot.to_string(), None)),
                Leaf::Member { track, member } if member == OPEN => {
                    let nodes = played.iter().filter(|p| p.track == track).flat_map(|p| &p.patch.nodes);
                    let gated = nodes.filter(|n| crate::graph::Kind::parse(&n.kind).is_some_and(|k| k.input(OPEN).is_some()));
                    return gated.map(|n| (prefixed(&track, &format!("{}.{OPEN}", n.id)), Some(track.clone()))).collect();
                }
                _ => None,
            };
            one.into_iter().collect()
        };
        let set_by_stage = |n: &str| SOURCES.iter().any(|(s, _, slot)| (*s == CAMERA || *s == TRIGGER) && slot.starts_with(&format!("{n}.")));
        // a route from or to a muted track is off with it; a part's spot is live only when the part played (#1226 U6)
        let live = |t: &Option<String>| t.as_deref().is_none_or(|t| playing(t) || stood.contains(t));
        let mut sensor_routes = Vec::new();
        for (index, r) in self.routes.iter().enumerate() {
            if super::address::sensor_source(&r.from) {
                // #1255 review: a sensor route stands only with a reader of its sensor in the track it lands in (a
                // route left from a removed Motion or Camera spore asks for nothing), and a controls line carries no
                // scale or offset: either one is said, never dropped silently
                for (path, tt) in ends(&r.to) {
                    if !live(&tt) {
                        continue;
                    }
                    let nodes = played.iter().filter(|p| tt.as_deref().is_none_or(|t| p.track == t)).flat_map(|p| &p.patch.nodes);
                    if !super::address::sensor_read_by(&r.from, nodes) {
                        notes.push(format!("route {} → {}: no node reading {} stands in its track – left out", r.from, r.to, r.from));
                        continue;
                    }
                    if r.scale != 1.0 || r.offset != 0.0 {
                        notes.push(format!("route {} → {}: a sensor's value moves its knob over the knob's whole range – the scale {} and offset {} are not carried", r.from, r.to, r.scale, r.offset));
                    }
                    sensor_routes.push(SensorRoute { route: index, source: r.from.clone(), path });
                }
                continue;
            }
            let Some((from, ft)) = ends(&r.from).into_iter().next() else { continue };
            for (to, tt) in ends(&r.to) {
                if !live(&ft) || !live(&tt) {
                    continue;
                }
                clock |= from.starts_with("tempo.");
                if let Some((n, _)) = from.split_once('.').filter(|(n, _)| set_by_stage(n)) {
                    if !outlets.iter().any(|o| o == n) {
                        outlets.push(n.to_string());
                    }
                }
                scene.links.push(link(from.clone(), to, r.scale, r.offset));
                homes.push(Home::Route { index });
            }
        }
        // the clock joins the rig's scene only when a route reads it
        if clock {
            scene.nodes.push(node("tempo", "tempo", &[]));
        }
        for n in &outlets {
            scene.nodes.push(node(n, "add", &[]));
        }
        // the being moves only by the routes its rig wires: no default breath with the sum's level (#492, owner 2026-11-12
        // [rigs]: "Breath with my loudness is a demo remain. Only if i decided the wiring" – `sound:level → being:pulse`)
        scene.nodes.push(node("space", "space", &[]));
        #[cfg(feature = "being")]
        {
            if let Some(c) = self.subject.strip_prefix("character.") {
                scene.being.character = c.split('.').next().unwrap_or(c).to_string();
            }
            for TrackPatch { track, .. } in &played {
                let inst = lib.instrument_for(self.tracks.iter().find(|t| &t.id == track).expect("played"))?;
                scene.being.expose.extend(inst.expose.iter().filter(|e| !inst.event_item(&e.path)).map(|e| prefixed(track, &super::instrument::canonical(&e.path))));
                // #424: the knobs' hover names – the labels the instrument gave its exposed parameters
                for e in inst.expose.iter().filter(|e| !e.label.is_empty() && !inst.event_item(&e.path)) {
                    scene.being.labels.insert(prefixed(track, &super::instrument::canonical(&e.path)), e.label.clone());
                }
            }
            if let Some((_, d)) = self.policy_module(lib)? {
                scene.being.expose.extend(d.params.iter().map(|p| format!("{}.{}", policy::NODE, p.name)));
            }
        }
        // #1226 U2: the rig's carried parts play in the same scene – each under its spot's prefix, its audio at the
        // carrier's `out`, its being at the carrier's `space` – so the canvas (`Bundle::spores`, the same play) has them.
        // (They folded above, before the routes, which may enter a part at its spot, #1226 U6.)
        crate::graph::Graph::build(&scene).map_err(|e| e.context(format!("rig {} flattened", self.subject)))?;
        debug_assert_eq!(homes.len(), scene.links.len(), "one home per link");
        let report = played.iter().flat_map(|p| p.report.iter().cloned()).chain(member_entries).chain(part_report).collect();
        let tracks = played.iter().map(|p| FlattenedTrack { track: p.track.clone(), preset: p.preset.clone() }).chain(part_tracks).collect();
        // #1255: the sensor wires ride with the scene, so a scene that plays the rig (scene_resolve) carries them
        scene.controls = sensor_routes.iter().filter_map(|r| crate::controls::sensor_line(&r.source, &r.path)).map(|line| line + "\n").collect();
        Ok(Flattened { scene, homes, report, tracks, part_tracks: carried_tracks, notes, sensor_routes })
    }

    /// Fold the rigs it carries into `scene` (#1226 U2, body.rs `Attached`): each part plays its own bundle (its own
    /// library, its own extends) and its nodes and links merge here under its spot's prefix – `out`, `space` and `tempo`
    /// stay single, so its audio sums into the carrier's sink and its being wires into the carrier's. Its audio also comes
    /// into the carrier's sum `fft` (#1226 U7: the rig's one ear, `sound:level` = all sound). A part the lookup
    /// does not have, a part that does not play, and a rig already in the chain are notes, not a refused carrier. The
    /// part's links are `Home::Compiled`: the carrier's document does not hold them. Every spot that played goes into
    /// `stood`, so a route into that part (#1226 U6) is live only when it did.
    fn fold_parts(&self, fold: &mut Folding<'_>, parts: Parts, visiting: &mut std::collections::BTreeSet<String>) {
        for a in &self.attached {
            let Some(subject) = a.subject() else { continue };
            let prefix = format!("{}_", a.spot);
            if !visiting.insert(subject.to_string()) {
                fold.notes.push(format!("attach {}: itself in a loop at '{}' – left out", a.rig, a.spot));
                continue;
            }
            let folded = parts(subject).map(|bundle| {
                let lib = bundle.library();
                let chosen = BTreeMap::new();
                let member = super::MemberLayers::default();
                let ctx = PlayContext { lib: &lib, persona: None, mood: None, chosen: &chosen, member: &member };
                let flat = bundle.rig.flattened_visiting(&ctx, parts, visiting);
                (flat, prefix)
            });
            match folded {
                None => fold.notes.push(format!("rig {}: no part {subject} at hand ('{}' at '{}'): it stays silent", self.subject, a.rig, a.spot)),
                Some((Err(e), _)) => fold.notes.push(format!("rig {}: the part {} at '{}' does not play: {e:#}", self.subject, a.rig, a.spot)),
                Some((Ok(f), prefix)) => {
                    fold.stood.insert(a.spot.clone());
                    for node in f.scene.nodes {
                        if SHARED.contains(&node.id.as_str()) {
                            continue;
                        }
                        let mut node = NodeDef { id: format!("{prefix}{}", node.id), ..node };
                        // a code rig's policy drives its own tracks: its strips and targets under the part's prefix
                        if node.id == format!("{prefix}{}", policy::NODE) {
                            policy::reprefix(&mut node, &prefix);
                        }
                        fold.scene.nodes.push(node);
                    }
                    for l in f.scene.links {
                        let from = part_end(&l.from, &prefix);
                        let to = part_end(&l.to, &prefix);
                        fold.scene.links.push(LinkDef { from: from.clone(), to, scale: l.scale, offset: l.offset, map: l.map.clone() });
                        fold.homes.push(Home::Compiled);
                        // #1226 U7: the carrier's sum `fft` is the rig's ear – a part's audio also comes into it, so
                        // `sound:level` on the carrier is all sound (its own tracks' and its parts'), not its drums alone
                        if l.to == "out.in" {
                            fold.scene.links.push(LinkDef { from, to: "fft.in".into(), scale: l.scale, offset: l.offset, map: l.map });
                            fold.homes.push(Home::Compiled);
                        }
                    }
                    #[cfg(feature = "being")]
                    {
                        // a part's being joins the carrier's: the carrier's own character wins, a part names one only
                        // when the carrier names none
                        if fold.scene.being.character.is_empty() {
                            fold.scene.being.character.clone_from(&f.scene.being.character);
                        }
                        fold.scene.being.expose.extend(f.scene.being.expose.iter().map(|e| part_being(&prefix, e)));
                        fold.scene.being.labels.extend(f.scene.being.labels.into_iter().map(|(k, v)| (part_being(&prefix, &k), v)));
                    }
                    fold.report.extend(f.report);
                    // #1226 U9: the tracks the part played are the part's, not boxes of the carrier's canvas; a name
                    // the carrier itself uses stays the carrier's
                    fold.part_tracks.extend(f.tracks.iter().map(|t| t.track.clone())
                        .filter(|t| !self.tracks.iter().any(|own| &own.id == t)));
                    fold.tracks.extend(f.tracks);
                    fold.notes.extend(f.notes);
                }
            }
            visiting.remove(subject);
        }
    }

    /// The tracks that sound summed on their strips (`policy::strip` over them: `mix1` takes the first four, each next
    /// mixer the one before on `in1` – gain 1 – and three more); the last mixer feeds `out` (audio_out) and `fft`. Silent
    /// tracks (#430) have no strip; with nothing but silent tracks `out` and `fft` stay unfed. Every link is compiled.
    fn mix(&self, played: &[TrackPatch], scene: &mut Scene, homes: &mut Vec<Home>) {
        let before = scene.links.len();
        let sounding: Vec<&TrackPatch> = played.iter().filter(|p| p.patch.out.is_some()).collect();
        let last = sounding.len().checked_sub(1).map(|i| policy::strip(i).0);
        for n in 1..=last.unwrap_or(0) {
            let id = format!("mix{n}");
            let (mut gains, mut links) = (Vec::new(), Vec::new());
            if n > 1 {
                gains.push(("gain1".to_string(), 1.0));
                links.push(link(format!("mix{}.out", n - 1), format!("{id}.in1"), 1.0, 0.0));
            }
            for (i, p) in sounding.iter().enumerate().filter(|(i, _)| policy::strip(*i).0 == n) {
                let k = policy::strip(i).1;
                debug_assert!(k <= MIXER_INPUTS);
                gains.push((format!("gain{k}"), self.tracks.iter().find(|t| t.id == p.track).map_or(1.0, |t| t.gain)));
                let out = prefixed(&p.track, p.patch.out.as_deref().expect("a sounding track"));
                // a track's `pan` (−1 left … 1 right): the core's panner between the two speakers of a stereo pair (±30°); a
                // centred track stays as it is. More speakers are the multichannel panner's (#459)
                let pan = self.tracks.iter().find(|t| t.id == p.track).map_or(0.0, |t| t.pan).clamp(-1.0, 1.0);
                let out = if pan.abs() > 1e-4 {
                    let panner = format!("{}_strip_pan", p.track);
                    scene.nodes.push(node(&panner, "pan", &[("azimuth", pan * 30.0)]));
                    links.push(link(out, format!("{panner}.in"), 1.0, 0.0));
                    format!("{panner}.out")
                } else {
                    out
                };
                links.push(link(out, format!("{id}.in{k}"), 1.0, 0.0));
            }
            let params: Vec<(&str, f32)> = gains.iter().map(|(k, g)| (k.as_str(), *g)).collect();
            scene.nodes.push(node(&id, "mixer", &params));
            scene.links.extend(links);
        }
        scene.nodes.push(node("out", "audio_out", &[]));
        scene.nodes.push(node("fft", "fft", &[]));
        if let Some(last) = last {
            scene.links.push(link(format!("mix{last}.out"), "out.in".into(), 1.0, 0.0));
            scene.links.push(link(format!("mix{last}.out"), "fft.in".into(), 1.0, 0.0));
        }
        homes.extend(std::iter::repeat_n(Home::Compiled, scene.links.len() - before));
    }

    /// A code rig's policy as the node `policy`: its module registered as a node kind (the library's descriptor, the
    /// mapping the native library uses too), its seed and parameters, the context it starts with, and the strip of
    /// each `@gain` target (`@gain = { <track> = "mixN.gainK" }`, bound by graph.rs). `@preset` stays unbound: the deck
    /// applies it (#410). Only tracks that sound have a strip (silent ones are refused by `Rig::targets`).
    fn policy_node(&self, lib: &Library, played: &[TrackPatch], persona: Option<&str>, mood: Option<&str>, scene: &mut Scene) -> Result<()> {
        let Some((policy, d)) = self.policy_module(lib)? else { return Ok(()) };
        modreg::register(&d.name, &ModuleDef::of(d));
        let mut params = toml::Table::new();
        if let Some(seed) = policy.seed {
            params.insert("seed".into(), toml::Value::Integer(i64::from(seed)));
        }
        for (k, v) in self.policy_values(persona, mood) {
            params.insert(k, toml::Value::Float(f64::from(v)));
        }
        if let Some(c) = self.subject.strip_prefix("character.") {
            params.insert("character".into(), toml::Value::String(c.split('.').next().unwrap_or(c).to_string()));
        }
        for (k, v) in [("persona", persona), ("mood", mood)] {
            if let Some(v) = v {
                params.insert(k.into(), toml::Value::String(v.to_string()));
            }
        }
        let mut gains = toml::Table::new();
        let sounding: Vec<&TrackPatch> = played.iter().filter(|p| p.patch.out.is_some()).collect();
        for t in self.targets(lib)?.iter().filter(|t| t.member == Member::Gain) {
            if let Some(i) = sounding.iter().position(|p| p.track == t.track) {
                let (n, k) = policy::strip(i);
                gains.insert(t.track.clone(), toml::Value::String(format!("mix{n}.gain{k}")));
            }
        }
        if !gains.is_empty() {
            params.insert(policy::GAIN_TABLE.into(), toml::Value::Table(gains));
        }
        scene.nodes.push(NodeDef { id: policy::NODE.to_string(), kind: format!("{}{}", modreg::PREFIX, d.name), params });
        Ok(())
    }
}
