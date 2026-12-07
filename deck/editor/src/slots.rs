//! An entity's "Modules" section (#590, research/MODULE-EXTENSIONS.md §4): its slots as the core lists them (deck-space
//! scene_modules.rs), each holding its module or empty – a dashed slot a module from the library drops on – and a × that
//! takes the module off. A slot the deck does not run yet is listed, muted. What fits where is the core's.
use deck_kit::base::draw::DrawList;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, Rect};
use deck_space::scene_modules::{On, SlotRow};

/// The layer which opened the Library. Its index is meaningful only in this Scene's opening stack.
pub(crate) struct LayerTarget {
    scene: String,
    pub layer: usize,
    layers: Vec<deck_space::Layer>,
}

#[cfg(test)]
impl LayerTarget {
    pub(crate) fn for_test(layer: usize) -> Self {
        Self { scene: "s".into(), layer, layers: Vec::new() }
    }
}

impl LayerTarget {
    pub(crate) fn capture(view: &crate::scene::SceneView, layer: usize) -> Option<Self> {
        let doc = &view.edit.doc;
        doc.stage.layers.get(layer)?;
        Some(Self { scene: doc.id.clone(), layer, layers: doc.stage.layers.clone() })
    }

    pub(crate) fn matches(&self, view: &crate::scene::SceneView) -> bool {
        view.inside.is_none() && view.sel == deck_space::scene_edit::Part::Layer(self.layer)
            && view.edit.doc.id == self.scene && view.edit.doc.stage.layers == self.layers
    }
}

/// The experience item which opened the Library (a target's printed image). Its index and the parts list are
/// meaningful only in this scene's opening stack.
pub(crate) struct ItemTarget {
    scene: String,
    pub part: usize,
    /// the item's label or id, for the pick's headline
    pub name: String,
    parts: Vec<deck_space::scene_parts::ScenePart>,
}

impl ItemTarget {
    pub(crate) fn capture(view: &crate::scene::SceneView, part: usize) -> Option<Self> {
        let doc = &view.edit.doc;
        let p = doc.parts.get(part)?;
        let name = p.label.clone().unwrap_or_else(|| p.id.clone());
        Some(Self { scene: doc.id.clone(), part, name, parts: doc.parts.clone() })
    }

    pub(crate) fn matches(&self, view: &crate::scene::SceneView) -> bool {
        view.inside.is_none() && view.sel == deck_space::scene_edit::Part::Free(self.part)
            && view.edit.doc.id == self.scene && view.edit.doc.parts == self.parts
    }
}

/// The story scene the Story Inspector's "Attach" pick answers (#1097): the chapter, its scene and the selected
/// representation captured when the pick opened. `matches` keeps the pick only while the story shows that exact
/// target – a chapter or scene change cancels it the same way a layer pick ends when its scene leaves.
pub(crate) struct StoryTarget {
    pub piece: deck_ui::story_editor::Piece,
    chapter: deck_ui::story_editor::ChapterKey,
    scene: String,
    representation: String,
    /// a story shot's picture slot (#1184): the shot, its slot `shots/<shot>/asset` in `representation`
    shot: Option<String>,
}

impl StoryTarget {
    pub(crate) fn capture(story: &deck_ui::story_editor::Story, piece: deck_ui::story_editor::Piece) -> Option<Self> {
        let (scene, representation) = story.selection()?;
        Some(Self { piece, chapter: story.chapter_key()?, scene: scene.id.clone(), representation: representation.id().to_string(), shot: None })
    }

    /// A story shot's picture slot (#1184): a still, its slot path `shots/<shot>/asset` – the same slot machinery as a
    /// representation's or a slice's.
    pub(crate) fn capture_shot(story: &deck_ui::story_editor::Story, key: &deck_ui::story_editor::ShotKey) -> Option<Self> {
        let view = story.shot_inspector().filter(|view| view.key == *key)?;
        Some(Self {
            piece: deck_ui::story_editor::Piece::Still,
            chapter: story.chapter_key()?,
            scene: view.key.scene.clone(),
            representation: format!("shots/{}/asset", view.key.shot),
            shot: Some(view.key.shot),
        })
    }

