//! Build edits a scene as well as a rig: the scene on the stage, its cast in the tree, the inspector of a member (its rig,
//! its spot, its knobs as the scene sets them), a member opened as its rig one level down, a save = the scene's draft.
//! The document, its members and the rule for their values are the core's (deck-space scene_edit.rs); here the rigs are
//! looked up (the toon's catalog, what scene-content gave the cached copy, the deck's core rigs) and the panel is drawn.
//! Slots and video nodes: scene_parts.rs.
use crate::rigs::Catalog;
use crate::show::build::SceneOpen;
use deck_kit::base::draw::DrawList;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, Rect};
use deck_space::published::Opened;
use deck_space::rig::bundle::Bundle;
use deck_space::rig::RigPreset;
use deck_space::scene::Scene;
use deck_space::scene_edit::{Part, SceneEdit};
use deck_space::scene_resolve::core_rigs;
use std::sync::Arc;

/// A scene open in Build.
pub struct SceneView {
    pub edit: SceneEdit,
    kept: Option<Opened>,
    catalog: Option<Arc<Catalog>>,
    pub sel: Part,
    /// the member opened as its rig (the stage plays its rig alone)
    pub inside: Option<usize>,
    /// the experience this scene was opened through (`<id>`, its title): the tree's level above the scene
    /// (decision 4 of the XR plan; `None` until #1139 opens experiences)
    pub experience: Option<(String, String)>,
    /// through the phone: the stage as a phone finds it – a found target places what stands on it (XD1)
    pub phone: bool,
    /// the targets found (by hand in the editor, by the adapter on a deck): the tracking state the stage reads
    pub tracking: deck_space::scene_targets::Tracking,
    /// what the tree's first lines stand for this frame
    pub rows: Vec<Part>,
    /// the stage plays it as edited (Show's sheet may have played another meanwhile)
    pub shown: bool,
    /// it saves itself as the scene's draft; a save carries back the document sent
    pub auto: crate::autosave::Autosave<deck_space::scene_document::SceneDocument>,
    /// where the stage drew its slots and video nodes this frame
    pub marks: Vec<(Rect, crate::scene_stage::Mark)>,
    /// the DOP panel's selection and the move it is making
    pub dop: crate::dop::Sel,
    pub(crate) take_editor: Option<crate::dop::curves::Editor>,
    /// where a card from the library is carried (a Modules slot under it lights up)
    pub carry: Option<(f32, f32)>,
    /// the video nodes' cards this frame: a live frame (posters.rs), or why there is none; and where a frame goes
    pub posters: Vec<(usize, Option<String>)>,
    pub poster_rects: Vec<(Rect, usize)>,
    /// the rig presets the editor knows (its catalog's and this session's): what the members' rigs may play on
    pub presets: Vec<RigPreset>,
    pub apply_reports: Vec<deck_space::scene_resolve::MemberApplyReport>,
    /// this opening of the scene: a reopened scene is another view, even of the same document
    pub opened: u64,
}

static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// `bundle` with these knob values written into its tracks (a slot no track's node names is left)
fn with_values(bundle: &Bundle, positions: &[(String, f32)]) -> Bundle {
    let mut out = bundle.clone();
    for (slot, v) in positions {
        let Some(key) = deck_space::scene_edit::value_key(&out.rig, slot) else { continue };
        let Some((track, local)) = key.split_once(':') else { continue };
        if let Ok(b) = crate::wires::set_value(&out, track, local, *v) {
            out = b;
        }
    }
    out
}

/// a member's rig: the toon's catalog, else scene-content's answer the cache kept, else the deck's core rig
fn rig_from(catalog: Option<&Catalog>, kept: Option<&Opened>, subject: &str, version: Option<&str>) -> Option<Bundle> {
    if let Some(version) = version {
        return kept.and_then(|k| k.exact_rig(subject, version));
    }
    catalog
        .and_then(|c| c.rig(subject).and_then(|e| c.bundle(e.content.clone()).ok()))
        .or_else(|| kept.and_then(|k| k.rig(subject)))
        .or_else(|| core_rigs(subject, version))
}

/// `b` with the rig presets of its rig the editor knows beyond what it came with (saved in this session)
fn with_presets(mut b: Bundle, known: &[RigPreset]) -> Bundle {
    for p in known.iter().filter(|p| p.rig == b.rig.subject) {
        if !b.rig_presets.iter().any(|q| q.id == p.id) {
            b.rig_presets.push(p.clone());
        }
    }
    b
}

