//! Prepared scene parts. Meshes and pictures use the same asset slots as rig
//! bodies and stage media, including decoded video frames.
use super::object::{ObjectId, Thing};
use super::{figure::FigureDraw, Space};
#[cfg(any(feature = "gpu", test))]
use super::layers::Plane;
#[cfg(any(feature = "gpu", test))]
use crate::cast::Picture;
use crate::scene_parts::{frames_with_tracking, PartContent, ScenePart};
use glam::{Mat4, Vec3};

pub(super) enum Draw {
    Figure(usize),
    // the picture's slot is read only by the plane pass (`part_planes`) – a build without `gpu` asks for no slot
    #[cfg(any(feature = "gpu", test))]
    Plane(usize),
    /// a printed rectangle (a surface's sheet, a target's picture): `half` metres across/up of its centre
    #[cfg(any(feature = "gpu", test))]
    Sheet { picture: Option<usize>, half: [f32; 2] },
    /// a directional light: its colour times its intensity, its softness and the camera shots it lights (none: all)
    Light { rgb: [f32; 3], soft: Option<f32>, shots: Vec<String> },
    Group,
}

pub(super) struct Placed {
    id: String,
    /// the thing it is (object.rs), taken from `id` once
    object: ObjectId,
    world: Mat4,
    parent: Mat4,
    draw: Draw,
    /// phone view: what stands on a target hides until the target is found
    hidden: bool,
    /// the module node whose look shades it: its own `shading`, else its nearest parent's (#1140)
    shading: Option<String>,
}

pub(super) fn item_frame(parts: &[Placed], id: &str) -> Option<Mat4> {
    parts.iter().find(|part| part.id == id).map(|part| part.world)
}

impl Space {
    pub fn set_parts(&mut self, parts: &[ScenePart]) {
        self.place_parts(parts, None);
    }

    /// The parts as a phone finds them (`tracking` = the scene's found targets): what stands on a target not found is
    /// not drawn.
    pub fn set_parts_found(&mut self, parts: &[ScenePart], tracking: &crate::scene_targets::Tracking) {
        self.place_parts(parts, Some(tracking));
    }

    fn place_parts(&mut self, parts: &[ScenePart], tracking: Option<&crate::scene_targets::Tracking>) {
        let Ok(transforms) = frames_with_tracking(parts, |id| tracking.and_then(|t| t.pose(id)).map(|p| p.matrix())) else {
            self.parts.clear();
            return;
        };
        let ids: std::collections::HashMap<&str, usize> = parts.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
        let hidden = |mut i: usize| -> bool {
            let Some(tracking) = tracking else { return false };
            while let Some(parent) = parts[i].parent.as_deref() {
                let Some(&j) = ids.get(parent) else { return false };
                if matches!(parts[j].content, PartContent::Target { .. }) && !tracking.seen(&parts[j].id) {
                    return true;
                }
                i = j;
            }
            false
        };
        let shading = |mut i: usize| -> Option<String> {
            for _ in 0..parts.len() {
                if let Some(node) = &parts[i].shading {
                    return Some(node.clone());
                }
                i = *ids.get(parts[i].parent.as_deref()?)?;
            }
            None
        };
        let models = self.part_models();
        self.parts.clear();
        for (i, (part, (world, parent))) in parts.iter().zip(transforms).enumerate() {
            let draw = match &part.content {
                PartContent::Model { .. } => part.content.file().map(|file| Draw::Figure(self.figures.request_body(file))).unwrap_or(Draw::Group),
                #[cfg(any(feature = "gpu", test))]
                PartContent::Image { .. } | PartContent::Video { .. } => part.content.file().map(|file| Draw::Plane(self.portraits.picture(Picture::media(file)))).unwrap_or(Draw::Group),
                #[cfg(not(any(feature = "gpu", test)))]
                PartContent::Image { .. } | PartContent::Video { .. } => Draw::Group,
                #[cfg(any(feature = "gpu", test))]
                PartContent::Surface { width, height } => Draw::Sheet { picture: None, half: [*width * 0.5, *height * 0.5] },
                #[cfg(any(feature = "gpu", test))]
                PartContent::Target { width, height, image, .. } => {
                    let picture = image.strip_prefix("image:").filter(|f| !f.is_empty()).map(|file| self.portraits.picture(Picture::media(file)));
                    Draw::Sheet { picture, half: [*width * 0.5, *height * 0.5] }
                }
                #[cfg(not(any(feature = "gpu", test)))]
                PartContent::Surface { .. } | PartContent::Target { .. } => Draw::Group,
                PartContent::Group | PartContent::Geo { .. } => Draw::Group,
                PartContent::Light { colour, intensity, soft, shots } => Draw::Light { rgb: colour.map(|c| c * intensity), soft: *soft, shots: shots.clone() },
            };
            self.parts.push(Placed { id: part.id.clone(), object: ObjectId::of(Thing::Part(&part.id)), world, parent, draw, hidden: hidden(i), shading: shading(i) });
        }
        if self.cast.iter().any(|member| member.parent.is_some()) {
            self.place_cast();
        }
        if models != self.part_models() {
            self.generation += 1;
        }
    }

