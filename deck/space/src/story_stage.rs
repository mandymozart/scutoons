//! Story's drafted scene and its camera preview, shared by both editor hosts.
use crate::published::{self, SceneRef};
use crate::push::Content;
use crate::rig::content::SceneRigs;
use crate::scene_document::SceneDocument;
use crate::{scene_based, scene_resolve};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[cfg(not(target_arch = "wasm32"))]
mod clip;
#[cfg(not(target_arch = "wasm32"))]
mod keys;
#[cfg(not(target_arch = "wasm32"))]
mod review;
#[cfg(not(target_arch = "wasm32"))]
mod way_in;
mod render;
#[cfg(test)]
mod tests;
pub use render::{Files, Frame, Picture, Still, Target};
#[cfg(not(target_arch = "wasm32"))]
pub use render::{CompareView, PlayheadTime};
#[cfg(not(target_arch = "wasm32"))]
pub use clip::{Clip, Cut, Device as ClipDevice, FPS_MAX};

#[derive(Default)]
pub struct Stage {
    replies: BTreeMap<String, Result<Value, String>>,
    asked: BTreeSet<String>,
    /// counts the rows' changes
    #[cfg(not(target_arch = "wasm32"))]
    revision: u64,
    /// rows edited here whose save builds the shown scene again
    #[cfg(not(target_arch = "wasm32"))]
    rebuild: BTreeSet<String>,
    fixture: Option<Fixture>,
    selected: Option<String>,
    frame: Option<Result<Box<Frame>, String>>,
    #[cfg(not(target_arch = "wasm32"))]
    prepared: Option<(String, Result<Box<Frame>, String>)>,
    #[cfg(not(target_arch = "wasm32"))]
    compared: render::Compared,
}

#[derive(Deserialize)]
struct Fixture {
    #[serde(default)]
    scenes: BTreeMap<String, Value>,
    #[serde(default, rename = "sceneContent")]
    content: BTreeMap<String, Value>,
}

fn scene_frame(
    id: String,
    scene: crate::scene::Scene,
    content: Content,
    doc: SceneDocument,
    cast: &[scene_resolve::Member],
) -> Result<Box<Frame>, Waiting> {
    let open = render::open_holders(&doc, cast);
    let frame = Frame::new(id, scene, content, open).map_err(Waiting::Error)?;
    #[cfg(not(target_arch = "wasm32"))]
    let frame = frame.with_curves(doc.curves);
    Ok(Box::new(frame))
}

impl Stage {
    pub fn is_selected(&self, reference: Option<&str>) -> bool {
        self.selected.as_deref() == reference
    }

    pub fn load_fixture(&mut self, text: &str) -> Result<(), String> {
        let fixture = serde_json::from_str(text).map_err(|why| why.to_string())?;
        *self = Self {
            fixture: Some(fixture),
            ..Self::default()
        };
        Ok(())
    }

