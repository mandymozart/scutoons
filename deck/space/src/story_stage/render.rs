use crate::cast::{card_height, Who};
use crate::graph::{Graph, Kind};
use crate::push::Content;
use crate::scene::Scene;
use crate::scene_document::Holder;
use crate::scene_resolve::Member;
#[cfg(target_arch = "wasm32")]
use crate::space::gpu::SpaceGpu;
#[cfg(not(target_arch = "wasm32"))]
use crate::space::values::Knobs;
use crate::space::{camera::GLIDE_S, figure::Figures, portrait::Portraits, values::Table, Space};
#[cfg(not(target_arch = "wasm32"))]
use crate::stage::{Over, Stage as Renderer, Tick};
use crate::look::{ink::Controls, Drawing};
use crate::story::Look;
use deck_kit::base::draw::Rect;
use deck_ui::story_editor::{CameraMark, FloorLine, HolderMark, Through};
use protocol::address_book::AddressKind;
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};

#[cfg(not(target_arch = "wasm32"))]
mod compare;
#[cfg(not(target_arch = "wasm32"))]
pub use compare::CompareView;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use compare::Compared;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct Target<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub scale: f32,
    #[cfg(not(target_arch = "wasm32"))]
    pub time: f32,
    pub ground: [f32; 3],
    pub sets: &'a Path,
}

pub struct Picture<'a> {
    pub overview: Option<(&'a wgpu::TextureView, bool)>,
    pub camera: Option<(&'a wgpu::TextureView, bool)>,
    pub marks: Vec<CameraMark>,
    /// the working floor of a place without a set, in the overview (place.rs `working_floor`)
    pub floor: Vec<FloorLine>,
    /// the holders this use leaves open: the editor's hint (#1222), never in a picture that goes out
    pub open: Vec<HolderMark>,
}

/// One holder the use leaves open: where it would stand and how tall its figure is. The scene's cast does not hold it (an
/// empty placeholder plays nothing, scene_resolve.rs); the editor's stage marks it instead (#1222, owner 2026-12-10).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct OpenHolder {
    pub id: String,
    /// the set's spot it stands at; none = the scene's spot
    pub spot: Option<String>,
    /// where it stands from its spot, in metres
    pub at: [f32; 3],
    /// the height its figure would stand (card_height, cast.rs)
    pub tall: f32,
}

/// The holders `doc` leaves open on the stage of `cast`: its placeholders no member fills. A placeholder that previews a
/// filler stands as that filler (the story stage resolves previews), so only one that plays nothing is open here.
pub(super) fn open_holders(doc: &crate::scene_document::SceneDocument, cast: &[Member]) -> Vec<OpenHolder> {
    let standing: Vec<&str> = cast.iter().map(|m| m.holder.as_str()).collect();
    doc.holders
        .iter()
        .filter(|h| h.is_placeholder() && !standing.contains(&h.id.as_str()))
        .map(|h: &Holder| {
            let items_only = h.fill.as_ref().is_some_and(|f| !f.kind.is_empty() && f.kind.iter().all(|k| *k == AddressKind::Item));
            let who = if items_only { Who::Item(String::new()) } else { Who::Character(String::new()) };
            OpenHolder { id: h.id.clone(), spot: h.spot.clone(), at: h.at.unwrap_or_default(), tall: card_height(&who) }
        })
        .collect()
}

/// The open holders' boxes on the overview: each where it would stand, `k` of the stage's open ones (place.rs
/// `standee_pixels`, as Build's empty slots stand), in fractions of the viewport.
fn holder_marks(space: &Space, (width, height): (u32, u32), open: &[OpenHolder]) -> Vec<HolderMark> {
    let of = open.len();
    let fraction = |(x, y): (f32, f32)| (x / width as f32, y / height as f32);
    open.iter()
        .enumerate()
        .filter_map(|(k, h)| {
            let [x, y, w, tall] = space.standee_pixels(h.spot.as_deref(), h.at, (k, of), h.tall)?;
            let (x, y) = fraction((x, y));
            Some(HolderMark { id: h.id.clone(), at: (x, y, w / width as f32, tall / height as f32) })
        })
        .collect()
}