impl SceneView {
    /// The scene opened: the view and what the stage plays, with the core's notes (and the opening's own). Err: the
    /// core's reasons it does not play.
    pub fn open(o: SceneOpen, catalog: Option<Arc<Catalog>>) -> Result<(SceneView, Scene, Vec<String>), String> {
        let SceneOpen { doc, base, kept, note, save } = o;
        let id = doc.id.clone();
        let (cat, k) = (catalog.as_deref(), kept.as_ref());
        let rig = |s: &str, v: Option<&str>| rig_from(cat, k, s, v).map(|b| with_presets(b, &[]));
        let set = |l: &str| k.and_then(|k| k.set(l));
        let (edit, resolved) = SceneEdit::open(doc, base, &rig, &set).map_err(|p| format!("scene:{id}: {}", p.join("; ")))?;
        let notes = note.into_iter().chain(resolved.notes).collect();
        let mut view = SceneView { edit, kept, catalog, sel: Part::Scene, inside: None, experience: None, phone: false, tracking: Default::default(), rows: Vec::new(), shown: true, auto: save.unwrap_or_else(|| crate::autosave::Autosave::new(base)), marks: Vec::new(), dop: Default::default(), take_editor: None, carry: None, posters: Vec::new(), poster_rects: Vec::new(), presets: Vec::new(), apply_reports: resolved.report, opened: OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed) };
        let scene = view.scene()?;
        Ok((view, scene, notes))
    }

    pub fn placement_updates(&self, api: &crate::show::api::Api) -> Result<Vec<deck_space::placement_edit::Update>, String> {
        let selectors = deck_space::placement_edit::update_selectors(&self.edit.doc);
        let entries = api.placements(&selectors)?;
        Ok(deck_space::placement_edit::updates(&self.edit.doc, &entries))
    }

    pub fn confirm_placement(&mut self, api: &crate::show::api::Api, update: &deck_space::placement_edit::Update) -> Result<(), String> {
        api.retain_placement(&update.selector())?;
        self.apply_placement(update)
    }

    pub fn merge_placements(&mut self, entries: deck_space::placement_edit::Entries) {
        if let Some(kept) = &mut self.kept {
            kept.merge_placements(entries);
        } else {
            self.kept = Some(Opened::placements(self.edit.doc.clone(), entries));
        }
    }

    pub fn apply_placement(&mut self, update: &deck_space::placement_edit::Update) -> Result<(), String> {
        let previous = self.edit.doc.clone();
        let cache = self.kept.clone();
        let entries = update.apply(&mut self.edit.doc).map_err(|e| format!("{e:#}"))?;
        self.merge_placements(entries);
        if let Err(why) = self.refresh().and_then(|_| self.scene().map(|_| ())) {
            self.edit.doc = previous;
            self.kept = cache;
            self.refresh()?;
            return Err(why);
        }
        Ok(())
    }

    /// what this editor keeps of the scene (its rigs as scene-content gave them), for opening its newest again
    pub fn kept(&self) -> Option<deck_space::published::Opened> {
        self.kept.clone()
    }

    /// the members again after a slot or a video node changed. Err: the core's reasons it does not play.
    pub fn refresh(&mut self) -> Result<(), String> {
        let (cat, k) = (self.catalog.as_deref(), self.kept.as_ref());
        let rig = |s: &str, v: Option<&str>| rig_from(cat, k, s, v).map(|b| if v.is_some() { b } else { with_presets(b, &self.presets) });
        let set = |l: &str| k.and_then(|k| k.set(l));
        let resolved = self.edit.refresh(&rig, &set).map_err(|p| format!("{}: {}", self.edit.key(), p.join("; ")))?;
        self.apply_reports = resolved.report;
        Ok(())
    }

    /// the scene as edited now, for the stage
    pub fn scene(&mut self) -> Result<Scene, String> {
        let (cat, k) = (self.catalog.as_deref(), self.kept.as_ref());
        let rig = |s: &str, v: Option<&str>| rig_from(cat, k, s, v).map(|b| if v.is_some() { b } else { with_presets(b, &self.presets) });
        let set = |l: &str| k.and_then(|k| k.set(l));
        let mut playback = self.edit.doc.clone();
        if let Some(k) = k {
            k.bind_modules(&mut playback).map_err(|e| format!("{e:#}"))?;
        } else {
            deck_space::rig::content::SceneRigs::default().bind_modules(&mut playback).map_err(|e| format!("{e:#}"))?;
        }
        let resolved = deck_space::scene_resolve::resolve(&playback, &Default::default(), true, &rig, &set)
            .map_err(|p| format!("{}: {}", self.edit.key(), p.join("; ")))?;
        self.apply_reports = resolved.report;
        Ok(resolved.scene)
    }

    /// the line in the rig picker's place: the scene, its draft's version, whether it changed
    pub fn line(&self) -> String {
        let version = self.edit.base.map_or_else(|| "never saved".to_string(), |v| format!("draft v{v}"));
        format!("{} · {version}{}", self.edit.key(), if self.edit.changed() { " · changed" } else { "" })
    }

    /// the top bar's title: the scene, and the member open as its rig
    pub fn title(&self) -> String {
        match self.inside.and_then(|m| self.edit.members.get(m)) {
            Some(m) => format!("{} › {}", self.edit.key(), m.holder),
            None => self.edit.key(),
        }
    }

    /// the member selected in the tree
    pub fn member(&self) -> Option<usize> {
        match self.sel {
            Part::Member(m) => Some(m),
            _ => None,
        }
    }

    /// the selected tree row's target id, when the row is a target
    pub fn sel_target(&self) -> Option<&str> {
        let Part::Free(i) = self.sel else { return None };
        let part = self.edit.doc.parts.get(i)?;
        matches!(part.content, deck_space::scene_parts::PartContent::Target { .. }).then_some(part.id.as_str())
    }
}

impl SceneView {
    /// The tree's first lines and what each one stands for (`rows`): at the scene, the scene and its members; inside a
    /// member, the scene and that member, the rig's own lines follow under it.
    pub fn tree_rows(&mut self) -> Vec<controls::TreeRow> {
        let lines = self.edit.tree();
        let shown: Vec<_> = match self.inside {
            None => lines,
            Some(m) => lines.into_iter().filter(|l| matches!(l.part, Part::Scene) || l.part == Part::Member(m)).collect(),
        };
        let experience = if self.inside.is_none() { self.experience.clone() } else { None };
        self.rows = shown.iter().map(|l| l.part).collect();
        if experience.is_some() {
            self.rows.insert(0, Part::Experience);
        }
        let mut rows: Vec<controls::TreeRow> = shown
            .into_iter()
            .map(|l| {
                let (open, icon) = match l.part {
                    Part::Experience | Part::Scene => (Some(true), "nodes"),
                    Part::Member(m) => (Some(self.inside == Some(m)), "folder"),
                    Part::Slot(_) => (None, "target"),
                    Part::Video(_) => (None, "video"),
                    Part::Layer(_) => (None, "layers"),
                    Part::Free(i) => match &self.edit.doc.parts[i].content {
                        deck_space::scene_parts::PartContent::Group => (Some(true), "folder"),
                        deck_space::scene_parts::PartContent::Surface { .. } => (Some(true), "layers"),
                        deck_space::scene_parts::PartContent::Target { .. } => (Some(true), "target"),
                        deck_space::scene_parts::PartContent::Geo { .. } => (Some(true), "globe"),
                        _ => (None, self.edit.doc.parts[i].content.name()),
                    },
                };
                controls::TreeRow { depth: l.depth + usize::from(experience.is_some()), label: l.label, detail: l.detail, icon, open, selected: self.inside.is_none() && self.sel == l.part }
            })
            .collect();
        if let Some((_, title)) = &experience {
            rows.insert(0, controls::TreeRow { depth: 0, label: title.clone(), detail: "experience".into(), icon: "layers", open: Some(true), selected: false });
        }
        rows
    }
}

