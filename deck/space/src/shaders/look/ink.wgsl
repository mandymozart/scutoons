// Ink, the first picture module (look.rs `ink`): the scene's passes in, one picture out at the target's size. Line where
// one thing ends (the object id changes), where the depth jumps or a surface turns; paper where the key reaches, black
// where it does not, dots between (the far floor) lying on the thing; nothing behind the scene is black. Every target
// pixel is the mean of its SCALE × SCALE pass pixels: the picture is brought down once, so no line is thinner than a pixel.
// No time and no noise: the same passes give the same picture.

struct Ink {
    // the passes' clip space back to the world
    inverse: mat4x4<f32>,
    // xyz the eye
    eye: vec4<f32>,
    // x the clay's own floor (its fill), y the distance the far begins at, z the line's reach in pass pixels, w how many frames
    tone: vec4<f32>,
    // the passes' size, the target's size
    size: vec4<u32>,
    // the key light's clip space from the world, where it looks from (w: how far behind its shadow pass is shadow)
    key: mat4x4<f32>,
    key_eye: vec4<f32>,
    // the things with a frame of their own: their ids, four to a row, and world → their frame
    ids: array<vec4<u32>, 16>,
    frames: array<mat4x4<f32>, 64>,
};

@group(0) @binding(0) var<uniform> ink: Ink;
@group(0) @binding(1) var lit: texture_2d<f32>;
@group(0) @binding(2) var normal_pass: texture_2d<f32>;
@group(0) @binding(3) var depth_object: texture_2d<u32>;
@group(0) @binding(4) var key_pass: texture_2d<u32>;

// how strongly the depth's second difference (in 1 / depth, relative) or a turn of the surface makes a line
const JUMP: f32 = 0.06;
const CREASE: f32 = 0.7;
// the key above the clay's floor: paper from PAPER up, black below SHADOW, dots between
const PAPER: f32 = 0.22;
const SHADOW: f32 = 0.06;
// past the far's beginning the key fades by FADE for each such distance, down to FAINT
const FADE: f32 = 0.9;
const FAINT: f32 = 0.2;
// a dot's cell: about DOT pass pixels across, snapped to a power of two of BASE metres
const DOT: f32 = 14.0;
const BASE: f32 = 0.01;

struct Out {
    @builtin(position) clip: vec4<f32>,
};

@vertex
fn vs_ink(@builtin(vertex_index) v: u32) -> Out {
    let p = vec2<f32>(f32((v << 1u) & 2u), f32(v & 2u));
    return Out(vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0));
}

struct Px {
    id: u32,
    depth: f32,
    n: vec3<f32>,
};

fn px(q: vec2<i32>) -> Px {
    let c = clamp(q, vec2<i32>(0), vec2<i32>(ink.size.xy) - 1);
    let d = textureLoad(depth_object, c, 0).xy;
    let n = textureLoad(normal_pass, c, 0).xyz * 2.0 - 1.0;
    return Px(d.y, bitcast<f32>(d.x), n);
}

// one side of a line: a neighbour at `o` and its mirror differ from the middle
fn apart(q: vec2<i32>, c: Px, o: vec2<i32>) -> bool {
    let a = px(q + o);
    let b = px(q - o);
    if a.id != c.id || b.id != c.id {
        return true;
    }
    if c.id == 0u {
        return false;
    }
    // a plane is straight in 1 / depth: its second difference stays near nothing, a step does not
    let bend = (1.0 / a.depth + 1.0 / b.depth - 2.0 / c.depth) * c.depth;
    return abs(bend) > JUMP || dot(c.n, a.n) < CREASE || dot(c.n, b.n) < CREASE;
}

fn line(q: vec2<i32>, c: Px) -> bool {
    let r = ink.tone.z;
    if r <= 0.0 {
        return false;
    }
    let dirs = array<vec2<f32>, 4>(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(0.70710678, 0.70710678), vec2<f32>(0.70710678, -0.70710678));
    for (var k = 0; k < 4; k++) {
        if apart(q, c, vec2<i32>(round(dirs[k] * r))) {
            return true;
        }
        if r >= 2.0 && apart(q, c, vec2<i32>(round(dirs[k] * r * 0.5))) {
            return true;
        }
    }
    return false;
}

