//! The rig's presets in Build (decisions/deck.md [deck-editor], provisional; the rules are deck-space rig_preset.rs): the
//! inspector's PRESET line, a preset loaded into the working state (its knobs stay local until a track's Save), the working
//! state saved as a new preset or over the loaded one (a factory one derives), Play's Keep, and a scene member's preset.
use crate::inspector::PresetLine;
use crate::rigs::{SavedPreset, Target};
use crate::{PresetList, PresetOf};
use deck_space::rig::rig_preset::{self, RigPreset, Saved, Values};
use deck_space::rig::{Bundle, Instrument, PresetBook, Track};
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
    /// each track's preset, or its instrument's own values, against the catalog's
    dirty: BTreeMap<String, bool>,
}

impl Seen {
    /// `listed` counts the catalog's changes, `saved` is its presets and instruments
    fn read<T>(&self, bundle: &Bundle, listed: u64, saved: impl FnOnce() -> (PresetBook, Vec<Instrument>), get: impl FnOnce(&State) -> T) -> T {
        let mut seen = self.0.borrow_mut();
        if !seen.as_ref().is_some_and(|s| s.listed == listed && s.bundle == *bundle) {
            let (book, instruments) = saved();
            let own = |t: &Track| bundle.own_dirty(&t.id, instruments.iter().find(|i| i.id == t.instrument)?);
            let dirty = bundle.rig.tracks.iter().filter_map(|t| Some((t.id.clone(), bundle.track_dirty(&t.id, &book).or_else(|| own(t))?))).collect();
            *seen = Some(State { bundle: bundle.clone(), listed, values: rig_preset::values_of(bundle), dirty });
        }
        get(seen.as_ref().expect("read above"))
    }
}

impl crate::App {
    fn preset_state<T>(&self, get: impl FnOnce(&State) -> T) -> T {
        self.rigs.seen.read(&self.stage.bundle, self.rigs.listed, || (self.rigs.book(), self.rigs.instruments()), get)
    }

    /// the rig's knobs as its documents have them, by their addresses
    fn preset_values(&self) -> Result<Values, String> {
        self.preset_state(|s| s.values.clone())
    }

    /// what a press on the PRESET line is for: the selected track's preset, else the rig's
    pub(crate) fn preset_target(&self) -> Option<Target> {
        let track = match &self.sel {
            crate::inspector::Sel::Track(id) => Some(id.as_str()),
            _ => None,
        };
        self.rigs.target(&self.stage.bundle, track)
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
            held: match loaded {
                Some(l) => (!presets.iter().any(|p| p.id == l.id)).then(|| l.name.clone()),
                None => self.stage.bundle.rig.loaded_preset.clone().filter(|_| self.rigs.catalog().is_some()),
            },
            ..Default::default()
        }
    }

    /// the PRESET line of a rig track's inspector: the presets of its instrument (none = the instrument's own), the one
    /// on it, pinned when a placement holds an old version of it
    fn track_preset_line(&self, track: &deck_space::rig::Track) -> PresetLine {
        let names = self.rigs.preset_choices(&self.stage.bundle, &track.instrument);
        // the preset the track holds (Core's one lookup): the pin's exact version and bundle receipt, whether the
        // bare id still lists or not – a held label ("name@version") only when the pin or the listing calls for it
        let held = self.stage.bundle.held_preset(track);
        let pinned = track.preset_pin.is_some();
        let listed = |id: &String| self.rigs.catalog().is_some_and(|c| c.versions.contains_key(&format!("preset:{id}")));
        let is_factory = |id: &String| self.rigs.catalog().is_some_and(|c| c.factory.contains_key(&format!("preset:{id}")));
        // deleted: what plays is its last known copy
        let gone = !pinned && track.preset.as_ref().is_some_and(|id| self.rigs.catalog().is_some_and(|c| !c.lists(id)));
        let own = !pinned && track.preset.as_ref().is_some_and(|id| listed(id) && !is_factory(id));
        PresetLine {
            shown: true,
            loaded: track.preset.as_ref().filter(|_| !gone).and_then(|id| names.iter().position(|n| n == id)),
            names,
            // a pinned one's receipt decides "factory", not the newest catalog entry; an unpinned one asks it
            factory: if pinned { held.as_ref().is_some_and(|h| h.bundle_version.is_some()) } else { track.preset.as_ref().is_some_and(is_factory) },
            dirty: self.preset_state(|s| s.dirty.get(&track.id).copied().unwrap_or_default()),
            over: own,
            as_new: !own,
            pinned,
            held: held.filter(|h| gone || !h.listed || h.version.is_some()).map(|h| match &h.version { Some(v) => format!("{}@{v}", h.name), None => h.name }),
            none: true,
            saving: self.rigs.catalog().is_some() && (pinned || track.preset.as_ref().is_none_or(|id| own || is_factory(id))),
            none_text: "the instrument's own",
            ..Default::default()
        }
    }

    /// the PRESET line a scene member's inspector picks its rig's presets on (none = the rig's own values)
    pub(crate) fn member_preset_line(&self, m: usize) -> PresetLine {
        let Some(view) = self.scene.as_ref() else { return PresetLine::default() };
        view.member_preset_line(m)
    }
}