/// a field of the scene's inspector
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    /// Review the newest published versions of the scene's placements.
    UpdatePlacements,
    /// a knob of the selected member, by its index among the rig's knobs: dragged, it sets the scene's value
    Knob(usize),
    /// back to the rig's own value
    Clear(usize),
    /// the member opened as its rig
    Into,
    /// a slot's filter chip, by its place in the question
    Fact(usize),
    /// a reference for a slot's list, its parent, picked from the book
    Refs,
    Parent,
    /// a slot's preview picked from the book, or taken off
    Fill,
    Empty,
    /// where a video node's picture plays, picked
    Plays,
    /// a video node opened in its Asset tab: that use, to trim it
    Asset,
    /// the slot, the video node or the layer taken out
    Remove,
    /// a layer's picture, typed
    Picture,
    /// a layer's anchor, the next one
    Anchor,
    /// the default parallax stack, or one empty layer
    AddStack,
    AddLayer,
    /// the scene's stage background: a click on its value types it, on its swatch opens the colour picker
    Background,
    BackgroundColour,
    /// the selected member's slot `i` (a module drops on it), its module taken off
    Slot(usize),
    Detach(usize),
    /// the selected member's rig preset select: opens the whole list (every preset, none first)
    PresetMenu,
    /// an experience item's printed picture: picked from the Library, or taken off
    ItemImage,
    ItemImageClear,
    /// the item's printed width (0) or height (1) in millimetres, typed (XD2)
    ItemSize(usize),
    /// a target's corner on its surface, right (0) or down (1) in millimetres, typed
    ItemCorner(usize),
    /// the surface a target lies on, picked
    ItemLiesOn,
    /// a surface's paper preset, picked
    ItemPreset,
    /// how a surface stands: lies (0) or hangs on a wall (1)
    ItemHang(usize),
    /// a target's prepared recognition data used
    ItemRecognition,
    /// a target in the experience (tracked) or out
    ItemEnabled,
    /// the item taken out
    ItemRemove,
}

/// the selected member's holder, where its slots are
pub fn member_slots(view: &SceneView) -> Option<deck_space::scene_modules::On> {
    let member = view.edit.members.get(view.member()?)?;
    view.edit.doc.holders.iter().position(|h| h.id == member.holder).map(deck_space::scene_modules::On::Holder)
}

