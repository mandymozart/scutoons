//! The orbit camera (#188): it orbits the being – a mouse drag turns it, the wheel / keys move it in and out, R resets it. Right-handed, Y up, wgpu's
//! depth range 0..1 (glam's `perspective_rh`). `ray` turns a pixel into a world ray for picking. It stands still
//! unless touched (owner 2026-10-31: "The turning camera isn't needed. It's enough that I can orbit."); a scene may
//! turn it slowly by itself once idle (`auto`, the space node's `auto_turn = true`).
use glam::{Mat4, Vec3, Vec4Swizzles};

/// seconds without input before the auto-orbit starts (it eases in over the next two)
pub const IDLE_S: f32 = 4.0;
/// the auto-orbit's speed (rad / s – a turn in ~2 minutes)
pub const AUTO_RAD_S: f32 = 0.05;
const PITCH_MIN: f32 = -1.2;
const PITCH_MAX: f32 = 1.4;
/// a free camera's limit: just short of the poles, where "up" would be undefined
const POLE: f32 = 1.56;
/// the vertical field of view a camera has unless a shot says otherwise (rad)
pub const FOV_Y: f32 = 55.0 * std::f32::consts::PI / 180.0;
/// the zoom glides to where the wheel / pinch sent it (owner 2026-10-31: "a bit of damping … it should ease in and
/// smooth out. Flowing", #224): the time constant of the distance's ease, s – ~95 % there after 3 of them
pub const ZOOM_EASE_S: f32 = 0.12;
/// #224: the focus glides the same way – to a tapped knob, back to the being: the time constant of the target's ease, s
pub const FOCUS_EASE_S: f32 = 0.2;
/// a screen held upright sees as much across as a landscape one from top to bottom, at most this wide (rad)
pub const PORTRAIT_FOV_MAX: f32 = 75.0 * std::f32::consts::PI / 180.0;
/// the narrowest lens a perspective ↔ orthographic blend passes through (rad), far back from its aim
pub const BLEND_FOV: f32 = 0.5 * std::f32::consts::PI / 180.0;
/// the free view blends between perspective and orthographic in this long (s), on its own clock (osct's)
pub const ORTHO_BLEND_S: f32 = 0.25;
/// a snap to an axis view, a focus and Home fly there in this long (s), eased out (osct's; a shot's glide is `GLIDE_S`)
pub const FLIGHT_S: f32 = 0.35;

/// The six views along the world's axes (Blender's numpad views, osct's gizmo) in the deck's frame: y up, the front on
/// +z (where the default view looks from), the right on +x. Blender and osct are z up with the front on −y; mapped so the
/// gizmo's balls and the numpad agree: +z Front (numpad 1), +x Right (3), +y Top (7), the minus sides Back, Left and
/// Bottom (Ctrl). Top looks down with x to the right and the back up the screen; Bottom looks up with the front up the
/// screen – Blender's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisView {
    Front,
    Back,
    Right,
    Left,
    Top,
    Bottom,
}

impl AxisView {
    /// the view from the plus or the minus side of world axis `axis` (0 x, 1 y, 2 z)
    pub fn of_axis(axis: usize, plus: bool) -> AxisView {
        match (axis, plus) {
            (0, true) => AxisView::Right,
            (0, false) => AxisView::Left,
            (1, true) => AxisView::Top,
            (1, false) => AxisView::Bottom,
            (_, true) => AxisView::Front,
            (_, false) => AxisView::Back,
        }
    }

    pub fn opposite(self) -> AxisView {
        match self {
            AxisView::Front => AxisView::Back,
            AxisView::Back => AxisView::Front,
            AxisView::Right => AxisView::Left,
            AxisView::Left => AxisView::Right,
            AxisView::Top => AxisView::Bottom,
            AxisView::Bottom => AxisView::Top,
        }
    }

    /// the orbit's yaw and pitch that look from this side (just short of the poles for top and bottom)
    pub fn angles(self) -> (f32, f32) {
        use std::f32::consts::{FRAC_PI_2, PI};
        match self {
            AxisView::Right => (FRAC_PI_2, 0.0),
            AxisView::Left => (-FRAC_PI_2, 0.0),
            AxisView::Top => (0.0, POLE),
            AxisView::Bottom => (0.0, -POLE),
            AxisView::Front => (0.0, 0.0),
            AxisView::Back => (PI, 0.0),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            AxisView::Front => "front",
            AxisView::Back => "back",
            AxisView::Right => "right",
            AxisView::Left => "left",
            AxisView::Top => "top",
            AxisView::Bottom => "bottom",
        }
    }
}

/// The free view's field of view on a screen of `aspect` (w / h): `FOV_Y` on a landscape one; upright, it widens with the
/// height (at most `PORTRAIT_FOV_MAX`). A shot's own lens is not widened (Space `fit_screen`).
pub fn screen_fov(aspect: f32) -> f32 {
    if aspect >= 1.0 {
        return FOV_Y;
    }
    (2.0 * ((FOV_Y * 0.5).tan() / aspect.max(1e-3)).atan()).min(PORTRAIT_FOV_MAX)
}

/// One end of a lens blend: the vertical field of view (rad), the orthographic view height if it is one (m), the distance
/// from the aim (m).
pub type LensEnd = (f32, Option<f32>, f32);

/// Between a perspective and an orthographic end, `u` of the way, as a dolly zoom: the lens narrows (or opens) while the
/// eye backs off (or comes in), so the view's height at the aim glides from one end's to the other's and the picture
/// flattens without a jump. The (field of view, distance) of the perspective view in between – it is orthographic only at
/// that end. None when both ends project alike.
pub fn projection_blend(from: LensEnd, to: LensEnd, u: f32) -> Option<(f32, f32)> {
    let (persp, o) = match (from.1, to.1) {
        (None, Some(_)) => (from, u),
        (Some(_), None) => (to, 1.0 - u),
        _ => return None,
    };
    let height = |e: LensEnd| e.1.unwrap_or_else(|| 2.0 * e.2 * (e.0 * 0.5).tan());
    let h = height(from) + (height(to) - height(from)) * u.clamp(0.0, 1.0);
    let tan = ((persp.0 * 0.5).tan() * (1.0 - o.clamp(0.0, 1.0))).max((BLEND_FOV * 0.5).tan());
    Some((2.0 * tan.atan(), h / (2.0 * tan)))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ray {
    pub origin: Vec3,
    /// unit length
    pub dir: Vec3,
}

impl Ray {
    /// the nearest t ≥ 0 where the ray meets the sphere, if it does
    pub fn sphere(&self, center: Vec3, radius: f32) -> Option<f32> {
        let oc = self.origin - center;
        let b = oc.dot(self.dir);
        let c = oc.length_squared() - radius * radius;
        let disc = b * b - c;
        if disc < 0.0 {
            return None;
        }
        let s = disc.sqrt();
        let t = if -b - s >= 0.0 { -b - s } else { -b + s };
        (t >= 0.0).then_some(t)
    }
}

/// #224: the camera's view as the knobs need it to stay reachable close up (being.rs `fold`): the eye, its axes, the
/// half-view's tangents (w / h), and the least depth a knob keeps in front of the eye
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub eye: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub tan_x: f32,
    pub tan_y: f32,
    pub min_depth: f32,
}

