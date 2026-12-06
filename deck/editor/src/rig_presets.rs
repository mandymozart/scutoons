//! The rig's presets in Build (decisions/deck.md [deck-editor], provisional; the rules are deck-space rig_preset.rs): the
//! inspector's PRESET line, a preset loaded into the working state (which saves itself as the rig's draft), the working
//! state saved as a new preset or over the loaded one (a factory one derives), Play's Keep, and a scene member's preset.
use crate::inspector::PresetLine;
use deck_space::rig::rig_preset::{self, RigPreset, Saved, Values};
use deck_space::rig::{Bundle, PresetBook};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::Instant;

/// The working state as the core reads it for the PRESET lines, read again only when the documents or the catalog changed:
/// the lines are drawn every frame.
#[derive(Default)]
pub struct Seen(RefCell<Option<State>>);

struct State {
    bundle: Bundle,
    listed: u64,
    values: Result<Values, String>,
    /// each track's preset against the catalog's
    dirty: BTreeMap<String, bool>,
}

impl Seen {
    /// `listed` counts the catalog's changes, `book` is its presets
    fn read<T>(&self, bundle: &Bundle, listed: u64, book: impl FnOnce() -> PresetBook, get: impl FnOnce(&State) -> T) -> T {
        let mut seen = self.0.borrow_mut();
        if !seen.as_ref().is_some_and(|s| s.listed == listed && s.bundle == *bundle) {
            let book = book();
            let dirty = bundle.rig.tracks.iter().filter_map(|t| Some((t.id.clone(), bundle.track_dirty(&t.id, &book)?))).collect();
            *seen = Some(State { bundle: bundle.clone(), listed, values: rig_preset::values_of(bundle), dirty });
        }
        get(seen.as_ref().expect("read above"))
    }
}

impl crate::App {
    fn preset_state<T>(&self, get: impl FnOnce(&State) -> T) -> T {
        self.rigs.seen.read(&self.stage.bundle, self.rigs.listed, || self.rigs.book(), get)
    }

    /// the rig's knobs as its documents have them, by their addresses
    fn preset_values(&self) -> Result<Values, String> {
        self.preset_state(|s| s.values.clone())
    }

    fn preset_taken(&self) -> Vec<String> {
        self.rigs.preset_ids()
    }

    /// the PRESET line of the rig's inspector; none shown while a scene is open (a member has its own)
    pub(crate) fn preset_line(&self) -> PresetLine {
        if self.scene.is_some() {
            return PresetLine::default();
        }
        let presets = self.rigs.presets(&self.stage.bundle.rig.subject);
        let loaded = self.rigs.preset.as_ref().map(|l| &l.preset).filter(|p| p.rig == self.stage.bundle.rig.subject);
        PresetLine {
            shown: true,
            names: presets.iter().map(|p| p.name.clone()).collect(),
            loaded: loaded.and_then(|l| presets.iter().position(|p| p.id == l.id)),
            dirty: loaded.is_some_and(|l| self.preset_state(|s| s.values.as_ref().is_ok_and(|now| l.dirty(now)))),
            factory: loaded.is_some_and(|l| l.factory),
            // the loaded one the listing no longer knows is still the working state's preset, not "none"
            held: loaded.filter(|l| !presets.iter().any(|p| p.id == l.id)).map(|l| l.name.clone()),
            ..Default::default()
        }
    }

