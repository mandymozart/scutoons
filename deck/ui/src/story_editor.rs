use deck_kit::editor::controls::TreeRow;
use deck_story::story::{Representation, StoryChapter, StoryScene};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

mod binding;
#[cfg(test)]
mod binding_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod d5_tests;
mod draw;
mod edits;
mod inspector;
#[cfg(not(target_arch = "wasm32"))]
mod media;
mod stage;
mod navigation;
#[cfg(not(target_arch = "wasm32"))]
mod timeline;
#[cfg(test)]
mod tests;

pub use draw::{hit, script_hit, BrowserView, Hits, INSPECTOR_PANEL, STORY_PANEL};
pub use navigation::{Controls, Key, Level, ShotKey, SliceKey};
#[cfg(not(target_arch = "wasm32"))]
pub use navigation::AnimaticFrame;
pub use binding::{SaveCamera, StageAction, StageRequest, Through, SAVE_CAMERA_MESSAGE};
pub use edits::{DraftTarget, TimelineSave, TimelineSaveError};
pub use inspector::{inspector_hit, InspectorAnswer, InspectorPress, InspectorView, Piece};
pub use draw::SCRIPT_PANEL;
// the season script's outline / locale rules are deck-story's (the canonical side), re-read through the model
pub use deck_story::script;
#[cfg(not(target_arch = "wasm32"))]
pub use media::{StoryFrame, StoryMedia, STORY_FRAME, STORY_FRAMES_PER_ASSET};
pub use stage::{stage_hit, CameraMark, StageHits, StageLayout, StagePicture};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ChapterKey {
    pub toon: String,
    pub number: u32,
}