/// a camera to look through: where it aims, from which side, how far and how wide
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub target: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov_y: f32,
    /// an orthographic view's height (m); none = perspective
    pub ortho: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    pub target: Vec3,
    /// where the focus glides to (`target` follows it in `step`, #224)
    pub goal: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    /// where the zoom glides to (`distance` follows it in `step`)
    pub want: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    /// vertical field of view (rad)
    pub fov_y: f32,
    /// seconds since the last input
    pub idle: f32,
    /// turn slowly by itself once idle (the space node's `auto_turn`; off by default)
    pub auto: bool,
    /// an editor's camera (#454): the pivot stays where the hand put it, the pitch goes to the poles
    pub free: bool,
    /// the camera looked through: the view glides to it and stays until a hand moves the view
    pub through: Option<Shot>,
    /// an orthographic view's height (m); none = perspective
    pub ortho: Option<f32>,
    /// mid perspective ↔ orthographic blend: far back with a long lens; a hand leaving it brings the eye in as the lens
    /// opens, the view's height held
    pub far_back: bool,
    /// the free view orthographic by hand (numpad 5): it stays through an orbit
    pub ortho_hand: bool,
    /// orthographic because the view snapped to an axis: the first orbit leaves the axis view and this with it
    pub ortho_auto: bool,
    /// the axis view the free view snapped to; none once orbited away
    pub axis_view: Option<AxisView>,
    /// how far the free view's orthographic blend has come: 0 perspective … 1 orthographic
    flat: f32,
    /// the free view flying to a view (a snap, a focus, Home)
    flight: Option<Flight>,
    /// a hand moved the view since the last `take_touched` (a playing move stops)
    touched: bool,
    home: (f32, f32, f32),
    /// the field of view to go back to when the view leaves a camera
    free_fov: f32,
    /// the free view the camera left for a shot: `go_free` glides back to it
    free_view: Option<Shot>,
    /// gliding back to the free view: on arrival the camera is free again
    returning: bool,
    /// a hand left a shot: the field of view glides back to the free one
    fov_back: bool,
    /// the view a glide into `through` started from, and how long it has run (s)
    glide_from: Shot,
    glide_t: f32,
    /// where a motion module moved the camera this frame, on top of all the above: the picture's view (none: the base)
    pub over: Option<Over>,
    /// a tracked phone's camera: it is the picture's view and lens whole, its roll with it
    #[cfg(any(feature = "way-b", test))]
    pub held: Option<Held>,
}

/// A tracked camera: its pose in the scene (metres) and its lens in the deck's clip space (depth 0..1).
#[cfg(any(feature = "way-b", test))]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub pose: Mat4,
    pub proj: Mat4,
}

/// A camera's view as a motion module left it (space/motion.rs): eye and aim, the vertical field of view, an orthographic
/// view's height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Over {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov_y: f32,
    pub ortho: Option<f32>,
}

/// how long a glide into a shot, or back to the free view, takes (s): eased in and out
pub const GLIDE_S: f32 = 1.0;

/// a free view's flight: where it started, where it goes (the aim, the angles, the distance), how long it has run (s)
#[derive(Debug, Clone, Copy, PartialEq)]
struct Flight {
    from: Shot,
    to: Shot,
    t: f32,
}

/// The view `u` of the way from `a` to `b`: the aim along a straight line, the yaw the shorter way round, the pitch evenly
/// (it stays short of the poles, so that is its shorter way), the distance evenly in scale. (aim, yaw, pitch, distance)
fn between(a: &Shot, b: &Shot, u: f32) -> (Vec3, f32, f32, f32) {
    let ln = |d: f32| d.max(1e-4).ln();
    (a.target.lerp(b.target, u), wrap_angle(a.yaw + wrap_pi(b.yaw - a.yaw) * u), a.pitch + (b.pitch - a.pitch) * u, (ln(a.distance) + (ln(b.distance) - ln(a.distance)) * u).exp())
}

impl Orbit {
    pub fn new(target: Vec3, yaw: f32, pitch: f32, distance: f32) -> Orbit {
        Orbit {
            target,
            goal: target,
            yaw,
            pitch,
            distance,
            want: distance,
            min_distance: 0.4,
            max_distance: 14.0,
            fov_y: FOV_Y,
            idle: IDLE_S,
            auto: false,
            free: false,
            through: None,
            ortho: None,
            far_back: false,
            ortho_hand: false,
            ortho_auto: false,
            axis_view: None,
            flat: 0.0,
            flight: None,
            touched: false,
            home: (yaw, pitch, distance),
            free_fov: FOV_Y,
            free_view: None,
            returning: false,
            fov_back: false,
            glide_from: Shot { target, yaw, pitch, distance, fov_y: FOV_Y, ortho: None },
            glide_t: 0.0,
            over: None,
            #[cfg(any(feature = "way-b", test))]
            held: None,
        }
    }

    /// whether a tracked phone holds the camera
    pub fn tracked(&self) -> bool {
        #[cfg(any(feature = "way-b", test))]
        {
            self.held.is_some()
        }
        #[cfg(not(any(feature = "way-b", test)))]
        {
            false
        }
    }

    /// whether a hand moved the view since the last ask
    pub fn take_touched(&mut self) -> bool {
        std::mem::take(&mut self.touched)
    }

    /// look through `shot`: the view glides there (`step`) and holds it
    pub fn look_through(&mut self, shot: Shot) {
        if self.through.is_none() && !self.returning {
            self.free_fov = if self.fov_back { self.free_fov } else { self.fov_y };
            // orthographic by hand comes back with the free view (Blender's), as high as it is now
            let ortho = self.ortho_hand.then(|| 2.0 * self.want * (self.free_fov * 0.5).tan());
            self.free_view = Some(Shot { ortho, ..self.as_shot(self.free_fov) });
        }
        (self.returning, self.fov_back) = (false, false);
        if self.through.is_none() {
            self.hand_off();
        }
        self.glide_from = Shot { target: self.target, yaw: self.yaw, pitch: self.pitch, distance: self.distance, fov_y: self.fov_y, ortho: self.ortho };
        self.glide_t = 0.0;
        self.flight = None;
        self.max_distance = self.max_distance.max(shot.distance);
        self.through = Some(shot);
        self.goal = shot.target;
        self.want = shot.distance.clamp(self.min_distance, self.max_distance);
        self.idle = 0.0;
    }

    /// this view as a shot, with the field of view `fov_y`
    fn as_shot(&self, fov_y: f32) -> Shot {
        Shot { target: self.goal, yaw: self.yaw, pitch: self.pitch, distance: self.want, fov_y, ortho: None }
    }

    /// the eased glide back to the free view the camera left for a shot; already free: nothing
    pub fn go_free(&mut self) {
        match self.free_view.take() {
            Some(free) if self.through.is_some() => {
                self.look_through(free);
                self.returning = true;
            }
            _ => {}
        }
    }

    /// whether the camera looks through a shot (or glides to one) – not on its way back to the free view
    pub fn looking(&self) -> bool {
        self.through.is_some() && !self.returning
    }

