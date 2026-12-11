//! The tracker's numbers (8th Wall's XrController) in the deck's conventions. The one place this happens.
//!
//! The tracker: right-handed, the camera looks along its −Z, lengths in units of its own, a found picture in its XY
//! plane (+Y up the print, +Z out of it), a column-major OpenGL projection (depth −1..1). The deck: metres, a target in
//! its XZ plane (+Z down the print, +Y out of it, `space/parts.rs`), XYZ degrees, depth 0..1 (`space/camera.rs`).
use crate::scene_parts::PartTransform;
use crate::space::camera::Held;
use glam::{EulerRot, Mat4, Quat, Vec3, Vec4};

/// A found picture as the tracker reports it: position (3), rotation (4, xyzw), scale, scaled width, and the picture's
/// share of the tracked frame's width (the frame around a picture that is not 3:4).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sighting {
    position: Vec3,
    rotation: Quat,
    /// the printed picture's width in the tracker's units
    width: f32,
}

impl Sighting {
    pub const NUMBERS: usize = 10;

    /// none: not finite, no rotation or no width
    pub fn read(n: &[f64]) -> Option<Sighting> {
        let n = numbers::<{ Sighting::NUMBERS }>(n)?;
        let width = n[7] * n[8] * n[9];
        (width.is_finite() && width > 0.0).then_some(Sighting { position: Vec3::new(n[0], n[1], n[2]), rotation: rotation(&n[3..7])?, width })
    }

    /// how many metres one of the tracker's units is, for a print `printed` metres wide
    pub fn metres(&self, printed: f32) -> f32 {
        printed / self.width
    }

    /// the target's frame in the scene
    pub fn pose(&self, metres: f32) -> PartTransform {
        let turn = self.rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        let (x, y, z) = turn.normalize().to_euler(EulerRot::XYZ);
        PartTransform { position: (self.position * metres).into(), rotation: [x, y, z].map(f32::to_degrees), scale: [1.0; 3] }
    }
}

/// The tracked camera of one frame: position (3), rotation (4, xyzw), projection (16, column-major).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tracked {
    position: Vec3,
    rotation: Quat,
    lens: Mat4,
}

impl Tracked {
    pub const NUMBERS: usize = 23;

    /// none: not finite, no rotation or no lens
    pub fn read(n: &[f64]) -> Option<Tracked> {
        let n = numbers::<{ Tracked::NUMBERS }>(n)?;
        let lens = Mat4::from_cols_slice(&n[7..23]);
        (lens.x_axis.x != 0.0 && lens.y_axis.y != 0.0).then_some(Tracked { position: Vec3::new(n[0], n[1], n[2]), rotation: rotation(&n[3..7])?, lens })
    }

    /// The camera in the scene. The lens keeps its shape and its centre; its near and far planes are in the tracker's
    /// units and become metres with everything else.
    pub fn held(&self, metres: f32) -> Held {
        let half = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::new(0.0, 0.0, 0.5, 0.0), Vec4::new(0.0, 0.0, 0.5, 1.0));
        Held {
            pose: Mat4::from_rotation_translation(self.rotation, self.position * metres),
            proj: half * self.lens * Mat4::from_scale(Vec3::splat(1.0 / metres)),
        }
    }
}

fn numbers<const N: usize>(n: &[f64]) -> Option<[f32; N]> {
    let n: [f64; N] = n.try_into().ok()?;
    n.iter().all(|v| v.is_finite()).then(|| n.map(|v| v as f32))
}

