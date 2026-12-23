use super::Native;
use crate::{show::api, ui::Ui, App};
use deck_kit::base::draw::Rect;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::floats::Floats;
use deck_space::story_stage::{PlayheadTime, Stage, Target};
use deck_ui::story_editor::{
    self as view, AnimaticFrame, StageHits, StageLayout, StagePicture, StageRequest, Story, Through,
};
use serde_json::Value;
use std::sync::mpsc::{self, Receiver, TryRecvError};

mod compare;
mod render;
mod still;

const CAMERA: &str = "story-camera";

pub(crate) struct Paint<'a> {
    pub pointer: (f32, f32),
    pub api: &'a str,
    /// the Library's CDN: the shown scene's model files that are not in the cache come from there
    pub cdn: &'a str,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub scale: f32,
    pub clock_seconds: f64,
    pub volume: f32,
    pub live: bool,
    pub dark: bool,
    /// the Library pick of a Story piece is open: the panel is shown and takes the room
    pub picking: bool,
    pub time: f32,
    /// where a file of this name goes in the Library (the open item's folder), for Frame's still
    pub upload_to: &'a dyn Fn(&str) -> Option<String>,
}

type SceneRead = (String, Receiver<Result<Value, String>>);
type Saving = Receiver<Result<u64, (String, bool)>>;

#[derive(Default)]
pub(super) struct NativeStage {
    pub(super) scene: Stage,
    pub(super) hits: StageHits,
    animatic: bool,
    pub(super) look_hits: StageHits,
    reads: Vec<SceneRead>,
    save: Option<Saving>,
    stills: compare::Stills,
    frame_still: still::Job,
    render: render::Job,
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
            if let Ok(version) = &result {
                crate::autosave::remember(*version);
            }
            story.finish_camera_save(result);
        }
    }

    pub(super) fn reload_scene(&mut self, id: &str, content: Value, version: u64) {
        self.scene.refresh_draft(id, serde_json::json!({ "content": content, "version": { "id": version } }));
    }

    fn request(&mut self, path: String, base: &str) {
        let api = api::Api::new(base.into());
        let request = path.clone();
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(api.read_story_scene(&request));
        });
        self.reads.push((path, receive));
    }

    pub(super) fn draw(
        &mut self,
        story: &mut Story,
        d: &mut Ui,
        t: &Tokens,
        (area, backdrop, panels): (Rect, Rect, &Floats),
        mut paint: Paint<'_>,
        animatic: Option<&AnimaticFrame>,
    ) {
        self.poll(story);
        self.frame_still.step(story, t, &mut paint);
        self.render.step(story, t, &mut paint);
        self.hits.clear();
        self.animatic = animatic.is_some();
        let shown = stage_reference(story);
        let reference = animatic.map_or(shown.as_deref(), |frame| frame.reference.as_deref());
        if let Some(path) = self.scene.prepare(reference) {
            self.request(path, paint.api);
        }
        if let Some(path) = animatic.and_then(|frame| frame.next_reference.as_deref())
            .and_then(|next| self.scene.prefetch(next))
        {
            self.request(path, paint.api);
        }
        let has_scene = reference.is_some();
        story.receive_stage_curves(self.scene.curves());
        let room = StageLayout::new(t, backdrop, area, panels);
        if self.draw_compare(story, d, t, room, &mut paint, animatic) {
            return;
        }
        let Some(layout) = room.filter(|_| has_scene) else {
            story.draw_stage(d, t, area);
            if let Some(room) = room {
                story.draw_compare_button(d, t, room, animatic, paint.pointer, &mut self.hits);
            }
            return;
        };
        let (mut marks, mut floor, mut open) = (Vec::new(), Vec::new(), Vec::new());
        let through = animatic.map_or_else(|| story.through(), |frame| {
            frame.camera.as_deref().map_or(Through::Unassigned, Through::Shot)
        });
        if let Some(frame) = self.scene.frame() {
            let cache = crate::cache_dir();
            frame.set_playhead(playhead(animatic));
            frame.set_way_in(animatic.and_then(|frame| frame.way_from.clone()));
            let cdn = paint.cdn;
            let picture = frame.draw(&mut target(&mut paint, t, &cache.join("sets")), (Some(layout.scene), layout.camera), through, &story.stage_look(), |files| {
                crate::part_files::loaders_for(&cache, cdn, files)
            });
            // the same mechanism as the Scene workspace: the stage texture under the whole window,
            // with the bar, timeline and floating panels in the UI layer over it
            if let Some((texture, _)) = picture.overview {
                d.set_stage(paint.device, texture);
                d.stage(layout.scene.x, layout.scene.y, layout.scene.w, layout.scene.h);
            }
            if let Some((texture, fresh)) = picture.camera {
                d.set_card(paint.device, CAMERA, texture, fresh);
                d.card(CAMERA, layout.camera.x, layout.camera.y, layout.camera.w, layout.camera.h);
            }
            marks = picture.marks;
            floor = picture.floor;
            open = picture.open;
        }
        let picture = StagePicture {
            cameras: self.scene.cameras(),
            marks: &marks,
            floor: &floor,
            open: &open,
            error: self.scene.status(),
        };
        if self.animatic {
            story.draw_animatic_stage(d, t, layout, picture, through, &mut self.hits);
        } else {
            story.draw_scene_stage(d, t, layout, picture, paint.pointer, &mut self.hits);
        }
        story.draw_compare_button(d, t, layout, animatic, paint.pointer, &mut self.hits);
    }
}

pub(super) fn target<'a>(paint: &'a mut Paint<'_>, t: &Tokens, sets: &'a std::path::Path) -> Target<'a> {
    let [r, g, b, _] = t.color.stage;
    Target { device: paint.device, queue: paint.queue, encoder: paint.encoder, scale: paint.scale, time: paint.time, ground: [r, g, b], sets }
}

/// The scene the stage shows for its selection: a canvas slot's picked version (`results::story::shown`), else the
/// representation's own scene.
fn stage_reference(story: &Story) -> Option<String> {
    let reference = story.stage_scene()?;
    if !reference.starts_with("generator:") {
        return Some(reference.to_string());
    }
    let ((scene, representation), doc, chapter) = (story.stage_slot()?, story.canvas_doc()?, story.chapter_key()?.address());
    deck_spores::results::story::shown(doc, &chapter, scene, representation).ok().flatten()
}

fn playhead(animatic: Option<&AnimaticFrame>) -> Option<PlayheadTime> {
    animatic.map(|frame| PlayheadTime { seconds: frame.seconds, bpm: frame.bpm, per_bar: frame.per_bar, playing: frame.playing })
}

impl Native {
    fn stage_press(&mut self, x: f32, y: f32, base: &str) -> bool {
        let panel = self.panels.floats.covers(x, y);
        if !panel && !self.stage.animatic && !self.stage.scene.is_selected(stage_reference(&self.story).as_deref()) {
            return false;
        }
        let Some(action) = view::stage_hit(if panel { &self.stage.look_hits } else { &self.stage.hits }, x, y) else {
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
                            save.message,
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
