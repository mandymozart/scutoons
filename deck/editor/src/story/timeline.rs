use super::Native;
use crate::{show::api, App};
use deck_kit::editor::timeline::{waveform_peaks, Event};
use deck_core::sound_preview::Clip as SoundClip;
use deck_media::{Clip, Frames, Player, Software};
use deck_ui::story_editor::{
    AnimaticFrame, DraftTarget, StoryFrame, StoryMedia, TimelineSave, TimelineSaveError, STORY_FRAME,
    STORY_FRAMES_PER_ASSET,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type SaveReply = (TimelineSave, Receiver<Result<u64, TimelineSaveError>>);
type MediaReply = (String, Receiver<Result<(String, Preview), String>>);
/// a page cell's live picture (#1111 u6): its path and the decoded RGBA the read answers
type PictureReply = (String, Receiver<Result<(String, (u32, u32, Vec<u8>)), String>>);

struct Preview {
    media: StoryMedia,
    sound: Option<Arc<SoundClip>>,
}

#[derive(Default)]
struct SongVoice {
    out: Option<crate::media::Out>,
    playing: Option<(String, bool)>,
    refused: bool,
}

#[derive(Default)]
pub(super) struct Host {
    saves: Vec<SaveReply>,
    media: Option<MediaReply>,
    refused_media: BTreeSet<String>,
    /// the page cells' live picture read in flight (#1111 u6) and the paths that answered none
    page_picture: Option<PictureReply>,
    refused_pictures: BTreeSet<String>,
    cdn: Option<String>,
    sounds: BTreeMap<String, Arc<SoundClip>>,
    song: SongVoice,
    pub(super) previous_press: Option<(u64, (f32, f32))>,
    pub(super) painted: u64,
}

impl Native {
    pub(super) fn poll_timeline(&mut self, base: &str) {
        self.poll_timeline_with_api(|| api::Api::new(base.into()));
    }

    pub(super) fn poll_timeline_with_api(&mut self, make_api: impl Fn() -> api::Api) {
        self.stage.scene.sync_keys(&mut self.story);
        self.stage.scene.sync_review(&mut self.story);
        self.stage.scene.sync_way_in(&mut self.story);
        if self.fixture {
            for (id, content) in self.story.finish_fixture_timeline_saves() {
                self.stage.scene.keep_draft(&id, serde_json::json!({ "content": content }));
            }
            return;
        }
        let stage = &mut self.stage.scene;
        self.timeline.saves.retain_mut(|(save, receive)| {
            let result = match receive.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err(TimelineSaveError::Failed(
                    "Story save was interrupted".into(),
                )),
            };
            // Move the payload out of the finished channel slot.
            let save = TimelineSave {
                target: save.target.clone(),
                base: save.base,
                content: std::mem::take(&mut save.content),
                message: save.message,
            };
            if let (DraftTarget::Scene(id), Ok(version)) = (&save.target, &result) {
                stage.keep_draft(id, serde_json::json!({ "content": save.content.clone(), "version": { "id": version } }));
            }
            if let Ok(version) = &result {
                crate::autosave::remember(*version);
            }
            self.story.finish_timeline_save(save, result);
            false
        });
        for save in self.story.take_timeline_saves() {
            let api = make_api();
            let (send, receive) = mpsc::channel();
            let target = save.target.clone();
            let content = save.content.clone();
            let version = Some(save.base);
            let message = save.message;
            std::thread::spawn(move || {
                let result = match target {
                    DraftTarget::Chapter(key) => {
                        api.save_draft(&key.address(), &content, version, message)
                    }
                    DraftTarget::Scene(id) => api.save_scene(&id, &content, version, message),
                }
                .map_err(|why| match why {
                    api::Refusal::Conflict { theirs, .. } => {
                        TimelineSaveError::Conflict { latest: theirs }
                    }
                    other => TimelineSaveError::Failed(other.to_string()),
                });
                let _ = send.send(result);
            });
            self.timeline.saves.push((save, receive));
        }
    }

    pub(super) fn poll_media(&mut self, base: &str, animatic: Option<&AnimaticFrame>) {
        self.sync_canvas_shows();
        if self.fixture {
            return;
        }
        let mut refs = self.story.timeline_media_refs();
        if let Some(frame) = animatic {
            for scene in [Some(frame.scene.as_str()), frame.next_scene.as_deref()].into_iter().flatten() {
                refs.extend(self.story.animatic_songs(scene).map(|(_, reference, _)| reference.to_owned()));
            }
        }
        self.story.retain_media(&refs);
        self.timeline.sounds.retain(|id, _| refs.contains(id));
        self.timeline.refused_media.retain(|id| refs.contains(id));
        if let Some((id, receive)) = &self.timeline.media {
            let result = match receive.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err("Story media read was interrupted".into()),
            };
            if refs.contains(id) {
                let ready = result.and_then(|(cdn, asset)| {
                    self.timeline.cdn = Some(cdn);
                    self.story.receive_media(id.clone(), asset.media)?;
                    if let Some(sound) = asset.sound {
                        self.timeline.sounds.insert(id.clone(), sound);
                    }
                    Ok(())
                });
                if let Err(why) = ready {
                    self.timeline.refused_media.insert(id.clone());
                    self.story.status = Some(format!("{id}: {why}"));
                }
            }
            self.timeline.media = None;
        }
        // a canvas slot with nothing picked keeps its `generator:` address: no file to read, the lane shows the gap
        let Some(reference) = refs
            .into_iter()
            .find(|r| !r.starts_with("generator:") && !self.story.has_media(r) && !self.timeline.refused_media.contains(r))
        else {
            return;
        };
        let (send, receive) = mpsc::channel();
        let api = api::Api::new(base.into());
        let cdn = self.timeline.cdn.clone();
        let request = reference.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let (cdn, bytes) = library_bytes(&api, cdn, &request)?;
                Ok((cdn, preview(request.split(':').next().unwrap_or_default(), bytes)?))
            })();
            let _ = send.send(result);
        });
        self.timeline.media = Some((reference, receive));
    }

    /// What each canvas slot of the cut's media lanes shows, as the core answers it (`results::story::shown`, #1121):
    /// a video a canvas made plays on its lane like any other once it is picked.
    fn sync_canvas_shows(&mut self) {
        let slots = self.story.canvas_media_slots();
        let shows = match (self.story.canvas_doc(), self.story.chapter_key()) {
            (Some(doc), Some(key)) if !slots.is_empty() => {
                let chapter = key.address();
                slots
                    .into_iter()
                    .filter_map(|(scene, rep)| {
                        let shown = deck_spores::results::story::shown(doc, &chapter, &scene, &rep).ok().flatten()?;
                        Some(((scene, rep), shown))
                    })
                    .collect()
            }
            _ => BTreeMap::new(),
        };
        self.story.set_canvas_shows(shows);
    }

    /// the page cells' live pictures (#1111 u6): every picture file the shown page wants is read
    /// once (a slice's own `image`, or the file its `from` resolves to), thumbnailed and fed to the
    /// Story; a read that answers nothing is refused once, like the timeline's media previews
    pub(super) fn poll_page_pictures(&mut self, base: &str) {
        if self.fixture {
            return;
        }
        let refs = self.story.page_picture_refs();
        self.story.retain_page_pictures(&refs);
        self.timeline.refused_pictures.retain(|path| refs.contains(path));
        if let Some((path, receive)) = &self.timeline.page_picture {
            let result = match receive.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err("Story page picture read was interrupted".into()),
            };
            if refs.contains(path) {
                let ready = result.and_then(|(cdn, (w, h, rgba))| {
                    self.timeline.cdn = Some(cdn);
                    self.story.receive_page_picture(path, w, h, rgba)
                });
                if let Err(why) = ready {
                    self.timeline.refused_pictures.insert(path.clone());
                    self.story.status = Some(format!("{path}: {why}"));
                }
            }
            self.timeline.page_picture = None;
        }
        let Some(path) = refs
            .into_iter()
            .find(|path| !self.story.has_page_picture(path) && !self.timeline.refused_pictures.contains(path))
        else {
            return;
        };
        let (send, receive) = mpsc::channel();
        let api = api::Api::new(base.into());
        let cdn = self.timeline.cdn.clone();
        let request = path.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let (cdn, bytes) = library_bytes(&api, cdn, &format!("image:{request}"))?;
                let img = image::load_from_memory(&bytes).map_err(|why| why.to_string())?.to_rgba8();
                Ok((cdn, page_thumbnail(img)))
            })();
            let _ = send.send(result);
        });
        self.timeline.page_picture = Some((path, receive));
    }

    pub(super) fn play_song(&mut self, frame: Option<&AnimaticFrame>, volume: f32, live: bool) {
        let song = &mut self.timeline.song;
        if frame.is_some_and(|frame| frame.seeked) {
            song.refused = false;
        }
        let placement = frame.filter(|frame| frame.playing).and_then(|frame| {
            self.story.animatic_song(&frame.scene, frame.seconds)
        });
        let Some((id, reference, from, clip)) = placement.and_then(|(id, reference, from)| {
            Some((id, reference, from, self.timeline.sounds.get(reference)?))
        }) else {
            if let Some(out) = &mut song.out {
                if song.playing.is_some() && out.stop_story_song() {
                    song.playing = None;
                }
            }
            return;
        };
        if song.refused || song.playing.as_ref().is_some_and(|(key, cue)| {
            key == id && *cue == live && !frame.is_some_and(|frame| frame.seeked)
        }) {
            return;
        }
        let result = (|| {
            if song.out.is_none() {
                song.out = Some(crate::media::start_out(reference, volume, live)?);
            }
            let out = song.out.as_mut().expect("started");
            let accepted = out.play_story_song(clip.clone(), from, clip.seconds(), live);
            Ok::<_, String>(accepted)
        })();
        match result {
            Ok(true) => song.playing = Some((id.into(), live)),
            Ok(false) => song.playing = None, // retry under a congested voice queue
            Err(why) => {
                self.story.status = Some(why);
                song.refused = true;
            }
        }
    }

    pub(crate) fn leave_animatic(&mut self) {
        self.controls.pause_animatic();
        self.timeline.song = SongVoice::default();
    }

    pub(crate) fn media_pictures(&self) -> Vec<(u64, &[u8])> {
        self.story.media_pictures()
    }

    /// the page's text boxes, re-laid out when its slices changed (#1112): the atlas is repacked
    pub(crate) fn refresh_lettering(&mut self) -> bool {
        self.story.refresh_lettering()
    }

    pub(crate) fn lettering_pictures(&self) -> Vec<(u64, [u32; 2], &[u8])> {
        self.story.lettering_pictures()
    }

    /// the page cells' live pictures (#1111 u6): the atlas is repacked when the host fed new ones
    pub(crate) fn page_cell_pictures(&self) -> Vec<(u64, [u32; 2], &[u8])> {
        self.story.page_cell_pictures()
    }

    pub(crate) fn take_page_pictures_changed(&mut self) -> bool {
        self.story.take_page_pictures_changed()
    }

    pub(crate) fn take_media_pictures_changed(&mut self) -> bool {
        let revision = self.story.media_revision();
        let changed = self.timeline.painted != revision;
        self.timeline.painted = revision;
        changed
    }
}

