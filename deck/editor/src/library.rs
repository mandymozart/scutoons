//! The library panel (deck-kit `library`) in Build, Show and Module: the server's Library of the toon (`served`, the same
//! list the creator shows), a thing stepped into, the workspace's own entries only until the server has answered once
//! (and their previews – a module's wiring, a still – where the server has no picture), the previews' pictures – a
//! still the stage drew of what it played, kept in the cache by key, and a picture fetched once – and the card's way
//! out: dropped where the workspace takes it (Build's stage: a track; Show's cell: its piece), opened in its editor
//! view on a second press. The toon's files' families (`GET /api/assets`, deck-catalog `library::shelf`) give a card its
//! versions, a slot its fit and an upload its folder.
use crate::show::api::Api;
use deck_catalog::library::served::Place;
use deck_catalog::library::shelf::{Context, Shelf, Use};
use deck_catalog::library::{self, Entry, Kind, Preview, Purpose};
use deck_spores::builtin;
use deck_spores::results::story as result_story;

mod served;
pub(crate) mod shelf;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::library::{Browser, Did, Hit, Source};
use image::RgbaImage;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

pub const PANEL: &str = "library";
/// the Library's + in the Scene workspace
pub const NEW_EXPERIENCE: &str = "+ Experience";
/// the panel's width: three cards
pub const WIDTH: f32 = 3.0 * 132.0 + 2.0 * 8.0;
/// a still's size, twice a card's preview
pub const STILL: (u32, u32) = (264, 168);
/// frames a thing plays before its still is taken
const SETTLE: u64 = 90;
/// the pictures the screen holds at once (the newest; an older one shows its kind again)
const KEPT: usize = 48;

/// the previews' pictures: the cache's stills and fetched pictures by key, each a picture id of the screen
pub struct Pictures {
    dir: PathBuf,
    loaded: HashMap<String, u64>,
    pub images: Vec<(u64, RgbaImage)>,
    asked: HashSet<String>,
    tx: Sender<(String, Option<RgbaImage>)>,
    rx: Receiver<(String, Option<RgbaImage>)>,
    /// the screen has not got the newest pictures yet
    pub changed: bool,
}

fn id_of(key: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut h);
    h.finish()
}

/// a still's or a picture's key in the cache
fn key_of(p: &Preview) -> Option<&str> {
    match p {
        Preview::Still { key } => Some(key),
        Preview::Picture { url } => Some(url),
        _ => None,
    }
}

/// a picture cut to the still's shape (its middle) and made the still's size
pub fn fitted(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let want = STILL.0 as f32 / STILL.1 as f32;
    let (cw, ch) = if w as f32 / h.max(1) as f32 > want { ((h as f32 * want) as u32, h) } else { (w, (w as f32 / want) as u32) };
    let crop = image::imageops::crop_imm(img, (w - cw.min(w)) / 2, (h - ch.min(h)) / 2, cw.max(1), ch.max(1)).to_image();
    image::imageops::resize(&crop, STILL.0, STILL.1, image::imageops::FilterType::Triangle)
}

impl Pictures {
    pub fn new(dir: PathBuf) -> Pictures {
        let (tx, rx) = channel();
        Pictures { dir, loaded: HashMap::new(), images: Vec::new(), asked: HashSet::new(), tx, rx, changed: false }
    }

    fn file(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{:016x}.png", id_of(key)))
    }

    /// the screen's picture of a preview, once it is there
    pub fn get(&self, p: &Preview) -> Option<u64> {
        key_of(p).and_then(|k| self.loaded.get(k).copied())
    }

    /// the screen's picture of `key`, once it is there
    pub fn of(&self, key: &str) -> Option<u64> {
        self.loaded.get(key).copied()
    }

    /// whether the cache has a picture of `key`
    pub fn has(&self, key: &str) -> bool {
        self.loaded.contains_key(key)
    }

    /// The previews of `entries` asked for once each: a still from the cache, a picture from the cache or the net (on a
    /// thread).
    pub fn want(&mut self, entries: &[Entry]) {
        for e in entries {
            if let Some(key) = key_of(&e.preview) {
                self.ask(key, matches!(e.preview, Preview::Picture { .. }));
            }
        }
    }

    /// the stills of `keys` (a node's piece) asked of the cache once each
    pub fn want_stills(&mut self, keys: &[String]) {
        for k in keys {
            self.ask(k, false);
        }
    }

    fn ask(&mut self, key: &str, fetch: bool) {
        if !self.asked.insert(key.to_string()) {
            return;
        }
        {
            let (file, tx, key) = (self.file(key), self.tx.clone(), key.to_string());
            let url = fetch.then(|| key.clone());
            std::thread::spawn(move || {
                let img = image::open(&file).ok().map(|i| i.to_rgba8()).or_else(|| {
                    let url = url?;
                    let bytes = if std::path::Path::new(&url).is_file() { std::fs::read(&url).ok()? } else { Api::bytes_of(&url).ok()? };
                    let img = fitted(&image::load_from_memory(&bytes).ok()?.to_rgba8());
                    if let Some(dir) = file.parent() {
                        std::fs::create_dir_all(dir).ok();
                    }
                    img.save(&file).ok();
                    Some(img)
                });
                let _ = tx.send((key, img));
            });
        }
    }

    /// what the threads brought
    pub fn poll(&mut self) {
        while let Ok((key, img)) = self.rx.try_recv() {
            if let Some(img) = img {
                self.show(key, img);
            }
        }
    }

    fn show(&mut self, key: String, img: RgbaImage) {
        let id = id_of(&key);
        self.images.retain(|(i, _)| *i != id);
        self.images.push((id, img));
        self.loaded.insert(key, id);
        if self.images.len() > KEPT {
            let (gone, _) = self.images.remove(0);
            self.loaded.retain(|_, i| *i != gone);
        }
        self.changed = true;
    }

    /// a still the stage drew of `key`: kept in the cache and shown
    pub fn keep(&mut self, key: &str, img: RgbaImage) {
        let img = fitted(&img);
        std::fs::create_dir_all(&self.dir).ok();
        if let Err(e) = img.save(self.file(key)) {
            tracing::warn!("a still of {key}: {e}");
        }
        self.asked.insert(key.to_string());
        self.show(key.to_string(), img);
    }
}

/// the toon's assets, asked once signed in: their families (deck-catalog `library::shelf`)
#[derive(Default)]
struct Assets {
    shelf: Option<Shelf>,
    /// where their paths are served from (the answer's `cdn`)
    cdn: String,
    rx: Option<Receiver<Result<Answer, String>>>,
    /// a paging failure to show once on the status line
    notice: Option<String>,
    asked: bool,
}

/// the assets' families and their CDN base
type Answer = (Shelf, String);

/// the assets' answer's CDN base
pub(crate) fn cdn_of(text: &str) -> String {
    serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v["cdn"].as_str().map(str::to_string)).unwrap_or_default()
}

/// `GET /api/assets`' answer as the shelf's families and their CDN base
fn answer(text: &str) -> Result<Answer, String> {
    Ok((Shelf::from_json(text)?, cdn_of(text)))
}

impl Assets {
    fn take(&mut self, (mut shelf, cdn): Answer, context: &Context) {
        shelf.set_context(context.clone());
        (self.shelf, self.cdn) = (Some(shelf), cdn);
    }
}

/// A scene's context: what its stage shows (the background's and the layers' media) is used by it.
pub fn scene_context(id: &str, toons: &[String], media: Vec<String>, toon: Option<&str>) -> Context {
    let open = format!("scene:{id}");
    let uses = media.into_iter().map(|path| Use { path, item: open.clone(), part: "stage".into(), at: String::new() }).collect();
    Context { toon: toons.first().cloned().or_else(|| toon.map(str::to_string)), open: Some(open), uses, ..Context::default() }
}

/// A character rig's context: no use index for a rig, its files are the ones in its character's folder.
pub fn rig_context(character: &str, toon: Option<&str>) -> Context {
    let id = character.strip_prefix("character:").unwrap_or(character).split('.').next().unwrap_or(character);
    Context { open: Some(format!("character:{id}")), toon: toon.map(str::to_string), by_home: true, ..Context::default() }
}

/// the pictures asked at once: the cards on screen, at most this many
const SEEN: usize = 60;

/// what an open pick answers: a scene layer's picture, or the Story Inspector's piece (an existing file
/// of the piece's kind – song `audio:`, sketch and still `image:`, video `video:`)
enum PickTarget {
    StoryPlacement(deck_ui::story_editor::ChapterKey, String, String),
    Layer(crate::slots::LayerTarget),
    StoryPiece(crate::slots::StoryTarget),
    /// an experience item's printed picture (a target's `image:`)
    Item(crate::slots::ItemTarget),
}

impl PickTarget {
    /// the file kinds the pick lists and takes; a story slot's pick also lists the canvases
    /// (`generator:` tiles – canvases are Library things, TRANSFORMS §6)
    fn kinds(&self) -> Vec<Kind> {
        match self {
            Self::StoryPlacement(..) => vec![Kind::Item],
            Self::Layer(_) | Self::Item(_) => vec![Kind::Image],
            Self::StoryPiece(target) => match target.piece {
                deck_ui::story_editor::Piece::Song => vec![Kind::Audio, Kind::Generator],
                deck_ui::story_editor::Piece::Sketch | deck_ui::story_editor::Piece::Still => vec![Kind::Image, Kind::Generator],
                deck_ui::story_editor::Piece::Video => vec![Kind::Video, Kind::Generator],
                // a script piece is refused before a pick opens (it is not a Library file)
                deck_ui::story_editor::Piece::Script => Vec::new(),
            },
        }
    }

    /// the pick's headline over the cards
    fn what(&self) -> String {
        match self {
            Self::StoryPlacement(..) => "Place an item".into(),
            Self::Layer(t) => format!("Layer {} · Pictures", t.layer + 1),
            Self::Item(t) => format!("{} · Printed picture", t.name),
            Self::StoryPiece(t) => match t.shot() {
                Some(key) => format!("Shot {} · Picture · {}", key.shot, self.kinds().iter().map(|k| k.word()).collect::<Vec<_>>().join("/")),
                None => format!("{} · {}", t.piece.label(), self.kinds().iter().map(|k| k.word()).collect::<Vec<_>>().join("/")),
            },
        }
    }
}

struct AssetPick {
    target: PickTarget,
    browse: Browser,
    full: Option<String>,
    stage: deck_ui::stage::StageState,
    place: deck_kit::editor::floats::Place,
    /// the pick's "a canvas comes as": `false` an instance (the default, §6a.1), `true` a clone
    clone_canvas: bool,
    /// the selection's switch: what fits is listed, "show all" shows the rest with the sentence why not
    show_all: bool,
}

/// the story pick's button that opens the one chosen canvas as a master with no slot (#1176)
pub const OPEN_MASTER: &str = "Open";

/// the first `Hit::Aux` of the shelf's own hits (below it: the pick's header choices)
const SHELF: u8 = 10;

/// the library panel's state, one for the editor
pub struct Library {
    pub browser: Browser,
    pick: Option<AssetPick>,
    /// the entries listed: the server's (a place's, or what the thing stepped into uses), else the workspace's own
    pub entries: Vec<Entry>,
    /// the workspace's own entries this frame
    local: Vec<Entry>,
    /// the server's Library
    served: served::Served,
    /// the toon and the open item the places are asked for
    toon: Option<String>,
    open: Option<String>,
    /// the entries are to be made again (the server answered, the place or the workspace's own entries changed)
    pub(crate) dirty: bool,
    pub purpose: Purpose,
    pub pictures: Pictures,
    assets: Assets,
    /// what plays on the stage and since which frame, until its still is taken
    playing: Option<(String, u64)>,
    /// the rig the "related" filter last turned itself on for (an empty character rig: its modules first)
    related_for: Option<String>,
    /// the open item and what it uses, handed to the shelf
    context: Context,
    /// counts the shelf's and its context's changes (the browser asks its view again)
    stamp: u64,
    /// the API the assets came from (an upload goes there, then they are asked again)
    base: String,
    /// a dropped file on its way: the path it lands at, or why not
    uploading: Option<Receiver<Result<String, String>>>,
    /// the file just uploaded: its card is chosen once the assets come back
    fresh: Option<String>,
    /// the path an upload returned, once the assets were asked again after it
    landed: Option<String>,
    /// why the last upload or the assets after it failed
    failed: Option<String>,
    /// the story pick's canvas tiles (the open chapter's stored canvases and the shipped ones), each
    /// with the kind word its required output yields plus whether it is an orphan and archived –
    /// what fits is listed, "show all" the rest; orphans offer archive / delete on demand (§6)
    canvases: Vec<(Entry, String, bool, bool)>,
    /// masters the open chapter holds at a pinned version
    pinned_masters: Vec<String>,
    /// the shown tiles that do not fit (drawn dimmed by their sentence, "show all")
    unfit: std::collections::HashSet<String>,
    /// the story pick's canvases by bundle (U19), shown instead of the cards while open
    pub(crate) shelf: shelf::ShelfView,
}

impl Library {
    pub fn new(cache: PathBuf) -> Library {
        Library {
            browser: Browser::default(),
            pick: None,
            entries: Vec::new(),
            local: Vec::new(),
            served: served::Served::new(cache.join("library")),
            toon: None,
            open: None,
            dirty: true,
            purpose: Purpose::Build,
            pictures: Pictures::new(cache.join("stills")),
            assets: Assets::default(),
            playing: None,
            related_for: None,
            context: Context::default(),
            stamp: 0,
            base: String::new(),
            uploading: None,
            fresh: None,
            landed: None,
            failed: None,
            canvases: Vec::new(),
            pinned_masters: Vec::new(),
            unfit: std::collections::HashSet::new(),
            shelf: shelf::ShelfView::default(),
        }
    }

    /// The entries already held as the spore registry's Library sources. The panel's Entry carries no per-entry
    /// toon, so the held query context names it until the answer type does.
    pub(crate) fn spore_sources(&self) -> Vec<deck_spores::registry::LibraryItem> {
        let Some(toon) = self.toon.as_deref().or(self.context.toon.as_deref()) else { return Vec::new() };
        self.entries.iter().map(|entry| deck_spores::registry::LibraryItem {
            toon: toon.to_string(),
            item: entry.address.clone(),
            label: entry.label.clone(),
        }).collect()
    }