impl ChapterKey {
    pub fn parse(key: &str) -> Option<Self> {
        let (toon, number) = key.strip_prefix("chapter:")?.split_once(':')?;
        if toon.is_empty() || !toon.bytes().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'-') {
            return None;
        }
        Some(Self { toon: toon.into(), number: number.parse().ok()? })
    }

    pub fn address(&self) -> String {
        format!("chapter:{}:{}", self.toon, self.number)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Read {
    Toons,
    Toon(String),
    Chapter(ChapterKey),
    #[cfg(not(target_arch = "wasm32"))]
    ChapterAt(ChapterKey, u32),
    #[cfg(not(target_arch = "wasm32"))]
    Scene(String),
}

#[derive(Deserialize)]
struct Toon {
    id: String,
    #[serde(default)]
    title: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct ToonDetail {
    seasons: Vec<Season>,
    /// the toon's languages, source first (`toonLanguages`); older entries name them only in title / i18n keys
    #[serde(default)]
    languages: Vec<String>,
    #[serde(default, rename = "sourceLanguage")]
    source_language: Option<String>,
    #[serde(default)]
    title: BTreeMap<String, String>,
    #[serde(default)]
    i18n: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct Season {
    number: u32,
    chapters: Vec<ChapterSummary>,
}

#[derive(Deserialize)]
struct ChapterSummary {
    number: u32,
}

#[derive(Deserialize)]
struct Fixture {
    toons: Value,
    details: BTreeMap<String, Value>,
    chapters: BTreeMap<String, Value>,
    /// the season scripts the fixture serves, `season-script:<toon>:<n>` → the `ToonScript` draft (+ `locale`)
    #[serde(default)]
    scripts: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    Toon(String),
    Season(u32),
    Chapter(ChapterKey),
    Scene(String),
    Representation(String),
    Shots,
    Shot(ShotKey),
    Slice(SliceKey),
}

#[derive(Default)]
pub struct Story {
    toons: Option<Vec<Toon>>,
    details: BTreeMap<String, ToonDetail>,
    chapters: BTreeMap<ChapterKey, StoryChapter>,
    #[cfg(not(target_arch = "wasm32"))]
    chapter_history: BTreeMap<(ChapterKey, u32), Option<StoryChapter>>,
    toon: Option<String>,
    season: Option<u32>,
    chapter: Option<ChapterKey>,
    chapter_open: bool,
    scene: Option<String>,
    representation: Option<String>,
    shots: bool,
    level: Level,
    focused: Option<Pick>,
    binding: binding::Bindings,
    edits: edits::Edits,
    #[cfg(not(target_arch = "wasm32"))]
    media: media::MediaBook,
    #[cfg(not(target_arch = "wasm32"))]
    stage_curves: Option<(String, BTreeMap<String, deck_core::curve::Curve>)>,
    /// the deck address an Inspector "Open" press asked for; the host follows it (a tab natively) or says it
    pub open_request: Option<String>,
    /// the piece kind an Inspector "Attach" press asked the host's picker to choose an existing file of
    /// (`attach_piece` takes its answer); a wasm host reads it like `open_request`
    pub attach_request: Option<Piece>,
    /// the script an Inspector press asked for: the host proves the draft exists (`Api::draft` along the locale
    /// chain), feeds it back through `receive_script`, then `show_script_scene` / `begin_script_pick` applies it
    pub script_request: Option<ScriptRequest>,
    /// the fetched season scripts, `season-script:<toon>:<n>` → the `ToonScript` text and the locale it came from
    scripts: BTreeMap<String, ScriptDoc>,
    /// the read-only script view the float shows (Open on a script representation)
    script_view: Option<ScriptView>,
    /// the scene pick an Attach press waits on (one scene of a proven season script)
    script_pick: Option<ScriptPick>,
    /// bumped each time the script view / pick is replaced, so the host reopens the float once
    script_serial: u64,
    pub status: Option<String>,
}

/// a season script's fetched draft: the screenplay text and the locale that held it
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptDoc {
    pub text: String,
    pub locale: Option<String>,
}

/// the script fetch an Inspector press needs from the host (`story.script_request`)
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptRequest {
    /// `season-script:<toon>:<n>` (empty for an attach pick: the host probes the toon's seasons)
    pub reference: String,
    /// the script scene to show; None on an attach (the scene pick answers it)
    pub scene: Option<u32>,
    /// the request is the attach pick (the scenes become the choice), not the read-only open
    pub attach: bool,
}

/// the read-only script view the Script float shows
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptView {
    pub reference: String,
    pub scene: u32,
    pub heading: String,
    /// the scene's screenplay text, exactly as stored (heading line first)
    pub text: String,
    /// the draft's locale, when known
    pub locale: Option<String>,
}

/// one proven season script and its scenes, a row each in the Attach pick
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptCandidate {
    pub reference: String,
    /// (script scene number, heading) of the fetched outline
    pub scenes: Vec<(u32, String)>,
}

/// the scene pick an Attach on a script waits on
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptPick {
    pub candidates: Vec<ScriptCandidate>,
}

/// a press inside the Script float
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptPress {
    /// attach this script scene to the selected story scene
    Scene { reference: String, number: u32 },
}

/// what the Script float shows (`story.script_panel()`)
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptPanel<'a> {
    /// the read-only scene text of an open script piece
    View(&'a ScriptView),
    /// the attach pick: proven season scripts with their scenes
    Pick(&'a ScriptPick),
}

impl Story {
    pub fn has(&self, read: &Read) -> bool {
        match read {
            Read::Toons => self.toons.is_some(),
            Read::Toon(toon) => self.details.contains_key(toon),
            Read::Chapter(key) => self.chapters.contains_key(key),
            #[cfg(not(target_arch = "wasm32"))]
            Read::ChapterAt(key, id) => self.chapter_history.contains_key(&(key.clone(), *id)),
            #[cfg(not(target_arch = "wasm32"))]
            Read::Scene(id) => self.acknowledged(&DraftTarget::Scene(id.clone())).is_some(),
        }
    }

    pub fn receive(&mut self, read: &Read, data: Value) -> Result<(), String> {
        self.receive_versioned(read, data, None)
    }

    pub fn receive_versioned(&mut self, read: &Read, data: Value, version: Option<u64>) -> Result<(), String> {
        match read {
            Read::Toons => self.toons = Some(serde_json::from_value(data).map_err(|why| why.to_string())?),
            Read::Toon(toon) => {
                self.details.insert(toon.clone(), serde_json::from_value(data).map_err(|why| why.to_string())?);
                self.reveal_season();
            }
            Read::Chapter(key) => {
                let story = StoryChapter::read(&data).map_err(|why| why.join("\n"))?;
                if story.number.is_some_and(|number| number != key.number) {
                    return Err(format!("{} returned a different chapter", key.address()));
                }
                #[cfg(not(target_arch = "wasm32"))]
                if !self.accept_timeline_read(&DraftTarget::Chapter(key.clone()), version) {
                    return Ok(());
                }
                self.chapters.insert(key.clone(), story);
                self.received_chapter(key, data, version);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Read::ChapterAt(key, id) => {
                let chapter = StoryChapter::read(&data).map_err(|why| why.join("\n"))?;
                if chapter.number.is_some_and(|number| number != key.number) {
                    return Err(format!("{} returned a different chapter", key.address()));
                }
                self.chapter_history.insert((key.clone(), *id), Some(chapter));
            }
            #[cfg(not(target_arch = "wasm32"))]
            Read::Scene(id) => { self.receive_scene_draft(id, data, version.ok_or("Scene draft has no version ID")?)?; }
        }
        Ok(())
    }

    pub fn load_fixture(&mut self, text: &str) -> Result<(), String> {
        let document: Value = serde_json::from_str(text).map_err(|why| why.to_string())?;
        let Fixture { toons, details, chapters, scripts } = serde_json::from_value(document.clone()).map_err(|why| why.to_string())?;
        let mut fixture = Self::default();
        fixture.receive(&Read::Toons, toons)?;
        for (toon, data) in details {
            fixture.receive(&Read::Toon(toon), data)?;
        }
        for (reference, data) in scripts {
            let locale = data["locale"].as_str().map(str::to_string);
            fixture.receive_script(reference, locale, data["doc"].clone())?;
        }
        for (key, data) in chapters {
            let key = ChapterKey::parse(&key).ok_or_else(|| format!("{key}: invalid chapter address"))?;
            fixture.receive_versioned(&Read::Chapter(key), data, Some(0))?;
        }
        fixture.binding.fixture = Some(document);
        *self = fixture;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_native_fixture(&mut self, text: &str) -> Result<(), String> {
        let mut fixture = Self::default();
        fixture.load_fixture(text)?;
        let document = fixture.binding.fixture.take().expect("loaded Story fixture");
        if let Some(scenes) = document["scenes"].as_object() {
            for (reference, data) in scenes {
                if let Some(id) = reference.strip_prefix("scene:").filter(|id| !id.contains('@')) {
                    fixture.receive_scene_draft(id, data.clone(), 0)?;
                }
            }
        }
        if let Some(assets) = document.get("d5Media") {
            let assets = serde_json::from_value::<BTreeMap<String, StoryMedia>>(assets.clone())
                .map_err(|why| why.to_string())?;
            for (reference, asset) in assets {
                fixture.receive_media(reference, asset)?;
            }
        }
        fixture.binding.fixture = Some(document);
        *self = fixture;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn receive_media(&mut self, reference: String, asset: StoryMedia) -> Result<(), String> {
        self.media.add(reference, asset)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn has_media(&self, reference: &str) -> bool { self.media.contains(reference) }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn retain_media(&mut self, refs: &[String]) { self.media.retain(refs); }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn media_revision(&self) -> u64 { self.media.revision() }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn media_pictures(&self) -> Vec<(u64, &[u8])> { self.media.pictures() }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn receive_stage_curves(&mut self, current: Option<(&str, &BTreeMap<String, deck_core::curve::Curve>)>) {
        if self.stage_curves.as_ref().map(|(name, curves)| (name.as_str(), curves)) != current {
            self.stage_curves = current.map(|(name, curves)| (name.into(), curves.clone()));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn story_read_failed(&mut self, read: &Read) -> bool {
        let Read::ChapterAt(key, id) = read else { return false };
        self.chapter_history.insert((key.clone(), *id), None);
        true
    }

    pub fn open_chapter(&mut self, key: ChapterKey) {
        if self.chapter.as_ref() != Some(&key) {
            self.select_scene(None);
            self.level = Level::default();
            self.focused = None;
        }
        self.toon = Some(key.toon.clone());
        self.chapter = Some(key);
        self.chapter_open = true;
        self.reveal_season();
    }

    pub fn close_chapter(&mut self) {
        self.chapter = None;
        self.chapter_open = false;
        self.select_scene(None);
        self.level = Level::default();
        self.focused = None;
    }

    fn reveal_season(&mut self) {
        if let Some((key, details)) = self.chapter.as_ref().and_then(|key| self.details.get(&key.toon).map(|d| (key, d))) {
            if self.toon.as_ref() == Some(&key.toon) {
                self.season = details.seasons.iter().find(|s| s.chapters.iter().any(|c| c.number == key.number)).map(|s| s.number);
            }
        }
    }

    fn select_scene(&mut self, scene: Option<String>) {
        self.clear_stage_pick();
        self.scene = scene;
        self.representation = None;
        self.shots = false;
    }

    pub fn pick(&mut self, pick: Pick) -> Option<Read> {
        self.focused = Some(pick.clone());
        match pick {
            Pick::Toon(toon) => {
                if self.toon.as_ref() == Some(&toon) && self.has(&Read::Toon(toon.clone())) {
                    self.toon = None;
                    return None;
                }
                self.toon = Some(toon.clone());
                self.season = None;
                self.reveal_season();
                return Some(Read::Toon(toon));
            }
            Pick::Season(season) => self.season = (self.season != Some(season)).then_some(season),
            Pick::Chapter(key) if self.chapter.as_ref() == Some(&key) && self.has(&Read::Chapter(key.clone())) => {
                self.chapter_open = !self.chapter_open;
            }
            Pick::Chapter(key) => {
                self.open_chapter(key.clone());
                return Some(Read::Chapter(key));
            }
            Pick::Scene(scene) => self.select_scene((self.scene.as_ref() != Some(&scene)).then_some(scene)),
            Pick::Representation(rep) => {
                self.clear_stage_pick();
                self.representation = Some(rep);
            }
            Pick::Shots => self.shots = !self.shots,
            Pick::Shot(key) => self.show_shot(&key),
            Pick::Slice(key) => self.show_shot(&key.shot),
        }
        None
    }

    fn current_scene(&self) -> Option<&StoryScene> {
        self.scene_by_id(self.scene.as_deref()?)
    }

    pub fn selection(&self) -> Option<(&StoryScene, &Representation)> {
        let scene = self.current_scene()?;
        let id = self.representation.as_deref()?;
        Some((scene, scene.representations.iter().find(|rep| rep.id() == id)?))
    }

    /// the open chapter's key, for its drafts
    pub fn chapter_key(&self) -> Option<ChapterKey> {
        self.chapter.clone()
    }

    /// the open chapter's toon, for the address an attached script takes
    pub fn chapter_toon(&self) -> Option<&str> {
        self.chapter.as_ref().map(|key| key.toon.as_str())
    }

    /// the season the open chapter is shown under, else none
    pub fn chapter_season(&self) -> Option<u32> {
        self.season
    }

    /// The toon index entry the open chapter belongs to (its languages), else none.
    fn current_detail(&self) -> Option<&ToonDetail> {
        self.details.get(self.chapter_toon()?)
    }

    /// The locales a script draft of the open toon may live under, probe order (source, then the other
    /// languages – `toonLanguages` + `NeutralDoc::chain` with the source as the served locale).
    pub fn script_locales(&self) -> Vec<String> {
        let Some(detail) = self.current_detail() else { return vec![deck_story::script::DEFAULT_SOURCE_LANGUAGE.into()] };
        let (source, languages) = deck_story::script::toon_languages(
            detail.source_language.as_deref(),
            &detail.languages,
            &detail.title.keys().cloned().collect::<Vec<_>>(),
            &detail.i18n.keys().cloned().collect::<Vec<_>>(),
        );
        deck_story::script::locale_chain(Some(&source), &source, &languages)
    }

    /// The season-script references the open toon's seasons could hold (`season-script:<toon>:<n>` each), for
    /// the attach pick's existence probe.
    pub fn script_candidates(&self) -> Vec<String> {
        let Some((toon, detail)) = self.chapter_toon().and_then(|toon| self.details.get(toon).map(|d| (toon, d))) else {
            return Vec::new();
        };
        detail.seasons.iter().map(|season| format!("season-script:{toon}:{}", season.number)).collect()
    }

    /// A script draft the host fetched (`Api::draft` of `<reference>:<locale>`) or the fixture serves: the
    /// `ToonScript` document `{ text, meta? }`. Feeding it is what makes its scenes attachable / openable –
    /// nothing is ever written from an unproven reference.
    pub fn receive_script(&mut self, reference: String, locale: Option<String>, content: Value) -> Result<(), String> {
        let Some(text) = content["text"].as_str() else {
            return Err(format!("{reference}: the draft holds no script text"));
        };
        self.scripts.insert(reference, ScriptDoc { text: text.into(), locale });
        Ok(())
    }

    /// The scene pick's candidates: every fetched season script of the open toon with its outline scenes.
    fn script_pick_candidates(&self) -> Vec<ScriptCandidate> {
        self.script_candidates()
            .into_iter()
            .filter_map(|reference| {
                let doc = self.scripts.get(&reference)?;
                let scenes = deck_story::script::script_outline(&doc.text, false)
                    .into_iter()
                    .filter(|item| item.kind == deck_story::script::OutlineKind::Scene)
                    .map(|item| (item.number, item.heading))
                    .collect();
                Some(ScriptCandidate { reference, scenes })
            })
            .collect()
    }

    /// The host's answer to an attach `script_request`: the proven drafts are in (`receive_script`), the pick
    /// shows their scenes. No proven draft = the pick stays empty and the status says so.
    pub fn begin_script_pick(&mut self) {
        let candidates = self.script_pick_candidates();
        if candidates.is_empty() {
            self.status = Some("No season script of this toon has a draft to attach".into());
            return;
        }
        self.script_pick = Some(ScriptPick { candidates });
        self.script_view = None;
        self.script_serial += 1;
    }

    /// The read-only view of script scene `number` of `reference` (the Inspector's Open on a script piece).
    /// Needs the fetched draft (`receive_script` / fixture `scripts`); a missing draft or scene fails with a
    /// status and opens nothing.
    pub fn show_script_scene(&mut self, reference: &str, number: u32) -> bool {
        let Some(doc) = self.scripts.get(reference) else {
            self.status = Some(format!("{reference}: no script draft is loaded"));
            return false;
        };
        let outline = deck_story::script::script_outline(&doc.text, false);
        let Some(text) = deck_story::script::scene_text(&doc.text, &outline, number) else {
            self.status = Some(format!("{reference} has no scene {number}"));
            return false;
        };
        let heading = outline
            .iter()
            .find(|item| item.kind == deck_story::script::OutlineKind::Scene && item.number == number)
            .map(|item| item.heading.clone())
            .unwrap_or_default();
        self.script_view = Some(ScriptView {
            reference: reference.into(),
            scene: number,
            heading,
            text: text.into(),
            locale: doc.locale.clone(),
        });
        self.script_pick = None;
        self.script_serial += 1;
        true
    }

    /// what the Script float shows right now
    pub fn script_panel(&self) -> Option<ScriptPanel<'_>> {
        if let Some(view) = &self.script_view {
            return Some(ScriptPanel::View(view));
        }
        self.script_pick.as_ref().map(ScriptPanel::Pick)
    }

    /// the serial the host compares to reopen the Script float exactly once per new view / pick
    pub fn script_serial(&self) -> u64 {
        self.script_serial
    }

    /// A press inside the Script float: a scene row of the attach pick.
    pub fn script_press(&mut self, press: ScriptPress) -> InspectorAnswer {
        match press {
            ScriptPress::Scene { reference, number } => self.attach_script(&reference, number),
        }
    }

    /// show the representation `rep` of the current story scene (the Inspector's downstream rows name them)
    pub fn focus_representation(&mut self, rep: &str) {
        if self.current_scene().is_some_and(|scene| scene.representations.iter().any(|r| r.id() == rep)) {
            self.clear_stage_pick();
            self.representation = Some(rep.into());
        }
    }

    fn rows(&self) -> Vec<(TreeRow, Option<Pick>)> {
        let mut rows = Vec::new();
        let mut row = |depth, label, icon, open, selected, detail, pick| {
            rows.push((TreeRow { depth, label, icon, open, selected, detail }, pick));
        };
        for toon in self.toons.iter().flatten() {
            let open = self.toon.as_ref() == Some(&toon.id);
            row(0, title(&toon.title, &toon.id).to_string(), "book", Some(open), false, String::new(), Some(Pick::Toon(toon.id.clone())));
            if !open { continue; }
            let Some(details) = self.details.get(&toon.id) else { continue };
            for season in &details.seasons {
                let open = self.season == Some(season.number);
                row(1, format!("Season {}", season.number), "folder", Some(open), false, String::new(), Some(Pick::Season(season.number)));
                if !open { continue; }
                for chapter in &season.chapters {
                    let key = ChapterKey { toon: toon.id.clone(), number: chapter.number };
                    let active = self.chapter.as_ref() == Some(&key);
                    let open = active && self.chapter_open;
                    row(2, format!("Chapter {}", chapter.number), "entry", Some(open), active, String::new(), Some(Pick::Chapter(key.clone())));
                    if !open { continue; }
                    let Some(story) = self.chapters.get(&key) else { continue };
                    for scene in &story.scenes {
                        let open = self.scene.as_ref() == Some(&scene.id);
                        row(3, scene_row_label(scene), "video", Some(open), open && self.representation.is_none(), String::new(), Some(Pick::Scene(scene.id.clone())));
                        if !open { continue; }
                        for rep in &scene.representations {
                            let (label, icon) = representation_style(rep);
                            let (icon, detail) = if scene.canon == rep.id() { ("star", "Canon") } else { (icon, "") };
                            row(4, format!("{label} ({})", rep.id()), icon, None, self.representation.as_deref() == Some(rep.id()), detail.into(), Some(Pick::Representation(rep.id().into())));
                        }
                        if !scene.shots.is_empty() {
                            row(4, "Shots".into(), "list", Some(self.shots), false, scene.shots.len().to_string(), Some(Pick::Shots));
                            if self.shots {
                                for shot in &scene.shots {
                                    let key = ShotKey { scene: scene.id.clone(), shot: shot.id.clone() };
                                    let inside = self.shot_key() == Some(&key) || matches!(&self.level, Level::Slices(active) if active == &key);
                                    let pick = Pick::Shot(key);
                                    row(5, shot.id.clone(), "camera", None, inside || self.focused.as_ref() == Some(&pick), String::new(), Some(pick));
                                }
                            }
                        }
                    }
                }
            }
        }
        rows
    }
}

fn scene_title(scene: &StoryScene) -> &str {
    title(&scene.title, &scene.id)
}

fn title<'a>(titles: &'a BTreeMap<String, String>, id: &'a str) -> &'a str {
    titles.get("en").or_else(|| titles.values().next()).map(String::as_str).unwrap_or(id)
}

fn scene_row_label(scene: &StoryScene) -> String {
    let title = scene_title(scene);
    if title == scene.id {
        return title.to_string();
    }
    let id = scene.id.strip_prefix("story-").unwrap_or(&scene.id);
    format!("{id} {title}")
}

fn representation_style(rep: &Representation) -> (&'static str, &'static str) {
    match rep {
        Representation::Script { .. } => ("Script", "entry"),
        Representation::Song { .. } => ("Song", "activity"),
        Representation::Sketch { .. } => ("Sketch", "image"),
        Representation::Still { .. } => ("Still", "image"),
        Representation::Video { .. } => ("Video", "video"),
        Representation::Scene { .. } => ("Scene", "map"),
        Representation::Webtoon { .. } => ("Webtoon", "book"),
    }
}