/// the file a Library address names, and the CDN it came from
pub(super) fn library_bytes(api: &api::Api, cdn: Option<String>, reference: &str) -> Result<(String, Vec<u8>), String> {
    let cdn = match cdn {
        Some(cdn) => cdn,
        None => crate::library::cdn_of(&api.assets()?),
    };
    let (_, path) = reference.split_once(':').ok_or("Invalid media address")?;
    if !(cdn.starts_with("https://") || cdn.starts_with("http://"))
        || path
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == "..")
        || path.contains([':', '?', '#', '\\', '%'])
    {
        return Err("The Library has no usable media URL".into());
    }
    let url = format!("{}/{}", cdn.trim_end_matches('/'), path);
    let bytes = crate::media::fetch(&url, "")?;
    Ok((cdn, bytes))
}

fn preview(kind: &str, bytes: Vec<u8>) -> Result<Preview, String> {
    if kind == "audio" {
        let pcm = deck_media::audio::decode(bytes)
            .map_err(|e| e.0)?
            .ok_or("The Story song has no sound")?;
        let media = StoryMedia::Audio {
            duration: pcm.seconds(),
            peaks: waveform_peaks(&pcm.samples, usize::from(pcm.channels), 512),
        };
        let sound = Arc::new(SoundClip::from_interleaved(pcm.rate, pcm.channels, &pcm.samples));
        return Ok(Preview { media, sound: Some(sound) });
    }
    let clip = Clip::open(bytes.into()).map_err(|e| e.0)?;
    let mut player = Player::new(&clip, Box::<Software>::default()).map_err(|e| e.0)?;
    player.looping = false;
    let duration = player.length();
    let track = player.track();
    let aspect = track.width as f32 / track.height.max(1) as f32;
    let mut cache = Frames::new(4);
    let mut frames = Vec::new();
    for i in 0..STORY_FRAMES_PER_ASSET {
        let at = i as f64 * duration / STORY_FRAMES_PER_ASSET as f64;
        let Some(frame) = player.frame_for(at, &mut cache).map_err(|e| e.0)? else {
            continue;
        };
        if frames
            .last()
            .is_some_and(|last: &StoryFrame| last.time == frame.time)
        {
            continue;
        }
        let pixels = frame.picture.to_rgba();
        let image = image::RgbaImage::from_raw(pixels.width, pixels.height, pixels.data)
            .ok_or("Invalid decoded Story frame")?;
        let rgba = image::imageops::resize(
            &image,
            STORY_FRAME[0] as u32,
            STORY_FRAME[1] as u32,
            image::imageops::FilterType::Triangle,
        )
        .into_raw();
        frames.push(StoryFrame {
            time: frame.time,
            rgba,
        });
    }
    let media = StoryMedia::Video {
        duration,
        aspect,
        frames,
    };
    Ok(Preview { media, sound: None })
}