impl crate::scene::SceneView {
    pub(crate) fn member_preset_line(&self, m: usize) -> PresetLine {
        let view = self;
        let Some(member) = view.edit.members.get(m) else { return PresetLine::default() };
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
            rows: view.apply_reports.iter().filter(|r| r.holder == member.holder && r.filler == member.filler && r.place == member.place).flat_map(|r| r.entries.iter().cloned()).collect(),
            ..Default::default()
        }
    }

    /// the rig inspector's PRESET line while a member is open as its rig: the member's own apply reports ride the
    /// rows, shown only while a replay left any – no preset picking here (the member's own line has it, #1164)
    pub(crate) fn inside_preset_line(&self) -> PresetLine {
        let mut line = PresetLine { saving: false, ..Default::default() };
        if let Some(m) = self.inside {
            line.rows = self.member_preset_line(m).rows;
            line.shown = !line.rows.is_empty();
        }
        line
    }

}

impl crate::App {
    /// the inspector's one PRESET line of the current selection (#1144): the rig's, a track's instrument's, else none
    pub(crate) fn inspector_preset_line(&self) -> PresetLine {
        let mut line = match &self.sel {
            crate::inspector::Sel::Track(id) => self.stage.bundle.rig.tracks.iter().find(|t| &t.id == id).map(|t| self.track_preset_line(t)).unwrap_or_default(),
            // a part is its own rig, opened as its tab for its presets: the carrier's line is not the part's (#1226 U8)
            crate::inspector::Sel::Part(_) => PresetLine::default(),
            _ => self.preset_line(),
        };
        if self.scene.is_none() {
            let rig = &self.stage.bundle.rig.subject;
            let loaded = self.rigs.preset.as_ref().map(|l| &l.preset).filter(|p| &p.rig == rig).map(|p| p.id.as_str());
            line.rows = self.stage.apply.rows(&self.sel, rig, loaded);
        } else if let Some(view) = self.scene.as_ref().filter(|v| v.inside.is_some()) {
            // a member open as its rig: its own apply reports ride the inspector's rows as they do at the scene (#1164)
            if let Some(m) = view.inside {
                match &self.sel {
                    crate::inspector::Sel::Track(id) => line.rows = view.member_preset_line(m).rows.into_iter().filter(|e| e.track.as_deref() == Some(id.as_str())).collect(),
                    _ => line = view.inside_preset_line(),
                }
            }
        }
        line
    }