    pub(crate) fn matches(&self, story: &deck_ui::story_editor::Story) -> bool {
        story.chapter_key().as_ref() == Some(&self.chapter)
            && match &self.shot {
                Some(shot) => story.shot_key().is_some_and(|key| key.scene == self.scene && key.shot == *shot),
                None => story.selection().is_some_and(|(scene, rep)| scene.id == self.scene && rep.id() == self.representation),
            }
    }

    /// the shot whose picture slot this is, if it is one
    pub(crate) fn shot(&self) -> Option<deck_ui::story_editor::ShotKey> {
        Some(deck_ui::story_editor::ShotKey { scene: self.scene.clone(), shot: self.shot.clone()? })
    }

    /// the slot's scene id inside the captured chapter
    pub(crate) fn scene(&self) -> &str {
        &self.scene
    }

    /// the slot's representation id inside the scene
    pub(crate) fn representation(&self) -> &str {
        &self.representation
    }

    /// the kind word the slot takes a canvas's required output in, for the pick's "what fits" and the
    /// instance/clone write (#1153, TRANSFORMS §6): an empty word takes no canvas (a script)
    pub(crate) fn output_word(&self) -> &'static str {
        match self.piece {
            deck_ui::story_editor::Piece::Song => "audio",
            deck_ui::story_editor::Piece::Sketch | deck_ui::story_editor::Piece::Still => "still",
            deck_ui::story_editor::Piece::Video => "video",
            deck_ui::story_editor::Piece::Script => "",
        }
    }
}

/// what a press or a drop lands on
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    /// slot `i` of the rows: a module dropped here attaches
    Slot(usize),
    /// the module of slot `i` taken off
    Detach(usize),
}

const DASH: f32 = 5.0;

/// The section under `y`; `carry` = where a carried card is (the slot under it lights up). Where each part landed.
pub fn section(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, rows: &[SlotRow], carry: Option<(f32, f32)>) -> Vec<(Rect, Part)> {
    let mut out = Vec::new();
    *y += controls::section(d, t, area.x, *y, area.w, "MODULES", false);
    let h = t.size.row - 4.0;
    let small = t.size.small;
    for (i, s) in rows.iter().enumerate() {
        let r = Rect { x: area.x, y: *y, w: area.w, h };
        let text_y = r.y + (h - t.size.font * 1.25) * 0.5;
        match (&s.module, s.built) {
            (Some(m), _) => {
                d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, t.color.control);
                d.text(r.x + 8.0, text_y, t.size.font, &format!("{} · {m}", s.slot), t.color.text);
                let x = Rect { x: r.x + r.w - h, y: r.y, w: h, h };
                d.text(x.x + h * 0.35, text_y, t.size.font, "×", t.color.muted);
                out.push((r, Part::Slot(i)));
                out.push((x, Part::Detach(i)));
            }
            (None, true) => {
                let hot = carry.is_some_and(|(px, py)| r.has(px, py));
                let line = if hot { t.color.text } else { t.color.muted };
                if hot {
                    d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, t.color.selection);
                }
                controls::dashed(d, r, DASH, if hot { 2.0 } else { 1.0 }, line);
                d.text(r.x + 8.0, text_y, t.size.font, &controls::fit(&format!("{} – drop a module", s.slot), ((r.w - 16.0) / d.advance(t.size.font)) as usize), line);
                out.push((r, Part::Slot(i)));
            }
            (None, false) => {
                d.text(r.x + 8.0, text_y, t.size.font, &format!("{} – does nothing yet", s.slot), t.color.muted);
            }
        }
        *y += h + 6.0;
        if s.built {
            let words = format!("{} · writes {}", s.name, s.writes.join(", "));
            d.text(area.x + 8.0, *y, small, &controls::fit(&words, ((area.w - 8.0) / d.advance(small)) as usize), t.color.muted);
            *y += small * 1.6;
        }
    }
    out
}

