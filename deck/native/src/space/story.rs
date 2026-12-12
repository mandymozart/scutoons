//! The canvas chapter a deck hosts on its link (#1194): deck.toml's `story = "chapter:<toon>:<n>"` names it and `name`
//! is the deck its canvas events leave under (`deck:<name>/story:…`). Its newest draft comes from the API with the deck
//! token (`/entities/<key>?draft=1`, read with its member's rights) into the cache, else the cache's copy; deck-spores'
//! `story::far::Host` holds it on the link thread, so a far canvas event that arrives is heard by its listeners and what
//! their runs publish goes out to whoever asked. The rules are deck-spores'; this file only moves bytes, off the frame.
use std::path::{Path, PathBuf};

use super::link::Link;

/// the chapter this deck hosts, once its draft is loaded: what its listeners and runs made, to read
#[cfg(feature = "story")]
static HOSTED: std::sync::Mutex<Option<deck_spores::results::story::far::Hosted>> = std::sync::Mutex::new(None);

/// The chapter this deck hosts as it is now (None: none, or its draft is not loaded yet).
#[cfg(feature = "story")]
pub fn hosted() -> Option<serde_json::Value> {
    HOSTED.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|hosted| hosted.doc())
}

/// What a deck hosts: the chapter's address, this deck's name, where the draft comes from and is kept.
#[cfg_attr(not(feature = "story"), allow(dead_code))]
pub struct Story {
    key: String,
    deck: String,
    api: String,
    cache: PathBuf,
}

/// deck.toml's `story`: the canvas chapter this deck hosts (absent or blank: none)
#[derive(serde::Deserialize, Default)]
struct Keys {
    #[serde(default)]
    story: Option<String>,
}

impl Story {
    /// The chapter deck.toml names, on `api` with its cache (`--cache`, else the API's own); None without `story`, without
    /// a deck `name` (no other deck could address its events) or in a build without the feature.
    pub fn wanted(api: &str, cache: Option<&Path>) -> Option<Story> {
        let file = crate::live::config::deck_toml();
        let text = std::fs::read_to_string(&file).ok()?;
        let key = toml::from_str::<Keys>(&text).ok()?.story.filter(|s| !s.trim().is_empty())?;
        Self::of(&key, crate::live::config::Settings::read(&file).name, api, cache.map_or_else(|| crate::cache::for_api(api), Path::to_path_buf))
    }

    fn of(key: &str, deck: Option<String>, api: &str, cache: PathBuf) -> Option<Story> {
        if chapter_file(key).is_none() {
            tracing::warn!("story: deck.toml's `story = \"{key}\"` is no chapter address (chapter:<toon>:<number>)");
            return None;
        }
        let Some(deck) = deck.filter(|d| !d.trim().is_empty()) else {
            tracing::warn!("story: deck.toml names this deck not (`name = …`), so it hosts no chapter: no other deck could address its events");
            return None;
        };
        if !cfg!(feature = "story") {
            tracing::warn!("story: this build carries no `story` feature, so it hosts no chapter");
            return None;
        }
        Some(Story { key: key.to_string(), deck, api: api.to_string(), cache })
    }

    /// where the draft is kept: `<cache>/stories/<toon>-<n>.json`
    #[cfg(feature = "story")]
    fn cached(&self) -> PathBuf {
        self.cache.join("stories").join(chapter_file(&self.key).unwrap_or_default())
    }

    /// Load the draft on a thread of its own and hand the chapter to `link` once it is there (a deck without a network
    /// and without a cached copy hosts nothing and says so).
    #[cfg(feature = "story")]
    pub fn host(self, link: &Link) {
        let give = link.chapter_later();
        let spawned = std::thread::Builder::new().name("story".into()).spawn(move || match self.load() {
            Ok(doc) => {
                let (host, hosted) = deck_spores::results::story::far::Host::new(&self.deck, &self.key, doc);
                tracing::info!("story: {} hosted as deck {}", self.key, self.deck);
                *HOSTED.lock().unwrap_or_else(|e| e.into_inner()) = Some(hosted);
                give(Box::new(host));
            }
            Err(why) => tracing::warn!("story: {} not hosted: {why}", self.key),
        });
        if let Err(why) = spawned {
            tracing::warn!("story: no thread for the chapter: {why}");
        }
    }

