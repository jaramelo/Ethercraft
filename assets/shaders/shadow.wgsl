struct Light { m: mat4x4<f32>, p: vec4<f32> };
@group(0) @binding(0) var<uniform> light: Light;
@group(1) @binding(0) var albedo: texture_2d_array<f32>;
@group(1) @binding(1) var tex_sampler: sampler;
struct Output {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
};
@vertex fn vs(
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) packed_layer: u32,
) -> Output {
    var out: Output;
    out.clip = light.m * vec4<f32>(position, 1.0);
    out.uv = uv;
    out.layer = packed_layer & 0xffffu;
    return out;
}
@fragment fn fs(in: Output) {
    if textureSampleLevel(albedo, tex_sampler, in.uv, i32(in.layer), 0.0).a < 0.5 {
        discard;
    }
}
