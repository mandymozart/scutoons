use super::Native;
use crate::{show::api, App};
use deck_kit::editor::timeline::{waveform_peaks, Event};
use deck_media::{Clip, Frames, Player, Software};
use deck_ui::story_editor::{
    DraftTarget, StoryFrame, StoryMedia, TimelineSave, TimelineSaveError, STORY_FRAME,
    STORY_FRAMES_PER_ASSET,
};
use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type SaveReply = (TimelineSave, Receiver<Result<u64, TimelineSaveError>>);
type MediaReply = (String, Receiver<Result<(String, StoryMedia), String>>);

#[derive(Default)]
pub(super) struct Host {
    saves: Vec<SaveReply>,
    media: Option<MediaReply>,
    refused_media: BTreeSet<String>,
    cdn: Option<String>,
    pub(super) previous_press: Option<(u64, (f32, f32))>,
    pub(super) painted: u64,
}

impl Native {
    pub(super) fn poll_timeline(&mut self, base: &str) {
        if self.fixture {
            self.story.finish_fixture_timeline_saves();
            return;
        }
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
            self.story.finish_timeline_save(save, result);
            false
        });
        for save in self.story.take_timeline_saves() {
            let api = api::Api::new(base.into());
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
        self.poll_media(base);
    }

    fn poll_media(&mut self, base: &str) {
        let refs = self.story.timeline_media_refs();
        self.story.retain_media(&refs);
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
                    self.story.receive_media(id.clone(), asset)
                });
                if let Err(why) = ready {
                    self.timeline.refused_media.insert(id.clone());
                    self.story.status = Some(format!("{id}: {why}"));
                }
            }
            self.timeline.media = None;
        }
        let Some(reference) = refs
            .into_iter()
            .find(|r| !self.story.has_media(r) && !self.timeline.refused_media.contains(r))
        else {
            return;
        };
        let (send, receive) = mpsc::channel();
        let api = api::Api::new(base.into());
        let cdn = self.timeline.cdn.clone();
        let request = reference.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let cdn = match cdn {
                    Some(cdn) => cdn,
                    None => crate::library::cdn_of(&api.assets()?),
                };
                let (kind, path) = request.split_once(':').ok_or("Invalid media address")?;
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
                Ok((cdn, preview(kind, bytes)?))
            })();
            let _ = send.send(result);
        });
        self.timeline.media = Some((reference, receive));
    }

    pub(crate) fn media_pictures(&self) -> Vec<(u64, &[u8])> {
        self.story.media_pictures()
    }

    pub(crate) fn take_media_pictures_changed(&mut self) -> bool {
        let revision = self.story.media_revision();
        let changed = self.timeline.painted != revision;
        self.timeline.painted = revision;
        changed
    }
}

fn preview(kind: &str, bytes: Vec<u8>) -> Result<StoryMedia, String> {
    if kind == "audio" {
        let pcm = deck_media::audio::decode(bytes)
            .map_err(|e| e.0)?
            .ok_or("The Story song has no sound")?;
        return Ok(StoryMedia::Audio {
            duration: pcm.seconds(),
            peaks: waveform_peaks(&pcm.samples, usize::from(pcm.channels), 512),
        });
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
    Ok(StoryMedia::Video {
        duration,
        aspect,
        frames,
    })
}

impl App {
    pub(crate) fn story_timeline_input(&mut self, event: Event<'_>) -> bool {
        if self.workspace != crate::show::Workspace::Story {
            return false;
        }
        let native = &mut self.story_editor;
        native.controls.timeline_input(&mut native.story, event)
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
        let Some(Event::Key {
            key,
            shift,
            command,
        }) = crate::media_tab::timeline_key(event, self.mods)
        else {
            return false;
        };
        let native = &mut self.story_editor;
        native
            .controls
            .timeline_key(&mut native.story, key, shift, command)
    }
}
