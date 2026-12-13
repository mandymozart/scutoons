//! A module's look on the scene's parts (#1140; owner 2026-12-08: "a module may add shading code to the core drawing
//! pass", with a limit on loops). A module declares a `shader` slot (`#[asset(kind = "shader")]`, a .wgsl file); a scene
//! part names the module's node in `shading` (scene_parts.rs) and so do what stands on it, unless it names another. The
//! core keeps the pass, the vertex, the texture, the discard, the fog and the clay of the blocking look; the look's text
//! only decides a lit fragment's colour, and may bring an outline:
//!
//! ```wgsl
//! // required: the fragment's linear colour from what the core hands over
//! fn look_shade(i: LookIn) -> vec3<f32> { … }
//! // optional: the outline's linear colour (rgb) and its width in the model's own units (w; 0 = none) – the core draws
//! // the model once more, pushed out along its normals, the sides facing away only
//! fn look_outline(knobs: array<vec4<f32>, 4>) -> vec4<f32> { … }
//! ```
//!
//! `LookIn` holds the base colour (texture × vertex colour), the normal turned to the eye, the world position, the colour
//! the core would have drawn, the mean direction of the frame's directional lights (toward them, the core's key when
//! none) and the knobs: the module's first sixteen parameters (instances.rs `Look`). The text is checked before it is
//! compiled (`problem`): no entry points, bindings or globals of its own, and every loop a `for` counting to a number of
//! at most `MAX_LOOP` – an endless loop would stall the frame. A look that is refused or does not compile leaves the
//! parts in the core's own shading, said once in the log.
use crate::instances::{Look, LOOK_KNOBS};

/// the longest a look's text may be
pub const MAX_TEXT: usize = 16 * 1024;
/// the most rounds a look's `for` may count to
pub const MAX_LOOP: u32 = 64;

/// The looks the scene's modules bring: (module node id, its look); their version grows when they change.
#[derive(Debug, Default)]
pub struct Looks {
    pub list: Vec<(String, Look)>,
    pub version: u64,
}

impl Looks {
    /// the tables' looks (a node's first); the version grows only when they differ
    pub fn set(&mut self, next: Vec<(String, Look)>) {
        if next != self.list {
            self.list = next;
            self.version += 1;
        }
    }

    /// the look of module node `node`: its index + 1, or 0 (the core's own shading)
    pub fn index(&self, node: Option<&str>) -> u16 {
        node.and_then(|n| self.list.iter().position(|(id, _)| id == n)).map_or(0, |k| (k + 1) as u16)
    }
}

/// Why a look's text is refused, or None. A check on the text, before any compile: the shape a look has and the
/// limit on its loops.
pub fn problem(text: &str) -> Option<String> {
    if text.len() > MAX_TEXT {
        return Some(format!("{} bytes: a look has at most {MAX_TEXT}", text.len()));
    }
    let code = strip_comments(text);
    if !has_fn(&code, "look_shade") {
        return Some("no `fn look_shade(i: LookIn) -> vec3<f32>`".into());
    }
    if code.contains('@') {
        return Some("an attribute (`@…`): a look has no entry points or bindings of its own".into());
    }
    let words = words(&code);
    for (k, w) in words.iter().enumerate() {
        match *w {
            "loop" | "while" => return Some(format!("`{w}`: a look's loops are `for` loops counting to at most {MAX_LOOP}")),
            "var" if words.get(k + 1) == Some(&"<") => return Some("`var<…>`: a look has no globals or bindings of its own".into()),
            "for" => {
                if let Some(why) = bounded(&code, k, &words) {
                    return Some(why);
                }
            }
            _ => {}
        }
    }
    None
}

/// `for (var i = 0; i < N; i++)` (or `i += 1`, `u` suffixes, `<=`) with a literal N, at most MAX_LOOP rounds
fn bounded(_code: &str, at: usize, words: &[&str]) -> Option<String> {
    let rule = || format!("a look's `for` counts a variable from a number to a number of at most {MAX_LOOP} (`for (var i = 0; i < 8; i++)`)");
    // for ( var i [: T] = a ; i < b ; …
    let w = |k: usize| words.get(at + k).copied().unwrap_or("");
    if w(1) != "(" || w(2) != "var" {
        return Some(rule());
    }
    let name = w(3);
    let mut k = 4;
    if w(k) == ":" {
        k += 2;
    }
    if w(k) != "=" {
        return Some(rule());
    }
    let Some(from) = number(w(k + 1)) else { return Some(rule()) };
    if w(k + 2) != ";" || w(k + 3) != name {
        return Some(rule());
    }
    let (inclusive, b) = match (w(k + 4), w(k + 5)) {
        ("<", "=") => (true, w(k + 6)),
        ("<", b) => (false, b),
        _ => return Some(rule()),
    };
    let Some(to) = number(b) else { return Some(rule()) };
    let rounds = to.saturating_sub(from) + u32::from(inclusive);
    (rounds > MAX_LOOP).then(|| format!("a `for` of {rounds} rounds: a look's loops count to at most {MAX_LOOP}"))
}