    /// a hand takes the view where it is: no jump; the field of view glides back to the free one
    pub fn leave(&mut self) {
        self.touched = true;
        self.stop_flight();
        self.returning = false;
        if self.through.take().is_some() || self.far_back {
            self.fov_back = self.ortho.is_none();
        }
    }

    /// whether the view has arrived at the camera it looks through
    pub fn arrived(&self) -> bool {
        self.through.is_some() && self.glide_t >= GLIDE_S
    }

    /// The distance from which every sphere fits the view of `aspect` around `target`, from this side; the farthest the
    /// camera goes if even that is too close.
    pub fn fit_distance(&self, aspect: f32, target: Vec3, spheres: &[(Vec3, f32)], margin: f32) -> f32 {
        let fits = |d: f32| {
            let mut c = *self;
            (c.target, c.distance) = (target, d);
            c.fits(aspect, spheres.iter().copied(), margin)
        };
        let (mut lo, mut hi) = (self.min_distance, self.max_distance);
        if fits(lo) {
            return lo;
        }
        if !fits(hi) {
            return hi;
        }
        for _ in 0..24 {
            let mid = (lo * hi).sqrt();
            if fits(mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        hi
    }

    /// the start view (yaw, pitch, distance) – R goes back to it
    pub fn home(&self) -> (f32, f32, f32) {
        self.home
    }

    /// the eye the picture sees from (a motion module's, else the base's)
    pub fn eye(&self) -> Vec3 {
        #[cfg(any(feature = "way-b", test))]
        if let Some(h) = self.held {
            return h.pose.w_axis.xyz();
        }
        self.over.map_or_else(|| self.base_eye(), |o| o.eye)
    }

    /// the eye of the orbit, the shot, the move – before a motion module
    pub fn base_eye(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        self.target + self.lens().1 * Vec3::new(cp * sy, sp, cp * cy)
    }

    /// The lens the picture is taken with: the field of view, the eye's distance from the aim and an orthographic view's
    /// height – the camera's own, or the free view's orthographic blend over it: a dolly zoom (`projection_blend`, a
    /// smoothstep) that holds the plane at the aim, then the true orthographic projection, distance · tan(fov / 2) half
    /// high. Zooming in orthographic changes the distance and so the height.
    pub fn lens(&self) -> (f32, f32, Option<f32>) {
        if self.flat <= 0.0 || self.ortho.is_some() || self.through.is_some() {
            return (self.fov_y, self.distance, self.ortho);
        }
        let height = 2.0 * self.distance * (self.fov_y * 0.5).tan();
        if self.flat >= 1.0 {
            return (self.fov_y, self.distance, Some(height));
        }
        let k = self.flat * self.flat * (3.0 - 2.0 * self.flat);
        projection_blend((self.fov_y, None, self.distance), (self.fov_y, Some(height), self.distance), k).map_or((self.fov_y, self.distance, None), |(fov, d)| (fov, d, None))
    }

    /// Fly to aim at `target` from `yaw` / `pitch`, `distance` away: eased out over `FLIGHT_S`. A hand stops it where it
    /// is (`leave`).
    pub fn fly_to(&mut self, target: Vec3, yaw: f32, pitch: f32, distance: f32) {
        let from = Shot { target: self.target, yaw: self.yaw, pitch: self.pitch, distance: self.distance, fov_y: self.fov_y, ortho: None };
        let to = Shot { target, yaw: wrap_angle(yaw), pitch, distance: distance.clamp(self.min_distance, self.max_distance), ..from };
        self.flight = Some(Flight { from, to, t: 0.0 });
        self.idle = 0.0;
    }

    /// whether a flight runs
    pub fn flying(&self) -> bool {
        self.flight.is_some()
    }

    /// a running flight ends where it goes (a new snap, the orthographic switch)
    pub fn land(&mut self) {
        if let Some(f) = self.flight.take() {
            let to = f.to;
            (self.target, self.goal, self.yaw, self.pitch, self.distance, self.want) = (to.target, to.target, to.yaw, to.pitch, to.distance, to.distance);
        }
    }

    /// a running flight stops where it is (a press on the stage): short of its axis view, so out of it
    pub fn stop_flight(&mut self) {
        if self.flight.take().is_some() {
            self.leave_axis();
        }
    }

    /// Snap to an axis view (a gizmo ball, the numpad): a flight there, orthographic with it unless it is so by hand. A
    /// running flight lands first.
    pub fn snap(&mut self, view: AxisView) {
        self.land();
        self.leave();
        let (yaw, pitch) = view.angles();
        self.axis_view = Some(view);
        self.ortho_auto = !self.ortho_hand;
        self.fly_to(self.goal, yaw, pitch, self.want);
    }

    /// the view a click on `view`'s gizmo ball snaps to: the opposite when the view already looks from there (Blender's)
    pub fn clicked_view(&self, view: AxisView) -> AxisView {
        if self.axis_view == Some(view) {
            view.opposite()
        } else {
            view
        }
    }

    /// fly back to the start view (numpad 0), leaving an axis view
    pub fn fly_home(&mut self) {
        self.land();
        self.leave();
        self.leave_axis();
        let (yaw, pitch, distance) = self.home;
        self.fly_to(self.goal, yaw, pitch, distance);
    }

    /// whether the view is (or is on its way to) orthographic
    pub fn orthographic(&self) -> bool {
        self.ortho.is_some() || self.ortho_hand || self.ortho_auto
    }

    /// Numpad 5: orthographic by hand, or perspective again, blended either way; a running flight lands first. A view a
    /// hand took from an orthographic shot goes perspective the same way.
    pub fn toggle_ortho(&mut self) {
        self.land();
        if self.through.is_some() {
            self.leave();
        }
        if let Some(h) = self.ortho.filter(|_| self.through.is_none()) {
            self.distance = (h / (2.0 * (self.fov_y * 0.5).tan())).clamp(self.min_distance, self.max_distance.max(self.distance));
            (self.want, self.ortho, self.flat, self.ortho_hand, self.ortho_auto) = (self.distance, None, 1.0, false, false);
            return;
        }
        (self.ortho_hand, self.ortho_auto) = if self.orthographic() { (false, false) } else { (true, false) };
        self.idle = 0.0;
    }

    /// The free view hands the camera over (to a shot's glide, to the director's moves): its orthographic blend becomes
    /// the camera's own lens (`fov_y`, `distance`, `ortho`), which they take from there; its orthographic and axis view
    /// states and a running flight end. Nothing moves.
    pub fn hand_off(&mut self) {
        if self.flat > 0.0 {
            (self.fov_y, self.distance, self.ortho) = self.lens();
            self.want = self.distance;
        }
        (self.flat, self.ortho_hand, self.ortho_auto, self.axis_view, self.far_back, self.flight) = (0.0, false, false, None, false, None);
    }

    /// an orbit leaves the axis view, and the orthographic view that came with it
    fn leave_axis(&mut self) {
        (self.axis_view, self.ortho_auto) = (None, false);
    }

    /// what the picture aims at
    pub fn aim(&self) -> Vec3 {
        self.over.map_or(self.target, |o| o.target)
    }

    pub fn view(&self) -> Mat4 {
        #[cfg(any(feature = "way-b", test))]
        if let Some(h) = self.held {
            return h.pose.inverse();
        }
        Mat4::look_at_rh(self.eye(), self.aim(), Vec3::Y)
    }

    pub fn proj(&self, aspect: f32) -> Mat4 {
        #[cfg(any(feature = "way-b", test))]
        if let Some(h) = self.held {
            return h.proj;
        }
        let (fov_y, distance, ortho) = self.over.map_or_else(|| self.lens(), |o| (o.fov_y, self.distance, o.ortho));
        // far back mid-blend the near plane moves out with the eye, so the depth keeps its precision
        let near = (distance * 0.005).max(0.05);
        match ortho {
            Some(h) => {
                let (hh, hw) = (h * 0.5, h * 0.5 * aspect.max(1e-3));
                Mat4::orthographic_rh(-hw, hw, -hh, hh, 0.05, 200.0 + distance)
            }
            None => Mat4::perspective_rh(fov_y, aspect.max(1e-3), near, 200.0 + distance),
        }
    }

    /// The free view's field of view (`screen_fov`); `now` = the view takes it at once (it looks through no lens of its own).
    pub fn set_free_fov(&mut self, fov: f32, now: bool) {
        self.free_fov = fov;
        if let Some(v) = self.free_view.as_mut() {
            v.fov_y = fov;
        }
        if now {
            self.fov_y = fov;
            self.fov_back = false;
            if let Some(t) = self.through.as_mut().filter(|t| t.ortho.is_none()) {
                t.fov_y = fov;
            }
        }
    }

    pub fn free_fov(&self) -> f32 {
        self.free_fov
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj(aspect) * self.view()
    }

    /// aim at `p` at once (a new spot, a set's arrival – no glide across the room)
    pub fn look_at(&mut self, p: Vec3) {
        (self.target, self.goal) = (p, p);
    }

    /// the zoom's and the focus' glides, and the auto-orbit once idle (eased in) when `auto`
    pub fn step(&mut self, dt: f32) {
        if let Some(s) = self.through {
            // a glide eased in and out: it starts and ends at rest, so neither the shot nor a hand meets a jump
            self.glide_t += dt.max(0.0);
            let x = (self.glide_t / GLIDE_S).min(1.0);
            let u = x * x * x * (x * (x * 6.0 - 15.0) + 10.0);
            let f = self.glide_from;
            let to = s.distance.clamp(self.min_distance, self.max_distance);
            (self.target, self.yaw, self.pitch, self.distance) = between(&f, &Shot { distance: to, ..s }, u);
            self.goal = self.target;
            self.fov_y = f.fov_y + (s.fov_y - f.fov_y) * u;
            self.ortho = match (f.ortho, s.ortho) {
                (Some(a), Some(b)) => Some((a.ln() + (b.ln() - a.ln()) * u).exp()),
                _ => s.ortho.filter(|_| f.ortho.is_some()),
            };
            let blend = projection_blend((f.fov_y, f.ortho, f.distance), (s.fov_y, s.ortho, to), u);
            self.far_back = blend.is_some() && x < 1.0;
            if let Some((fov, d)) = blend {
                (self.ortho, self.fov_y, self.distance) = (None, fov, d);
            }
            if x >= 1.0 {
                (self.target, self.goal, self.yaw, self.pitch, self.fov_y, self.distance, self.ortho) = (s.target, s.target, s.yaw, s.pitch, s.fov_y, to, s.ortho);
            }
            self.want = self.distance;
        } else if let Some(f) = self.flight.as_mut() {
            // eased out: it leaves at speed and settles
            f.t += dt.max(0.0);
            let k = (f.t / FLIGHT_S).min(1.0);
            let (target, yaw, pitch, distance) = between(&f.from, &f.to, 1.0 - (1.0 - k).powi(3));
            (self.target, self.goal, self.yaw, self.pitch, self.distance, self.want) = (target, target, yaw, pitch, distance, distance);
            if k >= 1.0 {
                self.land();
            }
        } else if self.fov_back {
            let far = self.far_back.then(|| 2.0 * self.distance * (self.fov_y * 0.5).tan());
            let k = 1.0 - (-dt.max(0.0) / FOCUS_EASE_S).exp();
            self.fov_y += (self.free_fov - self.fov_y) * k;
            if (self.fov_y - self.free_fov).abs() < 1e-5 {
                (self.fov_y, self.fov_back, self.far_back) = (self.free_fov, false, false);
            }
            if let Some(h) = far {
                self.distance = (h / (2.0 * (self.fov_y * 0.5).tan())).clamp(self.min_distance, self.distance);
                self.want = self.distance;
            }
        }
        if self.through.is_none() {
            let goal = if self.ortho_hand || self.ortho_auto { 1.0 } else { 0.0 };
            let by = dt.max(0.0) / ORTHO_BLEND_S;
            self.flat = if goal > self.flat { (self.flat + by).min(goal) } else { (self.flat - by).max(goal) };
        }
        // in the log of the distance, so a step in is as smooth close up as far out
        let k = 1.0 - (-dt.max(0.0) / ZOOM_EASE_S).exp();
        let d = (self.distance.ln() + (self.want.ln() - self.distance.ln()) * k).exp();
        self.distance = if (d / self.want - 1.0).abs() < 1e-4 { self.want } else { d };
        // the focus: a straight glide toward the goal, a share of the way each frame – never past it (#224)
        let k = 1.0 - (-dt.max(0.0) / FOCUS_EASE_S).exp();
        let t = self.target + (self.goal - self.target) * k;
        self.target = if t.distance(self.goal) < 1e-5 { self.goal } else { t };
        if self.returning && self.arrived() {
            (self.through, self.returning) = (None, false);
            // back orthographic by hand: the free view's own orthographic state again, the same height
            if let Some(h) = self.ortho.take() {
                self.distance = h / (2.0 * (self.fov_y * 0.5).tan());
                (self.want, self.flat, self.ortho_hand) = (self.distance, 1.0, true);
            }
        }
        self.idle += dt;
        if !self.auto {
            return;
        }
        let ease = ((self.idle - IDLE_S) / 2.0).clamp(0.0, 1.0);
        self.yaw = wrap_angle(self.yaw + AUTO_RAD_S * ease * dt);
    }

    /// a drag by (dx, dy) pixels: right turns the camera to the left around the target, up looks from above
    pub fn drag(&mut self, dx: f32, dy: f32) {
        self.leave();
        self.leave_axis();
        self.yaw = wrap_angle(self.yaw - dx * 0.006);
        let (lo, hi) = if self.free { (-POLE, POLE) } else { (PITCH_MIN, PITCH_MAX) };
        self.pitch = (self.pitch + dy * 0.006).clamp(lo, hi);
        self.idle = 0.0;
    }

    /// the camera's right, up and back in the world
    fn basis(&self) -> [Vec3; 3] {
        let v = self.view();
        [Vec3::new(v.x_axis.x, v.y_axis.x, v.z_axis.x), Vec3::new(v.x_axis.y, v.y_axis.y, v.z_axis.y), Vec3::new(v.x_axis.z, v.y_axis.z, v.z_axis.z)]
    }

    /// a drag by (dx, dy) pixels of a view `view_h` pixels high moves the view sideways, the pivot with it: the point at
    /// the pivot's depth stays under the pointer
    pub fn pan(&mut self, dx: f32, dy: f32, view_h: f32) {
        self.leave();
        let [right, up, _] = self.basis();
        let height = self.ortho.unwrap_or_else(|| 2.0 * self.distance * (self.fov_y * 0.5).tan());
        let per_pixel = height / view_h.max(1.0);
        let by = (up * dy - right * dx) * per_pixel;
        self.target += by;
        self.goal += by;
        self.idle = 0.0;
    }

    /// look along a world axis (0 x, 1 y, 2 z) from its plus side, or from its minus side, at once
    pub fn view_along(&mut self, axis: usize, plus: bool) {
        self.leave();
        (self.yaw, self.pitch) = AxisView::of_axis(axis, plus).angles();
        self.idle = 0.0;
    }

    /// the world's x, y and z on the screen: each axis as (right, down, toward the eye), of length 1 in all three
    pub fn axes(&self) -> [(f32, f32, f32); 3] {
        let [right, up, back] = self.basis();
        [Vec3::X, Vec3::Y, Vec3::Z].map(|a| (a.dot(right), -a.dot(up), a.dot(back)))
    }

    /// `steps` > 0 moves in (a wheel notch = 1, 12 % each); the camera glides there in `step`
    pub fn zoom(&mut self, steps: f32) {
        self.leave();
        self.want = (self.want * crate::gesture::ZOOM_STEP.powf(steps)).clamp(self.min_distance, self.max_distance);
        if let Some(h) = self.ortho.as_mut() {
            *h = (*h * crate::gesture::ZOOM_STEP.powf(steps)).clamp(crate::scene_camera::SIZE_RANGE.0, crate::scene_camera::SIZE_RANGE.1);
        }
        self.idle = 0.0;
    }

    /// turn by `rad` (the arrow keys)
    pub fn turn(&mut self, rad: f32) {
        self.leave();
        self.leave_axis();
        self.yaw = wrap_angle(self.yaw + rad);
        self.idle = 0.0;
    }

    pub fn reset(&mut self) {
        self.leave();
        self.leave_axis();
        (self.yaw, self.pitch, self.distance) = self.home;
        self.want = self.distance;
        self.idle = 0.0;
    }

    /// #224: this view's frame for a w / h of `aspect`
    pub fn frame(&self, aspect: f32) -> Frame {
        let eye = self.eye();
        let fwd = (self.aim() - eye).try_normalize().unwrap_or(Vec3::NEG_Z);
        let right = fwd.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let tan_y = (self.fov_y * 0.5).tan();
        Frame { eye, fwd, right, up: right.cross(fwd), tan_x: tan_y * aspect.max(1e-3), tan_y, min_depth: self.distance * 0.6 }
    }

    /// #224: every sphere (centre, radius) inside the view of `aspect` (w / h), kept `margin` (a share of the half
    /// width / height) off the edges and in front of the near plane
    pub fn fits(&self, aspect: f32, spheres: impl IntoIterator<Item = (Vec3, f32)>, margin: f32) -> bool {
        let view = self.view();
        let ty = (self.fov_y * 0.5).tan() * (1.0 - margin);
        let tx = ty * aspect.max(1e-3);
        spheres.into_iter().all(|(c, r)| {
            let q = view.transform_point3(c);
            let z = -q.z;
            // the sphere's edge against each side plane, conservatively (r along the plane's normal ≤ r)
            z > r + 0.05 && q.x.abs() + r * (1.0 + tx * tx).sqrt() <= z * tx && q.y.abs() + r * (1.0 + ty * ty).sqrt() <= z * ty
        })
    }

    /// the world ray through pixel (x, y) of a w × h view (y down, like the window's cursor)
    pub fn ray(&self, x: f32, y: f32, w: f32, h: f32) -> Ray {
        let inv = self.view_proj(w / h).inverse();
        let ndc = (2.0 * x / w - 1.0, 1.0 - 2.0 * y / h);
        let near = inv * glam::Vec4::new(ndc.0, ndc.1, 0.0, 1.0);
        let far = inv * glam::Vec4::new(ndc.0, ndc.1, 1.0, 1.0);
        let (near, far) = (near.xyz() / near.w, far.xyz() / far.w);
        Ray { origin: near, dir: (far - near).normalize() }
    }
}

/// The photographer's focus (owner 2026-10-31: "the focus point depends on the zoom"): from `far` out the camera aims at
/// the whole being's centre (`body`), from `near` in at its head's, between them it wanders up smoothly – a smoothstep
/// over the distance's log, so each zoom step moves it alike.
pub fn focus_target(body: Vec3, head: Vec3, distance: f32, near: f32, far: f32) -> Vec3 {
    let span = (far.max(near * 1.001) / near.max(1e-3)).ln();
    let t = ((far.max(1e-3) / distance.max(1e-3)).ln() / span).clamp(0.0, 1.0);
    body.lerp(head, t * t * (3.0 - 2.0 * t))
}

fn wrap_angle(a: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    a - tau * (a / tau).floor()
}

/// an angle as the shorter turn, in −π..π
fn wrap_pi(a: f32) -> f32 {
    let pi = std::f32::consts::PI;
    wrap_angle(a + pi) - pi
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pan_moves_the_pivot_sideways_and_keeps_the_distance() {
        let mut c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 4.0);
        c.pan(100.0, 0.0, 800.0);
        assert!(c.target.x < 0.0, "dragged right, the world follows the hand: {:?}", c.target);
        assert!(c.target.y.abs() < 1e-5 && c.target.z.abs() < 1e-5);
        assert_eq!(c.goal, c.target);
        assert_eq!(c.distance, 4.0);
    }

    #[test]
    fn looking_through_a_camera_glides_there_holds_and_a_hand_leaves_it() {
        let mut c = Orbit::new(Vec3::ZERO, 0.2, 0.1, 4.0);
        c.free = true;
        let shot = Shot { target: Vec3::new(1.0, 0.5, -1.0), yaw: -0.4, pitch: 0.3, distance: 2.5, fov_y: 40f32.to_radians(), ortho: None };
        c.look_through(shot);
        assert!(!c.arrived(), "no jump");
        c.step(1.0 / 60.0);
        assert!(c.yaw < 0.2 || c.yaw > 6.0, "the shorter way round: {}", c.yaw);
        for _ in 0..240 {
            c.step(1.0 / 60.0);
        }
        assert!(c.arrived(), "{c:?}");
        // a pan while looking through leaves the camera, the free field of view glides back
        c.pan(10.0, 0.0, 800.0);
        assert_eq!(c.through, None);
        assert!((c.fov_y - shot.fov_y).abs() < 1e-4, "no jump of the lens");
        for _ in 0..240 {
            c.step(1.0 / 60.0);
        }
        assert_eq!(c.fov_y, FOV_Y);
        c.look_through(shot);
        c.zoom(1.0);
        assert_eq!(c.through, None, "a zoom leaves it too");
        c.look_through(shot);
        c.drag(1.0, 0.0);
        assert_eq!(c.through, None, "and an orbit");
    }

    /// the largest change of the eye (m), the angles (rad) and the lens (rad) from one frame to the next
    fn worst_step(frames: &[Orbit]) -> (f32, f32, f32) {
        frames.windows(2).fold((0.0f32, 0.0f32, 0.0f32), |(e, a, f), w| {
            let angle = wrap_pi(w[1].yaw - w[0].yaw).abs() + (w[1].pitch - w[0].pitch).abs();
            (e.max(w[0].eye().distance(w[1].eye())), a.max(angle), f.max((w[1].fov_y - w[0].fov_y).abs()))
        })
    }

    /// into a shot and back to the free view, each an eased glide; a hand mid-glide takes the view where it is – no
    /// frame jumps in position, angle or lens either way
    #[test]
    fn into_a_shot_and_back_to_free_glide_without_a_jump_even_when_grabbed() {
        let start = |c: &mut Orbit| {
            *c = Orbit::new(Vec3::new(0.0, 1.0, 0.0), 0.3, 0.1, 4.0);
            c.free = true;
        };
        let shot = Shot { target: Vec3::new(1.5, 0.8, -1.0), yaw: 2.6, pitch: 0.5, distance: 1.8, fov_y: 20f32.to_radians(), ortho: None };
        let mut c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 1.0);
        start(&mut c);
        let free = c;
        let run = |c: &mut Orbit, n: usize, frames: &mut Vec<Orbit>| {
            for _ in 0..n {
                c.step(1.0 / 60.0);
                frames.push(*c);
            }
        };
        // in, all the way, then back to free, all the way
        let mut frames = vec![c];
        c.look_through(shot);
        run(&mut c, 240, &mut frames);
        assert!(c.arrived() && c.looking());
        c.go_free();
        run(&mut c, 240, &mut frames);
        assert!(!c.looking() && c.through.is_none(), "free again once back");
        assert!(c.eye().distance(free.eye()) < 1e-3 && (c.fov_y - free.fov_y).abs() < 1e-4, "back where it was: {c:?} vs {free:?}");
        let (e, a, f) = worst_step(&frames);
        assert!(e < 0.4 && a < 0.4 && f < 0.05, "no jump: {e} m, {a} rad, {f} rad");
        assert!(frames.len() > 400 && e > 0.0);
        // grabbed mid-glide, in and on the way back: the frame of the grab is the frame before
        for back in [false, true] {
            start(&mut c);
            let mut frames = vec![c];
            c.look_through(shot);
            run(&mut c, if back { 240 } else { 10 }, &mut frames);
            if back {
                c.go_free();
                run(&mut c, 10, &mut frames);
            }
            let before = c;
            c.drag(0.0, 0.0);
            assert!(c.through.is_none() && !c.looking());
            assert!(c.eye().distance(before.eye()) < 1e-6 && c.fov_y == before.fov_y, "the grab itself moves nothing");
            run(&mut c, 120, &mut frames);
            let (e, a, f) = worst_step(&frames);
            assert!(e < 0.4 && a < 0.4 && f < 0.05, "back {back}: {e} m, {a} rad, {f} rad");
        }
    }

