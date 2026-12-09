// The scene's passes (look.rs `Pass`) as a fragment writes them (prepass.rs): the normal into an Rgb10a2Unorm target, a
// unit vector in world space turned toward the eye as 0.5 + 0.5 n, alpha 1 where a thing is; the depth and the object
// into one Rg32Uint target, x the metres from the eye to the surface as f32 bits, y the thing's id (0 nothing). Both
// formats are colour-renderable on WebGL2 without an extension (a float target is not), and two targets of one blend
// and one write mask need no independent blending.

struct Passes {
    @location(0) normal: vec4<f32>,
    @location(1) depth_object: vec2<u32>,
};

fn passes_out(normal: vec3<f32>, world: vec3<f32>, eye: vec3<f32>, object: u32) -> Passes {
    let n = normalize(normal);
    var o: Passes;
    o.normal = vec4<f32>(select(-n, n, dot(n, eye - world) >= 0.0) * 0.5 + 0.5, 1.0);
    o.depth_object = vec2<u32>(bitcast<u32>(distance(world, eye)), object);
    return o;
}