    /// The PRESET select's list (the kit's typeahead menu, #455): every preset of the line – the seventh and the rest
    /// too, at any width – "none · …" first where the line has it; a pick takes the line's own route (`preset_pick`).
    pub(crate) fn open_presets(&mut self, x: f32, y: f32) {
        let member = self.scene.as_ref().filter(|v| v.inside.is_none()).and_then(|v| Some((v, v.member()?)));
        let (line, list) = match member.and_then(|(v, m)| Some((v, m, v.edit.members.get(m)?))) {
            Some((v, m, member)) => (self.member_preset_line(m), PresetList { of: PresetOf::Member(v.edit.doc.id.clone(), member.holder.clone()), ids: v.edit.presets(m).iter().map(|p| p.id.clone()).collect() }),
            None => {
                let Some(target) = self.preset_target() else { return };
                let ids = match target.track.as_ref().and_then(|id| self.stage.bundle.rig.tracks.iter().find(|t| &t.id == id)) {
                    Some(t) => self.rigs.preset_choices(&self.stage.bundle, &t.instrument),
                    None => self.rigs.presets(&target.rig).into_iter().map(|p| p.id).collect(),
                };
                let line = if target.track.is_some() { self.inspector_preset_line() } else { self.preset_line() };
                (line, PresetList { of: PresetOf::Rig(target), ids })
            }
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

    /// Row `row` of an open PRESET list: its preset goes where the list was opened for, or nowhere when that is gone.
    pub(crate) fn preset_pick(&mut self, list: PresetList, row: usize) {
        let preset = list.ids.get(row).cloned();
        if preset.is_none() && row != usize::MAX {
            return;
        }
        match list.of {
            PresetOf::Member(scene, holder) => {
                let Some(v) = self.scene.as_ref().filter(|v| v.edit.doc.id == scene) else { return };
                let Some(m) = v.member().filter(|m| v.edit.members.get(*m).is_some_and(|x| x.holder == holder)) else { return };
                let at = match &preset {
                    Some(id) => v.edit.presets(m).iter().position(|p| &p.id == id),
                    None => Some(usize::MAX),
                };
                if let Some(i) = at {
                    self.scene_preset(i);
                }
            }
            PresetOf::Rig(target) if target.stands(&self.stage.bundle) => match (target.track, preset) {
                (Some(track), preset) => self.track_preset(&track, preset.as_deref()),
                (None, Some(id)) => self.preset_load(&id),
                (None, None) => {}
            },
            PresetOf::Rig(_) => {}
        }
    }

    /// Track `id` on a preset (none: the instrument's own values) as the catalog has it: the one already on loses its
    /// turns. An undo step.
    fn track_preset(&mut self, id: &str, preset: Option<&str>) {
        let (x, y) = self.cursor;
        self.stage.apply.clear_missing();
        let said = preset.map_or_else(|| format!("track {id}: the instrument's own values"), |p| format!("track {id} on the preset {p}"));
        let next = self.rigs.pick_preset(&self.stage.bundle, id, preset);
        if let (Ok(next), Some(c)) = (&next, self.rigs.catalog()) {
            c.rebase(&mut self.stage.base, next);
        }
        self.change(next, said, x, y);
    }

    /// The rig's preset `id` into its working state: its knobs where the preset puts them (an undo step; in Edit the rig's
    /// draft names it and the knobs stay local, in Play it is dropped on Stop).
    fn preset_load(&mut self, id: &str) {
        let (x, y) = self.cursor;
        let Some(p) = self.rigs.presets(&self.stage.bundle.rig.subject).into_iter().find(|p| p.id == id) else { return };
        self.stage.apply.clear_missing();
        let (mut next, missing) = p.load_report(&self.stage.bundle);
        next.rig.loaded_preset = Some(p.id.clone());
        let before = self.stage.bundle.clone();
        if self.take(next, x, y) {
            self.undo.push(before);
            self.stage.apply.load_missing(&p.rig, &p.id, missing);
            self.note(format!("preset {} loaded into the working state", p.name));
            self.rigs.preset = Some(self.rigs.loaded(p));
        }
    }

    /// an own instrument preset the server has: on the track it was saved from, when that is as it was
    pub(crate) fn instrument_preset_saved(&mut self, saved: &SavedPreset) {
        let (x, y) = self.cursor;
        let open = self.rig_in_front() && !self.playing();
        if saved.over() {
            return self.preset_written_over(saved, open);
        }
        match self.rigs.adopt(&self.stage.bundle, saved).filter(|_| open) {
            Some(next) => self.change(next, "own instrument preset saved as a draft; the track plays it now".into(), x, y),
            None => self.note(format!("own instrument preset {} saved as a draft; its track changed or is not in front, and stays as it is – pick the preset from its list", saved.preset.id)),
        }
    }

    /// An own preset written over: the rig it was saved from has it as its base, in front or in a tab behind. A track turned
    /// since keeps its turns and stays changed.
    fn preset_written_over(&mut self, saved: &SavedPreset, open: bool) {
        let (x, y) = self.cursor;
        let said = format!("preset {} saved as a draft", saved.preset.id);
        if !self.preset_written_behind(saved) && self.stage.base.rig.subject == saved.target.rig {
            saved.rebase(&mut self.stage.base);
            match self.rigs.adopt(&self.stage.bundle, saved).filter(|_| open) {
                Some(Ok(next)) if next != self.stage.bundle => return self.change(Ok(next), said, x, y),
                // Play's changes are dropped on Stop: no copy of them
                _ if self.playing() => {}
                _ if self.draft == crate::rigs::Copy::Outbox => self.rigs.saved(&self.stage.base, &self.stage.bundle),
                _ => self.keep_copy(x, y),
            }
        }
        self.note(said);
    }

    /// the selected track's working state over its own preset
    fn track_preset_save(&mut self, target: &Target) {
        let (x, y) = self.cursor;
        if self.scene.is_some() || self.playing() {
            return self.refuse("save an instrument preset from the rig's Edit working state".into(), x, y);
        }
        match self.rigs.overwrite_instrument_preset(&self.stage.base, &self.stage.bundle, target) {
            Ok(()) => self.note("saving the preset … your turns stay here until the server accepts it".into()),
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// the working state of what the name was asked for saved as a new preset named `name`
    pub(crate) fn preset_save_as(&mut self, name: &str, target: Option<Target>) {
        let (x, y) = self.cursor;
        let Some(target) = target.filter(|t| t.stands(&self.stage.bundle)) else {
            return self.refuse("the rig or the track the preset was for is not open any more – nothing was saved".into(), x, y);
        };
        if name.trim().is_empty() {
            return self.refuse("a preset has a name".into(), x, y);
        }
        if target.track.is_some() {
            if self.scene.is_some() || self.playing() {
                return self.refuse("save an instrument preset from the rig's Edit working state".into(), x, y);
            }
            match self.rigs.save_instrument_preset(&self.stage.bundle, &target, name) {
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

    /// the loaded preset saved with the working state: your own overwritten, a factory one stays and a derived one is yours;
    /// on a track, its own instrument preset
    pub(crate) fn preset_save(&mut self) {
        if let Some(target) = self.preset_target().filter(|t| t.track.is_some()) {
            return self.track_preset_save(&target);
        }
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

    /// the open rig's document names the rig preset that was just saved from it
    pub(crate) fn name_loaded(&mut self) {
        if self.rigs.name_loaded(&mut self.stage.bundle.rig, &mut self.undo) {
            let (x, y) = self.cursor;
            self.drafted(x, y);
        }
    }

    fn preset_send(&mut self, p: RigPreset, why: String) {
        let name = p.name.clone();
        let Some(target) = self.rigs.target(&self.stage.bundle, None) else { return };
        let (said, named) = self.rigs.send_preset(p, target, &mut self.stage.bundle.rig, &mut self.undo);
        if named {
            let (x, y) = self.cursor;
            self.drafted(x, y);
        }
        let said = said.unwrap_or_else(|| format!("preset {name} saving …"));
        self.note(format!("{said}{why}"));
    }

    /// Play's Keep: what Play changed is the working state now – Stop keeps it, and the rig's draft goes (the live layer is not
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
        self.note("Keep: what Play changed is the working state now – Stop keeps it".into());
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
            ("save-as" | "dirty", 60) => self.preset_save_as(name, self.preset_target()),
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
                let target = Target { rig: p.rig.clone(), track: None, preset: None, pin: None, version: None };
                self.rigs.save_preset(p, target);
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