/// The inspector of the scene or of its selected member; where its fields landed. `edits` false (Play) leaves out the
/// rows whose edits do not last: Add layer and the member's rig presets. `line` is the selected member's PRESET line
/// (the one the inspector shares with a rig's and a track's, #1144).
pub fn inspect(d: &mut DrawList, t: &Tokens, area: Rect, view: &SceneView, (hot, edits): (Option<Field>, bool), line: &crate::inspector::PresetLine) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let mut y = area.y;
    let e = &view.edit;
    match view.sel {
        Part::Free(i) => return crate::scene_parts::inspect_part(d, t, area, view, i, hot, edits),
        Part::Slot(s) => return crate::scene_parts::inspect_slot(d, t, area, view, s),
        Part::Video(v) => return crate::scene_parts::inspect_video(d, t, area, view, v, hot),
        Part::Layer(l) => return crate::scene_parts::inspect_layer(d, t, area, view, l, hot),
        _ => {}
    }
    let Some(m) = view.member() else {
        y += controls::section(d, t, area.x, y, area.w, "SCENE", true);
        controls::row(d, t, area, &mut y, "id", &e.doc.id);
        controls::row(d, t, area, &mut y, "name", &e.doc.stage.name);
        controls::row(d, t, area, &mut y, "toons", &e.doc.toons.join(" "));
        controls::row(d, t, area, &mut y, "cast", &e.members.len().to_string());
        controls::row(d, t, area, &mut y, "version", &view.line());
        if edits && !deck_space::placement_edit::update_selectors(&e.doc).is_empty() {
            if let Some(r) = controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Update to newest"], usize::MAX).into_iter().next() {
                out.push((r, Field::UpdatePlacements));
            }
            y += t.size.row;
        }
        let row = crate::inspector::background_row(e.doc.stage.background.as_ref(), "its rigs', else black");
        let (swatch, at) = crate::inspector::background(d, t, area, &mut y, &row);
        out.push((swatch, Field::BackgroundColour));
        out.push((at, Field::Background));
        controls::row(d, t, area, &mut y, "layers", &e.doc.stage.layers.len().to_string());
        if edits {
            for (r, f) in controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Parallax stack", "Add layer"], usize::MAX).into_iter().zip([Field::AddStack, Field::AddLayer]) {
                out.push((r, f));
            }
            y += t.size.row;
        }
        for n in &e.notes {
            if y + t.size.row > area.y + area.h {
                break;
            }
            d.text(area.x, y + 4.0, t.size.small, &controls::fit(n, (area.w / d.advance(t.size.small)) as usize), t.color.warn);
            y += t.size.small * 1.6;
        }
        return out;
    };
    let Some(member) = e.members.get(m) else { return out };
    y += controls::section(d, t, area.x, y, area.w, "MEMBER", true);
    controls::row(d, t, area, &mut y, "holder", &member.holder);
    controls::row(d, t, area, &mut y, "filler", &member.filler);
    controls::row(d, t, area, &mut y, "spot", member.spot.as_deref().unwrap_or("the scene's spot"));
    let rig = match (&member.subject, &member.bundle) {
        (Some(s), Some(_)) => format!("rig:{s}"),
        (Some(s), None) => format!("rig:{s} – not at hand"),
        (None, _) => "none".into(),
    };
    controls::row(d, t, area, &mut y, "rig", &rig);
    if member.bundle.is_some() {
        if let Some(r) = controls::pills(d, t, area.x, y, t.size.row - 4.0, &["Open as rig"], usize::MAX).into_iter().next() {
            out.push((r, Field::Into));
        }
        y += t.size.row;
        if edits && line.shown {
            for (r, f) in crate::inspector::presets(d, t, area, &mut y, line) {
                if let crate::inspector::Field::PresetMenu = f {
                    out.push((r, Field::PresetMenu));
                }
            }
        }
    }
    if let Some(on) = member_slots(view) {
        for (r, p) in crate::slots::section(d, t, area, &mut y, &e.slot_rows(on), view.carry) {
            out.push((r, match p {
                crate::slots::Part::Slot(i) => Field::Slot(i),
                crate::slots::Part::Detach(i) => Field::Detach(i),
            }));
        }
    }
    let knobs = e.knobs(m);
    if knobs.is_empty() {
        return out;
    }
    y += controls::section(d, t, area.x, y, area.w, "VALUES IN THE SCENE", false);
    let row = t.size.row;
    for (i, k) in knobs.iter().enumerate() {
        if y + row > area.y + area.h {
            break;
        }
        let x_w = if k.set { row } else { 0.0 };
        let f = crate::fraction(k.value, k.knob.min, k.knob.max, k.knob.log);
        let bar = controls::scrub(d, t, Rect { x: area.x, y, w: area.w - x_w, h: row }, k.knob.label_in("en"), &crate::number(k.value), f, hot == Some(Field::Knob(i)));
        out.push((bar, Field::Knob(i)));
        if k.set {
            let r = Rect { x: area.x + area.w - row, y, w: row, h: row };
            d.text(r.x + row * 0.35, y + (row - t.size.font * 1.25) * 0.5, t.size.font, "×", t.color.muted);
            out.push((r, Field::Clear(i)));
        }
        y += row;
    }
    out
}

fn fetch_placements(open: &mut SceneOpen, api: &crate::show::api::Api) -> Result<(), String> {
    let selectors = deck_space::placement_edit::selectors(&open.doc);
    if selectors.is_empty() {
        return Ok(());
    }
    match api.placements(&selectors) {
        Ok(entries) => {
            if let Some(kept) = &mut open.kept {
                kept.merge_placements(entries);
            } else {
                open.kept = Some(Opened::placements(open.doc.clone(), entries));
            }
        }
        Err(why) if open.kept.is_none() => return Err(why),
        Err(_) => {}
    }
    Ok(())
}

