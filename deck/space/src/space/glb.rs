//! A set's 3D from a binary glTF (.glb) – the subset tools/rooms' build writes (agents/research/LOCATION-SCENES.md §7):
//! triangle meshes with POSITION, COLOR_0 if any (Unreal's lights in the vertex colours – an atlas bake carries them
//! in its texture), TEXCOORD_0, unlit materials (KHR_materials_unlit: base colour texture × factor), WebP / PNG images
//! (EXT_texture_webp), quantized attributes (KHR_mesh_quantization), meshopt-compressed buffer views
//! (EXT_meshopt_compression, meshopt.rs) and empty nodes as named spots (`spot_*`, `view`). Everything is flattened
//! at load into one world-space vertex / index list with a draw range per material – the GPU side (gpu.rs) draws it
//! unlit with a depth buffer, in the rest pose. Beside it the model keeps its anatomy (anatomy.rs): the node tree, the
//! parts, the skins and the animation clips. A character's model (`figure_with`, figure.rs) keeps each part in its own
//! mesh space instead – the bind space its skin poses. Tangents, morph targets and cameras are ignored; sparse
//! accessors are refused.
use super::anatomy::{Anatomy, Channel, Influence, Interpolation, Node, Part, Path as Target, Skin};
use anyhow::{bail, ensure, Context, Result};
use glam::{Mat4, Quat, Vec3};
use serde::Deserialize;
use std::collections::HashMap;
use super::object::{pieces, ObjectId};
#[cfg(feature = "native")]
use std::path::Path;

/// One vertex of the room, world space (28 bytes).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct RoomVertex {
    pub pos: [f32; 3],
    /// the vertex colour × the material's base colour factor (sRGB-encoded bytes like the texture)
    pub color: [u8; 4],
    pub uv: [f32; 2],
    /// the set's piece it belongs to, its glTF node (object.rs `pieces`): the room's draws merge nodes by material
    pub object: ObjectId,
}

/// A material's index range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Draw {
    pub first: u32,
    pub count: u32,
    /// into `Model::images`; None = untextured
    pub image: Option<usize>,
}

/// an RGBA8 image (sRGB) with its mip chain: (width, height, pixels) per level, the full size first – made on the
/// loader's thread, so the frame that uploads it only copies
pub struct Image {
    pub levels: Vec<(u32, u32, Vec<u8>)>,
}

impl Image {
    pub fn size(&self) -> (u32, u32) {
        (self.levels[0].0, self.levels[0].1)
    }
}

