//! An experience open in the Scene workspace (#1139): the tree's level above its scenes – the experience, then each scene
//! it lists, in its order. A scene card from the Library let go on it is added last; a scene row is selected, opened
//! (twice, or Open), moved up or taken out. The document and every rule of it are the core's (deck-space experience.rs);
//! it saves itself as the `experience:<id>` draft like any document, and Publish sends it with its scenes.
use deck_kit::base::draw::DrawList;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls::{self, Rect};
use deck_space::experience::ExperienceDocument;
use std::time::Instant;

/// what the Inspector's pills do to the selected scene
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Open,
    Up,
    Remove,
}

const PILLS: [(&str, Press); 3] = [("Open", Press::Open), ("Move up", Press::Up), ("Remove", Press::Remove)];

pub struct ExperienceView {
    pub doc: ExperienceDocument,
    pub auto: crate::autosave::Autosave<ExperienceDocument>,
    /// the scene row selected (none: the experience itself)
    pub sel: Option<usize>,
    last_row: Option<(Option<usize>, Instant)>,
}

impl ExperienceView {
    pub fn open(doc: ExperienceDocument, version: Option<u64>) -> ExperienceView {
        ExperienceView { doc, auto: crate::autosave::Autosave::new(version), sel: None, last_row: None }
    }

    pub fn key(&self) -> String {
        self.doc.key()
    }

    /// the tree: the experience, then its scenes one level down
    pub fn tree_rows(&self) -> Vec<controls::TreeRow> {
        let top = controls::TreeRow {
            depth: 0,
            label: self.doc.name(crate::LOCALE),
            detail: format!("experience · {}", self.doc.kind),
            icon: "target",
            open: Some(true),
            selected: self.sel.is_none(),
        };
        std::iter::once(top)
            .chain(self.doc.scenes.iter().enumerate().map(|(i, s)| controls::TreeRow {
                depth: 1,
                label: s.trim_start_matches("scene:").to_string(),
                detail: format!("scene {}", i + 1),
                icon: "layers",
                open: None,
                selected: self.sel == Some(i),
            }))
            .collect()
    }

    /// row `i` of the tree pressed: selected; a scene pressed twice is the one to open
    pub fn row(&mut self, i: usize) -> Option<String> {
        let sel = i.checked_sub(1).filter(|s| *s < self.doc.scenes.len());
        let double = self.last_row.is_some_and(|(r, at)| r == sel && at.elapsed().as_millis() < 400);
        (self.sel, self.last_row) = (sel, Some((sel, Instant::now())));
        sel.filter(|_| double).map(|s| self.doc.scenes[s].clone())
    }

    /// a scene card let go on it: the core adds it last and it is selected
    pub fn add(&mut self, address: &str, now: Instant) -> Result<(), String> {
        self.doc.add_scene(address)?;
        self.sel = Some(self.doc.scenes.len() - 1);
        self.auto.edit(now);
        Ok(())
    }

    /// a pill pressed on the selected scene: what to open, or what the core refused
    pub fn press(&mut self, p: Press, now: Instant) -> Result<Option<String>, String> {
        let Some(i) = self.sel else { return Err("choose a scene of the experience first".into()) };
        match p {
            Press::Open => return Ok(self.doc.scenes.get(i).cloned()),
            Press::Up => {
                self.doc.move_scene(i, i.saturating_sub(1))?;
                self.sel = Some(i.saturating_sub(1));
            }
            Press::Remove => {
                self.doc.remove_scene(i)?;
                self.sel = None;
            }
        }
        self.auto.edit(now);
        Ok(None)
    }

    /// the Inspector's top line
    pub fn line(&self) -> String {
        format!("{} · {}", self.key(), self.auto.pill())
    }
}