    /// The workspace's own entries this frame (only the kinds its purpose loads): listed until the server answered, and
    /// lending their previews and "made for" to the server's entries of the same address.
    pub fn set(&mut self, purpose: Purpose, mut local: Vec<Entry>) {
        local.retain(|e| purpose.kinds().contains(&e.kind));
        if purpose != self.purpose {
            self.browser.filter.kinds.clear();
            self.browser.held = None;
            self.dirty = true;
        }
        self.purpose = purpose;
        if local != self.local {
            self.local = local;
            self.dirty = true;
        }
        if std::mem::take(&mut self.dirty) {
            self.entries = self.listed();
            if let Some(pick) = &self.pick {
                let kinds = pick.target.kinds();
                // a story pick's canvas tiles: what fits is listed; "show all" shows the rest with the
                // sentence why it does not fit (its output's kind against the slot's)
                if let PickTarget::StoryPiece(target) = &pick.target {
                    let want = target.output_word();
                    self.unfit.clear();
                    for (entry, output, orphan, archived) in &self.canvases {
                        if self.entries.iter().any(|e| e.address == entry.address) {
                            continue;
                        }
                        // an archived canvas is put away; "show all" still lists it (§6, on demand)
                        if *archived && !pick.show_all {
                            continue;
                        }
                        let fits = *output == want;
                        if !pick.show_all && !fits {
                            continue;
                        }
                        let mut entry = entry.clone();
                        let mut parts: Vec<String> = Vec::new();
                        if *archived {
                            parts.push("archived".into());
                        }
                        if *orphan {
                            parts.push("orphan".into());
                        }
                        if !fits {
                            parts.push(format!("does not fit: its output is {output}, the slot takes {want}"));
                            self.unfit.insert(entry.address.clone());
                        }
                        if !parts.is_empty() {
                            entry.detail = parts.join(" · ");
                        }
                        self.entries.push(entry);
                    }
                }
                self.entries.retain(|e| kinds.contains(&e.kind)
                    && (!matches!(pick.target, PickTarget::StoryPlacement(..)) || e.address.starts_with("item:")));
            }
        }
    }

    /// The one canvas tile chosen in a story pick, its address: what "Open" opens as a master (#1176).
    pub fn chosen_canvas(&self) -> Option<&str> {
        let pick = self.pick.as_ref()?;
        if !matches!(pick.target, PickTarget::StoryPiece(_)) {
            return None;
        }
        let [one] = self.browser.chosen.as_slice() else { return None };
        (self.pinned_masters.contains(one) || self.canvases.iter().any(|(e, ..)| e.address == *one)).then_some(one.as_str())
    }

    /// whether the tile is a stored master's: the server lists it, or the open chapter holds no canvas of that address
    fn lists_master(&self, address: &str) -> bool {
        let served = self.served.entries.as_ref().is_some_and(|(list, _)| list.iter().any(|e| e.address == address));
        !builtin::ships(address) && (served || !self.canvases.iter().any(|(e, _, _, _)| e.address == address))
    }

    /// the masters the open chapter holds at a version its slots are pinned to: "Open" shows that version
    pub fn set_pinned_masters(&mut self, masters: Vec<String>) {
        self.pinned_masters = masters;
    }

    /// the story pick's canvas tiles, rebuilt from the chapter draft each frame (`follow_library`):
    /// entry, output kind word, orphan, archived
    pub fn set_canvases(&mut self, canvases: Vec<(Entry, String, bool, bool)>) {
        if canvases != self.canvases {
            self.canvases = canvases;
            self.dirty = true;
        }
    }

    /// what the panel lists: the thing stepped into's things and files, else the place's entries, else the workspace's own
    fn listed(&self) -> Vec<Entry> {
        let lend = |mut e: Entry| {
            if let Some(l) = self.local.iter().find(|l| l.address == e.address) {
                if !matches!(e.preview, Preview::Picture { .. }) && !matches!(l.preview, Preview::Kind) {
                    e.preview = l.preview.clone();
                }
                e.made_for.clone_from(&l.made_for);
            }
            e
        };
        match (&self.served.inside, self.served.at(), &self.served.entries) {
            (Some((i, _)), Some(_), _) => i.uses.iter().cloned().map(lend).collect(),
            (None, Some(_), _) => Vec::new(),
            (_, None, Some((list, _))) => list.iter().cloned().map(lend).collect(),
            (_, None, None) => self.local.clone(),
        }
    }

    /// The server's Library for `toon` and the open item: asked (from the cache at once, then the server), its answers
    /// taken. Signed out: only what is kept.
    pub fn ask_served(&mut self, base: &str, token: Option<String>, toon: Option<String>, open: Option<String>) {
        let now = now();
        if (&toon, &open) != (&self.toon, &self.open) {
            (self.toon, self.open) = (toon, open);
            self.dirty = true;
        }
        let before = self.served.place.clone();
        self.served.ask(base, token, self.toon.as_deref(), self.open.as_deref(), now);
        if self.served.poll() || before != self.served.place {
            self.dirty = true;
        }
        if let Some(why) = self.served.failed.take() {
            tracing::info!("the Library: {why}");
        }
    }

    /// the place shown, by its index among those offered (the browser's chips)
    pub fn choose_place(&mut self, n: usize) {
        if let Some(p) = Place::offered(self.open.as_deref(), self.toon.as_deref()).get(n) {
            self.served.place = Some(p.clone());
            self.served.step_into("", None, None, now());
            self.dirty = true;
        }
    }

    /// step into `address` (none: out again)
    pub fn step_into(&mut self, base: &str, token: Option<String>, address: Option<&str>) {
        self.served.step_into(base, token, address, now());
        (self.browser.chosen, self.browser.held) = (Vec::new(), None);
        self.dirty = true;
    }

    /// the thing stepped into
    pub fn inside(&self) -> Option<&deck_catalog::library::served::Inside> {
        self.served.inside.as_ref().map(|(i, _)| i).filter(|_| self.served.at().is_some())
    }

    /// the address stepped into, until it is left
    pub fn stepped(&self) -> Option<&str> {
        self.served.at()
    }

    /// whether the list is the server's (a thing of it can be stepped into)
    pub fn served_listed(&self) -> bool {
        self.served.entries.is_some() || self.served.at().is_some()
    }

    /// the assets once, on a thread (signed in: the API answers only an editor)
    pub fn ask_assets(&mut self, base: &str) {
        if std::mem::replace(&mut self.assets.asked, true) {
            return;
        }
        self.base = base.to_string();
        let (tx, rx) = channel();
        let api = Api::new(base.to_string());
        std::thread::spawn(move || {
            crate::show::api::assets_paged(
                move |page| api.assets_page(page),
                |r| {
                    let _ = tx.send(r.and_then(|t| answer(&t)));
                },
            );
        });
        self.assets.rx = Some(rx);
    }

    /// A check run's catalog folder (`--catalog`): its assets (`assets.json`, `/assets`) and the Module workspace's list
    /// of its modules (`modules.json`).
    pub fn answers(&mut self, dir: &std::path::Path) -> Option<Vec<crate::module::Entry>> {
        if let Ok(text) = std::fs::read_to_string(dir.join("assets.json")) {
            self.assets.asked = true;
            match answer(&text) {
                Ok(a) => {
                    self.assets.take(a, &self.context);
                    self.stamp += 1;
                }
                Err(e) => tracing::warn!("--catalog assets: {e}"),
            }
        }
        let text = std::fs::read_to_string(dir.join("modules.json")).ok()?;
        crate::module::entries(&text).map_err(|e| tracing::warn!("--catalog modules: {e}")).ok()
    }

    /// where the assets' paths are served from (empty until they are known)
    pub fn cdn(&self) -> &str {
        &self.assets.cdn
    }

