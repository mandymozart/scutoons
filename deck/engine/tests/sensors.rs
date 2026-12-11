//! A `needs` module fed through the engine's seam (`ModuleInstance::set_sensor`), the host's `Instance` behind it: the
//! channels the deck hands over reach the module, and a call without a live needed sensor is skipped and counted.
#![cfg(feature = "modules")]
use deck_engine::ModuleInstance;
use deck_module::host::parse;
use deck_module::{Layout as IoLayout, Sensor, Shape, Status};
use deck_module_host::wasmtime_backend::{Wasmtime, WasmtimeEngine};
use deck_module_host::{Instance, Loaded, Setup};
use std::sync::Arc;

const NEEDY: &str = r#"{"abi":2,"name":"needy","version":"1","needs":["motion"],"params":[],"ports":[{"name":"sum","dir":"out","type":"control"}]}"#;
const IO: u32 = 1024;

/// a module that needs motion and writes the sum of its ten channels, each weighted by its place (1 … 10), to `sum`
fn needy() -> Box<dyn ModuleInstance> {
    let io = IoLayout::of(&Shape::of(&parse(NEEDY).unwrap()).unwrap());
    let slot = io.sensor_slot(Sensor::Motion).expect("motion is declared");
    let chans = IO + io.sensors[slot] + 4;
    let sum: String = (0..10).map(|c| format!("(f32.add (f32.mul (f32.load (i32.const {})) (f32.const {})) ", chans + 4 * c, c + 1)).collect();
    let process = format!("(f32.store (i32.const {}) {sum}(f32.const 0){}) (i32.store (i32.const {}) (i32.const 1))", IO + io.control_out, ")".repeat(10), IO + io.written);
    let wasm = wat::parse_str(format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "dm_abi") (result i32) i32.const 2)
            (func (export "dm_io") (result i32) i32.const {IO})
            (func (export "dm_layout") (result i32) i32.const {})
            (func (export "dm_new"))
            (func (export "dm_process") {process})
            (@custom "deck.module" "{}"))"#,
        io.hash as i32,
        NEEDY.replace('"', "\\\"")
    ))
    .expect("wat");
    let engine = WasmtimeEngine::new(None);
    let loaded = Arc::new(Loaded::<Wasmtime>::load(&engine, &wasm).unwrap());
    Box::new(Instance::new(&loaded, Setup::new(48_000.0, 1).unbudgeted()).unwrap())
}

#[test]
fn a_needs_module_is_fed_through_the_seam_and_its_skip_counted() {
    let mut m = needy();
    assert!(!m.process(0.0, 128), "nothing fed: not run");
    assert_eq!((m.unavailable(), m.skipped(), m.silenced()), (Some("motion"), 1, false));
    for status in [Status::Asking, Status::Denied, Status::Unavailable] {
        assert!(m.set_sensor(Sensor::Motion, status, &[]));
        assert!(!m.process(128.0, 128));
        assert_eq!(m.unavailable(), Some("motion"));
    }
    assert_eq!(m.skipped(), 4);
    assert!(!m.set_sensor(Sensor::Position, Status::Live, &[52.5, 13.4]), "not declared");
    let sample: [f32; 10] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
    assert!(m.set_sensor(Sensor::Motion, Status::Live, &sample));
    assert!(m.process(512.0, 128), "live: it runs");
    assert_eq!(m.unavailable(), None);
    // 1·1 + 2·2 + … + 10·10: all ten channels, each in its place
    assert_eq!(m.control_out(0), (385.0, true));
    assert_eq!(m.skipped(), 4, "a run is not a skip");
    // a sample shorter than the sensor zeroes the rest
    m.set_sensor(Sensor::Motion, Status::Replay, &[2.0]);
    assert!(m.process(640.0, 128));
    assert_eq!(m.control_out(0), (2.0, true));
}