    pub fn part_origin(&self, index: usize) -> Option<Vec3> {
        Some(self.parts.get(index)?.world.transform_point3(Vec3::ZERO))
    }

    /// Point on the camera-facing plane through the part. Valid in perspective
    /// and orthographic views, including a front view parallel to the ground.
    pub fn part_plane_point(&self, x: f32, y: f32, origin: Vec3) -> Option<Vec3> {
        let normal = (self.camera.eye() - self.camera.target).normalize_or_zero();
        let ray = self.camera.ray(x, y, self.view.0, self.view.1);
        let denom = ray.dir.dot(normal);
        let distance = (origin - ray.origin).dot(normal) / denom;
        (denom.abs() > 1e-5 && distance > 0.).then(|| ray.origin + ray.dir * distance)
    }

    /// Convert a world displacement into the selected part's parent coordinates.
    pub fn part_displacement(&self, index: usize, delta: Vec3) -> Option<Vec3> {
        Some(self.parts.get(index)?.parent.inverse().transform_vector3(delta))
    }

    pub(super) fn part_models(&self) -> usize {
        self.parts.iter().filter(|p| matches!(p.draw, Draw::Figure(_))).count()
    }

    pub(super) fn part_figures(&self, out: &mut Vec<FigureDraw>) {
        for p in self.parts.iter().filter(|p| !p.hidden) {
            if let Draw::Figure(slot) = p.draw {
                if self.figures.ready(slot) {
                    let look = self.shading.index(p.shading.as_deref());
                    out.push(FigureDraw { slot, clip: None, world: p.world, glow: 0., hue: 0., pulse: 0., object: p.object, look });
                }
            }
        }
    }

    #[cfg(any(feature = "gpu", test))]
    pub(crate) fn part_planes(&self, out: &mut Vec<Plane>) {
        for p in self.parts.iter().filter(|p| !p.hidden) {
            // a printed sheet or target: its plane is its local XZ (down the print is +Z)
            if let Draw::Sheet { picture, half } = &p.draw {
                if picture.is_none_or(|slot| self.portraits.ready(slot)) {
                    out.push(Plane {
                        layer: usize::MAX, picture: *picture, middle: p.world.transform_point3(Vec3::ZERO),
                        across: p.world.transform_vector3(Vec3::X * half[0]),
                        up: p.world.transform_vector3(Vec3::NEG_Z * half[1]), uv: [0., 0., 1., 1.], object: p.object,
                    });
                }
            }
            if let Draw::Plane(slot) = p.draw {
                if self.portraits.ready(slot) {
                    let aspect = self.portraits.slots[slot].aspect;
                    out.push(Plane {
                        layer: usize::MAX, picture: Some(slot), middle: p.world.transform_point3(Vec3::ZERO),
                        across: p.world.transform_vector3(Vec3::X * aspect * 0.5),
                        up: p.world.transform_vector3(Vec3::Y * 0.5), uv: [0., 0., 1., 1.], object: p.object,
                    });
                }
            }
        }
    }

    /// A negative range in the existing light buffer denotes a directional
    /// source. The xyz vector points from the lit surface toward the light.
    pub(super) fn part_lights(&self, out: &mut [[f32; 8]]) -> usize {
        let lights = self.shot_lights().map(|(dir, [r, g, b], _)| [dir.x, dir.y, dir.z, -1., r, g, b, 0.]);
        out.iter_mut().zip(lights).map(|(slot, light)| *slot = light).count()
    }

    /// The light parts that light the view through the camera shot `shot` (none: no shot), in the scene's order – the
    /// direction toward each light, its colour times its intensity and its softness. A light naming shots lights only those.
    pub(super) fn part_lights_for<'a>(&'a self, shot: Option<&'a str>) -> impl Iterator<Item = (Vec3, [f32; 3], Option<f32>)> + 'a {
        self.part_lights_between(shot, shot, 1.0)
    }

    /// The light parts on the way `u` (0..1) from shot `from` to shot `to`: a light of `from` alone fades out, one of
    /// `to` alone fades in, one lighting both (or every view) stays.
    pub(super) fn part_lights_between<'a>(&'a self, from: Option<&'a str>, to: Option<&'a str>, u: f32) -> impl Iterator<Item = (Vec3, [f32; 3], Option<f32>)> + 'a {
        let lights = |shot: Option<&str>, shots: &[String]| shots.is_empty() || shot.is_some_and(|s| shots.iter().any(|x| x == s));
        self.parts.iter().filter_map(move |p| match &p.draw {
            Draw::Light { rgb, soft, shots } => {
                let share = |shot, part: f32| if lights(shot, shots) { part } else { 0.0 };
                let w = if from == to { share(to, 1.0) } else { share(from, 1.0 - u) + share(to, u) };
                (w > 0.0).then(|| (p.world.transform_vector3(Vec3::Z).normalize_or_zero(), rgb.map(|c| c * w), *soft))
            }
            _ => None,
        })
    }
}