fn number(w: &str) -> Option<u32> {
    w.trim_end_matches(['u', 'i']).parse().ok()
}

fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("//").into_iter().chain(rest.find("/*")).min() {
        out.push_str(&rest[..start]);
        let line = rest[start..].starts_with("//");
        let end = if line { rest[start..].find('\n').map(|e| start + e) } else { rest[start..].find("*/").map(|e| start + e + 2) };
        match end {
            Some(e) => {
                out.push(' ');
                rest = &rest[e..];
            }
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// the text's words and its single punctuation marks, in order
fn words(code: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in code.char_indices() {
        let word = c.is_alphanumeric() || c == '_' || c == '.';
        match (word, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push(&code[s..i]);
                start = None;
            }
            _ => {}
        }
        if !word && !c.is_whitespace() {
            out.push(&code[i..i + c.len_utf8()]);
        }
    }
    if let Some(s) = start {
        out.push(&code[s..]);
    }
    out
}

fn has_fn(code: &str, name: &str) -> bool {
    let w = words(code);
    w.windows(3).any(|x| x[0] == "fn" && x[1] == name && x[2] == "(")
}

/// whether the look brings an outline
pub fn has_outline(text: &str) -> bool {
    has_fn(&strip_comments(text), "look_outline")
}

/// What the core puts between its own shader and a look's text: what a look is handed, the shaded fragment and the
/// outline's vertex and fragment. `figure_shade`'s steps, the colour from the look.
pub const HOOK: &str = r#"
// ---- a module's look (#1140, look_shading.rs) ----

struct LookIn {
    // texture × vertex colour, linear
    base: vec3<f32>,
    // turned to the eye
    normal: vec3<f32>,
    world: vec3<f32>,
    // what the core would draw, linear, before the fog
    lit: vec3<f32>,
    // the mean direction toward the frame's directional lights (by their brightness), the core's key when none
    light: vec3<f32>,
    // the module's first sixteen parameters
    knobs: array<vec4<f32>, 4>,
}

fn look_light() -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    let count = i32(frame.screen.z);
    for (var k = 0; k < 8; k++) {
        if k >= count {
            break;
        }
        let at = frame.lights[2 * k];
        if at.w < 0.0 {
            let s = dot(frame.lights[2 * k + 1].rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
            sum += s * at.xyz;
            weight += s;
        }
    }
    if weight > 0.0 && dot(sum, sum) > 1e-8 {
        return normalize(sum);
    }
    return normalize(frame.clay_key.xyz);
}

@fragment
fn fs_figure_look(i: FigureOut) -> @location(0) vec4<f32> {
    let n0 = normalize(i.normal);
    let n = select(-n0, n0, dot(n0, frame.eye.xyz - i.world) >= 0.0);
    if frame.screen.w == 2.0 { return clay(n); }
    let tex = textureSample(room_tex, room_smp, i.uv);
    if tex.a * i.color.a < 0.5 {
        discard;
    }
    let base = tex.rgb * i.color.rgb;
    var l: LookIn;
    l.base = base;
    l.normal = n;
    l.world = i.world;
    l.lit = base * (keyed(n) * frame.look.y + glow_light(i.world, n));
    l.light = look_light();
    l.knobs = figure.knobs;
    return vec4<f32>(to_srgb(fogged(look_shade(l), i.world)), 1.0);
}
"#;

/// the outline's vertex and fragment, for a look that brings `look_outline`
pub const HULL: &str = r#"
@vertex
fn vs_figure_hull(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
    @location(5) color: vec4<f32>,
) -> FigureOut {
    // vs_figure's skinning (an entry point cannot be called), the vertex pushed out along its normal first
    let width = max(look_outline(figure.knobs).w, 0.0);
    let w = weights / max(dot(weights, vec4<f32>(1.0)), 1e-4);
    let m = figure.joints[joints.x] * w.x + figure.joints[joints.y] * w.y + figure.joints[joints.z] * w.z + figure.joints[joints.w] * w.w;
    let world = (m * vec4<f32>(pos + normalize(normal) * width, 1.0)).xyz;
    var o: FigureOut;
    o.clip = frame.view_proj * vec4<f32>(world, 1.0);
    o.color = color;
    o.uv = uv;
    o.world = world;
    o.normal = (m * vec4<f32>(normal, 0.0)).xyz;
    return o;
}

@fragment
fn fs_figure_hull(i: FigureOut) -> @location(0) vec4<f32> {
    let o = look_outline(figure.knobs);
    // the hull's sides that face away from the eye only, by their normal: a model's winding may be mirrored
    if frame.screen.w == 2.0 || o.w <= 0.0 || dot(i.normal, frame.eye.xyz - i.world) > 0.0 {
        discard;
    }
    return vec4<f32>(to_srgb(fogged(o.rgb, i.world)), 1.0);
}
"#;

/// The whole shader a look is compiled as: the core's, the hook, the look's text (and the outline's stages).
pub fn composed(core: &str, look: &str) -> String {
    let hull = if has_outline(look) { HULL } else { "" };
    format!("{core}\n{HOOK}\n{hull}\n// ---- the module's look ----\n{look}\n")
}

/// the knobs as the figure's uniform holds them
pub fn knob_rows(knobs: &[f32; LOOK_KNOBS]) -> [[f32; 4]; 4] {
    let mut rows = [[0.0; 4]; 4];
    for (k, v) in knobs.iter().enumerate() {
        rows[k / 4][k % 4] = *v;
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOON: &str = include_str!("../../../modules/toon/look.wgsl");

    #[test]
    fn a_look_has_a_shade_and_bounded_loops_only() {
        assert_eq!(problem(TOON), None, "the poster's toon is a look");
        assert!(has_outline(TOON));
        let shade = "fn look_shade(i: LookIn) -> vec3<f32> { return i.base; }";
        assert_eq!(problem(shade), None);
        assert!(!has_outline(shade));
        assert!(problem("fn other() {}").unwrap().contains("look_shade"));
        let with = |body: &str| problem(&format!("fn look_shade(i: LookIn) -> vec3<f32> {{ var c = i.base; {body} return c; }}"));
        assert_eq!(with("for (var k = 0; k < 8; k++) { c *= 0.9; }"), None);
        assert_eq!(with("for (var k: u32 = 0u; k <= 63u; k += 1u) { c *= 0.9; }"), None, "64 rounds");
        assert!(with("for (var k = 0; k < 65; k++) { c *= 0.9; }").unwrap().contains("65 rounds"));
        assert!(with("for (var k = 0; k < n; k++) { c *= 0.9; }").unwrap().contains("counts"), "a bound that is no number");
        assert!(with("loop { break; }").unwrap().contains("`loop`"));
        assert!(with("while true { break; }").unwrap().contains("`while`"));
        // what a comment says is not code
        assert_eq!(with("// loop forever? no\n /* while */"), None);
        assert!(problem(&format!("{shade}\n@fragment fn fs() -> @location(0) vec4<f32> {{ return vec4<f32>(1.0); }}")).unwrap().contains("attribute"));
        assert!(problem(&format!("{shade}\nvar<private> x: f32;")).unwrap().contains("globals"));
        assert!(problem(&format!("{shade}{}", " ".repeat(MAX_TEXT))).unwrap().contains("at most"));
    }

    #[test]
    fn the_looks_version_grows_only_when_they_change_and_a_node_finds_its_look() {
        let look = Look { slot: 0, text: TOON.into(), knobs: [0.0; LOOK_KNOBS] };
        let mut looks = Looks::default();
        looks.set(vec![("toon".into(), look.clone())]);
        looks.set(vec![("toon".into(), look.clone())]);
        assert_eq!(looks.version, 1);
        assert_eq!((looks.index(Some("toon")), looks.index(Some("other")), looks.index(None)), (1, 0, 0));
        looks.set(Vec::new());
        assert_eq!(looks.version, 2);
        let mut knobs = [0.0; LOOK_KNOBS];
        knobs[5] = 2.0;
        assert_eq!(knob_rows(&knobs)[1][1], 2.0);
    }
}
