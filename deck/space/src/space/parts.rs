//! Prepared scene parts. Meshes and pictures use the same asset slots as rig
//! bodies and stage media, including decoded video frames.
use super::{figure::FigureDraw, Space};
#[cfg(any(feature = "gpu", test))]
use super::layers::Plane;
#[cfg(any(feature = "gpu", test))]
use crate::cast::Picture;
use crate::scene_parts::{frames, PartContent, ScenePart};
use glam::{Mat4, Vec3};

pub(super) enum Draw {
    Figure(usize),
    // the picture's slot is read only by the plane pass (`part_planes`) – a build without `gpu` asks for no slot
    #[cfg(any(feature = "gpu", test))]
    Plane(usize),
    Light([f32; 3]),
    Group,
}

pub(super) struct Placed {
    id: String,
    world: Mat4,
    parent: Mat4,
    draw: Draw,
}

pub(super) fn item_frame(parts: &[Placed], id: &str) -> Option<Mat4> {
    parts.iter().find(|part| part.id == id).map(|part| part.world)
}

impl Space {
    pub fn set_parts(&mut self, parts: &[ScenePart]) {
        let Ok(transforms) = frames(parts) else {
            self.parts.clear();
            return;
        };
        let models = self.part_models();
        self.parts.clear();
        for (part, (world, parent)) in parts.iter().zip(transforms) {
            let draw = match &part.content {
                PartContent::Model { .. } => part.content.file().map(|file| Draw::Figure(self.figures.request_body(file))).unwrap_or(Draw::Group),
                #[cfg(any(feature = "gpu", test))]
                PartContent::Image { .. } | PartContent::Video { .. } => part.content.file().map(|file| Draw::Plane(self.portraits.picture(Picture::media(file)))).unwrap_or(Draw::Group),
                #[cfg(not(any(feature = "gpu", test)))]
                PartContent::Image { .. } | PartContent::Video { .. } => Draw::Group,
                PartContent::Group | PartContent::Surface { .. } | PartContent::Target { .. } | PartContent::Geo { .. } => Draw::Group,
                PartContent::Light { colour, intensity } => Draw::Light(colour.map(|c| c * intensity)),
            };
            self.parts.push(Placed { id: part.id.clone(), world, parent, draw });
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
        for p in &self.parts {
            if let Draw::Figure(slot) = p.draw {
                if self.figures.ready(slot) {
                    out.push(FigureDraw { slot, clip: None, world: p.world, glow: 0., hue: 0., pulse: 0. });
                }
            }
        }
    }

    #[cfg(any(feature = "gpu", test))]
    pub(super) fn part_planes(&self, out: &mut Vec<Plane>) {
        for p in &self.parts {
            if let Draw::Plane(slot) = p.draw {
                if self.portraits.ready(slot) {
                    let aspect = self.portraits.slots[slot].aspect;
                    out.push(Plane {
                        layer: usize::MAX, picture: Some(slot), middle: p.world.transform_point3(Vec3::ZERO),
                        across: p.world.transform_vector3(Vec3::X * aspect * 0.5),
                        up: p.world.transform_vector3(Vec3::Y * 0.5), uv: [0., 0., 1., 1.],
                    });
                }
            }
        }
    }

    /// A negative range in the existing light buffer denotes a directional
    /// source. The xyz vector points from the lit surface toward the light.
    pub(super) fn part_lights(&self, out: &mut [[f32; 8]]) -> usize {
        let lights = self.parts.iter().filter_map(|p| match p.draw {
            Draw::Light([r, g, b]) => {
                let dir = p.world.transform_vector3(Vec3::Z).normalize_or_zero();
                Some([dir.x, dir.y, dir.z, -1., r, g, b, 0.])
            }
            _ => None,
        });
        out.iter_mut().zip(lights).map(|(slot, light)| *slot = light).count()
    }
}
