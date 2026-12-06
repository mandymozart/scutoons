//! Wiring on the being (#431, W1 of research/MODULE-WIRING.md; owner 2026-11-09: on the being as it is, the Wire side of
//! the one stage). Nothing is decided here (RULES A1): the ports, their addresses and every cable's home are the core's
//! wiring, a gesture is `Bundle::connected` / `cut` on the document that holds the cable, whether it may stand is
//! `rig::validate`, its sentence is shown as it comes. The ports a dragged cable may reach are the core's answer too: each
//! is tried. The draft is a TOML file (the rig, the instruments that changed, the server version it was made on): the
//! offline copy beside the server's drafts (rigs.rs).
use anyhow::{Context, Result};
use deck_space::rig::address::{BEING, SOURCES};
use deck_space::rig::bundle::Played;
use deck_space::rig::edit::Op;
use deck_space::rig::content::Scope;
use deck_space::rig::validate;
use deck_space::rig::wiring::Home;
use deck_space::rig::{Bundle, Instrument, Preset, Rig};
use deck_space::space::being::Level;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// one cable into an input
#[derive(Debug, Clone, PartialEq)]
pub struct Cable {
    /// the other end's address, its node's id and its port (`""` address: a node of the scene's own)
    pub from: String,
    pub home: Home,
}

/// one port a cable can end at
#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    /// the flattened node's id: the graph's, so the being's point
    pub node: String,
    pub name: String,
    pub input: bool,
    pub ty: &'static str,
    /// the cable's name for it (`voice:voice.out`)
    pub address: String,
    /// the track it belongs to
    pub track: String,
    /// the cables feeding an input
    pub cables: Vec<Cable>,
}

/// every port of the played rig's tracks
pub fn ports(played: &Played) -> Result<Vec<Port>> {
    let w = played.wiring()?;
    let home = |k: usize| -> Home { played.homes.get(k).cloned().unwrap_or(Home::Bound) };
    // a cable's other end: its address, else the compiled slot it is
    let source = |n: usize, port: &str| w.nodes[n].address(port).unwrap_or_else(|| format!("{}.{port}", w.nodes[n].id));
    let mut out = Vec::new();
    for (i, n) in w.nodes.iter().enumerate() {
        for (input, list) in [(true, &n.inputs), (false, &n.outputs)] {
            for p in list {
                let Some(address) = n.address(&p.name) else { continue };
                let cables = if input {
                    w.links.iter().enumerate().filter(|(_, l)| l.to == i && l.input == p.name).map(|(k, l)| Cable { from: source(l.from, &l.out), home: home(k) }).collect()
                } else {
                    Vec::new()
                };
                out.push(Port { node: n.id.clone(), name: p.name.clone(), input, ty: p.ty, address, track: n.track.clone(), cables });
            }
        }
    }
    // what a rig reads from outside its tracks, and the being's inputs: no marks on the stage, the typeahead finds them
    for (scope, name, _) in SOURCES {
        out.push(Port { node: String::new(), name: name.to_string(), input: false, ty: "control", address: format!("{scope}:{name}"), track: String::new(), cables: Vec::new() });
    }
    if let Some((b, being)) = w.nodes.iter().enumerate().find(|(_, n)| n.id == "space") {
        for p in being.inputs.iter().filter(|p| p.ty == "control") {
            let cables = w.links.iter().enumerate().filter(|(_, l)| l.to == b && l.input == p.name).map(|(k, l)| Cable { from: source(l.from, &l.out), home: home(k) }).collect();
            out.push(Port { node: being.id.clone(), name: p.name.clone(), input: true, ty: p.ty, address: format!("{BEING}:{}", p.name), track: String::new(), cables });
        }
    }
    Ok(out)
}

/// what a port is seen as from outside its track (#457): an output nothing inside takes, or the instrument's own; a free
/// audio input
fn is_outlet(bundle: &Bundle, ports: &[Port], p: &Port) -> bool {
    if p.input {
        return p.ty == "audio" && p.cables.is_empty();
    }
    let own = bundle.rig.tracks.iter().find(|t| t.id == p.track).and_then(|t| bundle.instruments.iter().find(|i| i.id == t.instrument)).and_then(|i| i.out.as_deref());
    let local = p.address.split_once(':').map_or(p.address.as_str(), |(_, l)| l);
    let is_out = own.is_some_and(|o| o == local || format!("{o}.out") == local);
    is_out || !ports.iter().any(|q| q.track == p.track && q.cables.iter().any(|c| c.from == p.address))
}

