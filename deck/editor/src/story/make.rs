//! Story's plus on a picked scene: the base as the server has it now, the core's new row saved as a first version, then
//! the chapter's draft that names it (deck-ui story_editor/make.rs keeps the order).
use super::Native;
use crate::show::api::{Api, Refusal};
use deck_space::scene_document::SceneDocument;
use deck_space::story_derive::{derive_scene, free_representation, scene_row_id};
use deck_ui::story_editor::{MadeScene, MakeScene};
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[cfg(test)]
mod tests;

const MESSAGE: &str = "Made from a story scene";
/// ids tried before giving up: each taken one costs a request
const TRIES: u32 = 20;

type Made = Result<MadeScene, (Box<MakeScene>, String)>;
pub(super) type Reply = (MakeScene, Receiver<Made>);

impl Native {
    pub(super) fn poll_make(&mut self, base: &str) {
        if let Some((make, receive)) = &self.making {
            let result = match receive.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err((Box::new(make.clone()), "Making the scene was interrupted".into()))),
            };
            if let Some(result) = result {
                self.making = None;
                self.made(result);
            }
        }
        if let Some((make, chapter)) = self.story.take_make() {
            if self.fixture {
                let result = self.make_in_fixture(make, &chapter);
                self.made(result);
            } else {
                let api = Api::new(base.into());
                let (send, receive) = mpsc::channel();
                let job = make.clone();
                std::thread::spawn(move || {
                    let read = |id: &str| api.scene_draft(id)?.map(|d| Ok((d.content, d.version.ok_or("Scene draft has no version ID")?))).transpose();
                    let _ = send.send(save_row(job, &chapter, read, |id, row, held| api.save_scene(id, row, held, MESSAGE)));
                });
                self.making = Some((make, receive));
            }
        }
        self.story.place_made(|chapter, made| {
            let base = SceneDocument::from_value(made.base.clone()).map_err(|why| format!("{why:#}"))?;
            let rep = free_representation(chapter, &made.make.story_scene);
            let derived = derive_scene(chapter, &made.make.story_scene, &made.make.from, &rep, &made.scene, &base)?;
            Ok((derived.chapter, rep))
        });
    }

    /// the base the row was made on is what the stage shows under it
    fn made(&mut self, result: Made) {
        if let Ok(made) = &result {
            if self.story.receive_scene_draft(&made.make.base, made.base.clone(), made.base_version) == Ok(true) {
                self.stage.reload_scene(&made.make.base, made.base.clone(), made.base_version);
            }
        }
        self.story.finish_make(result);
    }

    fn make_in_fixture(&mut self, make: MakeScene, chapter: &Value) -> Made {
        let mut saved = None;
        let made = save_row(
            make,
            chapter,
            |id| Ok(self.story.fixture_scene(id).map(|doc| (doc.clone(), 0))),
            |id, row, _| {
                if self.story.fixture_scene(id).is_some() {
                    return Err(Refusal::Conflict { theirs: None, words: format!("scene:{id} is taken") });
                }
                saved = Some((id.to_string(), row.clone()));
                Ok(0)
            },
        );
        if let Some((id, row)) = saved {
            self.story.save_fixture_scene(&id, row.clone());
            self.stage.reload_scene(&id, row, 0);
        }
        made
    }
}

/// The new row as the first version of an id nobody has. A row an earlier try may have left without an answer is taken up
/// again when it is still as it was made.
fn save_row(
    mut make: MakeScene,
    chapter: &Value,
    read: impl Fn(&str) -> Result<Option<(Value, u64)>, String>,
    mut save: impl FnMut(&str, &Value, Option<u64>) -> Result<u64, Refusal>,
) -> Made {
    let tried = make.tried.clone();
    let result = (|| {
        let (content, base_version) = read(&make.base)?.ok_or_else(|| format!("scene:{}: scene not found", make.base))?;
        let base = SceneDocument::from_value(content.clone()).map_err(|why| format!("scene:{}: {why:#}", make.base))?;
        let rep = free_representation(chapter, &make.story_scene);
        let new = (1..=TRIES).map(|n| scene_row_id(&make.chapter.toon, make.chapter.number, &make.story_scene, n));
        for id in tried.iter().cloned().chain(new) {
            let row = derive_scene(chapter, &make.story_scene, &make.from, &rep, &id, &base)?.scene;
            let held = match (tried.as_ref() == Some(&id)).then(|| read(&id)).transpose()?.flatten() {
                Some((doc, version)) if as_made(&doc, &row) => Some(version),
                _ => None,
            };
            let body: Value = row.to_json().map_err(|why| why.to_string()).and_then(|text| serde_json::from_str(&text).map_err(|why| why.to_string()))?;
            match save(&id, &body, held) {
                Ok(_) => return Ok((id, content, base_version)),
                Err(Refusal::Conflict { .. }) => make.tried = None,
                Err(why) => {
                    make.tried = Some(id);
                    return Err(why.to_string());
                }
            }
        }
        Err(format!("no free scene id for {}", make.story_scene))
    })();
    match result {
        Ok((scene, base, base_version)) => Ok(MadeScene { make, scene, base, base_version }),
        Err(why) => Err((Box::new(make), why)),
    }
}

/// whether `doc` is `row` as it was saved: only the server's number and the base's version it saw may differ
fn as_made(doc: &Value, row: &SceneDocument) -> bool {
    let Ok(mut doc) = SceneDocument::from_value(doc.clone()) else { return false };
    doc.version = None;
    if let (Some(doc), Some(row)) = (&mut doc.based, &row.based) {
        doc.seen = row.seen;
    }
    doc == *row
}