    /// what the threads brought; a word for the status line when an upload or the assets' paging ended badly
    pub fn poll(&mut self) -> Option<String> {
        self.pictures.poll();
        if let Some(rx) = self.assets.rx.take() {
            let mut keep = true;
            loop {
                match rx.try_recv() {
                    Ok(Ok(a)) => {
                        self.assets.take(a, &self.context);
                        self.stamp += 1;
                        self.choose_fresh();
                    }
                    Ok(Err(e)) => {
                        tracing::info!("the library's assets: {e}");
                        let word = if self.assets.shelf.is_some() { format!("the Library's files are incomplete: {e}") } else { format!("the Library's files did not answer: {e}") };
                        self.assets.notice = Some(word);
                        if let Some(path) = self.fresh.take() {
                            self.failed = Some(format!("{path} uploaded, but the Library did not answer: {e}"));
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.finish_fresh();
                        keep = false;
                        break;
                    }
                }
            }
            if keep {
                self.assets.rx = Some(rx);
            }
        }
        let done = self.uploading.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(done) = done {
            self.uploading = None;
            return Some(match done {
                Ok(path) => {
                    tracing::debug!("upload returned {path}");
                    self.fresh = Some(path.clone());
                    self.assets.asked = false;
                    let base = self.base.clone();
                    self.ask_assets(&base);
                    format!("{path} uploaded")
                }
                Err(e) => {
                    let word = format!("the upload: {e}");
                    self.failed = Some(word.clone());
                    word
                }
            });
        }
        self.assets.notice.take()
    }

    /// an upload or the Library's answer after it is still on its way
    pub fn upload_pending(&self) -> bool {
        self.uploading.is_some() || self.fresh.is_some()
    }

    /// the Library is the full picker of a layer or of a Story piece
    pub fn picking(&self) -> bool {
        self.pick.is_some()
    }

    /// the open pick is the Story Inspector's (the Story workspace keeps it fed)
    pub fn story_picking(&self) -> bool {
        matches!(self.pick.as_ref().map(|p| &p.target), Some(PickTarget::StoryPiece(_) | PickTarget::StoryPlacement(..)))
    }

    /// an upload came back and the Library is asked again after it
    pub fn refreshing(&self) -> bool {
        self.uploading.is_none() && self.fresh.is_some()
    }

    /// the path the last upload returned, once the Library was asked again after it; else why it failed
    pub fn take_landed(&mut self) -> Option<Result<String, String>> {
        self.landed.take().map(Ok).or_else(|| self.failed.take().map(Err))
    }

    /// The registered picture at exactly `path` in the Library as it answered last: a layer takes nothing else.
    pub fn registered_picture(&self, path: &str) -> Result<String, String> {
        let shelf = self.assets.shelf.as_ref().ok_or("the Library has no files yet")?;
        let file = [shelf.family_in(path, false), shelf.family_in(path, true)].into_iter().flatten().flat_map(|f| &f.versions).find(|v| v.path == path);
        match file {
            Some(v) if v.kind == Kind::Image => Ok(path.to_string()),
            Some(v) => Err(format!("The layer needs a picture. {path} is {}.", v.kind.word())),
            None => Err(format!("{path} is not in the Library")),
        }
    }

    /// Where a file dropped on the editor lands: the core's upload path for the open item (its folder, else the toon's).
    pub fn upload_target(&self, file_name: &str) -> Option<String> {
        self.assets.shelf.as_ref()?.upload_path(file_name, None)
    }

    /// a file dropped on the editor: uploaded to the open item's folder on a thread; the path it goes to, or why not
    pub fn upload(&mut self, file: &std::path::Path) -> Result<String, String> {
        if self.upload_pending() {
            return Err("one upload at a time: the last one is still on its way".into());
        }
        let name = file.file_name().and_then(|n| n.to_str()).ok_or("the file has no name")?;
        let path = self.upload_target(name).ok_or("no folder for it: open a scene of a toon or a character's rig first")?;
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let (tx, rx) = channel();
        let (api, to) = (Api::new(self.base.clone()), path.clone());
        std::thread::spawn(move || {
            let _ = tx.send(api.upload_asset(&to, &bytes));
        });
        self.uploading = Some(rx);
        Ok(path)
    }

    /// the file just uploaded, chosen once its family is on the shelf
    fn choose_fresh(&mut self) {
        let Some(path) = self.fresh.as_ref().cloned() else { return };
        let Some(f) = self.assets.shelf.as_ref().and_then(|s| s.family_in(&path, false)) else { return };
        self.fresh.take();
        self.landed = Some(path);
        self.browser.chosen = vec![format!("{}:{}", f.kind.id(), f.main)];
    }

    /// the assets' pages are done: an upload they still do not name is handed back anyway, so its drop can say why
    fn finish_fresh(&mut self) {
        if let Some(path) = self.fresh.take() {
            self.landed = Some(path);
        }
    }

    /// What the stage plays now (`module:walk`, `character:catpope`); true = take its still after this frame.
    pub fn playing(&mut self, key: Option<String>, frame: u64) -> bool {
        match (key, &self.playing) {
            (None, _) => self.playing = None,
            (Some(k), Some((p, _))) if *p == k => {}
            (Some(k), _) => self.playing = Some((k, frame)),
        }
        matches!(&self.playing, Some((k, since)) if frame >= since + SETTLE && !self.pictures.has(k))
    }

    /// the still the stage drew of what plays
    pub fn still(&mut self, img: RgbaImage) {
        if let Some((key, _)) = self.playing.clone() {
            self.pictures.keep(&key, img);
        }
    }

    /// the panel's content in `a`; `action` = the workspace's one button
    pub fn draw(&mut self, d: &mut DrawList, t: &Tokens, a: Rect, pointer: (f32, f32), action: Option<&str>) {
        let pictures = &self.pictures;
        let current = self.served.place.as_ref();
        let places: Vec<(String, bool)> = if self.served.entries.is_some() { Place::offered(self.open.as_deref(), self.toon.as_deref()).into_iter().map(|p| (p.word().to_string(), Some(&p) == current)).collect() } else { Vec::new() };
        let note = match (self.inside(), &self.served.entries) {
            (Some(_), _) => self.served.inside.as_ref().and_then(|(_, w)| w.as_deref()),
            (None, Some((_, w))) if self.stepped().is_none() => w.as_deref(),
            _ => None,
        };
        let inside = self.served.inside.as_ref().map(|(i, _)| i).filter(|_| self.served.at().is_some());
        let mut body = a;
        let unfit = &self.unfit;
        let mut src = Source { entries: &self.entries, shelf: self.assets.shelf.as_ref(), places: &places, inside, note, dim: Some(&|e: &Entry| unfit.contains(&e.address)) };
        let mut action = action;
        // a story pick's own choices on the headline row (TRANSFORMS §6, #1153): "Weave" weaves a new
        // canvas for the slot, "as an instance / a copy" is what a picked canvas comes as (an instance
        // is the default), "show all" reveals the canvases that do not fit, each with the sentence why
        let mut extras: Vec<(Rect, u8)> = Vec::new();
        let cancel = self.pick.as_ref().map(|pick| {
            src.inside = None;
            let row = t.size.row;
            let cancel = deck_kit::editor::controls::button(d, t, (a.x, a.y, row - 4.0), "Cancel", "action", "rest");
            let what = pick.target.what();
            d.sans(cancel.x + cancel.w + t.size.pad, a.y + 4.0, t.size.font, &what, t.color.text);
            if let PickTarget::StoryPiece(_) = &pick.target {
                let mut x = cancel.x + cancel.w + t.size.pad + d.sans_width(t.size.font, &what) + 2.0 * t.size.pad;
                for (label, n) in [
                    ("Weave", 0u8),
                    (if pick.clone_canvas { "as a copy" } else { "as an instance" }, 1),
                    (if pick.show_all { "only what fits" } else { "show all" }, 2),
                    (if self.shelf.open { "Cards" } else { "Bundles" }, 6),
                ] {
                    let r = deck_kit::editor::controls::button(d, t, (x, a.y, row - 4.0), label, "quiet", "rest");
                    extras.push((r, n));
                    x = r.x + r.w + 6.0;
                }
                // an orphan canvas chosen: archive or delete it on demand (§6: "orphans stay")
                let chosen: std::collections::HashSet<&str> = self.browser.chosen.iter().map(String::as_str).collect();
                let orphan_chosen: Vec<&(Entry, String, bool, bool)> = self
                    .canvases
                    .iter()
                    .filter(|(e, _, orphan, _)| *orphan && chosen.contains(e.address.as_str()))
                    .collect();
                if !orphan_chosen.is_empty() {
                    let word = if orphan_chosen.iter().all(|(_, _, _, archived)| *archived) { "Unarchive" } else { "Archive" };
                    for (label, n) in [(word, 3u8), ("Delete", 4)] {
                        let r = deck_kit::editor::controls::button(d, t, (x, a.y, row - 4.0), label, "quiet", "rest");
                        extras.push((r, n));
                        x = r.x + r.w + 6.0;
                    }
                }
                // one canvas chosen: "Open" shows it as a master with no slot (#1176, MASTERS qualifier 2)
                if self.chosen_canvas().is_some() {
                    let r = deck_kit::editor::controls::button(d, t, (x, a.y, row - 4.0), OPEN_MASTER, "quiet", "rest");
                    extras.push((r, 5));
                }
            }
            body.y += row;
            body.h -= row;
            action = Some("Use");
            cancel
        });
        let shelf = self.shelf.open && matches!(self.pick.as_ref().map(|p| &p.target), Some(PickTarget::StoryPiece(_)));
        if shelf {
            self.browser.hits.clear();
            self.shelf.draw(d, t, body);
            self.browser.hits.extend(self.shelf.rects().take(usize::from(u8::MAX - SHELF)).enumerate().map(|(i, r)| (r, Hit::Aux(SHELF + i as u8))));
        } else {
            self.browser.draw(d, t, (body, pointer), &src, &|p| pictures.get(p), action);
        }
        if let Some(cancel) = cancel {
            self.browser.hits.push((cancel, Hit::Back));
        }
        self.browser.hits.extend(extras.iter().map(|(r, n)| (*r, Hit::Aux(*n))));
        let seen: Vec<Entry> = self.browser.hits.iter().filter(|(r, _)| r.y < a.y + a.h).filter_map(|(_, h)| if let Hit::Card(i) = h { self.entries.get(*i).cloned() } else { None }).take(SEEN).collect();
        self.pictures.want(&seen);
    }

    /// An empty character rig turns "related" on once, with the modules: what is made for it first (owner 2026-11-16
    /// [rigs]); any other rig leaves the filter as the viewer set it.
    pub fn follow_rig(&mut self, subject: &str, character: Option<&str>, empty: bool) {
        if self.related_for.as_deref() == Some(subject) {
            return;
        }
        self.related_for = Some(subject.to_string());
        if let (Some(_), true) = (character, empty) {
            self.browser.filter.related = Some(String::new());
            self.browser.filter.kinds = vec![Kind::Module];
        }
    }

    /// the open item and what it uses: the shelf takes it when it changed
    pub fn set_context(&mut self, context: Context) {
        if context == self.context {
            return;
        }
        if let Some(s) = self.assets.shelf.as_mut() {
            s.set_context(context.clone());
        }
        self.context = context;
        self.stamp += 1;
    }

    /// the family of a file's entry
    pub fn family(&self, e: &Entry) -> Option<&deck_catalog::library::family::Family> {
        self.assets.shelf.as_ref().filter(|_| e.kind.is_file()).and_then(|s| s.family_in(e.path(), false))
    }

    /// The highlighted file at Use, checked again against the pick's kinds: only the shelf's own record of this
    /// exact file (a concrete version and its kind) can establish that it exists and fits – a card's label or a
    /// name-derived kind cannot. (kind, address, path)
    fn selected_file(&self) -> Result<(Kind, String, String), String> {
        let Some(pick) = &self.pick else { return Err("no pick is open".into()) };
        let kinds = pick.target.kinds();
        let word = if kinds == [Kind::Image] { "picture" } else { "file" };
        let [address] = self.browser.chosen.as_slice() else { return Err(format!("Choose one {word}")) };
        let entry = self.entries.iter().find(|e| &e.address == address).ok_or("This file left the Library")?;
        let path = entry.path();
        let Some(shelf) = self.assets.shelf.as_ref() else {
            return Err(if self.assets.rx.is_some() {
                "the Library's files are still loading".into()
            } else {
                "the Library's files are not known".into()
            });
        };
        let file = [shelf.family_in(path, false), shelf.family_in(path, true)]
            .into_iter()
            .flatten()
            .flat_map(|f| &f.versions)
            .find(|v| v.path == path);
        let Some(file) = file else { return Err(format!("{path} is not in the Library")) };
        let kind = file.kind;
        if !kinds.contains(&entry.kind) || !kinds.contains(&kind) || path.trim().is_empty() {
            return Err(format!("{} {} {path} is {}.", pick.target.what(), match kinds.as_slice() { [Kind::Image] => "needs a picture:", _ => "needs another kind of file:" }, kind.word()));
        }
        Ok((kind, entry.address.clone(), path.to_string()))
    }

    /// a pick's answer for the checks: the path of the one chosen file
    #[cfg(test)]
    fn selected_picture(&self) -> Result<String, String> {
        self.selected_file().map(|(_, _, path)| path)
    }

    /// whether this workspace takes `e`: a file by its family (its kind, then the fit), anything else by its kind
    pub fn takes(&self, e: &Entry) -> Result<(), String> {
        match self.family(e) {
            Some(f) => self.purpose.takes_family(f),
            None => self.purpose.takes(e.kind),
        }
    }

    /// the entry dragged now, and whether this workspace takes it (else the core's sentence why not)
    pub fn carried(&self) -> Option<(&Entry, Result<(), String>)> {
        self.browser.dragging().and_then(|i| self.entries.get(i)).map(|e| (e, self.takes(e)))
    }
}

/// Module: the catalog's modules as the Module workspace listed them
pub fn of_modules(list: &[crate::module::Entry]) -> Vec<Entry> {
    list.iter()
        .filter_map(|m| library::module(&serde_json::json!({ "id": m.id, "factory": m.factory, "bundle_version": m.bundle_version, "draft": m.draft, "content": m.content })))
        .collect()
}

/// Show: the scene list's scenes (the book's, then the drafts) and the book's characters and items
pub fn of_show(scenes: Vec<deck_show::rows::PieceView>, book: Option<&deck_space::rig::book::Book>) -> Vec<Entry> {
    let mut out: Vec<Entry> = scenes
        .into_iter()
        .map(|p| Entry { preview: Preview::Still { key: p.address.clone() }, address: p.address, label: p.label, detail: p.detail, kind: Kind::Scene, made_for: Vec::new() })
        .collect();
    if let Some(b) = book {
        out.extend(deck_space::library::from_book(b, crate::LOCALE).into_iter().filter(|e| e.kind != Kind::Scene));
    }
    out
}

/// where a check run lets its card go
#[derive(Debug, Clone, PartialEq)]
pub enum DragTo {
    /// the stage's middle
    Middle,
    At(f32, f32),
    /// Show's node view: `node:<id>` a node, `canvas` a free spot beside the nodes
    Nodes(String),
}

impl DragTo {
    /// `X,Y`, `node:<id>`, `canvas`, or nothing: the parts of `--library-drag` after the address (without `hold`)
    pub fn parse(parts: &[&str]) -> anyhow::Result<DragTo> {
        Ok(match parts {
            [] => DragTo::Middle,
            [to] if *to == "canvas" || to.starts_with("node:") => DragTo::Nodes(to.to_string()),
            [x, y] => DragTo::At(x.parse()?, y.parse()?),
            _ => anyhow::bail!("--library-drag ADDRESS[,X,Y | ,node:ID | ,canvas][,hold], not {}", parts.join(",")),
        })
    }
}

/// a check run's drag: the card's address, where it is let go, kept in the hand
pub type ScriptDrag = (String, DragTo, bool);

/// several cards dropped at once land this far apart, down and to the right
const DROP_STEP: f32 = 28.0;

/// seconds since the editor started: the browser's clock for a second press
pub fn now() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}

/// what the stage plays that has a still: Build's character rig, Module's module once heard
pub fn playing_key(build: Option<&str>, module: Option<&str>) -> Option<String> {
    match (build, module) {
        (Some(subject), _) => subject.strip_prefix("character.").map(|c| format!("character:{}", c.split('.').next().unwrap_or(c))),
        (_, Some(id)) => Some(format!("module:{id}")),
        _ => None,
    }
}

/// The "factory v" a platform entry's card says (the bundle that installed it, #1142); own entries say nothing
fn factory_mark(cat: &crate::rigs::Catalog, address: &str) -> Option<String> {
    cat.factory.get(address).map(|v| format!("factory{}", v.as_deref().map(|v| format!(" {v}")).unwrap_or_default()))
}

/// Build: the catalog's modules, instruments, presets and rigs – factory ones and a member's own in one list (#1144) –
/// the book's characters to open
pub fn of_build(cat: &crate::rigs::Catalog, instruments: &[deck_space::rig::Instrument], book: Option<&deck_space::rig::book::Book>) -> Vec<Entry> {
    let mut out: Vec<Entry> = cat
        .modules
        .iter()
        .filter_map(|c| {
            let id = c["id"].as_str()?;
            library::module(&serde_json::json!({ "id": id, "factory": cat.factory.contains_key(&format!("module:{id}")), "bundle_version": cat.factory.get(&format!("module:{id}")).cloned().flatten(), "content": c }))
        })
        .collect();
    out.extend(deck_space::library::from_instruments(instruments));
    // the instrument presets (preset:<id>): factory ones and the member's own
    out.extend(cat.presets.iter().filter_map(|p| {
        let id = p["id"].as_str()?;
        Some(Entry { address: format!("preset:{id}"), label: p["name"]["en"].as_str().or(p["name"].as_str()).unwrap_or(id).to_string(), detail: format!("of {}", p["instrument"].as_str().unwrap_or("?")), kind: Kind::Preset, preview: Preview::Kind, made_for: Vec::new() })
    }));
    // the catalog's rigs open as their asset tab (`character:<id>`): factory ones read-only on the server
    out.extend(cat.rigs.iter().map(|r| {
        let (address, name) = crate::tab_view::rig_key(&r.subject);
        let detail = [factory_mark(cat, &format!("rig:{}", r.subject)), r.draft.then(|| "draft".to_string())].into_iter().flatten().collect::<Vec<_>>().join(" · ");
        Entry { preview: Preview::Still { key: address.clone() }, address, label: name, detail, kind: Kind::Rig, made_for: Vec::new() }
    }));
    // the factory badge: detail "factory vX.Y.Z" first, the version of the bundle that installed it
    for e in out.iter_mut().filter(|e| e.kind != Kind::Rig) {
        if let Some(mark) = factory_mark(cat, &e.address) {
            e.detail = if e.detail.is_empty() { mark } else { format!("{mark} · {}", e.detail) };
        }
    }
    if let Some(b) = book {
        out.extend(deck_space::library::from_book(b, crate::LOCALE).into_iter().filter(|e| e.kind == Kind::Character));
    }
    out
}

/// Build at a scene: the book's characters and items to fill its slots (without a book, what the deck's core rigs stand
/// for) and the modules with a slot
pub fn of_scene(modules: &[serde_json::Value], book: Option<&deck_space::rig::book::Book>) -> Vec<Entry> {
    let mut out: Vec<Entry> = match book {
        Some(b) => deck_space::library::from_book(b, crate::LOCALE).into_iter().filter(|e| matches!(e.kind, Kind::Character | Kind::Item)).collect(),
        None => deck_space::rig::bundle::CORE
            .iter()
            .filter_map(|(s, _)| deck_space::scene_document::FillerRef::of_rig(s))
            .map(|f| {
                let kind = if f.starts_with("item:") { Kind::Item } else { Kind::Character };
                let label = f.split_once(':').map_or(f.as_str(), |(_, id)| id).to_string();
                Entry { address: f.clone(), label, detail: f, kind, preview: Preview::Kind, made_for: Vec::new() }
            })
            .collect(),
    };
    let slotted = modules.iter().filter(|c| c["descriptor"]["slot"].is_string());
    out.extend(slotted.filter_map(|c| library::module(&serde_json::json!({ "id": c["id"], "content": c }))));
    out
}