/// One level of the tree on the stage (#457): the path's last step, or the rig. At the rig each track is one body with only
/// its outlets; inside a track all its nodes and ports. The answer: what the being shows, and which ports are at the level.
pub fn level(bundle: &Bundle, ports: &[Port], node_ids: &[String], core_node: usize, track: Option<&str>) -> (Level, Vec<bool>) {
    let index = |id: &str| node_ids.iter().position(|n| n == id);
    let mut shown: Vec<Option<usize>> = vec![None; node_ids.len()];
    let mut visible = vec![false; ports.len()];
    let mut outlets = Vec::new();
    match track {
        None => {
            shown[core_node] = Some(core_node);
            let mut first: Vec<(String, usize)> = Vec::new();
            for p in ports.iter().filter(|p| !p.track.is_empty()) {
                let Some(n) = index(&p.node) else { continue };
                let rep = match first.iter().find(|(t, _)| *t == p.track) {
                    Some((_, r)) => *r,
                    None => {
                        first.push((p.track.clone(), n));
                        n
                    }
                };
                shown[n] = Some(rep);
            }
        }
        Some(track) => {
            for p in ports.iter().filter(|p| p.track == track) {
                if let Some(n) = index(&p.node) {
                    shown[n] = Some(n);
                }
            }
        }
    }
    for (i, p) in ports.iter().enumerate() {
        // the sources and the being's inputs: at every level, without a place on the stage
        if p.track.is_empty() {
            visible[i] = true;
            continue;
        }
        let here = match track {
            None => is_outlet(bundle, ports, p),
            Some(t) => p.track == t,
        };
        if let (true, Some(n)) = (here, index(&p.node)) {
            visible[i] = true;
            outlets.push((n, p.name.clone(), p.input));
        }
    }
    (Level { shown, outlets, ..Default::default() }, visible)
}

/// `a` joined to `b` (dragged either way): the changed bundle, or the core's sentence
pub fn connect(bundle: &Bundle, a: &Port, b: &Port) -> Result<Bundle, String> {
    let (from, to) = if a.input && !b.input { (b, a) } else { (a, b) };
    checked(bundle.connected(&from.address, &to.address)?)
}

/// a track's gain set; the changed bundle
pub fn set_gain(bundle: &Bundle, track: &str, gain: f32) -> Result<Bundle, String> {
    checked(bundle.track_set(&Op::SetTrack { id: track.to_string(), instrument: None, preset: None, gain: Some(gain), pan: None, mute: None })?)
}

/// a track's pan set (−1 … 1); the changed bundle
pub fn set_pan(bundle: &Bundle, track: &str, pan: f32) -> Result<Bundle, String> {
    checked(bundle.track_set(&Op::SetTrack { id: track.to_string(), instrument: None, preset: None, gain: None, pan: Some(pan), mute: None })?)
}

/// a value inside a track (`node.port`); the changed bundle
pub fn set_value(bundle: &Bundle, track: &str, path: &str, value: f32) -> Result<Bundle, String> {
    checked(bundle.value_set(track, path, value)?)
}

/// a track muted or not; the changed bundle
pub fn set_mute(bundle: &Bundle, track: &str, mute: bool) -> Result<Bundle, String> {
    checked(bundle.track_set(&Op::SetTrack { id: track.to_string(), instrument: None, preset: None, gain: None, pan: None, mute: Some(mute) })?)
}

/// the last cable into input `port` taken off: the bundle without it, and the address it came from
pub fn pulled(bundle: &Bundle, port: &Port) -> Result<(Bundle, String), String> {
    let cable = port.cables.last().ok_or_else(|| format!("nothing feeds {}", port.address))?;
    Ok((bundle.cut(&cable.from, &port.address, &cable.home)?, cable.from.clone()))
}

/// the cable into `port` cut
pub fn cut(bundle: &Bundle, port: &Port) -> Result<Bundle, String> {
    checked(pulled(bundle, port)?.0)
}