fn rotation(n: &[f32]) -> Option<Quat> {
    let q = Quat::from_slice(n);
    (q.length_squared() > 1e-6).then(|| q.normalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    const A3: f32 = 0.297;

    /// an OpenGL perspective as the tracker gives it, its centre off by `off` (clip units)
    fn lens(fov_y: f32, aspect: f32, off: [f32; 2]) -> Mat4 {
        let mut m = Mat4::perspective_rh_gl(fov_y, aspect, 0.01, 1000.0);
        (m.z_axis.x, m.z_axis.y) = (off[0], off[1]);
        m
    }

    fn tracked(position: Vec3, rotation: Quat, lens: Mat4) -> Tracked {
        let n: Vec<f64> = position.to_array().into_iter().chain(rotation.to_array()).chain(lens.to_cols_array()).map(f64::from).collect();
        Tracked::read(&n).unwrap()
    }

    fn sighting(position: Vec3, rotation: Quat, scale: f32, scaled_width: f32, share: f32) -> Sighting {
        let n: Vec<f64> = position.to_array().into_iter().chain(rotation.to_array()).chain([scale, scaled_width, share]).map(f64::from).collect();
        Sighting::read(&n).unwrap()
    }

    /// where a point of the print lands: `x` right and `y` up from its middle, in widths of the print – on the deck's way
    fn deck(c: &Tracked, s: &Sighting, x: f32, y: f32) -> Vec3 {
        let m = s.metres(A3);
        let held = c.held(m);
        let world = s.pose(m).matrix().transform_point3(Vec3::new(x * A3, 0.0, -y * A3));
        (held.proj * held.pose.inverse()).project_point3(world)
    }

    /// the same point on the tracker's own way (what today's reader does in three.js)
    fn tracker(c: &Tracked, s: &Sighting, x: f32, y: f32) -> Vec3 {
        let world = s.position + s.rotation * (Vec3::new(x, y, 0.0) * s.width);
        (c.lens * Mat4::from_rotation_translation(c.rotation, c.position).inverse()).project_point3(world)
    }

    #[test]
    fn every_corner_lands_where_the_tracker_sees_it() {
        let turns = [
            Quat::IDENTITY,
            Quat::from_euler(EulerRot::YXZ, 0.5, -0.3, 0.0),
            Quat::from_euler(EulerRot::YXZ, -0.7, 0.4, 2.1),
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        ];
        for camera in turns {
            for print in turns {
                for (scale, off) in [(1.0, [0.0; 2]), (0.35, [0.08, -0.05]), (4.0, [0.0, 0.1])] {
                    let c = tracked(Vec3::new(0.3, 2.0, -0.4), camera, lens(1.0, 0.46, off));
                    let s = sighting(c.position + camera * Vec3::new(0.1, -0.2, -3.0), camera * print, scale, 0.75, 0.94);
                    for (x, y) in [(-0.5, 0.7), (0.5, 0.7), (0.5, -0.7), (-0.5, -0.7), (0.0, 0.0)] {
                        let (d, t) = (deck(&c, &s, x, y), tracker(&c, &s, x, y));
                        assert!((d - t).truncate().length() < 2e-3, "{camera} {print} {scale}: {d} {t}");
                        assert!((d.z - (t.z + 1.0) * 0.5).abs() < 1e-4, "depth 0..1 for −1..1: {d} {t}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_rolled_phone_rolls_the_picture() {
        let straight = sighting(Vec3::new(0.0, 0.0, -2.0), Quat::IDENTITY, 1.0, 1.0, 1.0);
        let at = |roll: f32| deck(&tracked(Vec3::ZERO, Quat::from_rotation_z(roll), lens(1.0, 1.0, [0.0; 2])), &straight, 0.0, 0.5);
        assert!(at(0.0).x.abs() < 1e-5 && at(0.0).y > 0.2, "up the print is up: {}", at(0.0));
        let turned = at(std::f32::consts::FRAC_PI_2);
        assert!(turned.y.abs() < 1e-5 && turned.x > 0.2, "the phone turned left: up the print is to the right, {turned}");
    }

    #[test]
    fn the_print_is_as_wide_and_as_far_as_it_is() {
        let s = sighting(Vec3::new(0.0, 0.0, -4.0), Quat::IDENTITY, 2.0, 0.75, 0.9);
        let m = s.metres(A3);
        assert!((m * s.width - A3).abs() < 1e-6);
        assert!((s.pose(m).position[2] + 4.0 * A3 / 1.35).abs() < 1e-6, "four units away, the print 1.35 units wide");
        assert!(s.pose(m).valid() && s.pose(m).scale == [1.0; 3], "what the core's tracking takes");
    }

    #[test]
    fn the_print_lies_in_its_plane_and_faces_the_camera() {
        let frame = sighting(Vec3::new(0.0, 0.0, -1.0), Quat::IDENTITY, 1.0, 1.0, 1.0).pose(1.0).matrix();
        assert!(frame.transform_vector3(Vec3::Y).abs_diff_eq(Vec3::Z, 1e-6), "out of the print is toward the camera");
        assert!(frame.transform_vector3(Vec3::Z).abs_diff_eq(Vec3::NEG_Y, 1e-6), "down the print is down");
        assert!(frame.transform_vector3(Vec3::X).abs_diff_eq(Vec3::X, 1e-6), "not mirrored");
    }

    #[test]
    fn numbers_that_are_no_pose_are_refused() {
        let good: Vec<f64> = vec![0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
        assert!(Sighting::read(&good).is_some());
        for (i, v) in [(0, f64::NAN), (6, 0.0), (7, 0.0), (9, f64::INFINITY)] {
            let mut bad = good.clone();
            bad[i] = v;
            assert_eq!(Sighting::read(&bad), None, "{i} = {v}");
        }
        assert_eq!(Sighting::read(&good[..9]), None);
        assert_eq!(Tracked::read(&[0.0; Tracked::NUMBERS]), None);
    }
}