// the world point a pass pixel shows, `depth` metres from the eye along its ray
fn world(q: vec2<f32>, depth: f32) -> vec3<f32> {
    let uv = q / vec2<f32>(ink.size.xy);
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let a = ink.inverse * vec4<f32>(ndc, 0.0, 1.0);
    let b = ink.inverse * vec4<f32>(ndc, 0.5, 1.0);
    let o = a.xyz / a.w;
    let dir = normalize(b.xyz / b.w - o);
    let e = o - ink.eye.xyz;
    let h = dot(dir, e);
    let t = -h + sqrt(max(h * h - dot(e, e) + depth * depth, 0.0));
    return o + dir * t;
}

// world → the frame of the thing `id` (its row in the table), the world's own where it has none
fn frame_of(id: u32) -> mat4x4<f32> {
    let count = u32(ink.tone.w);
    for (var i = 0u; i < count; i++) {
        if ink.ids[i / 4u][i % 4u] == id {
            return ink.frames[i];
        }
    }
    return mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
}

// 1 paper, 0 ink, for the dots of darkness `dark` (0 … 1) on the thing at pass pixel `q`
fn dots(q: vec2<i32>, c: Px, dark: f32) -> f32 {
    let at = vec2<f32>(q) + 0.5;
    let w = world(at, c.depth);
    // a pass pixel's reach on the surface, the longer way: a surface seen at a slant keeps round dots
    let step = max(distance(world(at + vec2<f32>(1.0, 0.0), c.depth), w), distance(world(at + vec2<f32>(0.0, 1.0), c.depth), w));
    let m = frame_of(c.id);
    let local = (m * vec4<f32>(w, 1.0)).xyz;
    let ln = abs((m * vec4<f32>(c.n, 0.0)).xyz);
    // the frame's metres: a thing scaled in its frame keeps its dots' size in the world at the moment it is drawn
    let unit = length((m * vec4<f32>(1.0, 0.0, 0.0, 0.0)).xyz);
    let cell = BASE * exp2(ceil(log2(max(step * DOT / BASE, 1.0)))) * unit;
    var g: vec2<f32>;
    if ln.y >= ln.x && ln.y >= ln.z {
        g = local.xz;
    } else if ln.x >= ln.z {
        g = local.zy;
    } else {
        g = local.xy;
    }
    g = g / cell;
    // rows half a cell apart: the dots sit as a printer sets them
    g.x += 0.5 * (floor(g.y) % 2.0);
    let r = sqrt(dark * 0.75 / 3.14159265);
    return select(1.0, 0.0, length(fract(g) - 0.5) < r);
}

// whether the key's light is held off the world point `w` by something nearer the light
fn shadowed(w: vec3<f32>) -> bool {
    let p = ink.key * vec4<f32>(w, 1.0);
    let ndc = p.xy / p.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0)) {
        return false;
    }
    let size = vec2<f32>(textureDimensions(key_pass));
    let near = textureLoad(key_pass, vec2<i32>(uv * size), 0).xy;
    return near.y != 0u && distance(w, ink.key_eye.xyz) > bitcast<f32>(near.x) + ink.key_eye.w;
}

fn tone(q: vec2<i32>, c: Px) -> f32 {
    if c.id == 0u {
        return 0.0;
    }
    if shadowed(world(vec2<f32>(q) + 0.5, c.depth)) {
        return 0.0;
    }
    let l = pow(max(textureLoad(lit, q, 0).rgb, vec3<f32>(0.0)), vec3<f32>(2.2));
    let key = max(max(l.r, l.g), l.b) / 0.36 - ink.tone.x;
    let fade = clamp(1.0 - (c.depth / ink.tone.y - 1.0) * FADE, FAINT, 1.0);
    let v = key * fade;
    if v >= PAPER {
        return 1.0;
    }
    if v < SHADOW {
        return 0.0;
    }
    return dots(q, c, (PAPER - v) / (PAPER - SHADOW));
}

@fragment
fn fs_ink(i: Out) -> @location(0) vec4<f32> {
    let p = vec2<u32>(i.clip.xy);
    var sum = 0.0;
    for (var y = 0u; y < SCALE; y++) {
        for (var x = 0u; x < SCALE; x++) {
            let q = vec2<i32>((p * SCALE + vec2<u32>(x, y)) * ink.size.xy / (ink.size.zw * SCALE));
            let c = px(q);
            sum += select(tone(q, c), 0.0, line(q, c));
        }
    }
    let v = sum / f32(SCALE * SCALE);
    return vec4<f32>(v, v, v, 1.0);
}