/// The library on the editor: its entries each frame, a card's way out, the find field's keys, a check run's drag.
impl crate::App {
    pub(crate) fn pick_layer_picture(&mut self, layer: usize) {
        let Some(target) = self.scene.as_ref().and_then(|v| crate::slots::LayerTarget::capture(v, layer)) else { return };
        let Some(place) = self.build.floats.places().get(PANEL).copied() else { return };
        self.library.pick = Some(AssetPick {
            target: PickTarget::Layer(target),
            browse: std::mem::take(&mut self.library.browser),
            full: self.build.full.replace(PANEL.into()),
            stage: self.build.stage.clone(),
            place,
            clone_canvas: false,
            show_all: false,
        });
        self.build.floats.reopen(PANEL);
        self.session.set_full(deck_ui::workspaces::Workspace::Scene, Some(PANEL));
        self.library.dirty = true;
        tracing::debug!("Library picture pick opened for layer {}", layer + 1);
    }

    /// An experience item's Inspector asked for its printed picture: the same full Library pick, answered to
    /// `set_target_image`.
    pub(crate) fn pick_item_image(&mut self, part: usize) {
        let Some(target) = self.scene.as_ref().and_then(|v| crate::slots::ItemTarget::capture(v, part)) else { return };
        let Some(place) = self.build.floats.places().get(PANEL).copied() else { return };
        self.library.pick = Some(AssetPick {
            target: PickTarget::Item(target),
            browse: std::mem::take(&mut self.library.browser),
            full: self.build.full.replace(PANEL.into()),
            stage: self.build.stage.clone(),
            place,
            clone_canvas: false,
            show_all: false,
        });
        self.build.floats.reopen(PANEL);
        self.session.set_full(deck_ui::workspaces::Workspace::Scene, Some(PANEL));
        self.library.dirty = true;
        tracing::debug!("Library picture pick opened for item {}", part + 1);
    }

    pub(crate) fn pick_story_placement(&mut self) {
        let Some(key) = self.story_editor.story.chapter_key() else { return };
        let Some((scene, rep)) = self.story_editor.story.selection() else { return };
        let (scene, rep) = (scene.id.clone(), rep.id().to_owned());
        let panels = &mut self.story_editor.panels;
        let Some(place) = panels.floats.places().get(PANEL).copied() else { return };
        self.library.pick = Some(AssetPick {
            target: PickTarget::StoryPlacement(key, scene, rep),
            browse: std::mem::take(&mut self.library.browser),
            full: panels.full.replace(PANEL.into()),
            stage: panels.stage.clone(), place, clone_canvas: false, show_all: false,
        });
        panels.floats.reopen(PANEL);
        self.session.set_full(deck_ui::workspaces::Workspace::Story, Some(PANEL));
        self.library.dirty = true;
    }

    /// The Story Inspector asked for an existing file of `piece`'s kind: the same full Library pick, answered
    /// to `story.attach_piece` (the shared model writes the draft; the usual save and reload follow).
    pub(crate) fn pick_story_piece(&mut self, piece: deck_ui::story_editor::Piece) {
        // a fixture holds no Library of files: its pick lists the chapter's canvases and the bundles only
        let Some(target) = crate::slots::StoryTarget::capture(&self.story_editor.story, piece) else { return };
        let panels = &mut self.story_editor.panels;
        let Some(place) = panels.floats.places().get(PANEL).copied() else { return };
        self.library.pick = Some(AssetPick {
            target: PickTarget::StoryPiece(target),
            browse: std::mem::take(&mut self.library.browser),
            full: panels.full.replace(PANEL.into()),
            stage: panels.stage.clone(),
            place,
            clone_canvas: false,
            show_all: false,
        });
        panels.floats.reopen(PANEL);
        self.session.set_full(deck_ui::workspaces::Workspace::Story, Some(PANEL));
        self.library.dirty = true;
        tracing::debug!("Library pick opened for a story {}", piece.kind());
    }

    /// The Story Inspector asked for a shot's picture (#1184): the same full Library pick as a piece's, its target the
    /// shot's slot `shots/<shot>/asset` – a file picked is the shot's `asset`, a canvas comes as an instance or a clone,
    /// Weave makes one (the core's slot ops, as for every slot).
    pub(crate) fn pick_story_slot(&mut self, key: &deck_ui::story_editor::ShotKey) {
        if self.story_editor.fixture {
            self.story_editor.story.status = Some("a fixture holds no Library to choose a picture from".into());
            return;
        }
        let Some(target) = crate::slots::StoryTarget::capture_shot(&self.story_editor.story, key) else { return };
        let panels = &mut self.story_editor.panels;
        let Some(place) = panels.floats.places().get(PANEL).copied() else { return };
        self.library.pick = Some(AssetPick {
            target: PickTarget::StoryPiece(target),
            browse: std::mem::take(&mut self.library.browser),
            full: panels.full.replace(PANEL.into()),
            stage: panels.stage.clone(),
            place,
            clone_canvas: false,
            show_all: false,
        });
        panels.floats.reopen(PANEL);
        self.session.set_full(deck_ui::workspaces::Workspace::Story, Some(PANEL));
        self.library.dirty = true;
        tracing::debug!("Library pick opened for shot {}'s picture", key.shot);
    }

    /// A Library file for a shot's picture slot, written by the core (`use_file`): the shot's `asset` and nothing else.
    pub(crate) fn story_slot_file(&mut self, key: &deck_ui::story_editor::ShotKey, address: &str) -> Result<(), String> {
        let (scene, slot, address_in) = (key.scene.clone(), format!("shots/{}/asset", key.shot), address.to_string());
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let ok = self.story_editor.story.edit_chapter("Set the shot's picture", move |doc| match result_story::use_file(doc, &scene, &slot, &address_in) {
            Ok(changed) => changed.then_some(()),
            Err(e) => {
                *why_too.borrow_mut() = Some(e);
                None
            }
        });
        let why = why.borrow_mut().take();
        match why {
            Some(why) => Err(why),
            None if !ok => Err(format!("shot {} already shows {address}, or the chapter draft cannot take it now", key.shot)),
            None => {
                self.story_editor.story.status = Some(format!("{address} is shot {}'s picture", key.shot));
                Ok(())
            }
        }
    }

    fn pick_live(&self, pick: &AssetPick) -> bool {
        match &pick.target {
            PickTarget::StoryPlacement(key, scene, rep) => self.workspace == crate::show::Workspace::Story && self.story_editor.story.composing()
                && self.story_editor.story.chapter_key().as_ref() == Some(key)
                && self.story_editor.story.selection().is_some_and(|(s, r)| &s.id == scene && r.id() == rep)
                && self.session.full.get(&deck_ui::workspaces::Workspace::Story).map(String::as_str) == Some(PANEL),
            PickTarget::Layer(target) => {
                self.workspace == crate::show::Workspace::Stage && !self.play.playing()
                    && self.build.full.as_deref() == Some(PANEL)
                    && self.scene.as_ref().is_some_and(|v| target.matches(v))
            }
            PickTarget::Item(target) => {
                self.workspace == crate::show::Workspace::Stage && !self.play.playing()
                    && self.build.full.as_deref() == Some(PANEL)
                    && self.scene.as_ref().is_some_and(|v| target.matches(v))
            }
            PickTarget::StoryPiece(target) => {
                self.workspace == crate::show::Workspace::Story
                    && self.story_editor.panels.full.as_deref() == Some(PANEL)
                    && target.matches(&self.story_editor.story)
            }
        }
    }

    pub(crate) fn end_pick(&mut self) {
        let Some(pick) = self.library.pick.take() else { return };
        self.library.browser = pick.browse;
        self.library.browser.hits.clear();
        self.library.browser.held = None;
        self.library.dirty = true;
        // Escape takes the full panel back to a float. Restore the layout of the workspace which opened it.
        let (panels, ws) = match &pick.target {
            PickTarget::Layer(_) | PickTarget::Item(_) => (&mut self.build, deck_ui::workspaces::Workspace::Scene),
            PickTarget::StoryPiece(_) | PickTarget::StoryPlacement(..) => (&mut self.story_editor.panels, deck_ui::workspaces::Workspace::Story),
        };
        panels.floats.restore(&[(PANEL.to_string(), pick.place)].into());
        panels.stage = pick.stage.clone();
        panels.full = pick.full.clone();
        self.session.set_stage(ws, pick.stage);
        self.session.set_full(ws, pick.full.as_deref());
        self.keep_session();
        tracing::debug!("Library pick closed");
    }

    fn use_pick(&mut self) {
        let Some(pick) = self.library.pick.as_ref() else { return };
        if !self.pick_live(pick) {
            tracing::debug!("Pick window or target left before Use; full {:?}, composing {}", self.story_editor.panels.full, self.story_editor.story.composing());
            return self.end_pick();
        }
        if matches!(pick.target, PickTarget::StoryPlacement(..)) {
            let [address] = self.library.browser.chosen.as_slice() else { return };
            let Some(asset) = address.strip_prefix("item:").map(str::to_owned) else { return };
            if !self.library.entries.iter().any(|entry| entry.address == *address && entry.kind == Kind::Item) { return; }
            self.end_pick();
            self.story_editor.story.page_press(deck_ui::story_editor::PagePress::Compose(deck_ui::story_editor::ComposePress::Place(asset)));
            return;
        }
        enum Picked { Layer(usize), StoryPiece(deck_ui::story_editor::Piece), Shot(deck_ui::story_editor::ShotKey), Item(usize) }
        let usage = match &pick.target {
            PickTarget::StoryPlacement(..) => return,
            PickTarget::Layer(t) => Picked::Layer(t.layer),
            PickTarget::StoryPiece(t) => t.shot().map_or(Picked::StoryPiece(t.piece), Picked::Shot),
            PickTarget::Item(t) => Picked::Item(t.part),
        };
        // a canvas tile (`generator:<id>`) is no Library file: the pick routes through the core's
        // canvas ops – an instance (the default) or a clone as the header's switch says (§6a.1)
        if let Picked::StoryPiece(_) | Picked::Shot(_) = usage {
            if let [address] = self.library.browser.chosen.as_slice() {
                if address.starts_with("generator:") {
                    let address = address.clone();
                    return self.use_canvas_pick(&address);
                }
            }
        }
        let selected = self.library.selected_file();
        match selected {
            Ok((_, address, path)) => {
                self.end_pick();
                match usage {
                    Picked::Layer(layer) => {
                        tracing::debug!("Library picture picked for layer {}: {path}", layer + 1);
                        self.scene_layer(layer, &path);
                    }
                    Picked::StoryPiece(piece) => {
                        tracing::debug!("Library {address} picked for a story {}", piece.kind());
                        self.story_editor.story.attach_piece(piece, &address);
                    }
                    Picked::Shot(key) => {
                        tracing::debug!("Library {address} picked for shot {}'s picture", key.shot);
                        if let Err(why) = self.story_slot_file(&key, &address) {
                            self.refuse(why, self.cursor.0, self.cursor.1);
                        }
                    }
                    Picked::Item(part) => {
                        tracing::debug!("Library picture {path} picked for item {part}");
                        let (x, y) = self.cursor;
                        if let Some(view) = self.scene.as_mut() {
                            let done = view.edit.set_target_image(part, format!("image:{path}"));
                            self.apply_scene_parts();
                            self.scene_changed(done, format!("{path} is the printed picture"), x, y);
                        }
                    }
                }
            }
            Err(why) => {
                tracing::debug!("Library pick refused: {why}");
                self.refuse(why, self.cursor.0, self.cursor.1);
            }
        }
    }