    pub fn answer(&mut self, path: String, result: Result<Value, String>) {
        self.asked.remove(&path);
        self.replies.insert(path, result);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.revision += 1;
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn refresh_draft(&mut self, id: &str, reply: Value) {
        self.keep_draft(id, reply);
        self.frame = None;
    }

    /// a row saved here: the shown scene has its curves already (`sync_keys`) and is built again only for more than those
    #[cfg(not(target_arch = "wasm32"))]
    pub fn keep_draft(&mut self, id: &str, reply: Value) {
        if let Some(fixture) = &mut self.fixture {
            fixture.scenes.insert(format!("scene:{id}"), reply["content"].clone());
        }
        self.answer(format!("/scenes/{id}?draft=1"), Ok(reply));
        self.compared = Default::default();
        self.prepared = None;
        if self.rebuild.remove(id) {
            self.frame = None;
        }
    }

    pub fn prepare(&mut self, reference: Option<&str>) -> Option<String> {
        if !self.is_selected(reference) {
            self.selected = reference.map(str::to_string);
            self.frame = None;
            #[cfg(not(target_arch = "wasm32"))]
            if self.prepared.as_ref().is_some_and(|(id, _)| Some(id.as_str()) == reference) {
                self.frame = self.prepared.take().map(|(_, frame)| frame);
            }
        }
        let reference = reference?;
        if self.frame.is_some() {
            return None;
        }
        match self.prepare_scene(reference) {
            Ok(frame) => self.frame = Some(Ok(frame)),
            Err(Waiting::Error(why)) => self.frame = Some(Err(why)),
            Err(Waiting::Read(path)) if self.asked.insert(path.clone()) => return Some(path),
            Err(Waiting::Read(_)) => {}
        }
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn prefetch(&mut self, reference: &str) -> Option<String> {
        if self.is_selected(Some(reference))
            || self.prepared.as_ref().is_some_and(|(id, _)| id == reference)
        {
            return None;
        }
        let frame = match self.prepare_scene(reference) {
            Ok(frame) => Ok(frame),
            Err(Waiting::Error(why)) => Err(why),
            Err(Waiting::Read(path)) => return self.asked.insert(path.clone()).then_some(path),
        };
        self.prepared = Some((reference.into(), frame));
        None
    }

    pub fn frame(&mut self) -> Option<&mut Frame> {
        self.frame.as_mut()?.as_mut().ok().map(|frame| &mut **frame)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn rendered_look(&self) -> Option<crate::story::Look> {
        self.frame.as_ref()?.as_ref().ok()?.rendered_look()
    }

    pub fn rendered_shot(&self) -> Option<&str> {
        self.frame.as_ref()?.as_ref().ok()?.rendered_shot.as_deref()
    }

    pub fn cameras(&self) -> &[String] {
        self.frame
            .as_ref()
            .and_then(|frame| frame.as_ref().ok())
            .map_or(&[], |frame| frame.cameras())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn curves(&self) -> Option<(&str, &BTreeMap<String, deck_core::curve::Curve>)> {
        Some((self.selected.as_deref()?, &self.frame.as_ref()?.as_ref().ok()?.curves))
    }

    pub fn status(&self) -> Option<&str> {
        self.selected.as_ref()?;
        match &self.frame {
            #[cfg(not(target_arch = "wasm32"))]
            Some(Ok(frame)) => frame.error(),
            #[cfg(target_arch = "wasm32")]
            Some(Ok(_)) => None,
            Some(Err(why)) => Some(why),
            None => Some("Loading sceneâ€¦"),
        }
    }

    fn prepare_scene(&self, reference: &str) -> Result<Box<Frame>, Waiting> {
        let root = scene_ref(reference)?;
        let doc = self.resolved(&root, &|_| None)?.doc;
        let fillers = BTreeMap::new();
        let first = scene_resolve::resolve(
            &doc,
            &fillers,
            true,
            &scene_resolve::no_rigs,
            &scene_resolve::no_sets,
        )
        .map_err(|why| Waiting::Error(why.join("\n")))?;
        let Some(path) = published::content_path(&doc, first.location.as_deref(), &first.cast) else {
            return scene_frame(root.id, first.scene, Content::default(), doc, &first.cast);
        };
        let scene_content = if let Some(fixture) = &self.fixture {
            fixture.content.get(&path).cloned().unwrap_or_default()
        } else {
            match self.reply(&path) {
                Ok(content) => content.clone(),
                Err(Waiting::Error(_)) => Value::Null,
                Err(need) => return Err(need),
            }
        };
        let rigs: SceneRigs = serde_json::from_value(scene_content.clone()).unwrap_or_default();
        let content: Content = serde_json::from_value(scene_content).unwrap_or_default();
        let resolved = scene_resolve::resolve(
            &doc,
            &fillers,
            true,
            &|id, version| rigs.played(id, version),
            &|id| content.set_of(id),
        )
        .map_err(|why| Waiting::Error(why.join("\n")))?;
        scene_frame(root.id, resolved.scene, content, doc, &resolved.cast)
    }

    /// The scene over its bases; `draft` gives a row's newer draft than the one read here.
    fn resolved<'a>(&'a self, root: &SceneRef, draft: &dyn Fn(&str) -> Option<&'a Value>) -> Result<scene_based::Resolved, Waiting> {
        let mut rows = HashMap::new();
        let mut next = vec![root.clone()];
        while let Some(r) = next.pop() {
            if rows.contains_key(&r) {
                continue;
            }
            let doc = match self.document(&r, draft) {
                Ok(doc) => doc,
                // Some scenes refer to a base version that the API no longer serves.
                Err(Waiting::Error(_)) if r.version.is_some() && r != *root => {
                    rows.insert(r, None);
                    continue;
                }
                Err(waiting) => return Err(waiting),
            };
            if let Some(based) = scene_based::inherited_base(&doc) {
                let base = scene_ref(&format!("scene:{}", based.on))?;
                if let Some(version) = based.seen {
                    next.push(SceneRef {
                        version: Some(version),
                        ..base.clone()
                    });
                }
                next.push(base);
            }
            rows.insert(r, Some(doc));
        }
        let get = |id: &str, version| {
            rows.get(&SceneRef {
                id: id.into(),
                version,
            })
            .and_then(Clone::clone)
        };
        let doc = get(&root.id, root.version)
            .ok_or_else(|| Waiting::Error(format!("{root}: scene not found")))?;
        scene_based::resolve_with(&doc, &|id| get(id, None), &|id, version| {
            get(id, Some(version))
        })
        .map_err(|why| Waiting::Error(why.join("\n")))
    }

    fn document<'a>(&'a self, r: &SceneRef, draft: &dyn Fn(&str) -> Option<&'a Value>) -> Result<SceneDocument, Waiting> {
        let value = if let Some(value) = r.version.is_none().then(|| draft(&r.id)).flatten() {
            value
        } else if let Some(fixture) = &self.fixture {
            let value = fixture
                .scenes
                .get(&r.to_string())
                .ok_or_else(|| Waiting::Error(format!("{r}: scene is absent from the fixture")))?;
            value
        } else if r.version.is_some() {
            &self.reply(&r.path())?["scene"]
        } else {
            &self.reply(&r.draft_path())?["content"]
        };
        let doc = SceneDocument::from_value(value.clone())
            .map_err(|why| Waiting::Error(format!("{r}: {why:#}")))?;
        if doc.id != r.id
            || r.version
                .is_some_and(|version| doc.version != Some(version))
        {
            return Err(Waiting::Error(format!(
                "{r}: the scene response has a different identity"
            )));
        }
        Ok(doc)
    }

    fn reply(&self, path: &str) -> Result<&Value, Waiting> {
        self.replies
            .get(path)
            .ok_or_else(|| Waiting::Read(path.into()))?
            .as_ref()
            .map_err(|why| Waiting::Error(why.clone()))
    }
}

enum Waiting {
    Read(String),
    Error(String),
}

fn scene_ref(reference: &str) -> Result<SceneRef, Waiting> {
    SceneRef::parse(reference)
        .unwrap_or_else(|| Err(format!("{reference}: expected a scene address")))
        .map_err(Waiting::Error)
}