/// a page cell's live picture (#1111 u6): its own aspect, fitted into the reader's standard slice
/// (390 × 624 – the wasm atlas's 512-wide rows hold it)
fn page_thumbnail(img: image::RgbaImage) -> (u32, u32, Vec<u8>) {
    let (w, h) = img.dimensions();
    let scale = (390.0 / w.max(1) as f64).min(624.0 / h.max(1) as f64).min(1.0);
    let (tw, th) = ((w as f64 * scale) as u32, (h as f64 * scale) as u32);
    let (tw, th) = (tw.max(1), th.max(1));
    let thumb = image::imageops::resize(&img, tw, th, image::imageops::FilterType::Triangle);
    (tw, th, thumb.into_raw())
}

impl App {
    pub(crate) fn story_timeline_input(&mut self, event: Event<'_>) -> bool {
        if self.workspace != crate::show::Workspace::Story {
            return false;
        }
        let native = &mut self.story_editor;
        match event {
            Event::Release if native.story.compose_dragging() => { let (x, y) = self.cursor;
                let surface = native.controls.page.iter().find_map(|(r, press)| match press {
                    deck_ui::story_editor::PagePress::Compose(deck_ui::story_editor::ComposePress::Surface(i, art)) if r.has(x, y) => Some((*i, *art)),
                    _ => None,
                });
                native.story.compose_release_on(self.cursor, surface); true }
            Event::Leave if native.story.compose_dragging() => native.story.compose_cancel_gesture(),
            Event::Cancel if native.story.compose_cancel_gesture() => true,
            Event::Move(x, y) if native.canvas.held() => native.canvas.move_to((x, y)),
            Event::Release if native.canvas.held() => {
                let library = self.library.spore_sources();
                native.canvas.release_with_library(&mut native.story, &library)
            }
            Event::Leave | Event::Cancel if native.canvas.held() => native.canvas.cancel(),
            _ => native.controls.timeline_input(&mut native.story, event),
        }
    }

    pub(crate) fn story_timeline_key(&mut self, event: &winit::event::KeyEvent) -> bool {
        if self.workspace != crate::show::Workspace::Story
            || self.panel.field.focused
            || self.main_menu.is_some()
            || self.tab_list
            || self.switcher
            || self.panels().full.is_some()
        {
            return false;
        }
        if matches!(event.logical_key, winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape)) && self.story_editor.story.compose_cancel() { return true; }
        if self.story_script_key(event) { return true; }
        let Some(Event::Key {
            key,
            shift,
            command,
        }) = crate::media_tab::timeline_key(event, self.mods)
        else {
            return false;
        };
        let native = &mut self.story_editor;
        if key == "escape" && native.canvas.escape() {
            return true;
        }
        native
            .controls
            .timeline_key(&mut native.story, key, shift, command)
    }
}
