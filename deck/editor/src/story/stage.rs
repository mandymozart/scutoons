use super::Native;
use crate::{show::api, ui::Ui, App};
use deck_kit::base::draw::Rect;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::floats::Floats;
use deck_space::story_stage::{Stage, Target};
use deck_ui::story_editor::{
    self as view, StageHits, StageLayout, StagePicture, StageRequest, Story,
};
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};

const SCENE: &str = "story-scene";
const CAMERA: &str = "story-camera";

pub(crate) struct Paint<'a> {
    pub pointer: (f32, f32),
    pub api: &'a str,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub scale: f32,
}

type SceneRead = (String, Receiver<Result<Value, String>>);
type Saving = Receiver<Result<u64, (String, bool)>>;

#[derive(Default)]
pub(super) struct NativeStage {
    pub(super) scene: Stage,
    pub(super) hits: StageHits,
    reads: Vec<SceneRead>,
    save: Option<Saving>,
}

impl NativeStage {
    fn poll(&mut self, story: &mut Story) {
        self.reads.retain(|(path, receive)| {
            let reply = match receive.try_recv() {
                Ok(reply) => reply,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err("Scene read was interrupted".into()),
            };
            if let (Ok(reply), Some(id)) = (&reply, path.strip_prefix("/scenes/").and_then(|path| path.strip_suffix("?draft=1"))) {
                if let Some(version) = reply.pointer("/version/id").and_then(Value::as_u64) {
                    match story.receive_scene_draft(id, reply["content"].clone(), version) {
                        Ok(true) => {}
                        Ok(false) => return false,
                        Err(why) => {
                            story.status = Some(why.clone());
                            self.scene.answer(path.clone(), Err(why));
                            return false;
                        }
                    }
                }
            }
            self.scene.answer(path.clone(), reply);
            false
        });
        if let Some(receive) = &self.save {
            let result = match receive.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    Err(("Camera save was interrupted".into(), false))
                }
            };
            self.save = None;
            story.finish_camera_save(result);
        }
    }

    pub(super) fn reload_scene(&mut self, id: &str, content: Value, version: u64) {
        self.scene.refresh_draft(id, serde_json::json!({ "content": content, "version": { "id": version } }));
    }

    pub(super) fn draw(
        &mut self,
        story: &mut Story,
        d: &mut Ui,
        t: &Tokens,
        area: Rect,
        panels: &Floats,
        paint: Paint<'_>,
    ) {
        self.poll(story);
        self.hits.clear();
        if let Some(path) = self.scene.prepare(story.stage_scene()) {
            let api = api::Api::new(paint.api.into());
            let request = path.clone();
            let (send, receive) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = send.send(api.read_story_scene(&request));
            });
            self.reads.push((path, receive));
        }
        story.receive_stage_curves(self.scene.curves());
        let Some(layout) = story
            .stage_scene()
            .and_then(|_| StageLayout::new(t, area, panels))
        else {
            story.draw_stage(d, t, area);
            return;
        };
        let mut marks = Vec::new();
        if let Some(frame) = self.scene.frame() {
            let cache = crate::cache_dir();
            let [r, g, b, _] = t.color.stage;
            let mut target = Target {
                device: paint.device,
                queue: paint.queue,
                encoder: paint.encoder,
                scale: paint.scale,
                ground: [r, g, b],
                sets: &cache.join("sets"),
            };
            let picture = frame.draw(&mut target, layout, story.through(), || {
                let (portraits, _, figures) =
                    deck_native::space::figures::local(&cache.join("portraits"));
                (portraits, figures)
            });
            let put = |d: &mut Ui, id, rect: Rect, (texture, fresh)| {
                d.set_card(paint.device, id, texture, fresh);
                d.card(id, rect.x, rect.y, rect.w, rect.h);
            };
            put(d, SCENE, layout.scene, picture.overview);
            if let Some(camera) = picture.camera {
                put(d, CAMERA, layout.camera, camera);
            }
            marks = picture.marks;
        }
        let picture = StagePicture {
            cameras: self.scene.cameras(),
            marks: &marks,
            error: self.scene.status(),
        };
        story.draw_scene_stage(d, t, layout, picture, paint.pointer, &mut self.hits);
    }
}

impl Native {
    fn stage_press(&mut self, x: f32, y: f32, base: &str) -> bool {
        if !self.stage.scene.is_selected(self.story.stage_scene()) {
            return false;
        }
        let Some(action) = view::stage_hit(&self.stage.hits, x, y) else {
            return false;
        };
        match self.story.stage_action(action, self.stage.scene.cameras()) {
            Some(StageRequest::Read(request)) => self.request(request, &api::Api::new(base.into())),
            Some(StageRequest::Save(_)) if self.fixture => self.story.finish_fixture_save(),
            Some(StageRequest::Save(save)) => {
                let api = api::Api::new(base.into());
                let (send, receive) = mpsc::channel();
                std::thread::spawn(move || {
                    let result = api
                        .save_draft(
                            &save.chapter.address(),
                            &save.content,
                            Some(save.base),
                            view::SAVE_CAMERA_MESSAGE,
                        )
                        .map_err(|why| match why {
                            api::Refusal::Conflict { .. } => ("A newer chapter was saved".into(), true),
                            other => (other.to_string(), false),
                        });
                    let _ = send.send(result);
                });
                self.stage.save = Some(receive);
            }
            None => {}
        }
        true
    }
}

impl App {
    pub(super) fn story_stage_press(&mut self, x: f32, y: f32) -> bool {
        self.story_editor.stage_press(x, y, &self.args.api)
    }
}