    /// the picture's view height at the aim and whether it is orthographic, from the projection itself
    fn picture(c: &Orbit) -> (f32, bool) {
        let p = c.proj(1.6);
        let ortho = p.w_axis.w == 1.0;
        let dist = c.eye().distance(c.aim());
        (if ortho { 2.0 / p.y_axis.y } else { 2.0 * dist / p.y_axis.y }, ortho)
    }

    #[test]
    fn numpad_five_blends_to_orthographic_holds_it_through_an_orbit_and_back() {
        let mut c = Orbit::new(Vec3::ZERO, 0.4, 0.2, 5.0);
        c.free = true;
        let (h0, ortho) = picture(&c);
        assert!(!ortho && !c.orthographic());
        c.toggle_ortho();
        assert!(c.orthographic(), "the flag at once");
        let mut frames = Vec::new();
        for _ in 0..30 {
            c.step(1.0 / 60.0);
            frames.push(picture(&c));
        }
        // a dolly zoom: perspective on the way, the eye far back, the plane at the aim the same size throughout
        let (mid, mid_ortho) = frames[7];
        assert!(!mid_ortho && (mid - h0).abs() < 1e-3 * h0, "mid-blend: {mid} vs {h0}");
        assert!((c.eye().distance(c.aim()) - 5.0).abs() < 1e-3, "back at its distance once there");
        let (h, ortho) = *frames.last().unwrap();
        assert!(ortho && (h - h0).abs() < 1e-3 * h0, "true orthographic, as high as the plane was: {h} vs {h0}");
        assert!(frames.iter().position(|f| f.1).unwrap() <= 16, "within 250 ms: {frames:?}");
        // an orbit keeps it (by hand); a zoom changes the distance and so the height
        c.drag(80.0, 20.0);
        c.step(1.0 / 60.0);
        assert!(c.orthographic() && picture(&c).1, "held through an orbit");
        c.zoom(2.0);
        for _ in 0..60 {
            c.step(1.0 / 60.0);
        }
        assert!(picture(&c).1 && picture(&c).0 < h0 * 0.8, "zoomed in: {}", picture(&c).0);
        c.toggle_ortho();
        assert!(!c.orthographic());
        for _ in 0..20 {
            c.step(1.0 / 60.0);
        }
        assert!(!picture(&c).1 && (c.lens().0 - c.fov_y).abs() < 1e-6, "perspective again");
    }