/// The model files a shown scene draws, by their CDN paths: its parts' and, by character, its cast's.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Files {
    pub parts: Vec<String>,
    pub models: Vec<(String, String)>,
}

impl Files {
    fn of(scene: &Scene, content: &Content) -> Self {
        Self {
            parts: scene.parts.iter().filter_map(|p| p.content.file().map(str::to_owned)).collect(),
            models: content.characters.iter().filter_map(|(id, c)| Some((id.clone(), c.model.as_ref()?.path.clone()))).collect(),
        }
    }
}

pub struct Frame {
    #[cfg(not(target_arch = "wasm32"))]
    start_time: Option<f32>,
    place: String,
    scene: Scene,
    graph: Graph,
    tempo: deck_core::tempo::Config,
    node: usize,
    content: Content,
    cameras: Vec<String>,
    /// the holders this use leaves open: an editor's hint, drawn where each would stand
    open: Vec<OpenHolder>,
    overview: Option<Box<View>>,
    preview: Option<Box<View>>,
    pub(super) rendered_shot: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) curves: BTreeMap<String, deck_core::curve::Curve>,
    playhead: Option<PlayheadTime>,
    /// the way into the shot looked through: the shot played before it and when the shot began (s of the show clock)
    way: Option<(String, f64)>,
    /// Frame's still on its way: its shot and size, and its own camera view
    #[cfg(not(target_arch = "wasm32"))]
    still: Option<(StillKey, Box<View>)>,
}

/// a still's shot and size
#[cfg(not(target_arch = "wasm32"))]
type StillKey = (String, (u32, u32));

/// A picture read back from the GPU: its size and its RGBA bytes, row after row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Still {
    pub size: (u32, u32),
    pub rgba: Vec<u8>,
}

impl Still {
    /// the picture as a PNG file
    #[cfg(feature = "native")]
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let image = image::RgbaImage::from_raw(self.size.0, self.size.1, self.rgba.clone()).ok_or("Frame: the still's bytes do not fit its size.")?;
        let mut out = std::io::Cursor::new(Vec::new());
        image.write_to(&mut out, image::ImageFormat::Png).map_err(|why| format!("Frame: the still cannot be written as PNG: {why}"))?;
        Ok(out.into_inner())
    }
}

#[derive(Clone, Copy)]
pub struct PlayheadTime {
    pub seconds: f64,
    pub bpm: f64,
    pub per_bar: u32,
    pub playing: bool,
}

impl PlayheadTime {
    /// the moment `drawing` draws this one from: Ink's held stretch's start (look.rs `Drawing::held`)
    fn held(self, drawing: &Drawing) -> Self {
        Self { seconds: drawing.held(self.seconds), ..self }
    }

