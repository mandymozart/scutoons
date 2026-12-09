use crate::graph::{Graph, Kind};
use crate::push::Content;
use crate::scene::Scene;
#[cfg(target_arch = "wasm32")]
use crate::space::gpu::SpaceGpu;
#[cfg(not(target_arch = "wasm32"))]
use crate::space::values::Knobs;
use crate::space::{camera::GLIDE_S, figure::Figures, portrait::Portraits, values::Table, Space};
#[cfg(not(target_arch = "wasm32"))]
use crate::stage::{Over, Stage as Renderer, Tick};
use crate::story::Look;
use deck_kit::base::draw::Rect;
use deck_ui::story_editor::{CameraMark, Through};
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
    overview: Option<View>,
    preview: Option<View>,
    pub(super) rendered_shot: Option<String>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) curves: BTreeMap<String, deck_core::curve::Curve>,
    playhead: Option<PlayheadTime>,
}

#[derive(Clone, Copy)]
pub struct PlayheadTime {
    pub seconds: f64,
    pub bpm: f64,
    pub per_bar: u32,
    pub playing: bool,
}

impl PlayheadTime {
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
    pub(super) fn new(id: String, scene: Scene, content: Content) -> Result<Self, String> {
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
            overview: None,
            preview: None,
            rendered_shot: None,
            #[cfg(not(target_arch = "wasm32"))]
            curves: BTreeMap::new(),
            playhead: None,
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

    /// The scene from outside in the first place, if it has one, and through `camera` in the second.
    pub fn draw(
        &mut self,
        target: &mut Target<'_>,
        (scene_place, camera_place): (Option<Rect>, Rect),
        camera: Through<'_>,
        scene_look: &Look,
        assets: impl Fn(&Files) -> (Portraits, Figures),
    ) -> Picture<'_> {
        #[cfg(not(target_arch = "wasm32"))]
        let distance = match (self.playhead, camera) {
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
        let files = Files::of(&self.scene, &self.content);
        let setup = |preview: bool, size: (u32, u32)| {
            let (portraits, figures) = assets(&files);
            let mut space = Space::new(
                &self.graph,
                self.node,
                &self.scene.being,
                target.sets,
                portraits,
            );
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
        };
        if let (None, Some(size)) = (&self.overview, overview_size) {
            self.overview = Some(setup(false, size));
        }
        let camera = match camera {
            Through::Scene => Some(Through::Scene),
            Through::Shot(id) if self.cameras.iter().any(|c| c == id) => Some(Through::Shot(id)),
            _ => None,
        };
        if camera.is_some() && self.preview.is_none() {
            self.preview = Some(setup(true, camera_size));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let time = {
            let start = *self.start_time.get_or_insert(target.time);
            self.playhead
                .map_or((target.time - start).max(0.0), |p| p.seconds as f32)
        };
        #[cfg(target_arch = "wasm32")]
        let time = 0.0;
        let paint = ViewPaint {
            time,
            #[cfg(not(target_arch = "wasm32"))]
            graph: &self.graph,
            tempo: &self.tempo,
            playhead: self.playhead,
            look: scene_look,
            lighting_camera: camera,
        };
        let mut marks = Vec::new();
        let overview = self.overview.as_mut().zip(overview_size).map(|(overview, size)| {
            let fresh = overview.paint(target, size, None, &paint);
            marks = camera_marks(&overview.space, size);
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
        }
    }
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
    lighting_camera: Option<Through<'a>>,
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
    size: (u32, u32),
    fresh: bool,
}

impl View {
    fn new(target: &Target<'_>, space: Space, graph: &Graph, size: (u32, u32)) -> Self {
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
            texture: texture(target.device, size),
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
        match crate::look::carried(paint.look) {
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
            self.texture = texture(target.device, size);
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
        if let Some((camera, distance)) = camera {
            look(space, camera, distance);
        }
        let centre = space.stage_centre();
        let tempo = paint.playhead.map_or_else(
            || crate::tempo::Now {
                bpm: clock.bpm,
                per_bar: clock.per_bar,
                running: true,
                pos: crate::tempo::position(f64::from(time) * clock.bpm / 60.0, clock.per_bar),
            },
            PlayheadTime::clock,
        );
        space.update(dt, time, &mut self.knobs, &tempo, &|_, _| 0.0);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(renderer) = &mut self.renderer {
            renderer.sync_space(target.device, target.queue, space);
        }
        #[cfg(target_arch = "wasm32")]
        self.gpu.sync(target.device, target.queue, space);
        if let Some((camera, distance)) = camera {
            look(space, camera, distance);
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

fn texture(device: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::TextureView {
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
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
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