/// the cable into `port` moved to the input `to`
pub fn moved(bundle: &Bundle, ports: &[Port], port: &Port, to: &Port) -> Result<Bundle, String> {
    let (without, from) = pulled(bundle, port)?;
    let source = ports.iter().find(|p| p.address == from).ok_or_else(|| format!("{from} is not a port"))?;
    connect(&without, source, to)
}

/// which ports a cable from `start` may reach: each tried on the core (the dragged one itself: no)
pub fn reachable(bundle: &Bundle, ports: &[Port], start: &Port) -> Vec<bool> {
    ports.iter().map(|q| q.address != start.address && q.input != start.input && connect(bundle, start, q).is_ok()).collect()
}

/// which inputs the cable into `port` may be moved to
pub fn reachable_moved(bundle: &Bundle, ports: &[Port], port: &Port) -> Vec<bool> {
    let Ok((without, from)) = pulled(bundle, port) else { return vec![false; ports.len()] };
    let Some(source) = ports.iter().find(|p| p.address == from) else { return vec![false; ports.len()] };
    ports.iter().map(|q| q.input && q.address != port.address && connect(&without, source, q).is_ok()).collect()
}

/// the bundle as the core's validate judges it
pub(crate) fn checked(bundle: Bundle) -> Result<Bundle, String> {
    let problems = validate::bundle_problems(&bundle);
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(bundle)
}

/// the draft: the server version it was made on, the rig, and the instruments that differ from the rig's own
#[derive(Serialize, Deserialize)]
struct Draft {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<u64>,
    rig: Rig,
    #[serde(default, rename = "instrument")]
    instruments: Vec<Instrument>,
    #[serde(default, rename = "preset")]
    presets: Vec<Preset>,
    /// the descriptors of modules a new track plays
    #[serde(default, rename = "module", skip_serializing_if = "Vec::is_empty")]
    modules: Vec<deck_catalog::Descriptor>,
    /// its changed instruments and presets as the base had them they were changed on (the outbox only)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    from_instruments: Vec<Instrument>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    from_presets: Vec<Preset>,
    /// the exact copies its pins name, for a base that has newer pins (the outbox only)
    #[serde(default, skip_serializing_if = "Scope::is_empty")]
    placements: Scope,
}

fn draft(base: &Bundle, bundle: &Bundle, version: Option<u64>) -> Draft {
    let instruments = bundle.instruments.iter().filter(|i| !base.instruments.contains(i)).cloned().collect();
    let presets = bundle.presets.iter().filter(|p| !base.presets.contains(p)).cloned().collect();
    let modules = bundle.modules.iter().filter(|m| !base.modules.iter().any(|x| x.name == m.name)).cloned().collect();
    Draft { version, rig: bundle.rig.clone(), instruments, presets, modules, from_instruments: Vec::new(), from_presets: Vec::new(), placements: Scope::default() }
}

/// what `bundle` changes of `base`, as the rig's outbox entry carries it
pub fn difference(base: &Bundle, bundle: &Bundle) -> serde_json::Value {
    let d = draft(base, bundle, None);
    let from_instruments = base.instruments.iter().filter(|i| d.instruments.iter().any(|x| x.id == i.id)).cloned().collect();
    let from_presets = base.presets.iter().filter(|p| d.presets.iter().any(|x| x.id == p.id)).cloned().collect();
    serde_json::to_value(Draft { from_instruments, from_presets, placements: bundle.placements.clone(), ..d }).unwrap_or_default()
}

/// `base` with the presets an outbox entry's were changed on in place of its own
pub fn made_from(difference: &serde_json::Value, mut base: Bundle) -> Bundle {
    let from = serde_json::from_value::<Draft>(difference.clone()).map(|d| d.from_presets).unwrap_or_default();
    for p in &mut base.presets {
        if let Some(was) = from.iter().find(|f| f.id == p.id) {
            *p = was.clone();
        }
    }
    base
}

/// an outbox entry's difference over `base`; one that no longer reads leaves `base`
pub fn over(difference: &serde_json::Value, base: &Bundle) -> Bundle {
    match serde_json::from_value::<Draft>(difference.clone()).map_err(|e| e.to_string()).and_then(|d| apply(d, base)) {
        Ok(b) => b,
        Err(e) => {
            tracing::warn!("the rig's kept copy: {e}, left out");
            base.clone()
        }
    }
}