    #[test]
    fn a_flight_moves_the_distance_in_scale_the_yaw_the_short_way_and_eases_out() {
        let from = Shot { target: Vec3::ZERO, yaw: 350f32.to_radians(), pitch: 0.2, distance: 2.0, fov_y: FOV_Y, ortho: None };
        let to = Shot { target: Vec3::new(2.0, 0.0, 0.0), yaw: 10f32.to_radians(), pitch: -0.4, distance: 8.0, ..from };
        let (aim, yaw, pitch, d) = between(&from, &to, 0.5);
        assert!((d - 4.0).abs() < 1e-4, "geometric: half way from 2 to 8 m is 4 m, not 5: {d}");
        assert!(wrap_pi(yaw).abs() < 1e-4, "through 0°, not 180°: {}", yaw.to_degrees());
        assert!((pitch + 0.1).abs() < 1e-5 && aim.distance(Vec3::new(1.0, 0.0, 0.0)) < 1e-5, "the pitch and the aim evenly");
        let mut c = Orbit::new(Vec3::ZERO, from.yaw, 0.2, 2.0);
        (c.free, c.max_distance) = (true, 20.0);
        c.fly_to(to.target, to.yaw, to.pitch, to.distance);
        let mut frames = vec![c];
        while c.flying() {
            c.step(1.0 / 60.0);
            frames.push(c);
            assert!(frames.len() < 60, "it lands");
        }
        assert!((21..=23).contains(&frames.len()), "350 ms at 60 frames a second: {} frames", frames.len() - 1);
        assert!((c.distance - 8.0).abs() < 1e-5 && c.target == to.target && (c.yaw - to.yaw).abs() < 1e-5 && c.pitch == to.pitch, "landed: {c:?}");
        assert!(frames.iter().all(|f| wrap_pi(f.yaw).abs() <= 10.5f32.to_radians()), "the short way round");
        // eased out: it leaves fast and settles
        let steps: Vec<f32> = frames.windows(2).map(|w| (w[1].distance / w[0].distance).ln()).collect();
        assert!(steps[0] > 5.0 * steps[steps.len() - 1] && steps.windows(2).all(|w| w[1] <= w[0] + 1e-6), "{steps:?}");
    }

