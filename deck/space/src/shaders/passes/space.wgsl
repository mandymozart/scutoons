// The space's things in the scene's passes (prepass.rs), after space.wgsl and out.wgsl: each kind's own vertex and, for
// a cut-out, its own coverage, so a thing lies in the passes exactly where the forward pass draws it. A blended surface
// (a head, a card) is in them where it covers at least half. What only glows over the scene (the tubes, the ghosts, the
// labels) writes no depth and is in the lit picture alone.

struct RoomPass {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) object: u32,
};

@vertex
fn vs_room_pass(@location(0) pos: vec3<f32>, @location(1) color: vec4<f32>, @location(2) uv: vec2<f32>, @location(3) object: u32) -> RoomPass {
    let v = room_vertex(pos, color, uv);
    return RoomPass(v.clip, v.world, object);
}

@fragment
fn fs_room_pass(i: RoomPass) -> Passes {
    return passes_out(facing(i.world), i.world, frame.eye.xyz, i.object);
}

@fragment
fn fs_figure_pass(i: FigureOut) -> Passes {
    _ = figure_shade(i);
    return passes_out(i.normal, i.world, frame.eye.xyz, figure.object.x);
}

struct ShapePass {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) @interpolate(flat) object: u32,
};

@vertex
fn vs_drawn_pass(
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) at: vec4<f32>,
    @location(3) rotation: vec4<f32>,
    @location(4) size: vec4<f32>,
    @location(5) color: vec4<f32>,
    @location(6) object: u32,
) -> ShapePass {
    let v = drawn_vertex(pos, normal, at, rotation, size, color);
    return ShapePass(v.clip, v.world, v.normal, object);
}

@vertex
fn vs_sphere_pass(
    @location(0) unit: vec3<f32>,
    @location(1) center: vec3<f32>,
    @location(2) radius: f32,
    @location(3) color: vec4<f32>,
    @location(4) extra: vec4<f32>,
    @location(5) object: u32,
) -> ShapePass {
    let v = sphere_vertex(unit, center, radius, color, extra);
    return ShapePass(v.clip, v.world, v.normal, object);
}

@fragment
fn fs_shape_pass(i: ShapePass) -> Passes {
    return passes_out(i.normal, i.world, frame.eye.xyz, i.object);
}

struct HeadPass {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) look: vec4<f32>,
    @location(4) more: vec4<f32>,
    @location(5) strain: f32,
    @location(6) @interpolate(flat) object: u32,
};

@vertex
fn vs_head_pass(
    @location(0) grid: vec2<f32>,
    @location(1) center_size: vec4<f32>,
    @location(2) right_bulge: vec4<f32>,
    @location(3) up_alpha: vec4<f32>,
    @location(4) fwd_layer: vec4<f32>,
    @location(5) extra: vec4<f32>,
    @location(6) more: vec4<f32>,
    @location(7) object: u32,
) -> HeadPass {
    let v = head_vertex(grid, center_size, right_bulge, up_alpha, fwd_layer, extra, more);
    return HeadPass(v.clip, v.uv, v.world, v.normal, v.look, v.more, v.strain, object);
}

@fragment
fn fs_head_pass(i: HeadPass) -> Passes {
    if head_shade(HeadOut(i.clip, i.uv, i.world, i.normal, i.look, i.more, i.strain)).a < 0.5 {
        discard;
    }
    return passes_out(i.normal, i.world, frame.eye.xyz, i.object);
}

struct CardPass {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world: vec3<f32>,
    @location(2) look: vec4<f32>,
    @location(3) @interpolate(flat) object: u32,
};

@vertex
fn vs_card_pass(
    @location(0) grid: vec2<f32>,
    @location(1) feet_glow: vec4<f32>,
    @location(2) right_hue: vec4<f32>,
    @location(3) up_pulse: vec4<f32>,
    @location(4) more: vec4<f32>,
    @location(5) object: u32,
) -> CardPass {
    let v = card_vertex(grid, feet_glow, right_hue, up_pulse, more);
    return CardPass(v.clip, v.uv, v.world, v.look, object);
}

@fragment
fn fs_card_pass(i: CardPass) -> Passes {
    if card_shade(CardOut(i.clip, i.uv, i.world, i.look)).a < 0.5 {
        discard;
    }
    return passes_out(facing(i.world), i.world, frame.eye.xyz, i.object);
}
