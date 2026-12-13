// The toon look of the Cat Pope poster (#1140), the shading of OSCT's `toon` plugin (the Demo Book's Code tab) as a
// module's look (deck-space look_shading.rs): the model's own colours in two flat tones, light and shade, the edge
// between them from the frame's directional lights, and a drawn outline.
//
// The knobs are the toon module's parameters in order: 0-2 the shade tone (sRGB), 3 the shade edge, 4 the edge's
// softness, 5 the amount, 6 the brightness, 7 the outline (0 off, 1 on), 8-10 the line colour (sRGB), 11 the line width
// in the model's own units.

fn toon_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn look_shade(i: LookIn) -> vec3<f32> {
    let shade = toon_linear(i.knobs[0].xyz);
    let edge = i.knobs[0].w;
    let soft = max(i.knobs[1].x, 1e-4);
    let amount = i.knobs[1].y;
    let bright = i.knobs[1].z;
    let band = smoothstep(edge - soft, edge + soft, dot(i.normal, i.light));
    let toon = i.base * mix(shade, vec3<f32>(1.0), band) * bright;
    return mix(i.lit, toon, amount);
}

fn look_outline(knobs: array<vec4<f32>, 4>) -> vec4<f32> {
    let width = select(0.0, knobs[2].w, knobs[1].w >= 0.5);
    return vec4<f32>(toon_linear(knobs[2].xyz), width);
}