    #[test]
    fn a_snap_flies_into_orthographic_the_same_ball_again_is_the_opposite_and_an_orbit_leaves_it() {
        let run = |c: &mut Orbit, n: usize| {
            for _ in 0..n {
                c.step(1.0 / 60.0);
            }
        };
        let mut c = Orbit::new(Vec3::ZERO, 0.6, 0.3, 4.0);
        c.free = true;
        c.snap(c.clicked_view(AxisView::Top));
        assert!(c.flying() && c.orthographic() && c.axis_view == Some(AxisView::Top), "the flag at once");
        run(&mut c, 8);
        assert!(c.flying() && c.orthographic(), "mid-flight");
        run(&mut c, 20);
        assert!(!c.flying() && picture(&c).1, "it ends orthographic");
        assert!(c.eye().normalize().distance(Vec3::Y) < 0.02, "from the top: {:?}", c.eye());
        let [x, _, z] = c.axes();
        assert!(x.0 > 0.99 && z.1 > 0.99, "x to the right, the back (−z) up the screen: {x:?} {z:?}");
        // the same ball again: the opposite view
        let v = c.clicked_view(AxisView::Top);
        assert_eq!(v, AxisView::Bottom);
        c.snap(v);
        run(&mut c, 30);
        assert!(c.eye().normalize().distance(-Vec3::Y) < 0.02 && picture(&c).1);
        // a new snap lands the running flight first
        c.snap(AxisView::Front);
        run(&mut c, 2);
        c.snap(AxisView::Right);
        assert!(c.pitch.abs() < 1e-6 && c.yaw.abs() < 1e-6, "landed at the front before it leaves for the right");
        run(&mut c, 30);
        assert!(c.eye().normalize().distance(Vec3::X) < 0.02);
        // an orbit leaves the axis view and the orthographic view that came with it
        c.drag(30.0, 0.0);
        assert!(!c.orthographic() && c.axis_view.is_none());
        run(&mut c, 20);
        assert!(!picture(&c).1, "perspective again");
        // orthographic by hand: a snap keeps it the hand's, an orbit keeps it
        c.toggle_ortho();
        c.snap(AxisView::Front);
        assert!(c.ortho_hand && !c.ortho_auto);
        run(&mut c, 30);
        c.drag(30.0, 10.0);
        run(&mut c, 5);
        assert!(c.orthographic() && picture(&c).1, "held through an orbit");
        // a press mid-flight stops it where it is; a drag does too
        c.snap(AxisView::Left);
        run(&mut c, 4);
        let here = c;
        c.stop_flight();
        run(&mut c, 10);
        assert!(!c.flying() && c.yaw == here.yaw && c.pitch == here.pitch && (c.distance - here.distance).abs() < 1e-5, "stopped where it was");
        assert!(c.axis_view.is_none() && c.orthographic(), "short of the axis view: out of it; orthographic by hand stays");
        c.snap(AxisView::Back);
        run(&mut c, 4);
        c.drag(0.0, 0.0);
        assert!(!c.flying());
        // home flies back to the start view and leaves the axis view
        c.toggle_ortho();
        c.snap(AxisView::Top);
        c.fly_home();
        assert!(!c.orthographic());
        run(&mut c, 30);
        assert!((c.yaw - 0.6).abs() < 1e-5 && (c.pitch - 0.3).abs() < 1e-5);
    }