/// The Inspector of the experience in `a`: its title, type, toons and scenes; the pills of the scene selected.
pub fn inspect(d: &mut DrawList, t: &Tokens, a: Rect, view: &ExperienceView) -> Vec<(Rect, Press)> {
    let (font, small, row, pad) = (t.size.font, t.size.small, t.size.row, t.size.pad);
    let mut y = a.y;
    let width = |d: &DrawList, size: f32| ((a.w - pad) / d.advance(size)).max(4.0) as usize;
    let lines = [
        ("title", view.doc.name(crate::LOCALE)),
        ("type", view.doc.kind.clone()),
        ("toons", if view.doc.toons.is_empty() { "–".into() } else { view.doc.toons.join(", ") }),
        ("scenes", view.doc.scenes.len().to_string()),
    ];
    for (label, value) in lines {
        d.text(a.x, y + (row - small * 1.25) * 0.5, small, label, t.color.muted);
        let x = a.x + a.w * 0.3;
        d.text(x, y + (row - font * 1.25) * 0.5, font, &controls::fit(&value, width(d, font).saturating_sub((a.w * 0.3 / d.advance(font)) as usize)), t.color.text);
        y += row;
    }
    let Some(i) = view.sel else { return Vec::new() };
    y += pad * 0.5;
    let scene = view.doc.scenes.get(i).cloned().unwrap_or_default();
    d.text(a.x, y, small, &controls::fit(&scene, width(d, small)), t.color.text);
    y += small * 1.6;
    let names: Vec<&str> = PILLS.iter().map(|(n, _)| *n).collect();
    controls::pills(d, t, a.x, y, row - 4.0, &names, usize::MAX).into_iter().zip(PILLS.iter().map(|(_, p)| *p)).collect()
}

impl crate::App {
    /// `experience:<id>` from the server takes the Scene workspace in its own tab; OSCT's imported shape is no such document
    pub(crate) fn open_experience(&mut self, key: &str) {
        let (x, y) = self.cursor;
        let draft = match self.show.api().draft(key) {
            Ok(Some(d)) => d,
            Ok(None) => return self.refuse(format!("{key}: not found"), x, y),
            Err(why) => return self.refuse(why, x, y),
        };
        if !deck_space::experience::is_listed(&draft.content) {
            return self.refuse(format!("{key}: an experience imported from OSCT – the reader plays it as it is"), x, y);
        }
        match serde_json::from_value::<ExperienceDocument>(draft.content) {
            Ok(doc) => self.take_experience(ExperienceView::open(doc, draft.version), false),
            Err(e) => self.refuse(format!("{key}: {e}"), x, y),
        }
    }

    /// a new experience, named, with its id: in its tab, saved as its first draft at once
    pub(crate) fn new_experience_tab(&mut self, id: &str, name: &str) {
        let doc = ExperienceDocument::new(id, name, crate::LOCALE, self.show.story_toon().into_iter().collect());
        let mut view = ExperienceView::open(doc, None);
        view.auto.edit(Instant::now());
        self.take_experience(view, true);
    }

    fn take_experience(&mut self, view: ExperienceView, new: bool) {
        let key = view.key();
        self.adopt(&key, &view.doc.id);
        self.workspace = crate::show::Workspace::Stage;
        self.drop_scene();
        self.stage.rest();
        self.experience = Some(view);
        self.note(if new { format!("{key}: new – drag its scenes in from the library") } else { format!("{key} open") });
    }

    /// the prompt for a new experience's name and id (the Library's +); the open tabs' experiences are taken
    pub(crate) fn ask_new_experience(&mut self) {
        let taken = self.tabs.list.iter().filter_map(|t| t.key.strip_prefix("experience:").map(String::from)).collect();
        self.scene_prompt = Some(crate::scene_prompt::ScenePrompt::of(crate::scene_prompt::Made::Experience, taken));
    }

    /// a row of the experience's tree pressed
    pub(crate) fn experience_row(&mut self, i: usize) {
        let Some(open) = self.experience.as_mut().and_then(|v| v.row(i)) else { return };
        self.open_item(&open, &crate::tabs::name_of(&open));
    }

    /// a scene card let go on the experience
    pub(crate) fn experience_drop(&mut self, address: &str, at: (f32, f32)) {
        let Some(v) = self.experience.as_mut() else { return };
        let key = v.key();
        match v.add(address, Instant::now()) {
            Ok(()) => self.note(format!("{address} added to {key}")),
            Err(why) => self.refuse(why, at.0, at.1),
        }
    }