/// a draft file's text as the outbox carries it: the version it was made on and its difference
pub fn draft_text(text: &str) -> Option<(Option<u64>, serde_json::Value)> {
    let d = toml::from_str::<Draft>(text).ok()?;
    Some((d.version, serde_json::to_value(Draft { version: None, ..d }).ok()?))
}

fn apply(d: Draft, base: &Bundle) -> Result<Bundle, String> {
    let mut b = Bundle { rig: d.rig, ..base.clone() };
    for i in d.instruments {
        match b.instruments.iter().position(|x| x.id == i.id) {
            // only turned: the turns go onto the base's nodes and cables, which may be newer
            Some(at) if d.from_instruments.iter().any(|from| from.id == i.id && i.with_values_of(from) == *from) => b.instruments[at] = b.instruments[at].with_values_of(&i),
            Some(at) => b.instruments[at] = i,
            // a new track's instrument
            None => b.instruments.push(i),
        }
    }
    for p in d.presets {
        match b.presets.iter().position(|x| x.id == p.id) {
            Some(at) => b.presets[at] = p,
            // A deliberately saved derivative need not have been in the rig's original catalog bundle.
            None => b.presets.push(p),
        }
    }
    for m in d.modules {
        if !b.modules.iter().any(|x| x.name == m.name) {
            b.modules.push(m);
        }
    }
    let Scope { instruments, presets, modules } = d.placements;
    for (mine, has) in [(instruments, &mut b.placements.instruments), (presets, &mut b.placements.presets), (modules, &mut b.placements.modules)] {
        for (key, copy) in mine {
            has.entry(key).or_insert(copy);
        }
    }
    checked(b)
}

/// the draft file `--draft` names over `base`, if it is there and still valid
pub fn load_draft(path: &Path, base: &Bundle) -> Bundle {
    let Ok(text) = std::fs::read_to_string(path) else { return base.clone() };
    let read = toml::from_str::<Draft>(&text).map_err(|e| e.to_string()).and_then(|d| apply(d, base));
    match read {
        Ok(b) => {
            tracing::info!("draft: {}", path.display());
            b
        }
        Err(e) => {
            tracing::warn!("draft {}: {e}, left out", path.display());
            base.clone()
        }
    }
}

/// the server version the draft file was made on; None: no file, or not readable (Some(None): made on no server version)
pub fn draft_version(path: &Path) -> Option<Option<u64>> {
    let text = std::fs::read_to_string(path).ok()?;
    toml::from_str::<Draft>(&text).ok().map(|d| d.version)
}