    #[cfg(not(feature = "story"))]
    pub fn host(self, _: &Link) {}

    /// the newest draft from the API (kept in the cache), else the cached copy
    #[cfg(feature = "story")]
    fn load(&self) -> Result<serde_json::Value, String> {
        let url = format!("{}/entities/{}?draft=1", self.api.trim_end_matches('/'), self.key);
        let agent = ureq::AgentBuilder::new().timeout_connect(std::time::Duration::from_secs(5)).timeout(std::time::Duration::from_secs(60)).build();
        let mut req = agent.get(&url);
        if let Some(token) = deck_link::TokenSource::from_env().get() {
            req = req.set("Authorization", &format!("Bearer {token}"));
        }
        let fetched = req.call().map_err(|e| format!("{url}: {e}")).and_then(|r| r.into_string().map_err(|e| format!("{url}: {e}")));
        let cached = self.cached();
        match fetched {
            Ok(text) => {
                let doc = chapter_doc(&text).map_err(|e| format!("{url}: {e}"))?;
                if let Err(why) = keep(&cached, text.as_bytes()) {
                    tracing::warn!("story: {} not kept: {why}", cached.display());
                }
                Ok(doc)
            }
            Err(why) => {
                let text = std::fs::read_to_string(&cached).map_err(|_| format!("{why} – and no cached copy at {}", cached.display()))?;
                tracing::warn!("story: {why} – the cached chapter plays");
                chapter_doc(&text)
            }
        }
    }
}

/// `chapter:<toon>:<n>` → `<toon>-<n>.json`: a toon of letters, digits, `-` and `_`, a number
fn chapter_file(key: &str) -> Option<String> {
    let (toon, n) = key.strip_prefix("chapter:")?.rsplit_once(':')?;
    let toon_ok = !toon.is_empty() && toon.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (toon_ok && n.parse::<u32>().is_ok()).then(|| format!("{toon}-{n}.json"))
}

/// a chapter document: a JSON object with its story scenes
#[cfg(feature = "story")]
fn chapter_doc(text: &str) -> Result<serde_json::Value, String> {
    let doc: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("not a chapter: {e}"))?;
    doc.get("scenes").and_then(serde_json::Value::as_array).ok_or("not a chapter: no story scenes")?;
    Ok(doc)
}

#[cfg(feature = "story")]
fn keep(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.part");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chapter_address_names_its_cache_file_and_anything_else_is_refused() {
        assert_eq!(chapter_file("chapter:catpope:3").as_deref(), Some("catpope-3.json"));
        assert_eq!(chapter_file("chapter:cat_pope-2:12").as_deref(), Some("cat_pope-2-12.json"));
        for wrong in ["catpope:3", "chapter:catpope", "chapter::3", "chapter:cat/../pope:3", "chapter:catpope:three"] {
            assert_eq!(chapter_file(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_deck_without_a_name_hosts_no_chapter() {
        assert!(Story::of("chapter:catpope:3", None, "http://127.0.0.1:1/api", PathBuf::from(".")).is_none());
        assert!(Story::of("chapter:catpope:3", Some(" ".into()), "http://127.0.0.1:1/api", PathBuf::from(".")).is_none());
        assert!(Story::of("catpope", Some("left".into()), "http://127.0.0.1:1/api", PathBuf::from(".")).is_none());
        assert_eq!(Story::of("chapter:catpope:3", Some("left".into()), "http://127.0.0.1:1/api", PathBuf::from(".")).is_some(), cfg!(feature = "story"));
    }
}
