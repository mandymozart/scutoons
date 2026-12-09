//! Native byte source for the open scene. Existing synced media are read first.
//! Uncached part files and cast models come from the open Library, on the renderer's loader threads.
use deck_space::cast::{Picture, MEDIA};
use deck_space::scene_parts::ScenePart;
use deck_space::space::{figure, portrait};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct Files {
    local: PathBuf,
    library: deck_native::library::Library,
    paths: HashSet<String>,
    /// a character → its model's CDN path, for a cast member whose model is not in the cache
    models: HashMap<String, String>,
}

impl Files {
    fn bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        if !self.paths.contains(path) || self.library.cdn.is_empty() {
            return Err(format!("{path}: missing from the scene cache"));
        }
        if let Some((folder, rest)) = path.split_once('/') {
            let file = self.library.file(folder, rest).map_err(|e| format!("{e:#}"))?;
            return std::fs::read(file).map_err(|e| e.to_string());
        }
        crate::media::fetch(path, &self.library.cdn)
    }
}

struct Source(Arc<Files>);

impl figure::Source for Source {
    fn load(&self, name: &str) -> Result<Vec<u8>, String> {
        figure::LocalDir(self.0.local.clone()).load(name).or_else(|missing| match self.0.models.get(name) {
            Some(path) => self.0.bytes(path),
            None => Err(missing),
        })
    }
    fn idle(&self, name: &str) -> Option<Vec<u8>> {
        figure::LocalDir(self.0.local.clone()).idle(name)
    }
    fn body(&self, path: &str) -> Result<Vec<u8>, String> {
        figure::LocalDir(self.0.local.clone()).body(path).or_else(|_| self.0.bytes(path))
    }
}

impl portrait::Source for Source {
    fn load(&self, picture: &Picture) -> Result<image::RgbaImage, String> {
        if picture.kind != MEDIA || !self.0.paths.contains(&picture.id) {
            return portrait::LocalDir(self.0.local.clone()).load(picture);
        }
        let bytes = self.bytes(picture)?;
        image::load_from_memory(&bytes).map(|p| p.to_rgba8()).map_err(|e| format!("{}: {e}", picture.id))
    }
    fn bytes(&self, picture: &Picture) -> Result<Vec<u8>, String> {
        portrait::LocalDir(self.0.local.clone()).bytes(picture).or_else(|e| {
            if picture.kind == MEDIA { self.0.bytes(&picture.id) } else { Err(e) }
        })
    }
}

pub fn loaders(cache: &Path, cdn: &str, parts: &[ScenePart]) -> (portrait::Portraits, figure::Figures) {
    let paths = parts.iter().filter_map(|p| p.content.file().map(str::to_owned)).collect();
    sources(cache, cdn, paths, HashMap::new())
}

/// the Story stage's: the shown scene's part files and its cast's models
pub fn loaders_for(cache: &Path, cdn: &str, shown: &deck_space::story_stage::Files) -> (portrait::Portraits, figure::Figures) {
    let paths = shown.parts.iter().chain(shown.models.iter().map(|(_, path)| path)).cloned().collect();
    sources(cache, cdn, paths, shown.models.iter().cloned().collect())
}

fn sources(cache: &Path, cdn: &str, paths: HashSet<String>, models: HashMap<String, String>) -> (portrait::Portraits, figure::Figures) {
    let files = Arc::new(Files {
        local: cache.join("portraits"),
        library: deck_native::library::Library { api: String::new(), cdn: cdn.into(), cache: cache.into() },
        paths,
        models,
    });
    (portrait::Portraits::new(Box::new(Source(files.clone()))), figure::Figures::new(Box::new(Source(files))))
}