    fn clock(self) -> crate::tempo::Now {
        crate::tempo::Now {
            bpm: self.bpm,
            per_bar: self.per_bar,
            pos: crate::tempo::position(self.seconds * (self.bpm / 60.0), self.per_bar),
            running: self.playing,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn distance(self, curve: &deck_core::curve::Curve) -> Option<f32> {
        use deck_core::units::{convert, Refs, Unit};
        let refs = Refs {
            bpm: Some(self.bpm),
            per_bar: Some(self.per_bar),
            ..Refs::default()
        };
        let time = convert(self.seconds, Unit::Seconds, curve.time_base().unit(), &refs)?;
        curve
            .value_at(time)
            .map(|d| d as f32)
            .filter(|d| d.is_finite() && *d > 0.0)
    }
}

impl Frame {
    pub(super) fn new(id: String, scene: Scene, content: Content, open: Vec<OpenHolder>) -> Result<Self, String> {
        let graph = Graph::build(&scene).map_err(|why| why.to_string())?;
        let tempo = crate::tempo::tempo_config(&graph).map_err(|why| why.to_string())?;
        let node = graph
            .first(Kind::Space)
            .ok_or("The scene has no space node")?;
        let cameras = scene
            .camera
            .iter()
            .flat_map(|cam| &cam.shots)
            .map(|shot| shot.id.clone())
            .collect();
        Ok(Self {
            #[cfg(not(target_arch = "wasm32"))]
            start_time: None,
            place: format!("scene:{id}"),
            scene,
            graph,
            tempo,
            node,
            content,
            cameras,
            open,
            overview: None,
            preview: None,
            rendered_shot: None,
            #[cfg(not(target_arch = "wasm32"))]
            curves: BTreeMap::new(),
            playhead: None,
            way: None,
            #[cfg(not(target_arch = "wasm32"))]
            still: None,
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn with_curves(mut self, curves: BTreeMap<String, deck_core::curve::Curve>) -> Self {
        self.curves = curves;
        self
    }

    /// curves edited while the scene is shown
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn set_curves(&mut self, curves: BTreeMap<String, deck_core::curve::Curve>) {
        if self.curves == curves {
            return;
        }
        self.scene.stage.keys.clone_from(&curves);
        self.curves = curves;
        for view in self.overview.iter_mut().chain(&mut self.preview) {
            view.space.set_curves(&self.scene.stage);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn rendered_look(&self) -> Option<Look> {
        let overview = self.overview.as_ref()?;
        overview.renderer.as_ref()?;
        Some(overview.space.drawn_look())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn error(&self) -> Option<&str> {
        self.overview
            .iter()
            .chain(&self.preview)
            .find_map(|v| v.refused.as_deref().or(v.error.as_deref()))
    }

    /// Sample the two painted views for the native animatic replay.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn rendered_views(&self) -> Option<serde_json::Value> {
        fn sample(view: &View) -> Option<serde_json::Value> {
            view.renderer.as_ref()?;
            let space = &view.space;
            let light = space.clay_light();
            Some(serde_json::json!({
                "look": space.drawn_look(), "eye": space.camera.eye().to_array(),
                "distance": space.camera.distance, "key": light.key, "rim": light.rim,
            }))
        }
        self.rendered_shot.as_ref()?;
        Some(serde_json::json!({
            "overview": sample(self.overview.as_ref()?)?, "camera": sample(self.preview.as_ref()?)?,
        }))
    }

    pub fn cameras(&self) -> &[String] {
        &self.cameras
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_playhead(&mut self, playhead: Option<PlayheadTime>) {
        self.playhead = playhead;
    }

    /// Story's play comes onto the shot looked through from shot `from`, the shot having begun at `at` s (way_in.rs);
    /// none: the shot is looked through as it is
    pub fn set_way_in(&mut self, way: Option<(String, f64)>) {
        self.way = way;
    }

    /// A view of the scene: from outside (`preview` false), or the camera view a shot is seen through.
    fn view(&self, target: &Target<'_>, preview: bool, size: (u32, u32), assets: &impl Fn(&Files) -> (Portraits, Figures)) -> View {
        let (portraits, figures) = assets(&Files::of(&self.scene, &self.content));
        let mut space = Space::new(&self.graph, self.node, &self.scene.being, target.sets, portraits);
        space.figures = figures;
        space.camera.free = true;
        space.camera.auto = false;
        space.set_stage(&self.scene.stage);
        space.set_parts(&self.scene.parts);
        space.set_looks(&self.content);
        space.set_camera(Some(&self.place), self.scene.camera.clone());
        space.set_motions(&self.scene);
        space.fit_screen(size.0 as f32, size.1 as f32);
        if !preview {
            frame_overview(&mut space, size);
        }
        View::new(target, space, &self.graph, size)
    }

    /// Frame's still: the scene through shot `shot` at `moment` of the show clock, `size` pixels, in `look` with its
    /// canvas's controls (Ink's Line and Hold; Ink draws the moment its hold holds) – a camera view of its own, set up
    /// and painted by the stage's own path (`view`, `View::paint`), so the stage paused at that moment through that
    /// camera at that size shows the same bytes. `Ok(None)` while its renderer or the scene's models
    /// and pictures still load: ask again on a later frame. A refused look, a camera the scene lacks or a renderer that
    /// failed is an error with the sentence why. The picture is read back before it returns (the GPU is waited for).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn still(
        &mut self,
        target: &mut Target<'_>,
        shot: &str,
        (look, controls): (&Look, Controls),
        moment: PlayheadTime,
        size: (u32, u32),
        assets: impl Fn(&Files) -> (Portraits, Figures),
    ) -> Result<Option<Still>, String> {
        if !self.cameras.iter().any(|c| c == shot) {
            return Err(format!("Frame: {} has no camera {shot}.", self.place));
        }
        let moment = moment.held(&crate::look::carried(look, controls)?);
        let fresh = !matches!(&self.still, Some((key, _)) if key.0 == shot && key.1 == size);
        if fresh {
            let view = self.view(target, true, size, &assets);
            self.still = Some(((shot.to_string(), size), Box::new(view)));
        }
        let distance = self.curves.get(&format!("camera.shot.{shot}.distance")).and_then(|curve| moment.distance(curve));
        let paint = ViewPaint {
            time: moment.seconds as f32,
            graph: &self.graph,
            tempo: &self.tempo,
            playhead: Some(moment),
            look,
            controls,
            lighting_camera: Some(Through::Shot(shot)),
            way: None,
        };
        let Some((_, view)) = self.still.as_mut() else { return Ok(None) };
        let mut encoder = target.device.create_command_encoder(&Default::default());
        let mut own = Target {
            device: target.device,
            queue: target.queue,
            encoder: &mut encoder,
            scale: target.scale,
            time: target.time,
            ground: target.ground,
            sets: target.sets,
        };
        view.paint(&mut own, size, Some((Through::Shot(shot), distance)), &paint);
        if let Some(why) = view.refused.clone().or_else(|| view.error.clone()) {
            self.still = None;
            return Err(why);
        }
        if view.renderer.is_none() || view.space.figures.loading() || view.space.portraits.loading() {
            target.queue.submit([encoder.finish()]);
            return Ok(None);
        }
        let still = view.read(target.device, target.queue, encoder);
        self.still = None;
        Ok(Some(still))
    }

    /// What the stage shows through its camera now, read back: the picture of the last `draw` once its encoder is
    /// submitted. `None` before the camera view was painted.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn shown(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Still> {
        let preview = self.preview.as_ref()?;
        preview.renderer.as_ref()?;
        Some(preview.read(device, queue, device.create_command_encoder(&Default::default())))
    }

    /// The scene from outside in the first place, if it has one, and through `camera` in the second.
    pub fn draw(
        &mut self,
        target: &mut Target<'_>,
        (scene_place, camera_place): (Option<Rect>, Rect),
        camera: Through<'_>,
        scene_look: &Look,
        assets: impl Fn(&Files) -> (Portraits, Figures),
    ) -> Picture<'_> {
        // the stage's look draws with the defaults until the stage carries a canvas's controls
        let playhead = self.playhead.map(|p| crate::look::carried(scene_look, Controls::default()).map_or(p, |d| p.held(&d)));
        #[cfg(not(target_arch = "wasm32"))]
        let distance = match (playhead, camera) {
            (Some(time), Through::Shot(id)) => self
                .curves
                .get(&format!("camera.shot.{id}.distance"))
                .and_then(|curve| time.distance(curve)),
            _ => None,
        };
        #[cfg(target_arch = "wasm32")]
        let distance = None;
        let overview_size = scene_place.map(|place| size(place, target.scale));
        let camera_size = size(camera_place, target.scale);
        if let (None, Some(size)) = (&self.overview, overview_size) {
            self.overview = Some(Box::new(self.view(target, false, size, &assets)));
        }
        let camera = match camera {
            Through::Scene => Some(Through::Scene),
            Through::Shot(id) if self.cameras.iter().any(|c| c == id) => Some(Through::Shot(id)),
            _ => None,
        };
        if camera.is_some() && self.preview.is_none() {
            self.preview = Some(Box::new(self.view(target, true, camera_size, &assets)));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let time = {
            let start = *self.start_time.get_or_insert(target.time);
            playhead.map_or((target.time - start).max(0.0), |p| p.seconds as f32)
        };
        #[cfg(target_arch = "wasm32")]
        let time = 0.0;
        let paint = ViewPaint {
            time,
            #[cfg(not(target_arch = "wasm32"))]
            graph: &self.graph,
            tempo: &self.tempo,
            playhead,
            look: scene_look,
            controls: Controls::default(),
            lighting_camera: camera,
            way: self.way.as_ref().map(|(from, at)| (from.as_str(), *at)),
        };
        let (mut marks, mut floor, mut open) = (Vec::new(), Vec::new(), Vec::new());
        let overview = self.overview.as_mut().zip(overview_size).map(|(overview, size)| {
            let fresh = overview.paint(target, size, None, &paint);
            marks = camera_marks(&overview.space, size);
            floor = floor_marks(&overview.space, size);
            open = holder_marks(&overview.space, size, &self.open);
            (&overview.texture, fresh)
        });
        self.rendered_shot = None;
        let camera_texture = self
            .preview
            .as_mut()
            .filter(|_| camera.is_some())
            .map(|preview| {
                let fresh = preview.paint(
                    target,
                    camera_size,
                    camera.map(|camera| (camera, distance)),
                    &paint,
                );
                if let crate::space::dop::Viewing::Shot(id) = preview.space.viewing() {
                    self.rendered_shot = Some(id.clone());
                }
                (&preview.texture, fresh)
            });
        Picture {
            overview,
            camera: camera_texture,
            marks,
            floor,
            open,
        }
    }
}

fn floor_marks(space: &Space, (width, height): (u32, u32)) -> Vec<FloorLine> {
    let fraction = |(x, y): (f32, f32)| (x / width as f32, y / height as f32);
    space.working_floor_pixels().into_iter().map(|(a, b, rim)| (fraction(a), fraction(b), rim)).collect()
}

fn camera_marks(space: &Space, (width, height): (u32, u32)) -> Vec<CameraMark> {
    let fraction = |(x, y): (f32, f32)| (x / width as f32, y / height as f32);
    space
        .camera_frusta()
        .into_iter()
        .filter_map(|(id, f, _)| {
            let eye = fraction(space.to_pixel(f.eye)?);
            let sight = space
                .segment_to_pixels(f.eye, f.aim)
                .map(|(a, b)| (fraction(a), fraction(b)));
            Some(CameraMark {
                id: id?,
                eye,
                sight,
            })
        })
        .collect()
}

/// the overview looks down on the blocking from above, as a floor plan with height
const OVERVIEW_PITCH: f32 = 0.95;

fn frame_overview(space: &mut Space, (width, height): (u32, u32)) {
    space.camera.pitch = OVERVIEW_PITCH;
    space.frame_all();
    space.camera.land();
    let eyes: Vec<_> = space
        .camera_frusta()
        .into_iter()
        .filter_map(|(id, f, _)| id.map(|_| (f.eye, 0.0)))
        .collect();
    if !eyes.is_empty() {
        let camera = &mut space.camera;
        let distance =
            camera.fit_distance(width as f32 / height as f32, camera.target, &eyes, 0.85);
        camera.distance = camera.distance.max(distance);
        camera.want = camera.distance;
    }
}

struct ViewPaint<'a> {
    time: f32,
    #[cfg(not(target_arch = "wasm32"))]
    graph: &'a Graph,
    tempo: &'a deck_core::tempo::Config,
    playhead: Option<PlayheadTime>,
    look: &'a Look,
    controls: Controls,
    lighting_camera: Option<Through<'a>>,
    /// the way into the shot looked through (`Frame::set_way_in`)
    way: Option<(&'a str, f64)>,
}

struct View {
    space: Space,
    #[cfg(target_arch = "wasm32")]
    gpu: SpaceGpu,
    knobs: Table,
    #[cfg(not(target_arch = "wasm32"))]
    renderer: Option<Renderer>,
    #[cfg(not(target_arch = "wasm32"))]
    loading: Option<Pin<Box<dyn Future<Output = anyhow::Result<Renderer>>>>>,
    #[cfg(not(target_arch = "wasm32"))]
    error: Option<String>,
    /// why the look asked for is not drawn (look.rs `carried`)
    #[cfg(not(target_arch = "wasm32"))]
    refused: Option<String>,
    last_time: Option<f32>,
    texture: wgpu::TextureView,
    /// what `texture` views, read back for a still
    pixels: wgpu::Texture,
    size: (u32, u32),
    fresh: bool,
}

impl View {
    fn new(target: &Target<'_>, space: Space, graph: &Graph, size: (u32, u32)) -> Self {
        let pixels = texture(target.device, size);
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            renderer: None,
            #[cfg(not(target_arch = "wasm32"))]
            loading: Some(Box::pin({
                let device = target.device.clone();
                let queue = target.queue.clone();
                let graph = graph.clone();
                async move {
                    let mut renderer =
                        Renderer::new(&device, &queue, FORMAT, size, 1.0, 1.0, false).await?;
                    renderer.load(&device, FORMAT, &graph, Vec::new()).await?;
                    Ok(renderer)
                }
            })),
            #[cfg(not(target_arch = "wasm32"))]
            error: None,
            #[cfg(not(target_arch = "wasm32"))]
            refused: None,
            last_time: None,
            texture: pixels.create_view(&Default::default()),
            pixels,
            #[cfg(target_arch = "wasm32")]
            gpu: SpaceGpu::new(target.device, target.queue, &space, FORMAT, size),
            space,
            knobs: Table::new(graph),
            size,
            fresh: true,
        }
    }

    fn paint(
        &mut self,
        target: &mut Target<'_>,
        size: (u32, u32),
        camera: Option<(Through<'_>, Option<f32>)>,
        paint: &ViewPaint<'_>,
    ) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(future) = &mut self.loading {
            if let Poll::Ready(result) = future
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
            {
                self.loading = None;
                match result {
                    Ok(mut renderer) => {
                        renderer.resize(target.device, self.size);
                        self.renderer = Some(renderer);
                    }
                    Err(why) => self.error = Some(why.to_string()),
                }
            }
        }
        let clock = paint.tempo;
        let time = paint.time;
        let dt = self
            .last_time
            .replace(time)
            .map_or(0.0, |last| (time - last).clamp(0.0, 0.1));
        let space = &mut self.space;
        // a look this build does not carry is refused by its name, never drawn in another look (look.rs `carried`)
        match crate::look::carried(paint.look, paint.controls) {
            Ok(drawing) => {
                space.set_drawing(drawing);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.refused = None;
                }
            }
            Err(why) => {
                #[cfg(not(target_arch = "wasm32"))]
                {
                    self.refused = Some(why);
                }
                #[cfg(target_arch = "wasm32")]
                tracing::warn!("{why}");
                return std::mem::take(&mut self.fresh);
            }
        }
        if let Some(Through::Shot(id)) = paint.lighting_camera {
            if space.light_camera.as_deref() != Some(id) {
                space.light_camera = Some(id.into());
            }
        } else {
            space.light_camera = None;
        }
        let resized = self.size != size;
        if resized {
            self.pixels = texture(target.device, size);
            self.texture = self.pixels.create_view(&Default::default());
            #[cfg(target_arch = "wasm32")]
            self.gpu.resize(target.device, size);
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(renderer) = &mut self.renderer {
                renderer.resize(target.device, size);
            }
            self.size = size;
            self.fresh = true;
        }
        space.fit_screen(size.0 as f32, size.1 as f32);
        space.set_ground(target.ground);
        let tempo = paint.playhead.map_or_else(
            || crate::tempo::Now {
                bpm: clock.bpm,
                per_bar: clock.per_bar,
                running: true,
                pos: crate::tempo::position(f64::from(time) * clock.bpm / 60.0, clock.per_bar),
            },
            PlayheadTime::clock,
        );
        // on the way into the shot the core's move holds the camera; else the shot is looked through
        let entering = match (camera, paint.way) {
            (Some((Through::Shot(to), _)), Some((from, at))) => space.enter_shot(from, to, at, &crate::space::dop::Clock::of(time, &tempo)),
            _ => false,
        };
        if let Some((camera, distance)) = camera.filter(|_| !entering) {
            look(space, camera, distance);
        }
        let centre = space.stage_centre();
        space.update(dt, time, &mut self.knobs, &tempo, &|_, _| 0.0);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(renderer) = &mut self.renderer {
            renderer.sync_space(target.device, target.queue, space);
        }
        #[cfg(target_arch = "wasm32")]
        self.gpu.sync(target.device, target.queue, space);
        if let Some((camera, distance)) = camera {
            if !entering {
                look(space, camera, distance);
            }
        } else if resized || centre != space.stage_centre() {
            frame_overview(space, size);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(renderer) = &mut self.renderer {
            let input = |node, port: &str, default| self.knobs.input(node, port, default);
            let tick = Tick {
                graph: paint.graph,
                input: &input,
                tempo: &tempo,
                time,
                dt,
            };
            let frame_target = crate::stage::FrameTarget {
                device: target.device,
                queue: target.queue,
                encoder: target.encoder,
                view: &self.texture,
            };
            renderer.frame_synced(
                frame_target,
                &tick,
                &Over {
                    hud: None,
                    splash: (0.0, false),
                    label_hidden: true,
                    label_centred: false,
                    hud_at: None,
                },
                Some(space),
            );
        }
        #[cfg(target_arch = "wasm32")]
        self.gpu.draw(
            target.queue,
            target.encoder,
            &self.texture,
            size,
            space,
            time,
        );
        std::mem::take(&mut self.fresh)
    }
}

impl View {
    /// the view's picture, read back once `encoder` (with what it painted) is submitted and the GPU is done
    #[cfg(not(target_arch = "wasm32"))]
    fn read(&self, device: &wgpu::Device, queue: &wgpu::Queue, mut encoder: wgpu::CommandEncoder) -> Still {
        let (width, height) = self.size;
        // a copied row is padded to 256 bytes
        let row = width * 4;
        let stride = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Frame's still"),
            size: u64::from(stride * height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            self.pixels.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
            },
            self.pixels.size(),
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        let mapped = buffer.slice(..).get_mapped_range().expect("the still's buffer is mapped");
        let rgba = mapped.chunks(stride as usize).flat_map(|line| &line[..row as usize]).copied().collect();
        Still { size: self.size, rgba }
    }
}

fn look(space: &mut Space, camera: Through<'_>, distance: Option<f32>) {
    match camera {
        Through::Scene => space.look_through_scene(),
        Through::Shot(id) => space.look_through_shot_at_distance(id, distance),
        Through::Unassigned => return,
    }
    space.camera.step(GLIDE_S);
}

fn size(rect: Rect, scale: f32) -> (u32, u32) {
    (
        (rect.w * scale).round().max(1.0) as u32,
        (rect.h * scale).round().max(1.0) as u32,
    )
}

fn texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::Texture {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("Story scene"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
}

#[cfg(test)]
#[test]
fn selected_shot_projects_from_the_stored_dop_eye() {
    let mut stage = super::Stage::default();
    stage
        .load_fixture(include_str!(
            "../../../ui/src/story_editor/fixtures/cameras.json"
        ))
        .unwrap();
    stage.prepare(Some("scene:fixture-alt"));
    let frame = stage.frame().unwrap();
    let mut space = Space::new(
        &frame.graph,
        frame.node,
        &frame.scene.being,
        Path::new(""),
        Portraits::manual(),
    );
    space.camera.free = true;
    space.set_camera(Some(&frame.place), frame.scene.camera.clone());
    space.fit_screen(240.0, 480.0);
    for (id, yaw) in [("wide", 20.0_f32), ("side", 70.0)] {
        let shot = frame.scene.camera.as_ref().unwrap().shot(id).unwrap();
        assert_eq!(shot.yaw, yaw);
        look(&mut space, Through::Shot(id), None);
        assert_eq!(
            space.viewing(),
            &crate::space::dop::Viewing::Shot(id.into())
        );
        assert!(
            space
                .camera
                .eye()
                .distance(glam::Vec3::from_array(shot.eye()))
                < 1e-4
        );
    }
    for distance in [6.0, 11.0] {
        look(&mut space, Through::Shot("side"), Some(distance));
        assert!(space.camera.arrived());
        assert_eq!(space.camera.distance, distance);
        assert!((space.camera.eye().distance(space.camera.target) - distance).abs() < 1e-4);
    }
}