    #[test]
    fn orthographic_by_hand_comes_back_after_a_shot() {
        let mut c = Orbit::new(Vec3::ZERO, 0.4, 0.2, 5.0);
        c.free = true;
        c.toggle_ortho();
        for _ in 0..30 {
            c.step(1.0 / 60.0);
        }
        let (h, ortho) = picture(&c);
        assert!(ortho);
        let shot = Shot { target: Vec3::new(1.0, 0.5, 0.0), yaw: -0.4, pitch: 0.3, distance: 2.5, fov_y: 40f32.to_radians(), ortho: None };
        c.look_through(shot);
        assert!(!c.ortho_hand && c.axis_view.is_none(), "the glide has the lens now, from where the free view was");
        for _ in 0..90 {
            c.step(1.0 / 60.0);
        }
        assert!(c.arrived() && !picture(&c).1, "perspective through the shot");
        c.go_free();
        for _ in 0..90 {
            c.step(1.0 / 60.0);
        }
        assert!(c.through.is_none() && c.ortho_hand && c.ortho.is_none(), "free again, orthographic by hand: {c:?}");
        let (back, ortho) = picture(&c);
        assert!(ortho && (back - h).abs() < 1e-3 * h, "as high as it was: {back} vs {h}");
        c.drag(20.0, 0.0);
        assert!(c.orthographic(), "still the hand's");
    }