impl crate::App {
    /// the Modules slot under (x, y) on the panels: the camera's (DOP) or the selected member's (the inspector)
    fn slot_under(&self, x: f32, y: f32) -> Option<On> {
        let view = self.scene.as_ref()?;
        self.panel.hits.iter().rev().find(|(r, _)| r.has(x, y)).and_then(|(_, h)| match h {
            crate::Hit::Dop(crate::dop::Field::Slot(_)) => Some(On::Camera),
            crate::Hit::SceneField(crate::scene::Field::Slot(_)) => crate::scene::member_slots(view),
            _ => None,
        })
    }

    /// A module from the library let go at (x, y): on a Modules slot it attaches (the core says whether it fits there),
    /// anywhere else it is refused with where it goes.
    pub(crate) fn module_drop(&mut self, address: &str, x: f32, y: f32) {
        let id = address.strip_prefix("module:").unwrap_or(address).to_string();
        let Some(on) = self.slot_under(x, y) else {
            self.refuse("a module goes on a Modules slot: the camera's in the DOP panel, a member's in its inspector".into(), x, y);
            return;
        };
        let descriptor = self.rigs.module_docs().iter().find(|c| c["id"].as_str() == Some(id.as_str())).and_then(|c| serde_json::from_value::<deck_catalog::Descriptor>(c["descriptor"].clone()).ok());
        let Some(d) = descriptor else {
            self.refuse(format!("module:{id} has no descriptor yet – build it first"), x, y);
            return;
        };
        let Some(view) = self.scene.as_mut() else { return };
        match view.edit.attach(on, &id, &d) {
            Ok(slot) => {
                let whose = match on {
                    On::Camera => "the camera".to_string(),
                    On::Holder(h) => view.edit.doc.holders.get(h).map_or_else(String::new, |h| h.id.clone()),
                };
                self.scene_changed(Ok(()), format!("{id} on {whose}'s {slot} slot"), x, y);
            }
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// A check run's: `--scene-file FILE` opened in Build; `--dop …modules` attaches each slot module of the catalog to
    /// the first entity of its slot (the camera, an item member).
    pub(crate) fn script_slots(&mut self) {
        if self.frames == 5 {
            if let Some(f) = self.args.scene_file.clone() {
                match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| deck_space::scene_document::SceneDocument::parse_json(&t).map_err(|e| format!("{e:#}"))) {
                    Ok(doc) => self.open_scene(crate::show::build::SceneOpen { doc, base: None, kept: None, note: Some(format!("from {}", f.display())), save: None }),
                    Err(e) => tracing::error!("--scene-file {}: {e}", f.display()),
                }
            }
        }
        if self.frames != 70 || !self.args.dop.as_deref().is_some_and(|s| s.contains("modules")) {
            return;
        }
        let (x, y) = self.cursor;
        let docs: Vec<(String, deck_catalog::Descriptor)> = self
            .rigs
            .module_docs()
            .iter()
            .filter_map(|c| Some((c["id"].as_str()?.to_string(), serde_json::from_value(c["descriptor"].clone()).ok()?)))
            .collect();
        let Some(view) = self.scene.as_mut() else { return };
        for (id, d) in docs {
            let Some(slot) = d.slot.as_deref().and_then(deck_catalog::slot::find) else { continue };
            let on = match slot.entity {
                deck_catalog::slot::Entity::Camera => Some(On::Camera),
                e => view.edit.doc.holders.iter().position(|h| h.entity() == e).map(On::Holder),
            };
            if let Some(on) = on {
                if let Err(e) = view.edit.attach(on, &id, &d) {
                    tracing::error!("--dop modules: {id}: {e}");
                }
            }
        }
        self.scene_changed(Ok(()), "the catalog's slot modules attached".into(), x, y);
    }

    /// the module of slot `i` of `on` taken off
    pub(crate) fn slot_detach(&mut self, on: On, i: usize, x: f32, y: f32) {
        let Some(view) = self.scene.as_mut() else { return };
        let Some(row) = view.edit.slot_rows(on).into_iter().nth(i) else { return };
        let done = view.edit.detach(on, row.slot);
        self.scene_changed(done, format!("the {} slot is empty", row.slot), x, y);
    }
}
