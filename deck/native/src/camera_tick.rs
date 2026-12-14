//! #1215 U12: the deck's camera step, out of main.rs (the ratchet, #363/#374). U10's `CameraInput` is started only while
//! a mapped camera channel asks for it (U6's controls text, `camera jaw.open voice.cutoff`); its sample goes into the
//! engine's sensors (U9's one writer, A6) and onto each mapped channel's path, and its state into the deck's report once
//! per change, on the flash thread. The fold is deck-core's once, so a mouth and a module that declares `camera.face` see
//! the same numbers in the same frame.
//!
//! A child of main.rs, like hud_status.rs: the bin's platform objects read the App's fields, and the logic lives here so
//! the entry file keeps its recorded budget. The helper's own policy (spawn, stop, a crash as a line) is
//! `deck_native::camera_helper`'s; this file is where the deck's frame drives it.
use std::sync::Arc;

use deck_engine::sensors::Sensors;

use crate::Show;

/// The engine's sensor readings a deck's handles keep (`Handles::sensors`); None = a deck without an engine. The one
/// place an adapter's sample lands (A6): the camera's step and a heard `hand.motion` (space/link.rs's) write it.
pub fn sensors(handles: Option<&deck_native::audio::Handles>) -> Option<Arc<Sensors>> {
    handles.map(|h| h.sensors.clone())
}

/// The deck's camera as the frame thread keeps it: the helper (feature `camera`) and the engine's readings it writes.
/// One per deck, on the deck's own thread, because a start is a spawn and a stop is a kill and a wait.
pub struct Camera {
    sensors: Option<Arc<Sensors>>,
    /// #1255: the motion reading the deck's controls took last (its version), and the phone's state said last
    #[cfg_attr(not(all(feature = "events", feature = "midi")), allow(dead_code))]
    motion_seen: (u64, Option<deck_engine::sensors::Status>),
    #[cfg(feature = "camera")]
    input: deck_native::camera_helper::CameraInput,
}

impl Camera {
    /// This deck's camera: its helper when the build carries one, and the engine's readings it writes into.
    pub fn new(handles: Option<&deck_native::audio::Handles>) -> Camera {
        Camera {
            sensors: sensors(handles),
            motion_seen: (0, None),
            #[cfg(feature = "camera")]
            input: deck_native::camera_helper::CameraInput::new(),
        }
    }
}

impl Show {
    /// #1215 U12: one frame of the deck's camera, before the controls update reads the paths it set. The mapped channels
    /// (`Controls::camera`) drive their parameters in the same frame the sensors got the sample. A build without the
    /// step still names the field, so main.rs keeps no branch for a camera it does not carry.
    pub(crate) fn camera_tick(&mut self) {
        #[cfg(all(feature = "events", feature = "midi"))]
        self.motion_step();
        #[cfg(all(feature = "camera", feature = "events", feature = "midi", feature = "live"))]
        self.camera_step();
        #[cfg(not(all(feature = "camera", feature = "events", feature = "midi", feature = "live")))]
        {
            let _ = &self.camera.sensors;
            #[cfg(feature = "camera")]
            let _ = &self.camera.input;
        }
    }

    /// #1255: the phone's motion (a heard `hand.motion`, in the engine's sensors) onto the deck's motion lines – a rig's
    /// sensor wires (`Scene::controls`) – the way the browser deck maps it; a phone that denies or lacks the sensor is said
    /// once, and a deck whose lines wait for a phone that never speaks keeps its knobs where they are.
    #[cfg(all(feature = "events", feature = "midi"))]
    fn motion_step(&mut self) {
        use deck_engine::sensors::{Sensor, Status, MAX_CHANNELS};
        if self.hardware.motion_bindings().is_empty() {
            return;
        }
        let Some(sensors) = self.camera.sensors.as_ref() else { return };
        let mut v = [0.0f32; MAX_CHANNELS];
        let Some((seen, status)) = sensors.latest(Sensor::Motion, self.camera.motion_seen.0, &mut v) else { return };
        if self.camera.motion_seen.1 != Some(status) && status != Status::Live {
            tracing::warn!("controls: the motion lines wait – the phone's motion is {status:?}");
        }
        self.camera.motion_seen = (seen, Some(status));
        if status != Status::Live {
            return;
        }
        let sample = deck_core::sensors::MotionSample::new([v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8], v[9]], 0.0);
        let (controls, graph, hardware) = (&mut self.controls, &self.graph, &self.hardware);
        for (path, value) in hardware.motion(&sample) {
            controls.set_path(graph, path, value);
        }
    }

    /// The step itself: the helper started only while a mapped channel asks (the venue's controls text), its sample into
    /// the engine's sensors and its state to the flash side (once per change, where the report is).
    #[cfg(all(feature = "camera", feature = "events", feature = "midi", feature = "live"))]
    fn camera_step(&mut self) {
        let Some(sensors) = self.camera.sensors.clone() else { return };
        let live = self.live.as_ref();
        let wanted = deck_native::camera_helper::wanted(&self.hardware);
        let (controls, graph, hardware) = (&mut self.controls, &self.graph, &self.hardware);
        self.camera.input.step_with(
            wanted,
            &sensors,
            &mut |sensor, status| {
                if let Some(l) = live {
                    l.sensor(sensor, status);
                }
            },
            |sample| {
                for (path, value) in hardware.camera(sample) {
                    controls.set_path(graph, path, value);
                }
            },
        );
    }
}