    /// the PRESET line of a rig track's inspector: the presets of its instrument (none = the instrument's own), the one
    /// on it, pinned when a placement holds an old version of it
    fn track_preset_line(&self, track: &deck_space::rig::Track) -> PresetLine {
        let presets: Vec<&deck_space::rig::Preset> = self.stage.bundle.presets.iter().filter(|p| p.instrument == track.instrument).collect();
        // the preset the track holds (Core's one lookup): the pin's exact version and bundle receipt, whether the
        // bare id still lists or not – a held label ("name@version") only when the pin or the listing calls for it
        let held = self.stage.bundle.held_preset(track);
        let pinned = track.preset_pin.is_some();
        PresetLine {
            shown: true,
            names: presets.iter().map(|p| p.id.clone()).collect(),
            loaded: track.preset.as_ref().and_then(|id| presets.iter().position(|p| &p.id == id)),
            // a pinned one's receipt decides "factory", not the newest catalog entry; an unpinned one asks it
            factory: if pinned { held.as_ref().is_some_and(|h| h.bundle_version.is_some()) } else { track.preset.as_ref().is_some_and(|id| self.rigs.catalog().is_some_and(|c| c.factory.contains_key(&format!("preset:{id}")))) },
            dirty: self.preset_state(|s| s.dirty.get(&track.id).copied().unwrap_or_default()),
            over: false,
            pinned,
            held: held.filter(|h| !h.listed || h.version.is_some()).map(|h| match &h.version { Some(v) => format!("{}@{v}", h.name), None => h.name }),
            none: true,
            // This first save unit derives a catalog factory preset. Own overwrite and Own values remain open.
            saving: track.preset.as_ref().is_some_and(|id| self.rigs.catalog().is_some_and(|c| c.factory.contains_key(&format!("preset:{id}")))) && track.preset_pin.is_none(),
            none_text: "the instrument's own",
            ..Default::default()
        }
    }

    /// the PRESET line a scene member's inspector picks its rig's presets on (none = the rig's own values)
    pub(crate) fn member_preset_line(&self, m: usize) -> PresetLine {
        let Some(view) = self.scene.as_ref() else { return PresetLine::default() };
        if view.edit.members.get(m).is_none() { return PresetLine::default() }
        let presets = view.edit.presets(m);
        let on = view.edit.preset(m);
        PresetLine {
            shown: true,
            names: presets.iter().map(|p| p.name.clone()).collect(),
            loaded: on.and_then(|id| presets.iter().position(|p| p.id == id)),
            factory: on.and_then(|id| presets.iter().find(|p| p.id == id)).is_some_and(|p| p.factory),
            // a rig preset has no pin (a holder's is a plain id): an unlisted one is "not listed", never "pinned"
            held: on.filter(|id| !presets.iter().any(|p| p.id == *id)).map(String::from),
            none: true,
            saving: false,
            none_text: "the rig's own values",
            ..Default::default()
        }
    }

    /// the inspector's one PRESET line of the current selection (#1144): the rig's, a track's instrument's, else none
    pub(crate) fn inspector_preset_line(&self) -> PresetLine {
        let mut line = match &self.sel {
            crate::inspector::Sel::Track(id) => self.stage.bundle.rig.tracks.iter().find(|t| &t.id == id).map(|t| self.track_preset_line(t)).unwrap_or_default(),
            _ => self.preset_line(),
        };
        if self.scene.is_none() {
            let rig = &self.stage.bundle.rig.subject;
            let loaded = self.rigs.preset.as_ref().map(|l| &l.preset).filter(|p| &p.rig == rig).map(|p| p.id.as_str());
            line.rows = self.stage.apply.rows(&self.sel, rig, loaded);
        }
        line
    }

    /// The PRESET select's list (the kit's typeahead menu, #455): every preset of the line – the seventh and the rest
    /// too, at any width – "none · …" first where the line has it; a pick takes the line's own route (`pick`).
    pub(crate) fn open_presets(&mut self, x: f32, y: f32) {
        let member = self.scene.as_ref().filter(|v| v.inside.is_none()).and_then(|v| v.member());
        let (line, list) = match member {
            Some(m) => (self.member_preset_line(m), crate::PresetList::Member),
            None if matches!(self.sel, crate::inspector::Sel::Track(_)) => (self.inspector_preset_line(), crate::PresetList::Track),
            None => (self.preset_line(), crate::PresetList::Rig),
        };
        if !line.shown {
            return;
        }
        let on = |i: usize| if line.on(i) { "on" } else { "" };
        let items = line.choices().into_iter().map(|(i, label)| deck_kit::editor::typeahead::Item { id: i, label, detail: on(i).to_string() }).collect::<Vec<_>>();
        if items.is_empty() {
            return;
        }
        self.menu = Some(crate::Menu { ta: deck_kit::editor::typeahead::Typeahead::new(items, x, y), from: None, far: None, rigs: false, add: Vec::new(), far_new: None, scene: None, preset: Some(list) });
    }