pub fn save_draft(path: &Path, base: &Bundle, bundle: &Bundle, version: Option<u64>) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let text = toml::to_string(&draft(base, bundle, version)).context("the draft as TOML")?;
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catpope() -> (Bundle, Vec<Port>) {
        let b = Bundle::core("character.catpope").expect("the core rig").expect("it reads");
        let p = again(&b);
        (b, p)
    }

    fn again(b: &Bundle) -> Vec<Port> {
        ports(&b.play(None, None).expect("it plays")).expect("it wires")
    }

    fn port<'a>(all: &'a [Port], address: &str) -> &'a Port {
        all.iter().find(|p| p.address == address).unwrap_or_else(|| panic!("no port {address}"))
    }

    fn draft_file(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("deck-editor-{name}-{}", std::process::id())).join("rig.toml")
    }

    #[test]
    fn the_ports_are_the_tracks_by_their_addresses() {
        let (_, p) = catpope();
        assert!(!port(&p, "voice:voice.out").input);
        assert_eq!(port(&p, "voice:voice.cv").cables[0].from, "voice:melody.cv");
        assert!(p.iter().all(|x| x.address.contains(':')), "every port is addressed");
        assert!(port(&p, "being:pulse").cables.is_empty(), "no default breath: only a wire moves the being (#492)");
    }

    #[test]
    fn a_dragged_cable_lands_and_plays() {
        let (b, p) = catpope();
        let next = connect(&b, port(&p, "voice:voice.out"), port(&p, "drone:mix.in3")).expect("it may stand");
        assert_eq!(next.rig.routes.len(), b.rig.routes.len() + 1);
        assert_eq!(port(&again(&next), "drone:mix.in3").cables[0].from, "voice:voice.out");
    }

    #[test]
    fn dragged_from_the_input_it_is_the_same_cable() {
        let (b, p) = catpope();
        let a = connect(&b, port(&p, "voice:voice.out"), port(&p, "drone:mix.in3")).expect("forwards");
        let c = connect(&b, port(&p, "drone:mix.in3"), port(&p, "voice:voice.out")).expect("backwards");
        assert_eq!(a.rig, c.rig);
    }

    #[test]
    fn a_wrong_type_is_refused_with_the_cores_sentence() {
        let (b, p) = catpope();
        let e = connect(&b, port(&p, "voice:voice.out"), port(&p, "drone:drone.freq")).expect_err("audio into a control input");
        assert!(e.contains("cannot feed"), "{e}");
    }

    #[test]
    fn a_cable_inside_a_track_can_be_drawn() {
        let (b, p) = catpope();
        let next = connect(&b, port(&p, "drone:drone.out"), port(&p, "drone:fifth.cv")).expect("the instrument holds it");
        assert_eq!(port(&again(&next), "drone:fifth.cv").cables[0].from, "drone:drone.out");
    }

    #[test]
    fn a_cable_is_cut_and_gone() {
        let (b, p) = catpope();
        let next = cut(&b, port(&p, "voice:voice.cv")).expect("the instrument's link");
        assert!(port(&again(&next), "voice:voice.cv").cables.is_empty());
    }

    #[test]
    fn a_cable_is_moved_to_another_input() {
        let (b, p) = catpope();
        let next = moved(&b, &p, port(&p, "voice:voice.cv"), port(&p, "drone:mix.in3")).expect("moved");
        let q = again(&next);
        assert!(port(&q, "voice:voice.cv").cables.is_empty());
        assert_eq!(port(&q, "drone:mix.in3").cables[0].from, "voice:melody.cv");
    }

    #[test]
    fn a_dragged_cable_can_reach_something_and_not_a_control_input() {
        let (b, p) = catpope();
        let r = reachable(&b, &p, port(&p, "voice:melody.cv"));
        let can: Vec<&str> = p.iter().zip(&r).filter(|(_, ok)| **ok).map(|(q, _)| q.address.as_str()).collect();
        assert!(can.contains(&"drone:mix.in3"), "{can:?}");
        assert!(!can.contains(&"voice:voice.freq"), "{can:?}");
    }

    #[test]
    fn a_reload_shows_the_same_cables_rig_and_instrument() {
        let (b, p) = catpope();
        let a = connect(&b, port(&p, "voice:voice.out"), port(&p, "drone:mix.in3")).expect("a route");
        let next = cut(&a, port(&p, "voice:voice.cv")).expect("an instrument's link");
        let file = draft_file("draft");
        save_draft(&file, &b, &next, Some(41)).expect("written");
        let read = load_draft(&file, &b);
        assert_eq!((&read.rig, &read.instruments), (&next.rig, &next.instruments));
        assert_eq!(draft_version(&file), Some(Some(41)), "the server version it was made on");
        std::fs::remove_file(&file).ok();
    }

    fn node_ids(p: &[Port]) -> Vec<String> {
        let mut ids: Vec<String> = p.iter().map(|q| q.node.clone()).collect();
        ids.dedup();
        ids.push("being".to_string());
        ids
    }

    #[test]
    fn from_outside_a_track_is_one_body_with_only_its_outlets() {
        let (b, p) = catpope();
        let ids = node_ids(&p);
        let core = ids.len() - 1;
        let (l, visible) = level(&b, &p, &ids, core, None);
        let seen: Vec<&str> = p.iter().zip(&visible).filter(|(_, v)| **v).map(|(q, _)| q.address.as_str()).collect();
        assert!(seen.contains(&"voice:voice.out"), "{seen:?}");
        assert!(seen.contains(&"drone:mix.in3"), "a free audio input: {seen:?}");
        assert!(!seen.contains(&"voice:voice.cv"), "fed inside the track: {seen:?}");
        assert!(!seen.contains(&"voice:melody.cv"), "taken inside the track: {seen:?}");
        assert!(!seen.contains(&"drone:drone.out"), "taken inside the track: {seen:?}");
        let reps: std::collections::BTreeSet<usize> = l.shown.iter().flatten().copied().collect();
        assert_eq!(reps.len(), 3, "two tracks and the being: {:?}", l.shown);
    }

    #[test]
    fn inside_a_track_is_all_of_it_and_nothing_else() {
        let (b, p) = catpope();
        let ids = node_ids(&p);
        let (l, visible) = level(&b, &p, &ids, ids.len() - 1, Some("voice"));
        assert!(p.iter().zip(&visible).all(|(q, v)| *v == (q.track == "voice" || q.track.is_empty())));
        assert_eq!(l.shown.iter().flatten().count(), 2, "melody and voice: {:?}", l.shown);
    }

    #[test]
    fn a_reload_shows_the_same_preset_values() {
        let (b, _) = catpope();
        let next = set_value(&b, "drone", "drone.gain", 0.33).expect("set");
        let file = draft_file("values");
        save_draft(&file, &b, &next, None).expect("written");
        assert_eq!(draft_version(&file), Some(None));
        assert_eq!(load_draft(&file, &b).presets, next.presets);
        std::fs::remove_file(&file).ok();
    }

    #[test]
    fn the_sound_and_the_clock_are_offered_to_a_being_input() {
        let (b, p) = catpope();
        let r = reachable(&b, &p, port(&p, "being:bounce"));
        let can: Vec<&str> = p.iter().zip(&r).filter(|(_, ok)| **ok).map(|(q, _)| q.address.as_str()).collect();
        assert!(can.contains(&"sound:level") && can.contains(&"clock:beat"), "{can:?}");
    }

    /// T6: a rig with a pinned track takes an edit and gets it back from the outbox, also over a base without that copy;
    /// the pinned copy and the newest document of its id stay as they are
    #[test]
    fn a_pinned_rig_takes_an_edit_and_gets_it_back() {
        use deck_space::rig::content::{Pin, Stored};
        let (newest, _) = catpope();
        let mut b = newest.clone();
        let pin = Pin { id: "drone.base".into(), version: "0123456789abcdef".into(), bundle_version: None };
        let mut old = b.presets.iter().find(|p| p.id == pin.id).expect("its preset").clone();
        old.values.insert("drone.gain".into(), 0.22);
        b.rig.tracks.iter_mut().find(|t| t.id == "drone").expect("the drone").preset_pin = Some(pin.clone());
        assert!(checked(b.clone()).expect_err("its exact copy is not there").contains("missing"));
        let stored = Stored { id: pin.id.clone(), version: pin.version.clone(), data: serde_json::to_value(&old).expect("JSON"), bundle_version: None, wasm: None, modules: Default::default(), parent: None };
        b.placements.presets.insert(pin.key(), stored);
        let next = set_gain(&b, "drone", 0.4).expect("a pinned rig is edited");
        let dir = std::env::temp_dir().join(format!("deck-editor-pinned-{}", std::process::id()));
        let outbox = crate::autosave::Outbox::at(&dir);
        outbox.put(&crate::autosave::Entry::new("rig", "character.catpope", Some(3), difference(&b, &next)));
        let kept = outbox.get("rig", "character.catpope").expect("kept");
        assert_eq!(over(&kept.body, &b), next);
        assert_eq!(over(&kept.body, &newest).rig, next.rig, "over a base that has no such copy");
        std::fs::remove_dir_all(&dir).ok();
        let e = set_value(&next, "drone", "drone.gain", 0.1).expect_err("a pinned copy is not turned");
        assert!(e.contains("drone.base@0123456789abcdef"), "{e}");
        let played = next.play(None, None).expect("it plays");
        assert_eq!(played.value("drone_drone.gain"), Some(0.22), "the pinned copy's value");
    }

    #[test]
    fn a_broken_draft_is_left_out() {
        let (b, _) = catpope();
        let file = draft_file("broken");
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(&file, "not toml [").expect("written");
        assert_eq!(load_draft(&file, &b).rig, b.rig);
        std::fs::remove_file(&file).ok();
    }
}
