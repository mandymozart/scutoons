//! The fields of a scene's entity a curve plays (space/scene_curves.rs binds them), each with the value it has without
//! keys: what an editor offers to key where no curve is yet.
use crate::graph::{Kind, PortType};
use crate::scene_camera::{Projection, ShotDef};
use crate::scene_document::SceneDocument;
use deck_core::units::Unit;

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// as scene_keys.rs names it (`holder.bubble.at.x`)
    pub address: String,
    pub value: f64,
    pub unit: Option<Unit>,
}

const AXES: [&str; 3] = ["x", "y", "z"];

/// through its text: 6.1 stays 6.1, as the document writes it
pub(crate) fn as_written(v: f32) -> f64 {
    v.to_string().parse().unwrap_or(f64::from(v))
}

/// The fields of the entity `id` of a list (`scene_keys::entity` names the lists); none for an entity `doc` lacks.
pub fn of(doc: &SceneDocument, list: &str, id: &str) -> Vec<Field> {
    match list {
        "holder" => doc.holders.iter().find(|h| h.id == id).map_or_else(Vec::new, |h| {
            let at = h.at.unwrap_or_default();
            AXES.iter().zip(at).map(|(axis, v)| field(&format!("holder.{id}.at.{axis}"), v, Some(Unit::Metres))).collect()
        }),
        "camera shot" => doc.camera.iter().flat_map(|c| &c.shots).find(|s| s.id == id).map_or_else(Vec::new, shot),
        "node" => doc.nodes.iter().find(|n| n.id == id).and_then(|n| Some((n, Kind::parse(&n.kind)?))).map_or_else(Vec::new, |(node, kind)| {
            let written = |port: &str| node.params.get(port).and_then(|v| v.as_float().or(v.as_integer().map(|i| i as f64)));
            let controls = kind.inputs().iter().filter(|p| p.ty == PortType::Control);
            let value = |port: &str| Some(written(port).unwrap_or_else(|| as_written(crate::params::default_for(kind, port)))).filter(|v| v.is_finite()).unwrap_or(0.0);
            controls.map(|p| Field { address: format!("node.{id}.{}", p.name), value: value(p.name), unit: None }).collect()
        }),
        _ => Vec::new(),
    }
}

fn field(address: &str, value: f32, unit: Option<Unit>) -> Field {
    Field { address: address.into(), value: as_written(value), unit }
}

/// what a shot takes from an address (`aim`, `focus_on`) is not keyed
fn shot(s: &ShotDef) -> Vec<Field> {
    let mut out = Vec::new();
    let mut add = |name: &str, v: f32, unit| out.push(field(&format!("camera.shot.{}.{name}", s.id), v, Some(unit)));
    add("distance", s.distance, Unit::Metres);
    add("yaw", s.yaw, Unit::Degrees);
    add("pitch", s.pitch, Unit::Degrees);
    match s.lens.projection {
        Projection::Perspective => add("lens.focal", s.lens.focal, Unit::Millimetres),
        _ => add("lens.size", s.lens.size, Unit::Metres),
    }
    if s.focus_on.is_none() {
        add("lens.focus", s.lens.focus.unwrap_or(s.distance), Unit::Metres);
    }
    if s.aim.is_none() {
        for (axis, v) in AXES.iter().zip(s.target) {
            add(&format!("target.{axis}"), v, Unit::Metres);
        }
    }
    out
}