impl crate::App {
    /// a scene opened (from Show, the library, Home) takes the stage in its own tab
    pub(crate) fn open_scene(&mut self, mut o: SceneOpen) {
        self.leave_view();
        let (x, y) = self.cursor;
        if let Err(why) = fetch_placements(&mut o, self.show.api()) {
            return self.refuse(why, x, y);
        }
        match SceneView::open(o, self.show.compose.catalog.clone()) {
            Ok((mut view, mut scene, notes)) => {
                // the presets saved in this session too
                view.presets = self.rigs.all_presets();
                if !view.presets.is_empty() && view.refresh().is_ok() {
                    scene = view.scene().unwrap_or(scene);
                }
                let id = view.edit.doc.id.clone();
                self.adopt(&view.edit.key(), &id);
                self.workspace = crate::show::Workspace::Stage;
                self.take_member_out();
                self.drop_scene();
                self.scene = Some(view);
                if let Err(err) = self.published.load_scene_builds(&scene) {
                    return self.refuse(err, x, y);
                }
                if let Err(err) = self.stage.play_scene(&id, scene) {
                    return self.refuse(format!("scene:{id}: {err:#}"), x, y);
                }
                self.stage.space.open_on_scene_camera();
                let line = std::iter::once(format!("scene:{id} open")).chain(notes).collect::<Vec<_>>().join(" – ");
                self.note(line);
            }
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// the scene as edited plays on the stage again
    pub(crate) fn replay_scene(&mut self) {
        let Some(view) = self.scene.as_mut() else { return };
        view.shown = true;
        let (x, y) = self.cursor;
        let id = view.edit.doc.id.clone();
        match view.scene().and_then(|scene| self.published.load_scene_builds(&scene).map(|_| scene)) {
            Ok(scene) => {
                if let Err(err) = self.stage.play_scene(&id, scene) {
                    self.refuse(format!("scene:{id}: {err:#}"), x, y);
                }
            }
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// a line of the scene's tree pressed: selected; a member pressed twice opens as its rig; the scene from inside a member
    /// takes Build's knobs into the scene and goes back up
    pub(crate) fn scene_row(&mut self, part: Part) {
        let double = self.last_row.is_some_and(|(p, at)| p == part && at.elapsed().as_millis() < 400);
        self.last_row = Some((part, std::time::Instant::now()));
        let Some(inside) = self.scene.as_ref().map(|v| v.inside) else { return };
        match (part, inside) {
            (Part::Scene, Some(_)) => self.scene_up(),
            (Part::Member(m), Some(i)) if m == i => self.sel = crate::inspector::Sel::Rig,
            (Part::Member(m), None) if double => self.scene_into(m),
            (p, _) => {
                if let Some(v) = self.scene.as_mut() {
                    v.sel = p;
                }
            }
        }
    }

    /// member `m` opened as its rig, one level down: the stage plays its rig alone with the scene's values on its knobs
    pub(crate) fn scene_into(&mut self, m: usize) {
        let (x, y) = self.cursor;
        let Some(view) = self.scene.as_mut() else { return };
        let Some(member) = view.edit.members.get(m).cloned() else { return };
        let Some(own) = member.bundle.clone() else { return self.refuse(format!("{}: its rig is not at hand", member.holder), x, y) };
        let bundle = with_values(&own, &view.edit.positions(m));
        (view.inside, view.sel) = (Some(m), Part::Member(m));
        self.stage.path.clear();
        self.stage.apply.clear_missing();
        if let Err(err) = self.stage.replay(bundle) {
            return self.refuse(format!("{err:#}"), x, y);
        }
        self.stage.base = own;
        (self.undo, self.sel, self.armed) = (Vec::new(), crate::inspector::Sel::Rig, None);
        // its knobs' turns stay out of the rig's own working copy
        self.draft = crate::rigs::Copy::Nothing;
        if let Some(l) = self.show.build.as_mut() {
            (l.place, l.prefix) = (member.place.clone(), member.prefix.clone().unwrap_or_default());
        }
        self.note(format!("{} · {} as its rig: its knobs go into the scene when you go back up", member.holder, member.filler));
    }

    /// Build's knobs of the member open go into the scene (the core says which it takes); the member leaves the stage
    fn take_member_out(&mut self) -> Option<String> {
        let view = self.scene.as_mut()?;
        let m = view.inside.take()?;
        let member = view.edit.members[m].clone();
        let persona = deck_space::scene_document::FillerRef::parse(&member.filler).ok().and_then(|f| f.persona);
        let positions: Vec<(String, f32)> = self.stage.bundle.play(persona.as_deref(), None).map(|p| p.knobs.into_iter().map(|k| (k.path, k.value)).collect()).unwrap_or_default();
        let (changed, refused) = view.edit.take(m, &positions);
        let own: Vec<(String, f32)> = member.knobs.iter().map(|k| (k.path.clone(), k.value)).collect();
        let rewired = member.bundle.as_ref().is_some_and(|b| with_values(b, &own) != with_values(&self.stage.bundle, &own));
        let mut said = format!("{}: {changed} value{} into the scene", member.holder, if changed == 1 { "" } else { "s" });
        if !refused.is_empty() {
            said.push_str(&format!(" – not taken: {}", refused.join("; ")));
        }
        if rewired {
            said.push_str(" – its rig's wiring is the rig's, not the scene's: open the rig itself to save it");
        }
        if let Some(l) = self.show.build.as_mut() {
            l.place.clone_from(&l.piece);
            l.prefix.clear();
        }
        Some(said)
    }

    /// back up from a member to the scene
    pub(crate) fn scene_up(&mut self) {
        let Some(said) = self.take_member_out() else { return };
        self.stage.path.clear();
        self.replay_scene();
        self.note(said);
    }

    /// the scene's draft on its way (saving.rs): Build's knobs of the member open go into it first
    pub(crate) fn scene_save(&mut self, now: std::time::Instant) {
        let inside = self.scene.as_ref().and_then(|v| v.inside);
        self.take_member_out();
        let Some(view) = self.scene.as_mut() else { return };
        view.auto.look(crate::autosave::fingerprint(&view.edit.doc), now);
        crate::show::saving::send_scene(self.show.api(), &mut view.auto, &view.edit.doc, now);
        if let Some(m) = inside {
            self.scene_into(m);
        }
    }

    /// a scene knob dragged to `x`: the core sets the selected member's value
    pub(crate) fn scene_knob_to(&mut self, i: usize, x0: f32, v0: f32, x: f32) {
        let Some(view) = self.scene.as_mut() else { return };
        match view.sel {
            Part::Free(p) => {
                let Some(part) = view.edit.doc.parts.get(p) else { return };
                if let deck_space::scene_parts::PartContent::Light { colour, intensity, .. } = part.content {
                    if i == 9 {
                        let intensity = (v0 * ((x - x0) / 160.).clamp(-8., 8.).exp()).max(0.);
                        if view.edit.set_light(p, colour, intensity).is_ok() { self.apply_scene_parts(); }
                        return;
                    }
                    if (10..=12).contains(&i) {
                        let mut colour = colour;
                        colour[i - 10] = (v0 + (x - x0) * 0.005).clamp(0., 1.);
                        if view.edit.set_light(p, colour, intensity).is_ok() { self.apply_scene_parts(); }
                        return;
                    }
                }
                let mut t = part.transform;
                let axis = i % 3;
                match i / 3 {
                    0 => t.position[axis] = v0 + (x - x0) * 0.01,
                    1 => t.rotation[axis] = v0 + (x - x0) * 0.5,
                    2 => t.scale[axis] = v0 * ((x - x0) / 160.).clamp(-8., 8.).exp(),
                    _ => return,
                }
                if view.edit.set_part_transform(p, t).is_ok() { self.apply_scene_parts(); }
                return;
            }
            Part::Video(v) => return crate::scene_parts::video_knob_to(view, v, i, x - x0, v0),
            Part::Layer(l) => {
                crate::scene_parts::layer_knob_to(view, l, i, x - x0, v0);
                let layers = view.edit.doc.stage.layers.clone();
                return self.stage.space.set_layers(&layers);
            }
            _ => {}
        }
        let Some(m) = view.member() else { return };
        let Some(k) = view.edit.members.get(m).and_then(|mm| mm.knobs.get(i)).cloned() else { return };
        let v = crate::scrub(v0, x - x0, k.min, k.max, k.log);
        let _ = view.edit.set(m, &k.path, v);
    }

    /// a scene knob let go, or a value cleared: the stage plays the scene as edited
    pub(crate) fn scene_settled(&mut self) {
        if let Some(view) = self.scene.as_ref().filter(|v| matches!(v.sel, Part::Free(_))) {
            self.stage.settle_parts(&view.edit.doc.parts);
            return;
        }
        self.replay_scene();
    }

    pub(crate) fn scene_clear(&mut self, i: usize) {
        let Some(view) = self.scene.as_mut() else { return };
        if let Part::Video(v) = view.sel {
            if let Some(param) = view.edit.video_knobs(v).get(i).map(|k| k.param.clone()) {
                view.edit.clear_video(v, &param);
            }
            return self.replay_scene();
        }
        let Some(m) = view.member() else { return };
        if let Some(path) = view.edit.members.get(m).and_then(|mm| mm.knobs.get(i)).map(|k| k.path.clone()) {
            view.edit.clear(m, &path);
        }
        self.replay_scene();
    }

    /// a check run's (`--member HOLDER[,inside]`): the member selected, its first knob turned to four fifths as a drag
    /// would, then opened as its rig if asked
    pub(crate) fn script_scene(&mut self) {
        let Some((holder, inside)) = self.args.member.clone() else { return };
        if holder.contains(['+', ':']) || holder == "stack" {
            return self.script_parts(&holder);
        }
        let Some(m) = self.scene.as_ref().and_then(|v| v.edit.members.iter().position(|x| x.holder == holder)) else { return };
        match self.frames {
            75 => self.scene_row(Part::Member(m)),
            80 => {
                if let Some(k) = self.scene.as_ref().and_then(|v| v.edit.members[m].knobs.first().cloned()) {
                    let x0 = self.cursor.0;
                    let v0 = self.scene_knob(0).unwrap_or(k.value);
                    let target = k.min + (k.max - k.min) * 0.8;
                    let dx = (crate::fraction(target, k.min, k.max, k.log) - crate::fraction(v0, k.min, k.max, k.log)) * crate::SCRUB_PX;
                    self.scene_knob_to(0, x0, v0, x0 + dx);
                    self.scene_settled();
                }
            }
            85 if inside => self.scene_into(m),
            _ => {}
        }
    }

    /// the knob `i` of the selected member as the scene has it (a drag starts from it)
    pub(crate) fn scene_knob(&self, i: usize) -> Option<f32> {
        let view = self.scene.as_ref()?;
        match view.sel {
            Part::Free(p) => {
                let part = view.edit.doc.parts.get(p)?;
                if let deck_space::scene_parts::PartContent::Light { colour, intensity, .. } = part.content {
                    if i == 9 {
                        return Some(intensity);
                    }
                    if (10..=12).contains(&i) {
                        return Some(colour[i - 10]);
                    }
                }
                let t = part.transform;
                return [t.position, t.rotation, t.scale].get(i / 3).map(|row| row[i % 3]);
            }
            Part::Video(v) => return view.edit.video_knobs(v).get(i).map(|k| k.value),
            Part::Layer(l) => return view.edit.layer_knobs(l).get(i).map(|k| k.value),
            _ => {}
        }
        view.edit.knobs(view.member()?).get(i).map(|k| k.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_space::scene_document::SceneDocument;

    #[test]
    fn member_apply_reports_reach_the_existing_preset_inspector_rows() {
        use deck_space::rig::{ApplyReason, AppliedValue};
        let doc = SceneDocument::from_value(serde_json::json!({
            "format": 2, "id": "reports", "holder": [
                {"id": "pope", "ref": "character:catpope", "values": {"voice:voice.index": 99.0, "voice:voice.lost": 7.0}},
                {"id": "toy", "ref": "character:toptoy"}
            ], "node": [{"id": "space", "kind": "space"}]
        })).unwrap();
        let (mut view, _, _) = SceneView::open(SceneOpen { doc, base: None, kept: None, note: None, save: None }, None).unwrap();
        let pope = view.edit.members.iter().position(|m| m.holder == "pope").unwrap();
        let toy = view.edit.members.iter().position(|m| m.holder == "toy").unwrap();
        assert!(view.member_preset_line(toy).rows.is_empty());
        let line = view.member_preset_line(pope);
        assert!(line.rows.iter().any(|e| e.reason == ApplyReason::Missing));
        assert!(line.rows.iter().any(|e| e.reason == ApplyReason::OutOfRange));
        view.sel = Part::Member(pope);
        let (mut draw, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 800.0, h: 2000.0 };
        inspect(&mut draw, &t, area, &view, (None, true), &line);
        let text = draw.prims().iter().filter_map(|p| match p {
            deck_kit::base::draw::Prim::Text { start, end, .. } => Some(draw.text_of(*start, *end)),
            _ => None,
        }).collect::<Vec<_>>().join(" ");
        assert!(text.contains("voice_voice.lost: missing — requested 7"), "{text}");
        assert!(text.contains("voice_voice.index: out of range — requested 99.0 — used 99.0"), "{text}");
        assert!(!text.contains("used 0"));
        // Every part of the identity must match, not just the holder's name.
        let original = view.apply_reports[0].clone();
        for part in [0, 1, 2] {
            view.apply_reports[0] = original.clone();
            match part {
                0 => view.apply_reports[0].holder.push_str("-other"),
                1 => view.apply_reports[0].filler.push_str("-other"),
                _ => view.apply_reports[0].place.push_str("-other"),
            }
            assert!(view.member_preset_line(pope).rows.is_empty());
        }
        view.apply_reports[0] = original;
        let e = &mut view.apply_reports[0].entries[0];
        e.reason = ApplyReason::PolicyOwned;
        e.used = Some(AppliedValue::PolicyOutput { path: "policy.voice_index".into() });
        let mut draw = DrawList::new(0.6);
        inspect(&mut draw, &t, area, &view, (None, true), &view.member_preset_line(pope));
        let text = draw.prims().iter().filter_map(|p| match p {
            deck_kit::base::draw::Prim::Text { start, end, .. } => Some(draw.text_of(*start, *end)),
            _ => None,
        }).collect::<Vec<_>>().join(" ");
        assert!(text.contains("policy owned") && text.contains("used policy.voice_index"), "{text}");
        view.edit.doc.holders[pope].values.clear();
        view.scene().unwrap();
        assert!(view.member_preset_line(pope).rows.is_empty(), "a replay replaces stale reports");
        let preset = RigPreset::of_values("character.catpope", "saved", std::collections::BTreeMap::from([("gone:lost.gain".into(), 0.2)]), &[]);
        view.edit.doc.holders[pope].preset = Some(preset.id.clone());
        view.presets.push(preset);
        view.refresh().unwrap();
        let line = view.member_preset_line(pope);
        assert_eq!(line.rows.len(), 1, "a lost rig-preset key is not silent");
        assert_eq!(line.rows[0].reason, ApplyReason::Missing);
    }

    #[test]
    fn member_as_rig_inspector_preset_line_carries_its_apply_reports() {
        let doc = SceneDocument::from_value(serde_json::json!({
            "format": 2, "id": "reports", "holder": [
                {"id": "pope", "ref": "character:catpope", "values": {"voice:voice.index": 99.0, "voice:voice.lost": 7.0}},
                {"id": "toy", "ref": "character:toptoy"}
            ], "node": [{"id": "space", "kind": "space"}]
        })).unwrap();
        let (mut view, _, _) = SceneView::open(SceneOpen { doc, base: None, kept: None, note: None, save: None }, None).unwrap();
        let pope = view.edit.members.iter().position(|m| m.holder == "pope").unwrap();
        let toy = view.edit.members.iter().position(|m| m.holder == "toy").unwrap();
        assert!(!view.inside_preset_line().shown, "no member open as its rig yet");
        view.inside = Some(toy);
        assert!(!view.inside_preset_line().shown, "a member without reports keeps the section hidden");
        // the member open as its rig: its own reports ride the rig inspector's rows (#1164, Note A)
        view.inside = Some(pope);
        let line = view.inside_preset_line();
        assert!(line.shown);
        let (mut draw, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 800.0, h: 2000.0 };
        let mut y = area.y;
        crate::inspector::presets(&mut draw, &t, area, &mut y, &line);
        let text = draw.prims().iter().filter_map(|p| match p {
            deck_kit::base::draw::Prim::Text { start, end, .. } => Some(draw.text_of(*start, *end)),
            _ => None,
        }).collect::<Vec<_>>().join(" ");
        assert!(text.contains("voice_voice.lost: missing — requested 7"), "{text}");
        assert!(text.contains("voice_voice.index: out of range — requested 99.0"), "{text}");
        // a replay that leaves nothing hides the section again
        view.edit.doc.holders[pope].values.clear();
        view.scene().unwrap();
        assert!(!view.inside_preset_line().shown);
    }

    fn duet() -> SceneOpen {
        let mut doc = SceneDocument::new("duet", "Duet", vec!["catpope".into()]);
        doc.recast(&["character:catpope".into(), "item:incense_burner".into()]);
        SceneOpen { doc, base: Some(3), kept: None, note: None, save: None }
    }

    #[test]
    #[ignore = "requires a driver-provided disposable loopback HTTP scene"]
    fn m2_http_preview_apply_reload() {
        use crate::show::api::Api;

        let base = std::env::var("SCUTOONS_M2_PROOF_API").expect("the proof script supplies a loopback API");
        let port = base.strip_prefix("http://127.0.0.1:").and_then(|b| b.strip_suffix("/api")).and_then(|p| p.parse::<u16>().ok());
        assert!(port.is_some(), "this proof is only for a disposable HTTP API on 127.0.0.1");
        let id = std::env::var("SCUTOONS_M2_PROOF_SCENE").expect("the proof script supplies a scene");
        assert!(id.starts_with("m2-proof-") && deck_space::rig::content::safe_id(&id));
        let api = Api::new(base);
        let reopen = || {
            let draft = api.scene_draft(&id).unwrap().unwrap();
            let doc = SceneDocument::from_value(draft.content).unwrap();
            let mut open = SceneOpen { doc, base: draft.version, kept: None, note: None, save: None };
            fetch_placements(&mut open, &api).unwrap();
            SceneView::open(open, None).unwrap()
        };
        let (mut view, scene, _) = reopen();
        let data = |scene: &Scene, id: &str, name: &str| scene.nodes.iter()
            .find(|n| n.id == id).unwrap().params[name].as_float().unwrap();
        assert_eq!((data(&scene, "air_older_hiss", "cutoff"), data(&scene, "air_newer_hiss", "cutoff")), (1100.0, 2300.0));
        assert_eq!((data(&scene, "air_older_hiss", "gain"), data(&scene, "air_newer_hiss", "gain")), (0.04_f32 as f64, 0.08_f32 as f64));
        let rig_before = view.edit.members[0].bundle.as_ref().unwrap().rig.clone();
        let before = view.edit.doc.clone();
        let update = view.placement_updates(&api).unwrap().pop().expect("the rig update is offered");
        let repeated = view.placement_updates(&api).unwrap().pop().unwrap();
        assert_eq!(update.selector(), repeated.selector());
        assert_eq!(update.differences, repeated.differences);
        assert!(update.differences.iter().any(|(path, _)| path == "data/track/1/gain"));
        assert!(!update.differences.iter().any(|(path, _)| path.starts_with("data/track/0/") || path.starts_with("content/")));
        assert_eq!(view.edit.doc, before);
        assert_eq!(reopen().0.edit.doc, before);

        view.confirm_placement(&api, &update).unwrap();
        let applied = view.edit.members[0].bundle.as_ref().unwrap();
        assert_eq!(applied.rig.tracks[0], rig_before.tracks[0]);
        assert_eq!(applied.rig.tracks[1].instrument_pin, rig_before.tracks[1].instrument_pin);
        assert_eq!(applied.rig.tracks[1].preset_pin, rig_before.tracks[1].preset_pin);
        assert_eq!(applied.rig.tracks[1].gain, 0.75);
        let document = serde_json::to_value(&view.edit.doc).unwrap();
        api.save_scene(&id, &document, view.edit.base, "M2 proof: apply the reviewed update").unwrap();
        let (reloaded, played, _) = reopen();
        assert_eq!(reloaded.edit.doc.holders, view.edit.doc.holders);
        assert_eq!(played, view.scene().unwrap());
        assert!(reloaded.placement_updates(&api).unwrap().is_empty());
    }

    /// the panel model: the default stack shows in the tree far to near, a layer's inspector has its picture, its anchor,
    /// Type path, Clear, Remove and its depth knob, and the stage plays the scene with it
    #[test]
    fn the_parallax_stack_in_the_tree_and_a_layers_inspector() {
        let (mut view, _, _) = SceneView::open(duet(), None).expect("it plays");
        view.edit.add_stack().unwrap();
        let rows = view.tree_rows();
        let layer_rows: Vec<_> = rows.iter().filter(|r| r.icon == "layers").map(|r| r.label.as_str()).collect();
        assert_eq!(layer_rows.len(), 7);
        assert_eq!(layer_rows.first(), Some(&"empty full"));
        let l = view.edit.empty_layer().unwrap();
        view.edit.fill_layer(l, Some("layers/hills.png")).unwrap();
        view.sel = Part::Layer(l);
        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 320.0, h: 2000.0 };
        let fields: Vec<Field> = inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default()).into_iter().map(|(_, f)| f).collect();
        assert_eq!(fields, [Field::Picture, Field::Anchor, Field::Fill, Field::Empty, Field::Remove, Field::Knob(0)]);
        assert_eq!(view.scene().unwrap().stage.layers[l].image.as_deref(), Some("layers/hills.png"), "the stage plays it");
    }

    /// the panel model: the scene opens with its cast in the tree, a member selected shows its knobs as the scene sets
    /// them, a value set through the core shows as set and changes the scene the stage plays
    #[test]
    fn a_scene_opens_and_a_members_values_are_edited() {
        let (mut view, scene, _) = SceneView::open(duet(), None).expect("it plays");
        deck_space::graph::Graph::build(&scene).expect("the stage builds it");
        assert_eq!(view.line(), "scene:duet · draft v3");
        let tree = view.edit.tree();
        assert_eq!(tree.iter().map(|l| l.part).collect::<Vec<_>>(), [Part::Scene, Part::Member(0), Part::Member(1)]);
        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 320.0, h: 2000.0 };
        let fields: Vec<Field> = inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default()).into_iter().map(|(_, f)| f).collect();
        assert_eq!(fields, [Field::UpdatePlacements, Field::BackgroundColour, Field::Background, Field::AddStack, Field::AddLayer], "the scene's update, background, its swatch first, then the layers' pills");
        view.edit.set_background("#336699").unwrap();
        assert_eq!(view.scene().unwrap().stage.background, Some(deck_space::Background::colour("#336699")), "the stage plays it");
        view.edit.set_background("").unwrap();
        view.sel = Part::Member(0);
        let fields = inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default());
        assert!(fields.iter().any(|(_, f)| *f == Field::Into));
        assert!(fields.iter().any(|(_, f)| *f == Field::Knob(0)) && !fields.iter().any(|(_, f)| matches!(f, Field::Clear(_))));
        let k = view.edit.members[0].knobs[0].clone();
        let v = if k.value == k.min { k.max } else { k.min };
        view.edit.set(0, &k.path, v).unwrap();
        assert!(view.line().ends_with(" · changed"));
        assert!(inspect(&mut d, &t, area, &view, (None, true), &crate::inspector::PresetLine::default()).iter().any(|(_, f)| *f == Field::Clear(0)));
        let played = view.scene().unwrap();
        let (node, port) = k.path.split_once('.').unwrap();
        let n = played.nodes.iter().find(|n| n.id == format!("catpope_{node}")).unwrap();
        assert_eq!(n.params.get(port).and_then(toml::Value::as_float).map(|x| x as f32), Some(v));
        // one level down the member's rig carries the scene's values; back up unchanged, nothing changes
        let own = view.edit.members[0].bundle.clone().unwrap();
        let down = with_values(&own, &view.edit.positions(0));
        let knobs: Vec<(String, f32)> = down.play(None, None).unwrap().knobs.into_iter().map(|k| (k.path, k.value)).collect();
        assert!(knobs.contains(&(k.path.clone(), v)));
        assert_eq!(view.edit.take(0, &knobs), (0, Vec::new()));
        let rig: Vec<(String, f32)> = view.edit.members[0].knobs.iter().map(|k| (k.path.clone(), k.value)).collect();
        assert_eq!(with_values(&own, &rig), with_values(&down, &rig), "a knob turned is no rewiring");
    }
}
