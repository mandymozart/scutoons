use crate::graph::{Graph, Kind};
use crate::push::Content;
use crate::scene::Scene;
use crate::space::{
    camera::GLIDE_S, figure::Figures, gpu::SpaceGpu, portrait::Portraits, values::Table, Space,
};
use deck_kit::base::draw::Rect;
use deck_ui::story_editor::{CameraMark, StageLayout, Through};
#[cfg(not(target_arch = "wasm32"))]
use std::collections::BTreeMap;
use std::path::Path;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

pub struct Target<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub scale: f32,
    pub ground: [f32; 3],
    pub sets: &'a Path,
}

pub struct Picture<'a> {
    pub overview: (&'a wgpu::TextureView, bool),
    pub camera: Option<(&'a wgpu::TextureView, bool)>,
    pub marks: Vec<CameraMark>,
}

pub struct Frame {
    place: String,
    scene: Scene,
    graph: Graph,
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
        let refs = Refs { bpm: Some(self.bpm), per_bar: Some(self.per_bar), ..Refs::default() };
        let time = convert(self.seconds, Unit::Seconds, curve.time_base().unit(), &refs)?;
        curve.value_at(time).map(|d| d as f32).filter(|d| d.is_finite() && *d > 0.0)
    }
}

impl Frame {
    pub(super) fn new(id: String, scene: Scene, content: Content) -> Result<Self, String> {
        let graph = Graph::build(&scene).map_err(|why| why.to_string())?;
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
            place: format!("scene:{id}"),
            scene,
            graph,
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

    pub fn cameras(&self) -> &[String] {
        &self.cameras
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_playhead(&mut self, playhead: Option<PlayheadTime>) {
        self.playhead = playhead;
    }

    pub fn draw(
        &mut self,
        target: &mut Target<'_>,
        layout: StageLayout,
        camera: Through<'_>,
        scene_look: deck_story::story::SceneLook,
        assets: impl Fn() -> (Portraits, Figures),
    ) -> Picture<'_> {
        #[cfg(not(target_arch = "wasm32"))]
        let distance = match (self.playhead, camera) {
            (Some(time), Through::Shot(id)) => self.curves.get(&format!("camera.shot.{id}.distance"))
                .and_then(|curve| time.distance(curve)),
            _ => None,
        };
        #[cfg(target_arch = "wasm32")]
        let distance = None;
        let overview_size = size(layout.scene, target.scale);
        let camera_size = size(layout.camera, target.scale);
        let setup = |preview: bool, size: (u32, u32)| {
            let (portraits, figures) = assets();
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
            space.set_looks(&self.content);
            space.set_camera(Some(&self.place), self.scene.camera.clone());
            space.fit_screen(size.0 as f32, size.1 as f32);
            if !preview {
                frame_overview(&mut space, size);
            }
            View::new(target, space, &self.graph, size)
        };
        let overview = self
            .overview
            .get_or_insert_with(|| setup(false, overview_size));
        let camera = match camera {
            Through::Scene => Some(Through::Scene),
            Through::Shot(id) if self.cameras.iter().any(|c| c == id) => Some(Through::Shot(id)),
            _ => None,
        };
        if camera.is_some() && self.preview.is_none() {
            self.preview = Some(setup(true, camera_size));
        }
        overview.space.scene_look = scene_look;
        let fresh = overview.paint(target, overview_size, None, self.playhead);
        let fraction =
            |(x, y): (f32, f32)| (x / overview_size.0 as f32, y / overview_size.1 as f32);
        let marks = overview
            .space
            .camera_frusta()
            .into_iter()
            .filter_map(|(id, f, _)| {
                let eye = fraction(overview.space.to_pixel(f.eye)?);
                let sight = overview
                    .space
                    .segment_to_pixels(f.eye, f.aim)
                    .map(|(a, b)| (fraction(a), fraction(b)));
                Some(CameraMark {
                    id: id?,
                    eye,
                    sight,
                })
            })
            .collect();
        self.rendered_shot = None;
        let camera_texture = self
            .preview
            .as_mut()
            .filter(|_| camera.is_some())
            .map(|preview| {
                preview.space.scene_look = scene_look;
                let fresh = preview.paint(target, camera_size, camera.map(|camera| (camera, distance)), self.playhead);
                if let crate::space::dop::Viewing::Shot(id) = preview.space.viewing() {
                    self.rendered_shot = Some(id.clone());
                }
                (&preview.texture, fresh)
            });
        Picture {
            overview: (&overview.texture, fresh),
            camera: camera_texture,
            marks,
        }
    }
}

fn frame_overview(space: &mut Space, (width, height): (u32, u32)) {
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

struct View {
    space: Space,
    knobs: Table,
    gpu: SpaceGpu,
    texture: wgpu::TextureView,
    size: (u32, u32),
    fresh: bool,
}

impl View {
    fn new(target: &Target<'_>, space: Space, graph: &Graph, size: (u32, u32)) -> Self {
        Self {
            gpu: SpaceGpu::new(target.device, target.queue, &space, FORMAT, size),
            texture: texture(target.device, size),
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
        playhead: Option<PlayheadTime>,
    ) -> bool {
        let resized = self.size != size;
        if resized {
            self.texture = texture(target.device, size);
            self.gpu.resize(target.device, size);
            self.size = size;
            self.fresh = true;
        }
        self.space.fit_screen(size.0 as f32, size.1 as f32);
        self.space.set_ground(target.ground);
        if let Some((camera, distance)) = camera {
            look(&mut self.space, camera, distance);
        }
        let centre = self.space.stage_centre();
        let seconds = playhead.map_or(0.0, |time| time.seconds as f32);
        self.space.update(
            0.0,
            seconds,
            &mut self.knobs,
            &playhead.map_or_else(crate::tempo::Now::default, PlayheadTime::clock),
            &|_, _| 0.0,
        );
        self.gpu.sync(target.device, target.queue, &mut self.space);
        if let Some((camera, distance)) = camera {
            if centre != self.space.stage_centre() || !self.space.camera.arrived() {
                look(&mut self.space, camera, distance);
            }
        } else if resized || centre != self.space.stage_centre() {
            frame_overview(&mut self.space, size);
        }
        self.gpu.draw(
            target.queue,
            target.encoder,
            &self.texture,
            size,
            &self.space,
            seconds,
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