    /// A rig track's preset picked on its PRESET line (`usize::MAX`: none, the instrument's own values). An undo step;
    /// the preset's values are the instrument's where they sit, out-of-range ones clamped by the replay.
    pub(crate) fn track_preset(&mut self, i: usize) {
        let (x, y) = self.cursor;
        let crate::inspector::Sel::Track(id) = self.sel.clone() else { return };
        let Some(track) = self.stage.bundle.rig.tracks.iter().find(|t| t.id == id) else { return };
        let instrument = track.instrument.clone();
        let preset = match i {
            usize::MAX => Some(String::new()),
            i => self.stage.bundle.presets.iter().filter(|p| p.instrument == instrument).nth(i).map(|p| p.id.clone()),
        };
        let Some(preset) = preset else { return };
        self.stage.apply.clear_missing();
        let said = if preset.is_empty() { format!("track {id}: the instrument's own values") } else { format!("track {id} on the preset {preset}") };
        match self.stage.bundle.track_set(&deck_space::rig::edit::Op::SetTrack { id: id.clone(), instrument: None, preset: Some(preset), gain: None, pan: None, mute: None }).and_then(crate::wires::checked) {
            Ok(next) => {
                let before = self.stage.bundle.clone();
                if self.take(next, x, y) {
                    self.undo.push(before);
                    self.note(said);
                }
            }
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// The rig's preset `i` into its working state: its knobs where the preset puts them (an undo step; in Edit it saves
    /// itself as the rig's draft, in Play it is dropped on Stop).
    pub(crate) fn preset_load(&mut self, i: usize) {
        let (x, y) = self.cursor;
        let Some(p) = self.rigs.presets(&self.stage.bundle.rig.subject).into_iter().nth(i) else { return };
        self.stage.apply.clear_missing();
        let (next, missing) = p.load_report(&self.stage.bundle);
        let before = self.stage.bundle.clone();
        if self.take(next, x, y) {
            self.undo.push(before);
            self.stage.apply.load_missing(&p.rig, &p.id, missing);
            self.note(format!("preset {} loaded into the working state", p.name));
            self.rigs.preset = Some(self.rigs.loaded(p));
        }
    }

    /// the working state saved as a new preset named `name`
    pub(crate) fn preset_save_as(&mut self, name: &str) {
        let (x, y) = self.cursor;
        if name.trim().is_empty() {
            return self.refuse("a preset has a name".into(), x, y);
        }
        if let crate::inspector::Sel::Track(track) = &self.sel {
            if self.scene.is_some() || self.playing() {
                return self.refuse("save an instrument preset from the rig's Edit working state".into(), x, y);
            }
            match self.rigs.save_instrument_preset(&self.stage.bundle, track, name) {
                Ok(()) => self.note("saving own instrument preset … the working copy stays until the server accepts it".into()),
                Err(why) => self.refuse(why, x, y),
            }
            return;
        }
        let taken = self.preset_taken();
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        match self.preset_values() {
            Ok(now) => self.preset_send(RigPreset::of_values(&self.stage.bundle.rig.subject, name, now, &taken), String::new()),
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// the loaded preset saved with the working state: your own overwritten, a factory one stays and a derived one is yours
    pub(crate) fn preset_save(&mut self) {
        let Some(loaded) = self.rigs.preset.clone().map(|l| l.preset) else { return };
        let taken = self.preset_taken();
        let taken: Vec<&str> = taken.iter().map(String::as_str).collect();
        let now = match self.preset_values() {
            Ok(now) => now,
            Err(why) => return self.refuse(why, self.cursor.0, self.cursor.1),
        };
        match loaded.save(&now, &taken) {
            Saved::Over(p) => self.preset_send(p, String::new()),
            Saved::Derived(p) => self.preset_send(p, format!(" – the factory preset {} stays, this one names it as its origin", loaded.name)),
        }
    }

    fn preset_send(&mut self, p: RigPreset, why: String) {
        let name = p.name.clone();
        let said = self.rigs.save_preset(p).unwrap_or_else(|| format!("preset {name} saving …"));
        self.note(format!("{said}{why}"));
    }

    /// Play's Keep: what Play changed is the working state now – Stop keeps it, and it saves itself (the live layer is not
    /// kept: only your hand)
    pub(crate) fn keep_play(&mut self) {
        let hand: Vec<(String, f32)> = self.stage.knobs.iter().map(|k| (k.path.clone(), self.stage.saved(k.node, &k.port))).collect();
        let (bundle, undo, scene) = (self.stage.bundle.clone(), self.undo.len(), self.scene.as_ref().map(|v| v.edit.doc.clone()));
        let Some(left) = self.play.left.as_mut() else { return };
        (left.bundle, left.knobs, left.undo, left.scene) = (bundle, hand, undo, scene);
        self.play.touched = false;
        if self.scene.is_none() {
            let (x, y) = self.cursor;
            self.keep_copy(x, y);
            self.rigs.auto.edit(Instant::now());
        }
        self.note("Keep: what Play changed is the working state now – Stop keeps it, it saves itself".into());
    }

    /// The selected scene member plays its rig on its preset `i` (`usize::MAX`: on the rig's own values); the scene's
    /// values stay single knobs over it.
    pub(crate) fn scene_preset(&mut self, i: usize) {
        let (x, y) = self.cursor;
        let Some(view) = self.scene.as_mut() else { return };
        let Some(m) = view.member() else { return };
        let id = match i {
            usize::MAX => None,
            i => match view.edit.presets(m).get(i) {
                Some(p) => Some(p.id.clone()),
                None => return,
            },
        };
        let said = match view.edit.set_preset(m, id.as_deref()).and_then(|said| view.refresh().map(|_| said)) {
            Ok(said) => said,
            Err(why) => return self.refuse(why, x, y),
        };
        self.stage.apply.clear_missing();
        self.replay_scene();
        self.note(said);
    }

    /// A check run's `--rig-preset`: `save-as:NAME` saves the working state as a preset at frame 60; `dirty:NAME` also
    /// turns the first knob at frame 66; `member:NAME` gives the `--member` holder's rig a preset (its values halved) and
    /// puts the member on it at frame 77.
    pub(crate) fn script_presets(&mut self) {
        let Some(spec) = self.args.rig_preset.clone() else { return };
        let (what, name) = spec.split_once(':').unwrap_or((spec.as_str(), "soft"));
        match (what, self.frames) {
            ("save-as" | "dirty", 60) => self.preset_save_as(name),
            ("dirty", 66) => {
                let Some(k) = self.stage.knobs.first() else { return };
                let (node, port, name, min, max) = (k.node, k.port_index, k.port.clone(), k.min, k.max);
                self.stage.set(node, port, min + (max - min) * 0.85, min, max);
                self.persist(node, &name);
            }
            ("member", 77) => {
                let Some(view) = self.scene.as_ref() else { return };
                let Some(b) = view.member().and_then(|m| view.edit.members.get(m)?.bundle.clone()) else { return };
                let Ok(mut p) = RigPreset::capture(&b, name, &[]) else { return };
                p.values.values_mut().for_each(|v| *v *= 0.5);
                self.rigs.save_preset(p);
                let all = self.rigs.all_presets();
                if let Some(v) = self.scene.as_mut() {
                    v.presets = all;
                    let _ = v.refresh();
                }
                self.scene_preset(0);
            }
            _ => {}
        }
    }
}
