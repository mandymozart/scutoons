//! Compare's pictures: a scene through the core's one story stage, a still or a sketch as its Library file.
use super::{api, playhead, target, AnimaticFrame, NativeStage, Paint, Rect, StageLayout, Story, Tokens, Ui};
use deck_space::story_stage::CompareView;
use deck_ui::story_editor::StageAction;
use std::sync::mpsc::{self, Receiver, TryRecvError};

const CARDS: [&str; 2] = ["story-compare-left", "story-compare-right"];
/// the longest side a still is shown with
const MOST: u32 = 2048;

type Read = Result<(String, image::RgbaImage), String>;

#[derive(Default)]
pub(super) struct Stills {
    cdn: Option<String>,
    sides: [Option<Still>; 2],
}

struct Still {
    reference: String,
    state: State,
}

enum State {
    Reading(Receiver<Read>),
    Ready { view: wgpu::TextureView, size: (f32, f32), fresh: bool },
    Failed(String),
}

impl Stills {
    fn show(&mut self, side: usize, reference: &str, fixture: bool, paint: &Paint<'_>) -> &mut State {
        if self.sides[side].as_ref().is_none_or(|still| still.reference != reference) {
            let state = State::Reading(read(reference.into(), self.cdn.clone(), fixture, paint.api));
            self.sides[side] = Some(Still { reference: reference.into(), state });
        }
        let state = &mut self.sides[side].as_mut().expect("the side was just set").state;
        if let State::Reading(receive) = state {
            let reply = match receive.try_recv() {
                Ok(reply) => Some(reply),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("The picture's read was interrupted".into())),
            };
            match reply {
                Some(Ok((cdn, image))) => {
                    self.cdn = (!cdn.is_empty()).then_some(cdn);
                    *state = ready(&image, paint);
                }
                Some(Err(why)) => *state = State::Failed(why),
                None => {}
            }
        }
        state
    }
}

fn read(reference: String, cdn: Option<String>, fixture: bool, base: &str) -> Receiver<Read> {
    let api = api::Api::new(base.into());
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let picture = || {
            let path = reference.strip_prefix("image:").ok_or("This variant has no picture yet")?;
            // a check run's pictures are files beside it
            let (cdn, bytes) = if fixture {
                (String::new(), crate::media::fetch(path, "")?)
            } else {
                crate::story::timeline::library_bytes(&api, cdn, &reference)?
            };
            let image = image::load_from_memory(&bytes).map_err(|why| format!("The picture: {why}"))?;
            let image = if image.width().max(image.height()) > MOST { image.thumbnail(MOST, MOST) } else { image };
            Ok((cdn, image.to_rgba8()))
        };
        let _ = send.send(picture());
    });
    receive
}

fn ready(image: &image::RgbaImage, paint: &Paint<'_>) -> State {
    let (width, height) = image.dimensions();
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let texture = paint.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Story still"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    paint.queue.write_texture(texture.as_image_copy(), image, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * width), rows_per_image: Some(height) }, size);
    State::Ready { view: texture.create_view(&Default::default()), size: (width as f32, height as f32), fresh: true }
}

/// the whole picture as large as `r` takes it, in its middle
fn fitted(r: Rect, (w, h): (f32, f32)) -> Rect {
    let scale = (r.w / w).min(r.h / h);
    let (w, h) = (w * scale, h * scale);
    Rect { x: r.x + (r.w - w) * 0.5, y: r.y + (r.h - h) * 0.5, w, h }
}

impl NativeStage {
    /// Two variants in the stage's place, when Story compares; false: the stage is drawn as ever.
    pub(super) fn draw_compare(&mut self, story: &Story, d: &mut Ui, t: &Tokens, room: Option<StageLayout>, paint: &mut Paint<'_>, animatic: Option<&AnimaticFrame>) -> bool {
        let (Some((_, reps)), Some(room)) = (story.comparing(animatic), room) else {
            self.scene.prepare_compare([None, None]);
            self.stills.sides = [None, None];
            return false;
        };
        let scenes = reps.map(|rep| rep.reference().filter(|_| rep.kind() == "scene"));
        for path in self.scene.prepare_compare(scenes) {
            self.request(path, paint.api);
        }
        let layout = story.compare_layout(t, room);
        let view = CompareView { through: story.compare_through(animatic), look: story.stage_look(), shot: story.stage_shot(animatic), playhead: playhead(animatic) };
        let cache = crate::cache_dir();
        let mut status = [None, None];
        for (side, (rep, place)) in reps.into_iter().zip(layout.pictures).enumerate() {
            if scenes[side].is_some() {
                self.stills.sides[side] = None;
                let picture = self.scene.draw_compared(side, &mut target(paint, t, &cache.join("sets")), place, view, || {
                    let (portraits, _, figures) = deck_native::space::figures::local(&cache.join("portraits"));
                    (portraits, figures)
                });
                if let Some((texture, fresh)) = picture {
                    d.set_card(paint.device, CARDS[side], texture, fresh);
                    d.card(CARDS[side], place.x, place.y, place.w, place.h);
                }
                status[side] = self.scene.compare_status(side, view.through);
                continue;
            }
            match self.stills.show(side, rep.reference().unwrap_or_default(), story.is_fixture(), paint) {
                State::Reading(_) => status[side] = Some("Loading picture…".into()),
                State::Failed(why) => status[side] = Some(why.clone()),
                State::Ready { view, size, fresh } => {
                    d.set_card(paint.device, CARDS[side], view, std::mem::take(fresh));
                    let r = fitted(place, *size);
                    d.card(CARDS[side], r.x, r.y, r.w, r.h);
                }
            }
        }
        story.draw_compare(d, t, &layout, (animatic, status), paint.pointer, &mut self.hits);
        true
    }

    /// the drawn control of compare a check run presses
    pub(in crate::story) fn compare_hit(&self, of: impl Fn(&deck_ui::story_editor::CompareAction) -> bool) -> Option<Rect> {
        self.hits.iter().find(|(_, action)| matches!(action, StageAction::Compare(action) if of(action))).map(|(r, _)| *r)
    }
}

#[cfg(test)]
#[test]
fn a_still_is_shown_whole_in_the_middle_of_its_side() {
    let place = Rect { x: 10.0, y: 0.0, w: 100.0, h: 100.0 };
    let wide = fitted(place, (400.0, 200.0));
    assert_eq!((wide.x, wide.y, wide.w, wide.h), (10.0, 25.0, 100.0, 50.0));
    let tall = fitted(place, (50.0, 200.0));
    assert_eq!((tall.x, tall.y, tall.w, tall.h), (47.5, 0.0, 25.0, 100.0));
}