pub struct Model {
    pub vertices: Vec<RoomVertex>,
    /// per vertex, in the vertices' space; zero where the file has none
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub draws: Vec<Draw>,
    pub images: Vec<Image>,
    /// the nodes without a mesh, world position by name (`spot_altar`, `view` …)
    pub spots: Vec<(String, Vec3)>,
    pub min: Vec3,
    pub max: Vec3,
    pub anatomy: Anatomy,
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn spot(&self, name: &str) -> Option<Vec3> {
        self.spots.iter().find(|(n, _)| n == name).map(|(_, p)| *p)
    }
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Doc {
    extensions_required: Vec<String>,
    scene: Option<usize>,
    scenes: Vec<SceneDef>,
    nodes: Vec<NodeDef>,
    meshes: Vec<MeshDef>,
    accessors: Vec<Accessor>,
    buffer_views: Vec<BufferView>,
    buffers: Vec<BufferDef>,
    materials: Vec<Material>,
    textures: Vec<Texture>,
    images: Vec<ImageDef>,
    skins: Vec<SkinDef>,
    animations: Vec<AnimationDef>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct SkinDef {
    name: Option<String>,
    joints: Vec<usize>,
    inverse_bind_matrices: Option<usize>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AnimationDef {
    name: Option<String>,
    channels: Vec<ChannelDef>,
    samplers: Vec<SamplerDef>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ChannelDef {
    sampler: usize,
    target: TargetDef,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TargetDef {
    node: Option<usize>,
    path: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SamplerDef {
    input: usize,
    output: usize,
    interpolation: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SceneDef {
    nodes: Vec<usize>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct NodeDef {
    name: Option<String>,
    children: Vec<usize>,
    mesh: Option<usize>,
    skin: Option<usize>,
    matrix: Option<[f32; 16]>,
    translation: Option<[f32; 3]>,
    rotation: Option<[f32; 4]>,
    scale: Option<[f32; 3]>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct MeshDef {
    primitives: Vec<Primitive>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Primitive {
    attributes: HashMap<String, usize>,
    indices: Option<usize>,
    material: Option<usize>,
    mode: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Accessor {
    buffer_view: Option<usize>,
    byte_offset: usize,
    component_type: u32,
    normalized: bool,
    count: usize,
    #[serde(rename = "type")]
    ty: String,
    min: Option<Vec<f64>>,
    max: Option<Vec<f64>>,
    sparse: Option<serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct BufferView {
    buffer: usize,
    byte_offset: usize,
    byte_length: usize,
    byte_stride: Option<usize>,
    extensions: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Meshopt {
    buffer: usize,
    byte_offset: usize,
    byte_length: usize,
    byte_stride: usize,
    count: usize,
    mode: String,
    filter: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct BufferDef {
    uri: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Material {
    pbr_metallic_roughness: Option<Pbr>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Pbr {
    base_color_factor: Option<[f32; 4]>,
    base_color_texture: Option<TexRef>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TexRef {
    index: usize,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Texture {
    source: Option<usize>,
    extensions: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct ImageDef {
    buffer_view: Option<usize>,
    uri: Option<String>,
}

/// a material's image and what uses it, gathered before the draw list is concatenated: vertices, normals, indices
type Group = (Option<usize>, Vec<RoomVertex>, Vec<[f32; 3]>, Vec<u32>);

/// the extensions a room may require
const SUPPORTED: &[&str] = &["EXT_meshopt_compression", "KHR_mesh_quantization", "EXT_texture_webp", "KHR_materials_unlit"];

/// A character's model in bind space (figure.rs): every part in its own mesh's space, nothing flattened, its images
/// decoded here (WebP, PNG, JPEG).
#[cfg(feature = "native")]
pub fn figure(bytes: &[u8], max_texture: u32) -> Result<Model> {
    figure_with(bytes, max_texture, &mut |_, b| Ok(image::load_from_memory(b)?.to_rgba8()))
}

/// `figure` with the images' decoder given (a browser decodes them itself)
pub fn figure_with(bytes: &[u8], max_texture: u32, decode: &mut dyn FnMut(usize, &[u8]) -> Result<image::RgbaImage>) -> Result<Model> {
    read_model(bytes, max_texture, &[], decode, false)
}

/// Load a room; `max_texture` caps the images' longer side (a bigger one is halved until it fits – the X1's memory);
/// `hide` = node names whose mesh is left out (the scene's `hide`, owner 2026-10-30: the cathedral without its incense
/// burner – the export stays as it is; the node's children and spots stay).
#[cfg(feature = "native")]
pub fn load(path: &Path, max_texture: u32, hide: &[String]) -> Result<Model> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    parse(&bytes, max_texture, hide).with_context(|| format!("in {}", path.display()))
}

/// `load` from the file's bytes, its images decoded here (WebP, PNG, JPEG)
#[cfg(feature = "native")]
pub fn parse(bytes: &[u8], max_texture: u32, hide: &[String]) -> Result<Model> {
    parse_with(bytes, max_texture, hide, &mut |_, b| Ok(image::load_from_memory(b)?.to_rgba8()))
}

/// The .glb's images still encoded (WebP, PNG), by their glTF index – a browser decodes them itself (#198, space-web)
/// and hands them to `parse_with`.
pub fn encoded_images(bytes: &[u8]) -> Result<Vec<(usize, Vec<u8>)>> {
    let (doc, bin) = split_glb(bytes)?;
    let doc: Doc = serde_json::from_slice(doc).context("the glTF JSON")?;
    let mut out = Vec::new();
    for (i, def) in doc.images.iter().enumerate() {
        if let Some(bv) = def.buffer_view {
            let mut none = HashMap::new();
            out.push((i, view(&doc, bin, &mut none, bv)?.0.to_vec()));
        }
    }
    Ok(out)
}

/// A model's anatomy alone (a check, a headless host): the file read without decoding its images.
pub fn anatomy(bytes: &[u8]) -> Result<Anatomy> {
    Ok(parse_with(bytes, 1, &[], &mut |_, _| Ok(image::RgbaImage::new(1, 1)))?.anatomy)
}

/// The tree, skins and clips of a file that may have no meshes at all (an animation asset, #817): nothing is drawn.
pub fn skeleton(bytes: &[u8]) -> Result<Anatomy> {
    let (doc, bin) = split_glb(bytes)?;
    let doc: Doc = serde_json::from_slice(doc).context("the glTF JSON")?;
    for e in &doc.extensions_required {
        ensure!(SUPPORTED.contains(&e.as_str()), "the file requires the glTF extension {e}, which the stage does not read");
    }
    let roots = doc.scenes.get(doc.scene.unwrap_or(0)).map(|s| s.nodes.clone()).unwrap_or_else(|| (0..doc.nodes.len()).collect());
    anatomy_of(&doc, bin, &mut HashMap::new(), roots, Vec::new())
}

/// `parse` with the images' decoder given: (the glTF image index, its encoded bytes) → RGBA8
pub fn parse_with(bytes: &[u8], max_texture: u32, hide: &[String], decode: &mut dyn FnMut(usize, &[u8]) -> Result<image::RgbaImage>) -> Result<Model> {
    read_model(bytes, max_texture, hide, decode, true)
}

/// `world`: every vertex through its node's world matrix (a room); else each part stays in its mesh's space (a figure)
fn read_model(bytes: &[u8], max_texture: u32, hide: &[String], decode: &mut dyn FnMut(usize, &[u8]) -> Result<image::RgbaImage>, world: bool) -> Result<Model> {
    let (doc, bin) = split_glb(bytes)?;
    let doc: Doc = serde_json::from_slice(doc).context("the glTF JSON")?;
    for e in &doc.extensions_required {
        ensure!(SUPPORTED.contains(&e.as_str()), "the file requires the glTF extension {e}, which the stage does not read");
    }
    let mut views: HashMap<usize, Vec<u8>> = HashMap::new();
    let mut room = Model { vertices: Vec::new(), normals: Vec::new(), indices: Vec::new(), draws: Vec::new(), images: Vec::new(), spots: Vec::new(), min: Vec3::INFINITY, max: Vec3::NEG_INFINITY, anatomy: Anatomy::default() };
    // materials → images (a texture's source, WebP's through its extension)
    let mut image_of: HashMap<usize, usize> = HashMap::new();
    let roots = doc.scenes.get(doc.scene.unwrap_or(0)).map(|s| s.nodes.clone()).unwrap_or_else(|| (0..doc.nodes.len()).collect());
    let mut stack: Vec<(usize, Mat4)> = roots.iter().map(|&n| (n, Mat4::IDENTITY)).collect();
    let objects = pieces(&doc.nodes.iter().map(|n| n.name.as_deref()).collect::<Vec<_>>());
    // per material: (vertices, normals, indices) gathered, then concatenated in material order
    let mut groups: Vec<Group> = Vec::new();
    // each with its group, its ranges still counted inside that group
    let mut parts: Vec<(usize, Part)> = Vec::new();
    while let Some((n, parent)) = stack.pop() {
        let node = doc.nodes.get(n).with_context(|| format!("no node {n}"))?;
        let m = parent * local(node);
        stack.extend(node.children.iter().map(|&c| (c, m)));
        let Some(mesh) = node.mesh else {
            if let Some(name) = &node.name {
                room.spots.push((name.clone(), m.transform_point3(Vec3::ZERO)));
            }
            continue;
        };
        if node.name.as_ref().is_some_and(|n| hide.contains(n)) {
            continue;
        }
        let mesh_at = mesh;
        let mesh = doc.meshes.get(mesh).with_context(|| format!("no mesh {mesh}"))?;
        for (prim_at, prim) in mesh.primitives.iter().enumerate() {
            if prim.mode.unwrap_or(4) != 4 {
                continue; // points / lines: not a room's
            }
            let Some(&pos) = prim.attributes.get("POSITION") else { continue };
            let positions = read(&doc, bin, &mut views, pos)?;
            check_bounds(&doc.accessors[pos], &positions)?;
            let n_verts = positions.len();
            let colors = match prim.attributes.get("COLOR_0") {
                // a VEC3 colour is opaque (glTF 2.0 §3.7.2.1): its alpha is 1, not the reader's 0 (#1140: such a
                // model was left out whole by the figures' alpha test)
                Some(&a) if doc.accessors.get(a).is_some_and(|acc| acc.ty == "VEC3") => read(&doc, bin, &mut views, a)?.into_iter().map(|[r, g, b, _]| [r, g, b, 1.0]).collect(),
                Some(&a) => read(&doc, bin, &mut views, a)?,
                None => vec![[1.0; 4]; n_verts],
            };
            let uvs = match prim.attributes.get("TEXCOORD_0") {
                Some(&a) => read(&doc, bin, &mut views, a)?,
                None => vec![[0.0; 4]; n_verts],
            };
            let normals = match prim.attributes.get("NORMAL") {
                Some(&a) => read(&doc, bin, &mut views, a)?,
                None => vec![[0.0; 4]; n_verts],
            };
            ensure!(colors.len() == n_verts && uvs.len() == n_verts && normals.len() == n_verts, "a primitive's attributes differ in length");
            let indices: Vec<u32> = match prim.indices {
                Some(a) => read(&doc, bin, &mut views, a)?.iter().map(|v| v[0] as u32).collect(),
                None => (0..n_verts as u32).collect(),
            };
            ensure!(indices.iter().all(|&i| (i as usize) < n_verts), "an index past the vertices (a broken meshopt stream?)");
            let (factor, tex) = match prim.material.and_then(|i| doc.materials.get(i)).and_then(|m| m.pbr_metallic_roughness.as_ref()) {
                Some(p) => (p.base_color_factor.unwrap_or([1.0; 4]), p.base_color_texture.as_ref().map(|t| t.index)),
                None => ([1.0; 4], None),
            };
            let image = match tex {
                Some(t) => {
                    let tex = doc.textures.get(t).with_context(|| format!("no texture {t}"))?;
                    let src = tex
                        .extensions
                        .get("EXT_texture_webp")
                        .and_then(|e| e.get("source"))
                        .and_then(|s| s.as_u64())
                        .map(|s| s as usize)
                        .or(tex.source);
                    match src {
                        Some(s) => Some(match image_of.get(&s) {
                            Some(&i) => i,
                            None => {
                                room.images.push(read_image(&doc, bin, s, max_texture, decode)?);
                                image_of.insert(s, room.images.len() - 1);
                                room.images.len() - 1
                            }
                        }),
                        None => None,
                    }
                }
                None => None,
            };
            let influences = match (node.skin, prim.attributes.get("JOINTS_0"), prim.attributes.get("WEIGHTS_0")) {
                (Some(_), Some(&j), Some(&w)) => {
                    let (joints, weights) = (read(&doc, bin, &mut views, j)?, read(&doc, bin, &mut views, w)?);
                    ensure!(joints.len() == n_verts && weights.len() == n_verts, "a primitive's attributes differ in length");
                    joints.iter().zip(&weights).map(|(j, w)| Influence { joints: j.map(|x| x as u16), weights: *w }).collect()
                }
                _ => Vec::new(),
            };
            let group = match groups.iter().position(|p| p.0 == image) {
                Some(i) => i,
                None => {
                    groups.push((image, Vec::new(), Vec::new(), Vec::new()));
                    groups.len() - 1
                }
            };
            let part = &mut groups[group];
            let base = part.1.len() as u32;
            let first = part.3.len() as u32;
            parts.push((
                group,
                Part {
                    node: n,
                    mesh: mesh_at,
                    primitive: prim_at,
                    image,
                    vertices: base..base + n_verts as u32,
                    indices: first..first + indices.len() as u32,
                    skin: node.skin.filter(|_| !influences.is_empty()),
                    influences,
                },
            ));
            let to = if world { m } else { Mat4::IDENTITY };
            let turn = glam::Mat3::from_mat4(to).inverse().transpose();
            for k in 0..n_verts {
                let p = to.transform_point3(Vec3::from_slice(&positions[k][..3]));
                part.2.push((turn * Vec3::from_slice(&normals[k][..3])).normalize_or_zero().into());
                room.min = room.min.min(p);
                room.max = room.max.max(p);
                let c = colors[k];
                let byte = |x: f32, f: f32| ((x * f).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                part.1.push(RoomVertex {
                    pos: p.into(),
                    color: [byte(c[0], factor[0]), byte(c[1], factor[1]), byte(c[2], factor[2]), byte(c[3], factor[3])],
                    uv: [uvs[k][0], uvs[k][1]],
                    object: objects[n],
                });
            }
            part.3.extend(indices.iter().map(|i| i + base));
        }
    }
    let mut starts = Vec::with_capacity(groups.len());
    for (image, verts, normals, idx) in groups {
        let base = room.vertices.len() as u32;
        starts.push((base, room.indices.len() as u32));
        room.draws.push(Draw { first: room.indices.len() as u32, count: idx.len() as u32, image });
        room.vertices.extend(verts);
        room.normals.extend(normals);
        room.indices.extend(idx.iter().map(|i| i + base));
    }
    ensure!(!room.indices.is_empty(), "the room has no triangles");
    let parts = parts
        .into_iter()
        .map(|(group, mut p)| {
            let (v, i) = starts[group];
            p.vertices = p.vertices.start + v..p.vertices.end + v;
            p.indices = p.indices.start + i..p.indices.end + i;
            p
        })
        .collect();
    room.anatomy = anatomy_of(&doc, bin, &mut views, roots, parts)?;
    Ok(room)
}

/// the file's tree, skins and animations around the parts the flattening found
fn anatomy_of(doc: &Doc, bin: &[u8], views: &mut HashMap<usize, Vec<u8>>, roots: Vec<usize>, parts: Vec<Part>) -> Result<Anatomy> {
    let nodes = doc.nodes.iter().map(|n| Node::new(n.name.clone().unwrap_or_default(), n.children.clone(), local(n), n.skin)).collect();
    let mut skins = Vec::with_capacity(doc.skins.len());
    for s in &doc.skins {
        let inverse_bind = match s.inverse_bind_matrices {
            Some(a) => read_mat4(doc, bin, views, a)?,
            None => vec![Mat4::IDENTITY; s.joints.len()],
        };
        skins.push(Skin { name: s.name.clone().unwrap_or_default(), joints: s.joints.clone(), inverse_bind });
    }
    for p in &parts {
        let joints = p.skin.and_then(|s| skins.get(s)).map_or(0, |s| s.joints.len());
        let known = |i: &Influence| i.joints.iter().zip(i.weights).all(|(&j, w)| w <= 0.0 || (j as usize) < joints);
        ensure!(p.influences.iter().all(known), "mesh {} is weighted to a joint its skin does not have", p.mesh);
    }
    let mut clips = Vec::with_capacity(doc.animations.len());
    for a in &doc.animations {
        let name = a.name.clone().unwrap_or_default();
        let mut channels = Vec::new();
        for c in &a.channels {
            let path = match c.target.path.as_str() {
                "translation" => Target::Translation,
                "rotation" => Target::Rotation,
                "scale" => Target::Scale,
                _ => continue, // morph weights
            };
            let Some(node) = c.target.node else { continue };
            let s = a.samplers.get(c.sampler).with_context(|| format!("the animation {name:?} has no sampler {}", c.sampler))?;
            let interpolation = match s.interpolation.as_deref() {
                None | Some("LINEAR") => Interpolation::Linear,
                Some("STEP") => Interpolation::Step,
                Some("CUBICSPLINE") => Interpolation::Cubic,
                Some(i) => bail!("the animation {name:?} uses the interpolation {i}"),
            };
            let times = read(doc, bin, views, s.input)?.iter().map(|v| v[0]).collect();
            let values = read(doc, bin, views, s.output)?;
            channels.push(Channel::new(node, path, interpolation, times, values).with_context(|| format!("in the animation {name:?}"))?);
        }
        clips.push((name, channels));
    }
    Anatomy::new(nodes, roots, parts, skins, clips)
}

/// an accessor of 4 × 4 float matrices (a skin's inverse bind matrices)
fn read_mat4(doc: &Doc, bin: &[u8], views: &mut HashMap<usize, Vec<u8>>, a: usize) -> Result<Vec<Mat4>> {
    let acc = doc.accessors.get(a).with_context(|| format!("no accessor {a}"))?;
    ensure!(acc.ty == "MAT4" && acc.component_type == 5126 && acc.sparse.is_none(), "accessor {a} is not a plain list of float matrices");
    let bv = acc.buffer_view.with_context(|| format!("accessor {a} has no data"))?;
    let (bytes, stride) = view(doc, bin, views, bv)?;
    let stride = stride.unwrap_or(64);
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let at = acc.byte_offset + i * stride;
        let e = bytes.get(at..at + 64).with_context(|| format!("accessor {a}: element {i} past its view"))?;
        out.push(Mat4::from_cols_array(&std::array::from_fn(|k| f32::from_le_bytes([e[4 * k], e[4 * k + 1], e[4 * k + 2], e[4 * k + 3]]))));
    }
    Ok(out)
}

/// a node's local matrix (`matrix`, else T · R · S)
fn local(n: &NodeDef) -> Mat4 {
    if let Some(m) = n.matrix {
        return Mat4::from_cols_array(&m);
    }
    let t = n.translation.map(Vec3::from).unwrap_or(Vec3::ZERO);
    let r = n.rotation.map(Quat::from_array).unwrap_or(Quat::IDENTITY);
    let s = n.scale.map(Vec3::from).unwrap_or(Vec3::ONE);
    Mat4::from_scale_rotation_translation(s, r, t)
}

/// the GLB container: (the JSON chunk, the BIN chunk)
fn split_glb(b: &[u8]) -> Result<(&[u8], &[u8])> {
    ensure!(b.len() >= 20 && &b[0..4] == b"glTF", "not a binary glTF (.glb)");
    let u32_at = |o: usize| -> Result<usize> {
        let s = b.get(o..o + 4).context("a truncated .glb")?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
    };
    ensure!(u32_at(4)? == 2, "glTF version {} (only 2)", u32_at(4)?);
    let (json_len, json_ty) = (u32_at(12)?, u32_at(16)?);
    ensure!(json_ty == 0x4E4F534A, "the first chunk is not JSON");
    let json = b.get(20..20 + json_len).context("a truncated JSON chunk")?;
    let at = 20 + json_len;
    let bin = if b.len() >= at + 8 && u32_at(at + 4)? == 0x004E4942 {
        b.get(at + 8..at + 8 + u32_at(at)?).context("a truncated BIN chunk")?
    } else {
        &[]
    };
    Ok((json, bin))
}

/// a buffer's bytes: the GLB's BIN chunk (buffer 0 without a uri); external files are not read (a room is one file)
fn buffer<'a>(doc: &Doc, bin: &'a [u8], i: usize) -> Result<&'a [u8]> {
    let b = doc.buffers.get(i).with_context(|| format!("no buffer {i}"))?;
    ensure!(i == 0 && b.uri.is_none(), "buffer {i} is not the .glb's own (external buffers are not read)");
    Ok(bin)
}

/// a buffer view's bytes and stride – meshopt-compressed views are decoded once and kept
fn view<'a>(doc: &Doc, bin: &'a [u8], views: &'a mut HashMap<usize, Vec<u8>>, i: usize) -> Result<(&'a [u8], Option<usize>)> {
    let v = doc.buffer_views.get(i).with_context(|| format!("no buffer view {i}"))?;
    if let Some(ext) = v.extensions.get("EXT_meshopt_compression") {
        let m: Meshopt = serde_json::from_value(ext.clone()).context("EXT_meshopt_compression")?;
        if let Some(f) = m.filter.as_deref().filter(|f| *f != "NONE") {
            bail!("buffer view {i}: the meshopt filter {f} is not supported – export the room without filters");
        }
        if let std::collections::hash_map::Entry::Vacant(slot) = views.entry(i) {
            let src = buffer(doc, bin, m.buffer)?.get(m.byte_offset..m.byte_offset + m.byte_length).context("a meshopt view past its buffer")?;
            let bytes = match m.mode.as_str() {
                "ATTRIBUTES" => crate::space::meshopt::decode_vertices(src, m.count, m.byte_stride)?,
                "TRIANGLES" => {
                    let idx = crate::space::meshopt::decode_triangles(src, m.count)?;
                    match m.byte_stride {
                        2 => idx.iter().flat_map(|&x| (x as u16).to_le_bytes()).collect(),
                        4 => idx.iter().flat_map(|&x| x.to_le_bytes()).collect(),
                        s => bail!("buffer view {i}: an index stride of {s}"),
                    }
                }
                mode => bail!("buffer view {i}: the meshopt mode {mode} is not supported"),
            };
            slot.insert(bytes);
        }
        return Ok((&views[&i], Some(m.byte_stride)));
    }
    let b = buffer(doc, bin, v.buffer)?;
    Ok((b.get(v.byte_offset..v.byte_offset + v.byte_length).context("a buffer view past its buffer")?, v.byte_stride))
}

/// an accessor's elements as f32 (normalized integers mapped like glTF says, up to 4 components)
fn read(doc: &Doc, bin: &[u8], views: &mut HashMap<usize, Vec<u8>>, a: usize) -> Result<Vec<[f32; 4]>> {
    let acc = doc.accessors.get(a).with_context(|| format!("no accessor {a}"))?;
    ensure!(acc.sparse.is_none(), "accessor {a} is sparse (not supported)");
    let comps = match acc.ty.as_str() {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        t => bail!("accessor {a}: type {t}"),
    };
    let size = match acc.component_type {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        t => bail!("accessor {a}: component type {t}"),
    };
    let Some(bv) = acc.buffer_view else { return Ok(vec![[0.0; 4]; acc.count]) };
    let (bytes, stride) = view(doc, bin, views, bv)?;
    let stride = stride.unwrap_or(comps * size);
    let mut out = Vec::with_capacity(acc.count);
    for i in 0..acc.count {
        let at = acc.byte_offset + i * stride;
        let e = bytes.get(at..at + comps * size).with_context(|| format!("accessor {a}: element {i} past its view"))?;
        let mut v = [0.0f32; 4];
        for (c, x) in v.iter_mut().enumerate().take(comps) {
            let s = &e[c * size..(c + 1) * size];
            let n = acc.normalized;
            *x = match acc.component_type {
                5120 => norm(s[0] as i8 as f32, 127.0, n).max(-1.0),
                5121 => norm(s[0] as f32, 255.0, n),
                5122 => norm(i16::from_le_bytes([s[0], s[1]]) as f32, 32767.0, n).max(-1.0),
                5123 => norm(u16::from_le_bytes([s[0], s[1]]) as f32, 65535.0, n),
                5125 => u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32,
                _ => f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
            };
        }
        out.push(v);
    }
    Ok(out)
}

fn norm(v: f32, max: f32, normalized: bool) -> f32 {
    if normalized {
        v / max
    } else {
        v
    }
}

/// The accessor's min / max (in its stored units) against what was decoded – a decoder that went wrong shows here.
fn check_bounds(acc: &Accessor, v: &[[f32; 4]]) -> Result<()> {
    let (Some(min), Some(max)) = (&acc.min, &acc.max) else { return Ok(()) };
    let scale = match (acc.normalized, acc.component_type) {
        (true, 5120) => 127.0,
        (true, 5121) => 255.0,
        (true, 5122) => 32767.0,
        (true, 5123) => 65535.0,
        _ => 1.0,
    };
    for c in 0..min.len().min(max.len()).min(3) {
        let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x[c] as f64), hi.max(x[c] as f64)));
        let tol = 1e-3 * (max[c] - min[c]).abs().max(1.0);
        ensure!(
            (lo * scale - min[c]).abs() <= tol && (hi * scale - max[c]).abs() <= tol,
            "decoded positions span {lo}..{hi}, the accessor says {}..{} (component {c})",
            min[c] / scale,
            max[c] / scale
        );
    }
    Ok(())
}

/// an image: its bytes (a buffer view, the only way in a .glb), decoded to RGBA8 (WebP, PNG), halved until it fits
fn read_image(doc: &Doc, bin: &[u8], i: usize, max_texture: u32, decode: &mut dyn FnMut(usize, &[u8]) -> Result<image::RgbaImage>) -> Result<Image> {
    let def = doc.images.get(i).with_context(|| format!("no image {i}"))?;
    let Some(bv) = def.buffer_view else { bail!("image {i} is not inside the .glb ({:?})", def.uri) };
    let mut none = HashMap::new();
    let (bytes, _) = view(doc, bin, &mut none, bv)?;
    let img = decode(i, bytes).with_context(|| format!("decoding image {i}"))?;
    Ok(mipmapped(img, max_texture))
}

/// an RGBA8 image halved until its longer side fits `max`, with its mip chain
pub fn mipmapped(img: image::RgbaImage, max: u32) -> Image {
    let mut img = img;
    while img.width().max(img.height()) > max.max(1) {
        img = image::imageops::resize(&img, (img.width() / 2).max(1), (img.height() / 2).max(1), image::imageops::FilterType::Triangle);
    }
    let mut levels = vec![(img.width(), img.height(), img.into_raw())];
    while let Some(&(w, h, ref px)) = levels.last().filter(|(w, h, _)| *w > 1 || *h > 1) {
        let next = half(w, h, px);
        levels.push(next);
    }
    Image { levels }
}

/// one mip level down: each texel the mean of its 2 × 2 (colour in linear light, alpha as is)
pub fn half(w: u32, h: u32, px: &[u8]) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let table = linear();
    let lin = |b: u8| table[b as usize];
    let mut out = vec![0u8; (nw * nh * 4) as usize];
    for y in 0..nh {
        for x in 0..nw {
            for c in 0..4 {
                let mut sum = 0.0;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                    let b = px[((sy * w + sx) * 4 + c) as usize];
                    sum += if c == 3 { b as f32 / 255.0 } else { lin(b) };
                }
                let v = sum / 4.0;
                let v = if c == 3 { v } else { encode(v) };
                out[((y * nw + x) * 4 + c) as usize] = (v * 255.0 + 0.5) as u8;
            }
        }
    }
    (nw, nh, out)
}


/// sRGB byte → linear light (a table: the same powf per byte, once – `half` reads it per texel)
fn linear() -> &'static [f32; 256] {
    static T: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|b| (b as f32 / 255.0).powf(2.2)))
}

/// linear light → sRGB-ish (the inverse of `linear`'s curve)
fn encode(v: f32) -> f32 {
    v.powf(1.0 / 2.2)
}

#[cfg(all(test, feature = "native"))]
mod tests {
    use super::*;

    /// the tiny room's glTF JSON: one triangle (float positions) on a node, a node without a mesh as a spot
    const TINY: &str = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0,1]}],
            "nodes":[{"mesh":0,"translation":[10,0,0],"scale":[2,2,2]},{"name":"spot_a","translation":[1,2,3]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":0}]}],
            "materials":[{"pbrMetallicRoughness":{"baseColorFactor":[1,0.5,0.25,1]}}],
            "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
                         {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}],
            "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":36},{"buffer":0,"byteOffset":36,"byteLength":6}],
            "buffers":[{"byteLength":44}]}"#;

    /// a .glb of the tiny room, built by hand
    fn tiny() -> Vec<u8> {
        pack(TINY)
    }

    fn pack(json: &str) -> Vec<u8> {
        let mut bin: Vec<u8> = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].iter().flatten().flat_map(|f| f.to_le_bytes()).collect();
        bin.extend([0u16, 1, 2, 0].iter().flat_map(|i| i.to_le_bytes()));
        let mut j = json.as_bytes().to_vec();
        while j.len() % 4 != 0 {
            j.push(b' ');
        }
        let mut out = Vec::new();
        out.extend(b"glTF");
        out.extend(2u32.to_le_bytes());
        out.extend(((12 + 8 + j.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend((j.len() as u32).to_le_bytes());
        out.extend(0x4E4F534Au32.to_le_bytes());
        out.extend(&j);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(0x004E4942u32.to_le_bytes());
        out.extend(&bin);
        out
    }

    #[test]
    fn a_mip_level_halves_and_keeps_flat_colours() {
        let px: Vec<u8> = [10u8, 128, 250, 255].repeat(5 * 3);
        let (w, h, out) = half(5, 3, &px);
        assert_eq!((w, h), (2, 1));
        for c in out.chunks(4) {
            assert!(c.iter().zip([10u8, 128, 250, 255]).all(|(a, b)| a.abs_diff(b) <= 1), "{c:?}");
        }
    }

    #[test]
    fn a_tiny_room_flattens_into_world_space() {
        let r = parse(&tiny(), 2048, &[]).unwrap();
        assert_eq!(r.triangles(), 1);
        assert_eq!(r.vertices[1].pos, [12.0, 0.0, 0.0], "translation · scale");
        assert_eq!(r.vertices[0].color, [255, 128, 64, 255], "white × the base colour factor");
        assert_eq!(r.spot("spot_a"), Some(Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!(r.draws, vec![Draw { first: 0, count: 3, image: None }]);
        assert_eq!((r.min, r.max), (Vec3::new(10.0, 0.0, 0.0), Vec3::new(12.0, 2.0, 0.0)));
    }

    #[test]
    fn a_hidden_node_drops_its_mesh_and_keeps_the_spots() {
        // a second node with the same mesh, named
        let json = TINY.replace(r#""nodes":[0,1]"#, r#""nodes":[0,1,2]"#).replace(r#"{"name":"spot_a","translation":[1,2,3]}]"#, r#"{"name":"spot_a","translation":[1,2,3]},{"name":"burner","mesh":0}]"#);
        let glb = pack(&json);
        assert_eq!(parse(&glb, 2048, &[]).unwrap().triangles(), 2);
        let r = parse(&glb, 2048, &["burner".to_string()]).unwrap();
        assert_eq!(r.triangles(), 1);
        assert_eq!(r.spot("spot_a"), Some(Vec3::new(1.0, 2.0, 3.0)));
    }

    #[test]
    fn each_vertex_carries_its_glb_node_as_its_piece_though_the_draw_merges_them() {
        use crate::space::object::{ObjectId, Thing};
        let json = TINY.replace(r#""nodes":[0,1]"#, r#""nodes":[0,1,2]"#).replace(r#"{"name":"spot_a","translation":[1,2,3]}]"#, r#"{"name":"spot_a","translation":[1,2,3]},{"name":"burner","mesh":0}]"#);
        let r = parse(&pack(&json), 2048, &[]).unwrap();
        assert_eq!(r.draws.len(), 1, "one material, one draw");
        let of = |id: ObjectId| r.vertices.iter().filter(|v| v.object == id).count();
        assert_eq!((of(ObjectId::of(Thing::Piece("#0"))), of(ObjectId::of(Thing::Piece("burner")))), (3, 3));
        assert_eq!(parse(&pack(&json), 2048, &[]).unwrap().vertices, r.vertices, "read again, the same");
    }

    #[test]
    fn a_model_file_s_empties_are_its_spots() {
        let json = TINY.replace(r#""nodes":[0,1]"#, r#""nodes":[0,1,2]"#).replace(
            r#"{"name":"spot_a","translation":[1,2,3]}]"#,
            r#"{"name":"spot_a","translation":[1,2,3]},{"name":"lamp","translation":[0,1,0],"children":[3,4]},{"name":"spot_flame.light","translation":[0,0.5,0]},{"name":"port_out","rotation":[0,1,0,0]}]"#,
        );
        let file = crate::space::spots::file(&anatomy(&pack(&json)).unwrap());
        let got: Vec<_> = file.spots.iter().map(|s| (s.name.as_str(), s.kind.word(), s.attach.to_string(), s.at, s.turn)).collect();
        let none = deck_catalog::spot::NO_TURN;
        assert_eq!(
            got,
            [("a", "mark", "root".to_string(), [1.0, 2.0, 3.0], none), ("flame", "light", "node:lamp".to_string(), [0.0, 0.5, 0.0], none), ("out", "port", "node:lamp".to_string(), [0.0; 3], [0.0, 1.0, 0.0, 0.0])]
        );
        assert_eq!(file.nodes, ["lamp"], "the unnamed mesh node is nothing to attach to");
    }

    #[test]
    fn unknown_required_extensions_are_errors() {
        let json = r#"{"extensionsRequired":["KHR_draco_mesh_compression"],"asset":{"version":"2.0"}}"#;
        let mut glb = Vec::new();
        glb.extend(b"glTF");
        glb.extend(2u32.to_le_bytes());
        glb.extend(((20 + json.len()) as u32).to_le_bytes());
        glb.extend((json.len() as u32).to_le_bytes());
        glb.extend(0x4E4F534Au32.to_le_bytes());
        glb.extend(json.as_bytes());
        let e = parse(&glb, 2048, &[]).err().unwrap();
        assert!(format!("{e:#}").contains("KHR_draco_mesh_compression"), "{e:#}");
    }

    /// The owner's cathedral (a local dev copy, not in git): meshopt + quantization + WebP decode, the bounds check
    /// passes, the spots are there. Skipped when the file is missing.
    #[test]
    fn the_cathedral_loads_when_present() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../media/scutoons/rooms/cathedral.low.glb");
        if !path.exists() {
            eprintln!("skipped: {} is not here", path.display());
            return;
        }
        let r = load(&path, 1024, &[]).unwrap();
        // the atlas re-bake (#74, tools/rooms/blender/bake_atlas.py): without the incense burner (cathedral.json `drop`),
        // decimated to the low level's 35k, one 1024² atlas with the light in it – one draw call
        assert_eq!(r.triangles(), 34_935, "the report's count");
        assert_eq!(r.draws.len(), 1, "the report's draw calls: one atlas");
        assert!(r.images.len() == 1 && r.images.iter().all(|i| i.size().0 <= 1024 && i.levels.last().unwrap().0 == 1));
        assert!(r.spot("spot_aisle").is_some() && r.spot("view").is_some());
        let size = r.max - r.min;
        assert!(size.max_element() < 100.0 && size.min_element() > 2.0, "a room in metres: {size}");
    }
}