    pub(crate) fn experience_press(&mut self, p: Press) {
        let (x, y) = self.cursor;
        let Some(v) = self.experience.as_mut() else { return };
        match v.press(p, Instant::now()) {
            Ok(Some(open)) => self.open_item(&open, &crate::tabs::name_of(&open)),
            Ok(None) => {}
            Err(why) => self.refuse(why, x, y),
        }
    }

    /// each frame: the answer of its save, then a save when one is due (at once when `leave`)
    pub(crate) fn save_experience(&mut self, leave: bool, now: Instant) {
        let (x, y) = self.cursor;
        let Some(v) = self.experience.as_mut() else { return };
        if let Some((_, Err(e))) = v.auto.poll() {
            if !matches!(e, crate::show::api::Refusal::Offline(_)) {
                self.refuse(e.to_string(), x, y);
            }
        }
        let Some(v) = self.experience.as_mut() else { return };
        if v.auto.due(now) || (leave && v.auto.leave()) {
            send(self.show.api(), v, now);
        }
    }

    /// ctrl+s on an experience
    pub(crate) fn experience_save_now(&mut self, now: Instant) {
        if let Some(v) = self.experience.as_mut().filter(|v| v.auto.now()) {
            send(self.show.api(), v, now);
        }
    }

    /// the experience leaves the stage: what it edited is sent first
    pub(crate) fn drop_experience(&mut self) {
        let now = Instant::now();
        if self.autosaves {
            self.save_experience(true, now);
        }
        self.experience = None;
    }
}

fn send(api: &crate::show::api::Api, v: &mut ExperienceView, now: Instant) {
    let Ok(content) = serde_json::to_value(&v.doc) else { return };
    let (put, sent, key) = (api.clone(), v.doc.clone(), v.key());
    v.auto.send(now, move |base| {
        let answer = put.save_draft(&key, &content, base, "deck editor");
        (sent, answer)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ExperienceView {
        let mut doc = ExperienceDocument::new("catpope-posters", "Cat Pope posters", "en", vec!["catpope".into()]);
        doc.add_scene("scene:poster-wall").unwrap();
        ExperienceView::open(doc, Some(4))
    }

    #[test]
    fn the_tree_is_the_experience_above_its_scenes_in_their_order() {
        let mut v = view();
        let now = Instant::now();
        v.add("scene:foyer", now).unwrap();
        let rows: Vec<(usize, String)> = v.tree_rows().into_iter().map(|r| (r.depth, r.label)).collect();
        assert_eq!(rows, [(0, "Cat Pope posters".to_string()), (1, "poster-wall".into()), (1, "foyer".into())]);
        assert_eq!(v.sel, Some(1), "the added scene is selected");
        assert!(v.auto.pending(), "an edit to save");
        assert!(v.add("scene:foyer", now).unwrap_err().contains("already"));
    }

    #[test]
    fn a_scene_moves_up_is_removed_and_opens_by_its_pill_or_a_second_press() {
        let mut v = view();
        let now = Instant::now();
        v.add("scene:foyer", now).unwrap();
        assert_eq!(v.press(Press::Up, now), Ok(None));
        assert_eq!(v.doc.scenes, ["scene:foyer", "scene:poster-wall"]);
        assert_eq!(v.sel, Some(0));
        assert_eq!(v.press(Press::Open, now), Ok(Some("scene:foyer".into())));
        assert_eq!(v.row(2), None, "one press selects");
        assert_eq!(v.row(2), Some("scene:poster-wall".into()), "a second opens");
        assert_eq!(v.press(Press::Remove, now), Ok(None));
        assert_eq!(v.doc.scenes, ["scene:foyer"]);
        assert!(v.press(Press::Up, now).is_err(), "nothing selected");
        assert_eq!(v.row(0), None);
        assert_eq!(v.sel, None, "the top row is the experience");
    }
}