    #[test]
    fn the_fit_distance_grows_with_what_must_fit() {
        let c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 4.0);
        let near = c.fit_distance(1.6, Vec3::ZERO, &[(Vec3::ZERO, 0.3)], 0.1);
        let far = c.fit_distance(1.6, Vec3::ZERO, &[(Vec3::new(-1.0, 0.0, 0.0), 0.3), (Vec3::new(1.0, 0.0, 0.0), 0.3)], 0.1);
        assert!(near < far, "{near} {far}");
        let mut at = c;
        at.distance = far;
        assert!(at.fits(1.6, [(Vec3::new(1.0, 0.0, 0.0), 0.3)], 0.1));
    }

    #[test]
    fn looking_along_an_axis_puts_the_eye_on_it() {
        let mut c = Orbit::new(Vec3::ZERO, 0.3, 0.2, 4.0);
        c.free = true;
        for (axis, plus, want) in [(0, true, Vec3::X), (0, false, -Vec3::X), (2, true, Vec3::Z), (2, false, -Vec3::Z), (1, true, Vec3::Y), (1, false, -Vec3::Y)] {
            c.view_along(axis, plus);
            assert!(c.eye().normalize().distance(want) < 0.02, "{axis} {plus}: {:?}", c.eye());
        }
    }

    #[test]
    fn the_axes_on_the_screen_follow_the_view() {
        let mut c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 4.0);
        c.view_along(2, true);
        let [x, y, z] = c.axes();
        assert!((x.0 - 1.0).abs() < 1e-4, "x points right: {x:?}");
        assert!((y.1 + 1.0).abs() < 1e-4, "y points up the screen: {y:?}");
        assert!((z.2 - 1.0).abs() < 1e-4, "z points at the eye: {z:?}");
    }

    #[test]
    fn only_a_free_camera_reaches_the_poles() {
        let mut c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 4.0);
        c.drag(0.0, 10_000.0);
        assert_eq!(c.pitch, PITCH_MAX);
        c.free = true;
        c.drag(0.0, 10_000.0);
        assert_eq!(c.pitch, POLE);
    }

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn the_eye_sits_on_the_orbit() {
        let c = Orbit::new(Vec3::new(1.0, 2.0, 3.0), 0.0, 0.0, 5.0);
        assert!(close(c.eye(), Vec3::new(1.0, 2.0, 8.0)), "yaw 0 looks along −z from +z");
        let c = Orbit::new(Vec3::ZERO, std::f32::consts::FRAC_PI_2, 0.0, 2.0);
        assert!(close(c.eye(), Vec3::new(2.0, 0.0, 0.0)));
        let c = Orbit::new(Vec3::ZERO, 0.3, 0.7, 3.0);
        assert!((c.eye().length() - 3.0).abs() < 1e-4);
    }

    #[test]
    fn the_centre_ray_hits_the_target() {
        let c = Orbit::new(Vec3::new(4.0, 0.0, 3.0), 1.1, 0.4, 2.5);
        let r = c.ray(640.0, 360.0, 1280.0, 720.0);
        let t = r.sphere(c.target, 0.01).expect("the target is hit");
        assert!((t - (2.5 - 0.05 - 0.01)).abs() < 0.02, "near plane to the target: {t}");
        // a pixel to the right looks right of the target
        let r = c.ray(1200.0, 360.0, 1280.0, 720.0);
        assert!(r.sphere(c.target, 0.3).is_none());
    }

    #[test]
    fn a_projected_point_comes_back_as_a_ray() {
        let c = Orbit::new(Vec3::ZERO, 0.5, 0.2, 3.0);
        let p = Vec3::new(0.3, -0.2, 0.1);
        let clip = c.view_proj(16.0 / 9.0) * p.extend(1.0);
        let ndc = clip.xyz() / clip.w;
        let (x, y) = ((ndc.x + 1.0) * 0.5 * 1600.0, (1.0 - ndc.y) * 0.5 * 900.0);
        assert!((0.0..=1.0).contains(&ndc.z), "wgpu's depth range");
        assert!(c.ray(x, y, 1600.0, 900.0).sphere(p, 1e-3).is_some());
    }

    #[test]
    fn zoom_and_pitch_are_clamped_and_reset_returns_home() {
        let mut c = Orbit::new(Vec3::ZERO, 0.2, 0.1, 2.0);
        c.zoom(100.0);
        assert_eq!(c.want, c.min_distance);
        c.step(2.0);
        assert_eq!(c.distance, c.min_distance);
        c.zoom(-100.0);
        c.step(2.0);
        assert_eq!(c.distance, c.max_distance);
        c.drag(0.0, 10_000.0);
        assert_eq!(c.pitch, PITCH_MAX);
        c.reset();
        assert_eq!((c.yaw, c.pitch, c.distance, c.want), (0.2, 0.1, 2.0, 2.0));
    }

    /// #224: a wheel notch doesn't jump – the distance glides there, a bit at each frame, and arrives
    #[test]
    fn the_zoom_glides() {
        let mut c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 4.0);
        c.zoom(3.0);
        let goal = c.want;
        assert_eq!(c.distance, 4.0, "no jump at the notch");
        let mut last = c.distance;
        let mut frames = 0;
        while c.distance != goal {
            c.step(1.0 / 60.0);
            assert!(c.distance < last && c.distance >= goal, "in, never past: {} → {}", last, c.distance);
            last = c.distance;
            frames += 1;
            assert!(frames < 120, "it arrives within two seconds");
        }
        assert!(frames > 6, "eased, not instant: {frames} frames");
    }

    /// #224: the focus glides to a new goal along a straight line, nearer each frame, never past it, and arrives
    #[test]
    fn the_focus_glides_and_never_overshoots() {
        let mut c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 3.0);
        c.goal = Vec3::new(0.6, -0.4, 0.2);
        let mut last = c.target.distance(c.goal);
        let mut frames = 0;
        while c.target != c.goal {
            c.step(1.0 / 60.0);
            let d = c.target.distance(c.goal);
            assert!(d < last, "nearer each frame: {last} → {d}");
            // on the straight line from the start: never off to a side, never beyond
            let along = c.target.dot(c.goal.normalize()) / c.goal.length();
            assert!((0.0..=1.0).contains(&along) && c.target.cross(c.goal).length() < 1e-5, "on the way: {:?}", c.target);
            last = d;
            frames += 1;
            assert!(frames < 180, "it arrives within three seconds");
        }
        assert!(frames > 8, "eased, not a jump: {frames} frames");
        // a long frame (a stall) lands on the goal, not past it
        c.goal = Vec3::new(-2.0, 0.0, 0.0);
        c.step(10.0);
        assert_eq!(c.target, c.goal);
        c.look_at(Vec3::ONE);
        assert_eq!((c.target, c.goal), (Vec3::ONE, Vec3::ONE), "a spot's change: at once");
    }

    #[test]
    fn a_sphere_fits_until_it_meets_the_view_edge() {
        let c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 3.0);
        assert!(c.fits(1.0, [(Vec3::ZERO, 0.5)], 0.0));
        assert!(!c.fits(1.0, [(Vec3::ZERO, 2.0)], 0.0), "bigger than the view");
        // the edge at depth 3: tan(27.5°) · 3 ≈ 1.56 – a small sphere just inside, then just outside
        let edge = (c.fov_y * 0.5).tan() * 3.0;
        assert!(c.fits(1.0, [(Vec3::new(0.0, edge - 0.15, 0.0), 0.1)], 0.0));
        assert!(!c.fits(1.0, [(Vec3::new(0.0, edge - 0.05, 0.0), 0.1)], 0.0));
        assert!(c.fits(2.0, [(Vec3::new(edge * 1.5, 0.0, 0.0), 0.1)], 0.0), "wider on a wide view");
        assert!(!c.fits(1.0, [(Vec3::new(0.0, 0.0, 3.5), 0.1)], 0.0), "behind the eye");
        assert!(!c.fits(1.0, [(Vec3::new(0.0, edge - 0.15, 0.0), 0.1)], 0.2), "the margin");
    }

    #[test]
    fn it_stands_still_unless_a_scene_asks_it_to_turn() {
        let mut c = Orbit::new(Vec3::ZERO, 0.0, 0.0, 2.0);
        for _ in 0..600 {
            c.step(1.0 / 60.0);
        }
        assert_eq!(c.yaw, 0.0, "by default it never turns by itself");
        // auto_turn: only when idle, eased in
        c.auto = true;
        c.drag(1.0, 0.0);
        let yaw = c.yaw;
        c.step(1.0);
        assert_eq!(c.yaw, yaw, "touched a second ago");
        for _ in 0..600 {
            c.step(1.0 / 60.0);
        }
        assert!(c.yaw != yaw, "ten seconds later it turns");
        let before = c.yaw;
        c.step(1.0);
        assert!((wrap_angle(c.yaw - before) - AUTO_RAD_S).abs() < 1e-4, "at full speed");
    }
}