    /// A canvas tile picked for a story slot (TRANSFORMS §6a, #1153): an instance – the slot's `ref`
    /// names the same canvas, the weave shared – or a copy of it for the slot when the header's switch says
    /// "as a copy". A stored master comes with its newest published version and the slot is pinned to it
    /// (`pinned::take_version`, #1179); on a slot that follows this master already its changes are reviewed first, beside
    /// the slot's canvas, and "as a copy" copies what the slot stands on. The core ops write the chapter draft (`use_as_instance`, `clone_for_slot`);
    /// the file-attach path never sees a `generator:` address.
    fn use_canvas_pick(&mut self, address: &str) {
        let Some(pick) = self.library.pick.as_ref() else { return };
        let PickTarget::StoryPiece(target) = &pick.target else { return };
        let want = target.output_word();
        let (scene, representation) = (target.scene().to_string(), target.representation().to_string());
        let clone = pick.clone_canvas;
        let Some(chapter) = self.story_editor.story.chapter_key().map(|k| k.address()) else {
            return self.end_pick();
        };
        let placement = match self.library.lists_master(address).then(|| self.master_version(address)).transpose() {
            Ok(found) => found.flatten(),
            Err(why) => return self.refuse(why, self.cursor.0, self.cursor.1),
        };
        // "what fits": the canvas's required output against the slot's kind (show-all lists the rest
        // dimmed by their sentence; a pick of one is refused with the same sentence)
        let output = match &placement {
            Some((_, output)) => output.clone(),
            None => self.story_editor.story.canvas_doc().and_then(|doc| result_story::canvas_output(doc, address).ok().flatten()),
        };
        match output.as_deref() {
            Some(found) if found != want => {
                return self.refuse(format!("the canvas's output is {found}, the slot takes {want}"), self.cursor.0, self.cursor.1)
            }
            _ => {}
        }
        let follows = placement.as_ref().zip(self.story_editor.story.canvas_doc()).map(|((entry, _), doc)| {
            result_story::pinned::review(doc, &scene, &representation, entry, &Default::default())
        });
        let follows = match follows.transpose() {
            Ok(review) => review.flatten(),
            Err(why) => return self.refuse(why, self.cursor.0, self.cursor.1),
        };
        if let (Some(review), Some((entry, _)), false) = (&follows, &placement, clone) {
            if !review.changes.is_empty() {
                let (entry, shot) = (entry.clone(), target.shot());
                self.end_pick();
                match shot {
                    Some(key) => self.story_editor.story.open_shot_canvas(&key),
                    None => self.story_editor.story.open_canvas(),
                };
                return self.story_editor.review_master(entry, &self.args.api);
            }
        }
        let copy_held = clone && follows.is_some();
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let found = std::rc::Rc::new(std::cell::RefCell::new(Vec::<result_story::loops::LoopWarning>::new()));
        let found_too = found.clone();
        let address_in = address.to_string();
        let (scene_after, representation_after) = (scene.clone(), representation.clone());
        let ok = self.story_editor.story.edit_chapter("Pick a canvas", move |doc| {
            let taken = match &placement {
                _ if copy_held => Ok(false),
                Some((entry, _)) => result_story::pinned::take_version(doc, &chapter, &scene, &representation, entry),
                None => {
                    // Second moment (#1197): the loop this canvas would close in the slot, a hint after the pick.
                    *found_too.borrow_mut() = result_story::loops::picking(doc, &chapter, &scene, &representation, &address_in).unwrap_or_default();
                    result_story::use_as_instance(doc, &scene, &representation, &address_in)
                }
            };
            if let Err(e) = taken {
                *why_too.borrow_mut() = Some(e);
                return None;
            }
            if clone {
                match result_story::clone_for_slot(doc, &chapter, &scene, &representation) {
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        *why_too.borrow_mut() = Some("the canvas could not be copied".into());
                        return None;
                    }
                    Err(e) => {
                        *why_too.borrow_mut() = Some(e);
                        return None;
                    }
                }
            }
            Some(())
        });
        let why = why.borrow_mut().take();
        if !ok || why.is_some() {
            let why = why.unwrap_or_else(|| "the chapter draft cannot take it now".into());
            self.refuse(why, self.cursor.0, self.cursor.1);
            return;
        }
        let found = std::mem::take(&mut *found.borrow_mut());
        self.story_editor.mark_canvas_loops(&found, &scene_after, &representation_after);
        self.end_pick();
        let how = if clone { "as a copy" } else { "as an instance" };
        let picked = format!("{address} picked {how}");
        self.story_editor.story.status = Some(match crate::story::canvas::loop_hint(&found) {
            Some(loops) => format!("{picked}. {loops}"),
            None => picked,
        });
    }

    /// The newest published version of the master `address` and its output's kind, kept by the server before the chapter
    /// pins it, as a placement's update is; `None` when the catalog has no such master.
    fn master_version(&self, address: &str) -> Result<Option<(serde_json::Value, Option<String>)>, String> {
        let api = self.show.api();
        let Some(entry) = api.placements(&[address.to_string()])?.remove(address) else { return Ok(None) };
        let (pin, master) = result_story::pinned::version(&entry)?;
        api.retain_placement(&pin.selector(deck_space::masters::KIND))?;
        Ok(Some((entry, result_story::output_of(&master))))
    }

    /// The story pick's "Weave" (TRANSFORMS §6: beside Upload, a new canvas for the slot with its
    /// output spore placed): the core stores the canvas in the chapter's `canvases`, points the slot's
    /// `ref` at it, and the slot's canvas opens. Upload keeps working as it did.
    fn weave_pick(&mut self) {
        let Some(pick) = self.library.pick.as_ref() else { return };
        let PickTarget::StoryPiece(target) = &pick.target else { return };
        let (scene, representation) = (target.scene().to_string(), target.representation().to_string());
        let shot = target.shot();
        let Some(chapter) = self.story_editor.story.chapter_key().map(|k| k.address()) else {
            return;
        };
        let made = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let made_too = made.clone();
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let ok = self.story_editor.story.edit_chapter("Weave a canvas", move |doc| {
            match result_story::weave_for_slot(doc, &chapter, &scene, &representation) {
                Ok(id) => {
                    *made_too.borrow_mut() = id.clone();
                    id.map(|_| ())
                }
                Err(e) => {
                    *why_too.borrow_mut() = Some(e);
                    None
                }
            }
        });
        let why = why.borrow_mut().take();
        if !ok || why.is_some() {
            let why = why.unwrap_or_else(|| "the chapter draft cannot take it now".into());
            self.refuse(why, self.cursor.0, self.cursor.1);
            return;
        }
        self.end_pick();
        // the new canvas opens on its slot (the float reopens on `canvas_serial`)
        match shot {
            Some(key) => self.story_editor.story.open_shot_canvas(&key),
            None => self.story_editor.story.open_canvas(),
        };
        let id = made.borrow_mut().take().unwrap_or_default();
        self.story_editor.story.status = Some(format!("{id} woven"));
    }

    /// The story pick's "Open" on one chosen canvas (#1176, MASTERS qualifier 2: from the Library a master is
    /// edited): the pick ends and the Canvas float shows the master with no slot, its wildcards unresolved and
    /// "Pick a slot to try it on" where Run would be.
    pub(crate) fn open_master_pick(&mut self) {
        let Some(address) = self.library.chosen_canvas() else { return };
        let Some(PickTarget::StoryPiece(target)) = self.library.pick.as_ref().map(|pick| &pick.target) else { return };
        let slot = Some((target.scene(), target.representation()));
        // the version meant: the one this slot stands on, else the one the chapter holds
        let held = self.story_editor.story.canvas_doc().and_then(|doc| result_story::master::held_as(doc, address, slot));
        let canvas = held.unwrap_or_else(|| address.to_string());
        self.end_pick();
        self.story_editor.story.open_master(&canvas);
    }

    /// An orphan canvas chosen in the story pick, archived or deleted on demand (TRANSFORMS §6:
    /// "orphans stay, archive or delete on demand"): every chosen tile that is an orphan canvas of
    /// the open chapter takes the op – the core refuses anything a slot still uses.
    fn canvas_orphan_pick(&mut self, delete: bool) {
        let Some(pick) = self.library.pick.as_ref() else { return };
        if !matches!(pick.target, PickTarget::StoryPiece(_)) {
            return;
        }
        let chosen: std::collections::HashSet<&str> = self.library.browser.chosen.iter().map(String::as_str).collect();
        let targets: Vec<(String, bool)> = self
            .library
            .canvases
            .iter()
            .filter(|(e, _, orphan, _)| *orphan && chosen.contains(e.address.as_str()))
            .map(|(e, _, _, archived)| (e.address.clone(), *archived))
            .collect();
        if targets.is_empty() {
            return;
        }
        let unarchive = !delete && targets.iter().all(|(_, archived)| *archived);
        let why = std::rc::Rc::new(std::cell::RefCell::new(None::<String>));
        let why_too = why.clone();
        let targets_in = targets.clone();
        let ok = self.story_editor.story.edit_chapter("Orphan canvas", move |doc| {
            for (id, _) in &targets_in {
                let step = if delete {
                    result_story::delete_canvas(doc, id)
                } else {
                    result_story::archive_canvas(doc, id, !unarchive)
                };
                if let Err(e) = step {
                    *why_too.borrow_mut() = Some(e);
                    return None;
                }
            }
            Some(())
        });
        let why = why.borrow_mut().take();
        if !ok || why.is_some() {
            let why = why.unwrap_or_else(|| "the chapter draft cannot take it now".into());
            self.refuse(why, self.cursor.0, self.cursor.1);
            return;
        }
        let word = if delete { "deleted" } else if unarchive { "unarchived" } else { "archived" };
        let names: Vec<String> = targets.iter().map(|(id, _)| id.clone()).collect();
        self.library.browser.chosen.retain(|a| !names.contains(a));
        self.story_editor.story.status = Some(format!("{} {word}", names.join(", ")));
        self.library.dirty = true;
    }

    pub(crate) fn follow_library(&mut self) {
        use crate::show::Workspace;
        if self.library.pick.as_ref().is_some_and(|pick| !self.pick_live(pick)) {
            tracing::debug!("Library pick target or picker left");
            self.end_pick();
        }
        if let Some(word) = self.library.poll() {
            self.note(word);
        }
        self.follow_file_drop();
        if self.workspace == Workspace::Story && self.story_editor.story.composing() && !self.story_editor.fixture {
            let toon = self.story_editor.story.chapter_toon().map(str::to_string);
            let open = self.story_editor.story.chapter_key().map(|k| k.address());
            self.library.ask_served(&self.args.api, self.auth.token(), toon, open);
            let cdn = self.library.cdn().trim_end_matches('/');
            let entries = self.library.served.entries.as_ref().into_iter().flat_map(|(entries, _)| entries);
            let inside = self.library.served.inside.as_ref().into_iter().flat_map(|(inside, _)| &inside.uses);
            for entry in entries.chain(inside) {
                let Some(item) = entry.address.strip_prefix("item:") else { continue };
                if let Preview::Picture { url } = &entry.preview {
                    if !cdn.is_empty() {
                        if let Some(path) = url.strip_prefix(cdn).and_then(|path| path.strip_prefix('/')) {
                            self.story_editor.story.receive_placement_picture(item, path);
                        }
                    }
                }
            }
        }
        // #1211: a fired canvas cell's picture is fetched under the Library's CDN base
        self.show.sub.media_cdn(self.library.cdn());
        if self.stage.part_cdn != self.library.cdn() {
            self.stage.part_cdn = self.library.cdn().to_string();
            if self.scene.as_ref().is_some_and(|v| v.inside.is_none() && !v.edit.doc.parts.is_empty()) {
                self.replay_scene();
            }
        }
        let purpose = match self.workspace {
            _ if self.module_tab() => Purpose::Module,
            Workspace::Stage if self.experience.is_some() => Purpose::Experience,
            Workspace::Stage if self.scene.as_ref().is_some_and(|v| v.inside.is_none()) => Purpose::Scene,
            Workspace::Stage => Purpose::Build,
            Workspace::Show => Purpose::Show,
            Workspace::Story if self.library.pick.as_ref().is_some_and(|p| matches!(p.target, PickTarget::StoryPlacement(..))) => {
                if !self.story_editor.fixture {
                    let toon = self.story_editor.story.chapter_toon().map(str::to_string);
                    let open = self.story_editor.story.chapter_key().map(|k| k.address());
                    self.library.ask_served(&self.args.api, self.auth.token(), toon.clone(), open.clone());
                    self.library.set(Purpose::Scene, Vec::new());
                    self.library.set_context(Context { toon, open, ..Context::default() });
                    return;
                }
                let entries = self.story_editor.story.composition_library().into_iter().map(|id| Entry {
                    address: format!("item:{id}"), label: id, detail: String::new(), kind: Kind::Item, preview: Preview::Kind, made_for: Vec::new(),
                }).collect();
                self.library.set(Purpose::Scene, entries);
                return;
            }
            Workspace::Story if self.library.story_picking() => {
                // the Story Inspector's pick lists the toon's files like any other Library: the server's
                // entries of the chapter and its toon, the assets' shelf for the kind check at Use
                if self.auth.token().is_some() {
                    self.library.ask_assets(&self.args.api);
                }
                let toon = self.story_editor.story.chapter_toon().map(str::to_string);
                let open = self.story_editor.story.chapter_key().map(|k| k.address());
                self.library.ask_served(&self.args.api, self.auth.token(), toon.clone(), open.clone());
                // the slot's canvas tiles (TRANSFORMS §6: all spore canvases are in the Library): the
                // open chapter's stored canvases and the shipped ones, each with its output's kind word
                // plus whether it is an orphan (no slot references it – they stay, §6) and archived
                let mut canvases: Vec<(Entry, String, bool, bool)> = Vec::new();
                if let Some(doc) = self.story_editor.story.canvas_doc() {
                    let orphans: std::collections::HashSet<String> = result_story::orphans(doc).into_iter().collect();
                    if let Some(map) = doc.get("canvases").and_then(serde_json::Value::as_object) {
                        for id in map.keys() {
                            if let Ok(Some(canvas)) = result_story::canvas_doc(doc, id) {
                                let output = result_story::canvas_output(doc, id).ok().flatten().unwrap_or_else(|| "?".into());
                                canvases.push((
                                    Entry {
                                        address: id.clone(),
                                        label: canvas.name.clone(),
                                        detail: format!("canvas · {output}"),
                                        kind: Kind::Generator,
                                        preview: Preview::Kind,
                                        made_for: Vec::new(),
                                    },
                                    output,
                                    orphans.contains(id),
                                    canvas.archived,
                                ));
                            }
                        }
                    }
                }
                for (address, name) in [(builtin::RENDER, builtin::RENDER_NAME)] {
                    if canvases.iter().any(|(e, _, _, _)| e.address == address) {
                        continue;
                    }
                    canvases.push((
                        Entry {
                            address: address.into(),
                            label: name.into(),
                            detail: "canvas · video".into(),
                            kind: Kind::Generator,
                            preview: Preview::Kind,
                            made_for: Vec::new(),
                        },
                        "video".into(),
                        false,
                        false,
                    ));
                }
                let held = self.story_editor.story.canvas_doc().and_then(|doc| doc.get("canvases")?.as_object());
                let pinned = held.into_iter().flat_map(|map| map.keys()).filter_map(|key| Some(key.split_once('@')?.0.to_string())).collect();
                self.library.set_pinned_masters(pinned);
                self.library.set_canvases(canvases);
                self.library.shelf.shelf = self.story_editor.shelf();
                let known = self.story_editor.levels_known();
                self.library.shelf.toon = self.story_editor.story.chapter_toon().map(str::to_string).filter(|_| known);
                self.library.shelf.universe = known;
                self.library.set(Purpose::Build, Vec::new());
                self.library.set_context(Context { toon, open, ..Context::default() });
                return;
            }
            // Home and a workspace opened empty (#1189): the server's Library of the toon, to open from – nothing is open
            // to lend entries, and nothing lands here (`library_drop`)
            Workspace::Home => {
                self.show.carried = None;
                let toon = self.book.book.as_deref().map(|b| b.toon().to_string()).filter(|t| !t.is_empty());
                self.library.ask_served(&self.args.api, self.auth.token(), toon.clone(), None);
                self.library.set(Purpose::Build, Vec::new());
                self.library.set_context(Context { toon, ..Context::default() });
                self.library.browser.character = None;
                return;
            }
            Workspace::Media | Workspace::Story => {
                // the Story stage loads its scene's models from the Library's CDN
                if self.workspace == Workspace::Story && self.auth.token().is_some() {
                    self.library.ask_assets(&self.args.api);
                }
                // the open chapter is where Frame's still and Render's video are uploaded (#1225): the same context a
                // Library pick in Story sets, so the shelf names the chapter's folder outside a pick too
                if self.workspace == Workspace::Story {
                    let toon = self.story_editor.story.chapter_toon().map(str::to_string);
                    let open = self.story_editor.story.chapter_key().map(|k| k.address());
                    self.library.set_context(Context { toon, open, ..Context::default() });
                }
                self.show.carried = None;
                return;
            }
        };
        if matches!(purpose, Purpose::Build | Purpose::Scene) && self.auth.token().is_some() {
            self.library.ask_assets(&self.args.api);
        }
        let rig = (self.scene.is_none() && self.experience.is_none()).then(|| self.stage.bundle.rig.subject.clone());
        let character = rig.as_deref().and_then(crate::toon::character).map(String::from);
        let toon = self.book.book.as_deref().map(|b| b.toon().to_string()).filter(|t| !t.is_empty());
        let open = match purpose {
            Purpose::Scene => self.scene.as_ref().map(|v| format!("scene:{}", v.edit.doc.id)),
            Purpose::Build => character.as_deref().map(|c| format!("character:{}", c.split('.').next().unwrap_or(c))),
            Purpose::Module => self.module.open.as_ref().map(|o| format!("module:{}", o.id)),
            // the scenes to add stand wherever the Library is, not inside the experience
            Purpose::Experience | Purpose::Show => None,
        };
        self.library.ask_served(&self.args.api, self.auth.token(), toon.clone(), open);
        let entries = match purpose {
            Purpose::Build => {
                let empty = crate::rigs::Catalog::default();
                of_build(self.rigs.catalog().unwrap_or(&empty), &crate::adding::instruments(&self.stage.bundle, self.rigs.instruments()), self.book.book.as_deref())
            }
            Purpose::Scene => of_scene(self.rigs.module_docs(), self.book.book.as_deref()),
            Purpose::Show => self.show.library_entries(),
            Purpose::Module => of_modules(&self.module.list),
            // the server's Library lists the scenes
            Purpose::Experience => Vec::new(),
        };
        self.library.set(purpose, entries);
        let context = match purpose {
            Purpose::Scene => self.scene.as_ref().map(|v| {
                let media = v.edit.doc.stage.media_with_parts(&v.edit.doc.parts);
                scene_context(&v.edit.doc.id, &v.edit.doc.toons, media, toon.as_deref())
            }),
            Purpose::Build => character.as_deref().map(|c| rig_context(c, toon.as_deref())),
            Purpose::Show | Purpose::Module | Purpose::Experience => None,
        };
        self.library.set_context(context.unwrap_or(Context { toon, ..Context::default() }));
        self.library.browser.character = if purpose == Purpose::Build { character.clone() } else { None };
        if let (Purpose::Build, Some(subject)) = (purpose, rig.as_deref()) {
            self.library.follow_rig(subject, character.as_deref(), crate::empty::is_empty(&self.stage.bundle));
        }
        self.show.carried = self.library.carried().filter(|_| purpose == Purpose::Show).map(|(e, takes)| takes.map(|()| e.address.clone()));
        if self.module_tab() {
            if let Some(j) = self.library_open.as_ref().and_then(|id| self.module.list.iter().position(|m| m.id == *id)) {
                self.library_open = None;
                let x = self.cursor.0;
                self.module.press(crate::module::Hit::Open(j), x, &self.stage);
            }
        }
        let key = match self.workspace {
            _ if self.module_tab() => playing_key(None, self.module.open.as_ref().filter(|_| self.module.heard).map(|o| o.id.as_str())),
            Workspace::Stage => playing_key(rig.as_deref(), None),
            // a Show scene on the stage: its still is the node's preview
            Workspace::Show => self.stage.scene.as_ref().map(|id| format!("scene:{id}")),
            Workspace::Home | Workspace::Media | Workspace::Story => None,
        };
        if self.library.playing(key, self.frames) {
            self.stage.ask_still();
        }
    }

    pub(crate) fn library_did(&mut self, did: Did) {
        if self.library.pick.is_some() {
            match did {
                Did::Action | Did::Open(_) => self.use_pick(),
                // the header's own choices: Weave, "as an instance / a clone", "show all"
                Did::Aux(0) => self.weave_pick(),
                Did::Aux(1) => {
                    if let Some(pick) = self.library.pick.as_mut() {
                        pick.clone_canvas = !pick.clone_canvas;
                        self.library.dirty = true;
                    }
                }
                Did::Aux(2) => {
                    if let Some(pick) = self.library.pick.as_mut() {
                        pick.show_all = !pick.show_all;
                        self.library.dirty = true;
                    }
                }
                Did::Aux(3) => self.canvas_orphan_pick(false),
                Did::Aux(4) => self.canvas_orphan_pick(true),
                Did::Aux(5) => self.open_master_pick(),
                Did::Aux(6) => {
                    self.library.shelf.open = !self.library.shelf.open;
                    self.story_editor.want_bundles(self.library.shelf.open);
                    self.library.dirty = true;
                }
                Did::Aux(n) if n >= SHELF => {
                    if let Some(ask) = self.library.shelf.ask(usize::from(n - SHELF)) {
                        self.shelf_asked(ask);
                    }
                }
                Did::Aux(_) => {}
                Did::Place(n) => self.library.choose_place(n),
                Did::Back => self.end_pick(),
                Did::Taken if self.library.browser.keys != (false, false) => {
                    if let Some(Hit::Card(i)) = self.library.browser.hit(self.cursor.0, self.cursor.1) {
                        if let Some(entry) = self.library.entries.get(i) {
                            self.library.browser.chosen = vec![entry.address.clone()];
                        }
                    }
                }
                Did::Drop { .. } => self.carry = None,
                _ => {}
            }
            return;
        }
        match did {
            // the Scene workspace's +: a new experience
            Did::Action if self.workspace == crate::show::Workspace::Stage && !self.module_tab() => self.ask_new_experience(),
            Did::Taken | Did::Action | Did::Aux(_) => {}
            Did::Click(i) if self.module_tab() => self.library_open_entry(i),
            // a thing of the server's Library is stepped into
            Did::Click(i) => {
                if let Some(e) = self.library.entries.get(i).filter(|e| !e.kind.is_file() && self.library.served_listed()) {
                    let address = e.address.clone();
                    self.library.step_into(&self.args.api, self.auth.token(), Some(&address));
                }
            }
            Did::Open(i) => self.library_open_entry(i),
            Did::Drop { entry, at } => {
                self.carry = None;
                self.library_drop(entry, at)
            }
            Did::Place(n) => self.library.choose_place(n),
            Did::Back => self.library.step_into(&self.args.api, None, None),
            Did::OpenAt => {
                if let Some(at) = self.library.inside().map(|i| i.at.clone()) {
                    self.library_open(at.kind, &at.address, &at.label);
                }
            }
            Did::Level(n) => {
                if let Some(l) = self.library.inside().and_then(|i| i.levels.get(n)).cloned() {
                    self.library_open(Kind::Character, &l.address, &l.name);
                }
            }
            Did::UsedIn(n) => {
                let Some(link) = self.library.inside().and_then(|i| i.used_in.get(n)).cloned() else { return };
                if link.thing {
                    self.library.step_into(&self.args.api, self.auth.token(), Some(&link.address));
                } else {
                    self.library_open(Kind::Item, &link.address, &link.name);
                }
            }
        }
    }

    /// A file dropped on the window: where the Library lists the toon's files (Build, a scene), uploaded to the open
    /// item's folder.
    pub(crate) fn library_file(&mut self, file: &std::path::Path) {
        if !matches!(self.library.purpose, Purpose::Build | Purpose::Scene) || !matches!(self.workspace, crate::show::Workspace::Stage) {
            self.note("files are added where the Library lists the toon's files: Build or a scene".into());
            return;
        }
        if self.auth.token().is_none() {
            self.note("sign in to add files".into());
            return;
        }
        let word = match self.library.upload(file) {
            Ok(path) => format!("uploading to {path}"),
            Err(e) => e,
        };
        self.note(word);
    }

    /// the pointer moved: a card dragged far enough goes into the one hand
    pub(crate) fn library_drag_to(&mut self, x: f32, y: f32) {
        if self.library.pick.is_some() {
            return;
        }
        self.library.browser.drag_to(x, y);
        if self.carry.is_none() {
            if let Some(e) = self.library.browser.dragging().and_then(|i| self.library.entries.get(i)) {
                let more = self.library.browser.carried().len().saturating_sub(1);
                let label = if more > 0 { format!("{} + {more}", e.label) } else { e.label.clone() };
                self.carry = Some(deck_kit::editor::carry::Carry::new(&e.address, &label));
            }
        }
    }

    /// an entry opened in its tab where the Library's open rule says, else its sentence
    fn library_open_entry(&mut self, i: usize) {
        let Some(e) = self.library.entries.get(i).cloned() else { return };
        self.library_open(e.kind, &e.address, &e.label);
    }

    /// `address` opened where the Library's open rule says, else its sentence
    fn library_open(&mut self, kind: Kind, address: &str, label: &str) {
        match deck_catalog::library::open::open_entry(kind, address, deck_catalog::library::open::Editor::Deck) {
            Ok(o) => self.open_item(&o.address, label),
            Err(why) => self.note(format!("{label}: {why}")),
        }
    }

    /// Cards let go at `at` (several when chosen cards were dragged): what this workspace takes lands, one after the
    /// other a little apart (Show: one cell down each); what it does not take is said once.
    fn library_drop(&mut self, entry: usize, at: (f32, f32)) {
        if self.library.browser.hit(at.0, at.1).is_some() {
            return;
        }
        if self.workspace == crate::show::Workspace::Home {
            return self.refuse("nothing is dropped here: a double click opens it in its tab".into(), at.0, at.1);
        }
        let mut list: Vec<Entry> = self.library.browser.dropped().iter().filter_map(|&i| self.library.entries.get(i).cloned()).collect();
        if list.is_empty() {
            list.extend(self.library.entries.get(entry).cloned());
        }
        let (fit, refused): (Vec<Entry>, Vec<Entry>) = list.into_iter().partition(|e| self.library.takes(e).is_ok());
        if let Some(why) = refused.first().and_then(|e| self.library.takes(e).err()) {
            let why = if fit.is_empty() && refused.len() == 1 { why } else { format!("{} of {} not dropped: {why}", refused.len(), refused.len() + fit.len()) };
            self.refuse(why, at.0, at.1);
        }
        if self.workspace == crate::show::Workspace::Show {
            let pieces: Vec<String> = fit.iter().map(|e| e.address.clone()).collect();
            self.show.drop_pieces(&pieces, at.0, at.1);
            return;
        }
        for (k, e) in fit.iter().enumerate() {
            let step = DROP_STEP * k as f32;
            self.library_drop_one(e, (at.0 + step, at.1 + step));
        }
    }

    /// one card that fits let go at `at`: Build's stage takes a module or an instrument as a track, a scene its slots'
    /// and layers' pieces
    fn library_drop_one(&mut self, e: &Entry, at: (f32, f32)) {
        match self.workspace {
            crate::show::Workspace::Stage if self.library.purpose == Purpose::Experience => self.experience_drop(&e.address, at),
            crate::show::Workspace::Stage if self.library.purpose == Purpose::Scene && e.kind == Kind::Module => self.module_drop(&e.address, at.0, at.1),
            crate::show::Workspace::Stage if self.library.purpose == Purpose::Scene => {
                if !self.panels().floats.covers(at.0, at.1) {
                    self.scene_drop(e.path(), e.kind, at.0, at.1);
                }
            }
            crate::show::Workspace::Stage if !self.panels().floats.covers(at.0, at.1) => {
                let choice = match e.kind {
                    Kind::Module => self.rigs.modules().0.into_iter().find(|(_, d)| format!("module:{}", d.name) == e.address).map(|m| crate::adding::Choice::Module(Box::new(m))),
                    _ => crate::adding::instruments(&self.stage.bundle, self.rigs.instruments()).into_iter().find(|i| format!("instrument:{}", i.id) == e.address).map(|i| crate::adding::Choice::Track(Box::new(i))),
                };
                match choice {
                    Some(c) => self.added(c, at.0, at.1),
                    None => self.refuse(format!("{} has no track to play yet", e.address), at.0, at.1),
                }
            }
            _ => {}
        }
    }

    pub(crate) fn library_key(&mut self, k: &winit::event::KeyEvent) {
        use winit::event::ElementState;
        use winit::keyboard::{Key, NamedKey};
        if k.state != ElementState::Pressed {
            return;
        }
        let ctrl = self.mods.control_key() || self.mods.super_key();
        let shift = self.mods.shift_key();
        let Some(f) = self.library.browser.typing.as_mut() else { return };
        match k.logical_key.as_ref() {
            Key::Named(NamedKey::Escape | NamedKey::Enter) => self.library.browser.stop_typing(),
            Key::Named(NamedKey::Backspace) => f.backspace(),
            Key::Named(NamedKey::Delete) => f.delete(),
            Key::Named(NamedKey::ArrowLeft) => f.left(ctrl, shift),
            Key::Named(NamedKey::ArrowRight) => f.right(ctrl, shift),
            Key::Named(NamedKey::Home) => f.home(shift),
            Key::Named(NamedKey::End) => f.end(shift),
            Key::Character(c) if ctrl && c.eq_ignore_ascii_case("a") => f.select_all(),
            _ => {
                if let Some(t) = k.text.as_ref().filter(|t| !ctrl && !t.chars().any(char::is_control)) {
                    f.insert(t);
                }
            }
        }
    }

    /// a check run's `--library-find`, `--library-list`, `--library-related` and `--library-drag`: the card pressed, carried, let go
    pub(crate) fn script_library(&mut self) {
        const START: u64 = 150;
        if self.frames == 1 {
            if let Some(q) = self.args.library_find.clone() {
                self.library.browser.filter.query = q;
            }
            self.library.browser.chosen = self.args.library_choose.clone();
            if self.args.library_list {
                self.library.browser.mode = deck_kit::editor::library::Mode::List;
            }
            if let Some(at) = self.args.library_at.clone() {
                self.library.step_into(&self.args.api, self.auth.token(), Some(&at));
            }
        }
        if let (2, Some(word)) = (self.frames, self.args.library_place.as_deref()) {
            let offered = Place::offered(self.library.open.as_deref(), self.library.toon.as_deref());
            match offered.iter().position(|p| p.word() == word) {
                Some(n) => self.library.choose_place(n),
                None => tracing::warn!("--library-place {word}: not one of {:?}", offered.iter().map(Place::word).collect::<Vec<_>>()),
            }
        }
        if self.frames == 2 && self.args.library_related {
            self.library.browser.filter.related = Some(String::new());
        }
        let Some((address, to, hold)) = self.args.library_drag.clone() else { return };
        if self.frames < START {
            return;
        }
        let middle = || {
            let (w, h) = self.window_size();
            (w * 0.5, h * 0.45)
        };
        let (x, y) = match &to {
            DragTo::Middle => middle(),
            DragTo::At(x, y) => (*x, *y),
            DragTo::Nodes(target) => self.show.node_drop_spot(target).unwrap_or_else(|| {
                if self.frames == START {
                    tracing::error!("--library-drag: no {target} in the node view of this row");
                }
                middle()
            }),
        };
        match self.frames {
            f if f == START => {
                let card = self.library.entries.iter().position(|e| e.address == address).and_then(|i| self.library.browser.hits.iter().find(|(_, h)| *h == deck_kit::editor::library::Hit::Card(i)).map(|(r, _)| *r));
                match card {
                    Some(r) => {
                        self.cursor = (r.x + r.w * 0.5, r.y + r.h * 0.5);
                        self.press();
                    }
                    None => tracing::warn!("--library-drag: no card of {address} in {:?}", self.library.entries.iter().map(|e| &e.address).collect::<Vec<_>>()),
                }
            }
            // a held card follows its target (the node view frames itself again when a preview arrives)
            f if f > START && (hold || f <= START + 10) => {
                let (x0, y0) = self.cursor;
                let k = 1.0 / (START + 11).saturating_sub(f).max(1) as f32;
                self.pointer(x0 + (x - x0) * k, y0 + (y - y0) * k);
            }
            f if f == START + 12 => self.release(),
            _ => {}
        }
        if self.frames == START + 14 {
            let row = self.show.shown().rows.get(self.show.row);
            let cells: Vec<String> = row.map(|r| r.cells.iter().map(|(c, cell)| format!("{c}: {}", deck_show::view::cell_text(cell))).collect()).unwrap_or_default();
            tracing::info!("library-drag {address}: row {} [{}]", row.map_or("-", |r| r.id.as_str()), cells.join(", "));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(id: &str) -> crate::module::Entry {
        crate::module::Entry { id: id.into(), factory: true, bundle_version: None, draft: false, latest: None, content: serde_json::json!({ "descriptor": { "name": id, "ports": [{ "name": "out", "dir": "out", "type": "audio" }] } }) }
    }

    /// `items` = `GET /api/assets`' list: the shelf records the pick's Use check trusts
    fn give_assets(lib: &mut Library, items: serde_json::Value) {
        lib.assets.take(answer(&serde_json::json!({ "cdn": "", "items": items }).to_string()).unwrap(), &Context::default());
    }

    fn card(kind: Kind, path: &str) -> Entry {
        Entry { address: format!("{}:{path}", kind.id()), kind, label: "Card".into(), detail: String::new(), preview: Preview::Kind, made_for: Vec::new() }
    }

    fn assets_page(page: usize, total: usize, paths: &[&str]) -> String {
        serde_json::json!({
            "cdn": "https://cdn.example",
            "items": paths.iter().enumerate().map(|(i, path)| serde_json::json!({ "id": format!("a{page}-{i}"), "kind": "image", "path": path })).collect::<Vec<_>>(),
            "pagination": { "total": total, "page": page, "pageSize": 1 }
        })
        .to_string()
    }

    /// #1043: a three-page answer is paged into the shelf; the first page is usable before the rest arrives.
    #[test]
    fn the_librarys_assets_are_paged_in_with_the_first_page_shown_at_once() {
        let pages = [assets_page(1, 3, &["cat/one.png"]), assets_page(2, 3, &["cat/two.png"]), assets_page(3, 3, &["cat/three.png"])];
        let mut out = Vec::new();
        crate::show::api::assets_paged(|page| Ok(pages[page - 1].clone()), |r| out.push(r));
        assert_eq!(out.len(), 3);
        assert_eq!(out.iter().map(|r| serde_json::from_str::<serde_json::Value>(r.as_ref().unwrap()).unwrap()["items"].as_array().unwrap().len()).collect::<Vec<_>>(), [1, 2, 3]);

        let mut lib = Library::new(std::env::temp_dir());
        let (tx, rx) = channel();
        lib.assets.rx = Some(rx);
        lib.fresh = Some("cat/three.png".into());
        for (r, path) in out.into_iter().zip(["cat/one.png", "cat/two.png", "cat/three.png"]) {
            tx.send(r.and_then(|t| answer(&t))).unwrap();
            assert_eq!(lib.poll(), None);
            assert_eq!(lib.registered_picture(path).as_deref(), Ok(path), "the page just read is on the shelf");
            if path == "cat/three.png" {
                assert!(!lib.upload_pending(), "the page that names an upload ends its wait");
            } else {
                assert!(lib.upload_pending(), "an upload waits for the page that names it");
            }
        }
        assert_eq!(lib.take_landed(), Some(Ok("cat/three.png".to_string())));
    }

    /// #1043: when page two fails, page one's shelf stays and the status line says why it is incomplete.
    #[test]
    fn a_failed_assets_page_keeps_what_is_there_and_says_so() {
        let first = assets_page(1, 2, &["cat/one.png"]);
        let mut out = Vec::new();
        crate::show::api::assets_paged(
            |page| if page == 1 { Ok(first.clone()) } else { Err("offline".into()) },
            |r| out.push(r),
        );
        assert_eq!(out.len(), 2);
        assert!(out[1].as_ref().unwrap_err().contains("assets page 2"));

        let mut lib = Library::new(std::env::temp_dir());
        let (tx, rx) = channel();
        lib.assets.rx = Some(rx);
        tx.send(out.remove(0).and_then(|t| answer(&t))).unwrap();
        assert_eq!(lib.poll(), None);
        assert_eq!(lib.registered_picture("cat/one.png").as_deref(), Ok("cat/one.png"));
        tx.send(out.remove(0).and_then(|t| answer(&t))).unwrap();
        let status = lib.poll().unwrap_or_default();
        assert!(status.contains("incomplete") && status.contains("assets page 2"), "status: {status}");
        assert_eq!(lib.registered_picture("cat/one.png").as_deref(), Ok("cat/one.png"), "what was there stays");
    }

    #[test]
    fn a_layer_pick_checks_the_selected_file_even_when_the_card_calls_it_a_picture() {
        let mut lib = Library::new(std::env::temp_dir());
        lib.pick = Some(AssetPick {
            target: PickTarget::Layer(crate::slots::LayerTarget::for_test(0)),
            browse: Browser::default(),
            full: None,
            stage: deck_ui::stage::StageState::default(),
            place: deck_kit::editor::floats::Place::at(deck_kit::editor::floats::Corner::TopLeft, 0.0, 0.0),
            clone_canvas: false,
            show_all: false,
        });
        give_assets(&mut lib, serde_json::json!([
            { "id": "a1", "kind": "image", "path": "a/cover.png" },
            { "id": "a2", "kind": "audio", "path": "a/audio.wav" },
        ]));
        lib.entries = vec![card(Kind::Image, "a/cover.png"), card(Kind::Image, "a/audio.wav")];
        assert!(lib.selected_picture().is_err());
        lib.browser.chosen.push("image:a/audio.wav".into());
        assert!(lib.selected_picture().is_err());
        lib.browser.chosen.push("image:a/cover.png".into());
        assert!(lib.selected_picture().is_err());
        lib.browser.chosen.remove(0);
        assert_eq!(lib.selected_picture().as_deref(), Ok("a/cover.png"));
        lib.entries.clear();
        assert!(lib.selected_picture().is_err());
    }

    /// #1097: Use trusts the shelf's own record of the file, never the card or the name's extension – an address
    /// that names no real file (`image:cat/ghost.png`) is refused, as is a loading, failed or missing shelf.
    #[test]
    fn a_pick_takes_only_a_file_the_shelf_records_of_the_picks_kind() {
        let mut lib = Library::new(std::env::temp_dir());
        lib.pick = Some(AssetPick {
            target: PickTarget::Layer(crate::slots::LayerTarget::for_test(0)),
            browse: Browser::default(),
            full: None,
            stage: deck_ui::stage::StageState::default(),
            place: deck_kit::editor::floats::Place::at(deck_kit::editor::floats::Corner::TopLeft, 0.0, 0.0),
            clone_canvas: false,
            show_all: false,
        });
        lib.entries = vec![card(Kind::Image, "cat/ghost.png")];
        lib.browser.chosen = vec!["image:cat/ghost.png".into()];
        assert_eq!(lib.selected_file().unwrap_err(), "the Library's files are not known", "no shelf yet: refused");
        let (_tx, rx) = channel::<Result<Answer, String>>();
        lib.assets.rx = Some(rx);
        assert_eq!(lib.selected_file().unwrap_err(), "the Library's files are still loading", "the answer on its way: wait");
        lib.assets.rx = None;
        give_assets(&mut lib, serde_json::json!([
            { "id": "a1", "kind": "image", "path": "cat/sky.png" },
            { "id": "a2", "kind": "audio", "path": "cat/tone.wav" },
        ]));
        assert_eq!(lib.selected_file().unwrap_err(), "cat/ghost.png is not in the Library", "a served card without a real record: refused");
        lib.entries = vec![card(Kind::Image, "cat/tone.wav")];
        lib.browser.chosen = vec!["image:cat/tone.wav".into()];
        assert!(lib.selected_file().unwrap_err().contains("audio"), "the shelf's kind wins over the card's");
        lib.entries = vec![card(Kind::Image, "cat/sky.png")];
        lib.browser.chosen = vec!["image:cat/sky.png".into()];
        assert_eq!(lib.selected_file().as_ref().map(|(k, a, p)| (*k, a.as_str(), p.as_str())), Ok((Kind::Image, "image:cat/sky.png", "cat/sky.png")));
    }

    /// #1097: each piece kind takes only its own Library kind of the shelf's record
    #[test]
    fn a_story_piece_pick_checks_the_shelf_record_for_its_kind() {
        use deck_ui::story_editor::Piece;
        let story = story_fixture();
        for (piece, kind, path, address) in [
            (Piece::Song, Kind::Audio, "cat/tone.wav", "audio:cat/tone.wav"),
            (Piece::Sketch, Kind::Image, "cat/draw.png", "image:cat/draw.png"),
            (Piece::Still, Kind::Image, "cat/draw.png", "image:cat/draw.png"),
            (Piece::Video, Kind::Video, "cat/clip.mp4", "video:cat/clip.mp4"),
        ] {
            let mut lib = Library::new(std::env::temp_dir());
            let target = crate::slots::StoryTarget::capture(&story, piece).expect("the story shows a piece target");
            lib.pick = Some(AssetPick {
                target: PickTarget::StoryPiece(target),
                browse: Browser::default(),
                full: None,
                stage: deck_ui::stage::StageState::default(),
                place: deck_kit::editor::floats::Place::at(deck_kit::editor::floats::Corner::TopLeft, 0.0, 0.0),
                clone_canvas: false,
                show_all: false,
            });
            give_assets(&mut lib, serde_json::json!([
                { "id": "a1", "kind": "audio", "path": "cat/tone.wav" },
                { "id": "a2", "kind": "image", "path": "cat/draw.png" },
                { "id": "a3", "kind": "video", "path": "cat/clip.mp4" },
            ]));
            lib.entries = vec![card(kind, path)];
            lib.browser.chosen = vec![address.to_string()];
            assert_eq!(lib.selected_file().as_ref().map(|(k, _, p)| (*k, p.as_str())), Ok((kind, path)), "a real file of the piece's kind");
            lib.entries = vec![card(kind, "cat/ghost.xyz")];
            lib.browser.chosen = vec![format!("{}:cat/ghost.xyz", kind.id())];
            assert!(lib.selected_file().unwrap_err().contains("not in the Library"), "no record: refused");
            let wrong = if kind == Kind::Image { ("audio", Kind::Audio, "cat/tone.wav") } else { ("image", Kind::Image, "cat/draw.png") };
            lib.entries = vec![card(wrong.1, wrong.2)];
            lib.browser.chosen = vec![format!("{}:{}", wrong.0, wrong.2)];
            assert!(lib.selected_file().unwrap_err().contains(wrong.0), "the wrong kind: refused");
        }
    }

    /// #1176 unit 2: one canvas tile chosen in a story pick is what "Open" opens as a master; a file, two tiles or
    /// no pick open nothing.
    #[test]
    fn a_story_picks_open_takes_the_one_chosen_canvas_tile() {
        let story = story_fixture();
        let mut lib = Library::new(std::env::temp_dir());
        let tile = |address: &str| Entry { address: address.into(), label: address.into(), detail: "canvas · video".into(), kind: Kind::Generator, preview: Preview::Kind, made_for: Vec::new() };
        lib.set_canvases(vec![(tile("generator:script-to-video"), "video".into(), false, false), (tile("generator:render"), "video".into(), false, false)]);
        lib.browser.chosen = vec!["generator:script-to-video".into()];
        assert_eq!(lib.chosen_canvas(), None, "no pick: no Open");
        let target = crate::slots::StoryTarget::capture(&story, deck_ui::story_editor::Piece::Video).expect("a piece target");
        lib.pick = Some(AssetPick {
            target: PickTarget::StoryPiece(target),
            browse: Browser::default(),
            full: None,
            stage: deck_ui::stage::StageState::default(),
            place: deck_kit::editor::floats::Place::at(deck_kit::editor::floats::Corner::TopLeft, 0.0, 0.0),
            clone_canvas: false,
            show_all: false,
        });
        assert_eq!(lib.chosen_canvas(), Some("generator:script-to-video"));
        lib.browser.chosen.push("generator:render".into());
        assert_eq!(lib.chosen_canvas(), None, "two tiles: no Open");
        lib.browser.chosen = vec!["video:cat/clip.mp4".into()];
        assert_eq!(lib.chosen_canvas(), None, "a file is no master");
        lib.browser.chosen = vec!["generator:shot-picture".into()];
        assert_eq!(lib.chosen_canvas(), None, "the chapter does not hold it");
        lib.set_pinned_masters(vec!["generator:shot-picture".into()]);
        assert_eq!(lib.chosen_canvas(), Some("generator:shot-picture"), "held only at a pinned version");
    }

    /// #1097: the pick's story target is the selected representation of one story scene of one chapter; a scene or
    /// chapter change (or a close) ends it before Use, so Use cannot attach to a scene the pick never meant.
    #[test]
    fn a_story_piece_pick_ends_when_its_scene_or_chapter_leaves() {
        use deck_ui::story_editor::{Pick, Piece};
        let mut story = story_fixture();
        let target = crate::slots::StoryTarget::capture(&story, Piece::Song).expect("scene + representation selected");
        assert!(target.matches(&story), "the shown story scene answers");
        // A → B: another story scene is picked while the Library stays open; the pick's target is gone
        story.pick(Pick::Scene("story-28".into()));
        assert!(!target.matches(&story), "scene B is not the pick's scene: Use must not run");
        // back to A's representation: live again; a chapter close ends it for good
        story.pick(Pick::Scene("story-25".into()));
        story.pick(Pick::Representation("story-25-blocking".into()));
        assert!(target.matches(&story));
        story.close_chapter();
        assert!(!target.matches(&story), "the chapter left: the pick cannot attach anywhere");
        let other = deck_ui::story_editor::Story::default();
        assert!(!target.matches(&other), "no chapter open: no target");
    }

    /// the Story Inspector fixture: Cat Pope chapter 3 descended to a story scene with its origin representation
    /// selected (deck/ui story_editor tests' `vector_story`)
    fn story_fixture() -> deck_ui::story_editor::Story {
        use deck_ui::story_editor::{ChapterKey, Pick, Read, Story};
        let vectors: serde_json::Value = serde_json::from_str(include_str!("../../../server/tests/fixtures/story/story.json")).unwrap();
        let fixture = serde_json::json!({
            "toons": [{"id": "catpope", "title": {"en": "Cat Pope"}}],
            "details": {"catpope": {"seasons": [{"number": 1, "chapters": [{"number": 3}]}]}},
            "chapters": {"chapter:catpope:3": vectors["cases"][0]["chapter"]},
        });
        let mut story = Story::default();
        story.load_fixture(&fixture.to_string()).unwrap();
        let chapter = ChapterKey { toon: "catpope".into(), number: 3 };
        assert_eq!(story.pick(Pick::Toon("catpope".into())), Some(Read::Toon("catpope".into())));
        story.pick(Pick::Season(1));
        assert_eq!(story.pick(Pick::Chapter(chapter.clone())), Some(Read::Chapter(chapter)));
        story.pick(Pick::Scene("story-25".into()));
        story.pick(Pick::Representation("story-25-blocking".into()));
        story
    }

    #[test]
    fn a_dropped_file_fills_only_the_registered_picture_at_the_returned_path_and_waits_for_its_refresh() {
        let mut lib = Library::new(std::env::temp_dir().join(format!("deck-editor-landed-{}", std::process::id())));
        let text = serde_json::json!({ "cdn": "", "items": [
            { "id": "a1", "kind": "image", "path": "cat/sky.png" },
            { "id": "a2", "kind": "audio", "path": "cat/tone.wav" },
        ] })
        .to_string();
        lib.assets.take(answer(&text).unwrap(), &Context::default());
        assert_eq!(lib.registered_picture("cat/sky.png").as_deref(), Ok("cat/sky.png"));
        assert!(lib.registered_picture("cat/tone.wav").unwrap_err().contains("audio"));
        assert!(lib.registered_picture("cat/ghost.png").is_err());
        assert!(lib.registered_picture("cat/sky").is_err());
        lib.fresh = Some("cat/sky.png".into());
        assert!(lib.upload(std::path::Path::new("Z:/nowhere/other.png")).unwrap_err().contains("one upload"), "no second upload while the Library is asked again");
    }

    #[test]
    fn each_workspace_loads_its_kinds_into_the_one_browser() {
        let mut lib = Library::new(std::env::temp_dir().join(format!("deck-editor-library-{}", std::process::id())));
        let modules = of_modules(&[module("walk"), module("analog")]);
        let scene = Entry { address: "scene:nave".into(), label: "Nave".into(), detail: String::new(), kind: Kind::Scene, preview: Preview::Kind, made_for: Vec::new() };
        let mut all = modules.clone();
        all.push(scene);
        lib.set(Purpose::Module, all.clone());
        assert_eq!(lib.entries.iter().map(|e| e.address.as_str()).collect::<Vec<_>>(), ["module:walk", "module:analog"], "Module: only modules");
        lib.set(Purpose::Show, all);
        assert_eq!(lib.entries.iter().map(|e| e.address.as_str()).collect::<Vec<_>>(), ["scene:nave"]);
    }

    /// #578's list beside an empty rig is the library's "related" filter on the modules: on once for an empty character
    /// rig, by the descriptor's rule (a persona of a character it names counts)
    #[test]
    fn an_empty_character_rig_shows_the_modules_made_for_it() {
        let made = |id: &str, characters: &[&str]| crate::module::Entry { id: id.into(), factory: false, bundle_version: None, draft: false, latest: None, content: serde_json::json!({ "descriptor": { "name": id, "characters": characters, "ports": [{ "name": "out", "dir": "out", "type": "audio" }] } }) };
        let mut lib = Library::new(std::env::temp_dir().join(format!("deck-editor-related-{}", std::process::id())));
        lib.set(Purpose::Build, of_modules(&[made("wing", &["yellowmouse"]), made("torso", &["catpope"]), made("drone", &[])]));
        lib.browser.character = Some("yellowmouse.kid".into());
        lib.follow_rig("character.yellowmouse.kid", Some("yellowmouse.kid"), true);
        let shown: Vec<&str> = lib.browser.shown(&lib.entries).into_iter().map(|i| lib.entries[i].address.as_str()).collect();
        assert_eq!(shown, ["module:wing"]);
        lib.browser.filter.related = None;
        lib.follow_rig("character.yellowmouse.kid", Some("yellowmouse.kid"), true);
        assert_eq!(lib.browser.shown(&lib.entries).len(), 3, "the viewer's choice stays for the same rig");
        lib.follow_rig("character.catpope", Some("catpope"), false);
        assert_eq!(lib.browser.filter.related, None, "a rig with tracks: as the viewer set it");
    }

    /// the server's answer is the list (every kind, the same as the creator's); the workspace's own entries lend a
    /// module its wiring; a file's family by its path says what fits
    #[test]
    fn the_servers_library_is_the_list_and_the_workspace_lends_its_previews() {
        let mut lib = Library::new(std::env::temp_dir().join(format!("deck-editor-served-list-{}", std::process::id())));
        let page = serde_json::json!({ "library": 1, "version": "v", "toon": "cat", "place": "toon", "locale": "en", "total": 4, "next": null, "counts": {}, "entries": [
            { "address": "toon:cat", "type": "toon", "name": "Cat", "picture": null, "toons": ["cat"], "usedIn": 0, "updated": null },
            { "address": "module:walk", "type": "module", "name": "walk", "picture": null, "toons": [], "usedIn": 2, "updated": null },
            { "address": "image:cat/s1/c1/hills.webp", "kind": "image", "name": "hills", "picture": "https://cdn.example/cat/s1/c1/hills.thumb.webp", "toons": ["cat"], "usedIn": 1, "updated": null },
            { "address": "audio:cat/bells.128.mp3", "kind": "audio", "name": "bells", "picture": null, "toons": ["cat"], "usedIn": 0, "updated": null }
        ] });
        lib.served.entries = Some((deck_space::library::served::entries(&[deck_space::library::served::list(&page.to_string()).unwrap()]), None));
        lib.dirty = true;
        lib.set(Purpose::Scene, of_modules(&[module("walk"), module("analog")]));
        assert_eq!(lib.entries.iter().map(|e| e.address.as_str()).collect::<Vec<_>>(), ["toon:cat", "module:walk", "image:cat/s1/c1/hills.webp", "audio:cat/bells.128.mp3"], "the server's, not the workspace's");
        assert!(matches!(lib.entries[1].preview, Preview::Code { .. }), "the module's face lent by the workspace");
        assert_eq!(lib.entries[2].preview, Preview::Picture { url: "https://cdn.example/cat/s1/c1/hills.thumb.webp".into() }, "the server's picture");
        let text = serde_json::json!({ "cdn": "https://cdn.example", "items": [
            { "id": "a1", "kind": "image", "renditions": [{ "path": "cat/s1/c1/hills.webp" }, { "path": "cat/s1/c1/hills.2x.webp" }, { "path": "cat/s1/c1/hills.3x.webp" }] },
            { "id": "a2", "kind": "audio", "path": "cat/bells.128.mp3" },
        ] })
        .to_string();
        lib.assets.take(answer(&text).unwrap(), &Context::default());
        let (hills, bells) = (lib.entries[2].clone(), lib.entries[3].clone());
        assert_eq!(lib.family(&hills).map(|f| f.versions.len()), Some(3), "its family by its path");
        assert_eq!(lib.takes(&hills), Ok(()), "a picture fits a scene's layer");
        assert!(lib.takes(&bells).unwrap_err().starts_with("audio cannot be dropped on a scene"), "the family's refusal says why");
        assert!(lib.takes(&lib.entries[0].clone()).unwrap_err().contains("does nothing yet"), "a toon dropped: nothing yet");
        lib.served.entries = None;
        lib.dirty = true;
        lib.set(Purpose::Scene, of_modules(&[module("walk")]));
        assert_eq!(lib.entries.iter().map(|e| e.address.as_str()).collect::<Vec<_>>(), ["module:walk"], "no answer yet: the workspace's own");
    }

    #[test]
    fn a_dropped_file_lands_in_the_open_items_folder() {
        let mut lib = Library::new(std::env::temp_dir().join(format!("deck-editor-upload-{}", std::process::id())));
        let text = serde_json::json!({ "items": [{ "id": "a1", "kind": "image", "path": "cat/s1/c2/sky.webp" }] }).to_string();
        assert_eq!(lib.upload_target("x.png"), None, "no assets yet: nowhere");
        lib.assets.take(answer(&text).unwrap(), &Context::default());
        assert_eq!(lib.upload_target("Sun Set.PNG"), None, "nothing open and no toon: the person picks a folder");
        lib.set_context(rig_context("yellowmouse.kid", Some("cat")));
        assert_eq!(lib.upload_target("Sun Set.PNG").as_deref(), Some("characters/yellowmouse/sun-set.png"), "a rig: its character's folder");
        lib.set_context(scene_context("nave", &[], Vec::new(), Some("cat")));
        assert_eq!(lib.upload_target("bell.mp3").as_deref(), Some("cat/bell.mp3"), "a scene: its toon's folder");
        assert!(lib.upload(std::path::Path::new("Z:/nowhere/bell.mp3")).unwrap_err().contains("nowhere"), "an unreadable file says so");
        let fresh = serde_json::json!({ "items": [{ "id": "a1", "kind": "image", "path": "cat/s1/c2/sky.webp" }, { "id": "a2", "kind": "image", "renditions": [{ "path": "cat/sun.webp" }, { "path": "cat/sun.2x.webp" }] }] }).to_string();
        lib.fresh = Some("cat/sun.2x.webp".into());
        lib.assets.take(answer(&fresh).unwrap(), &lib.context.clone());
        lib.choose_fresh();
        assert_eq!(lib.browser.chosen, ["image:cat/sun.webp"], "the new file's card is chosen");
    }

    #[test]
    fn a_scene_hands_its_stage_media_and_a_rig_its_characters_folder_to_the_shelf() {
        let c = scene_context("nave", &[], vec!["cat/s1/c2/sky.webp".into()], Some("cat"));
        assert_eq!((c.open.as_deref(), c.toon.as_deref(), c.uses.len(), c.uses[0].item.as_str()), (Some("scene:nave"), Some("cat"), 1, "scene:nave"));
        assert_eq!(scene_context("nave", &["dog".into()], Vec::new(), Some("cat")).toon.as_deref(), Some("dog"), "the scene's own toon first");
        let r = rig_context("yellowmouse.kid", None);
        assert_eq!((r.open.as_deref(), r.by_home), (Some("character:yellowmouse"), true));
        let mut lib = Library::new(std::env::temp_dir().join(format!("deck-editor-context-{}", std::process::id())));
        let text = serde_json::json!({ "items": [{ "id": "a1", "kind": "image", "path": "cat/s1/c2/sky.webp" }] }).to_string();
        lib.set_context(c.clone());
        let before = lib.stamp;
        lib.set_context(c);
        assert_eq!(lib.stamp, before, "the same context: the view stays");
        lib.assets.take(answer(&text).unwrap(), &lib.context.clone());
        let shelf = lib.assets.shelf.as_ref().unwrap();
        assert_eq!(shelf.view(&deck_catalog::library::shelf::Query::default()).order, ["cat/s1/c2/sky"], "in use by the scene");
    }

    #[test]
    fn a_still_is_taken_once_what_plays_settled_and_kept_in_the_cache() {
        let dir = std::env::temp_dir().join(format!("deck-editor-stills-{}", std::process::id()));
        let mut lib = Library::new(dir.clone());
        assert!(!lib.playing(Some("module:walk".into()), 10));
        assert!(!lib.playing(Some("module:walk".into()), 10 + SETTLE - 1));
        assert!(lib.playing(Some("module:walk".into()), 10 + SETTLE), "settled: take it");
        lib.still(RgbaImage::from_pixel(800, 400, image::Rgba([200, 10, 10, 255])));
        assert!(!lib.playing(Some("module:walk".into()), 10 + SETTLE + 1), "taken once");
        let p = Preview::Still { key: "module:walk".into() };
        assert!(lib.pictures.get(&p).is_some());
        assert_eq!(lib.pictures.images[0].1.dimensions(), STILL);
        let mut again = Pictures::new(dir.join("stills"));
        again.want(&[Entry { address: "module:walk".into(), label: String::new(), detail: String::new(), kind: Kind::Module, preview: p.clone(), made_for: Vec::new() }]);
        // the reading thread's one answer, however long a loaded machine takes (only a hang runs into the minute)
        let (key, img) = again.rx.recv_timeout(std::time::Duration::from_secs(60)).expect("the cache read answers");
        assert!(img.is_some(), "the next start reads it from the cache");
        again.show(key, img.unwrap());
        assert!(again.get(&p).is_some());
        assert!(!lib.playing(Some("character:catpope".into()), 500), "something else plays: it settles first");
        std::fs::remove_dir_all(&dir).ok();
    }
}
