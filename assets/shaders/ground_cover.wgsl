// Crossed cutout vegetation. Transparent pixels never write depth.
struct Camera {
    view_proj: mat4x4<f32>, haze: vec4<f32>, eye_day: vec4<f32>,
    axis_e: vec4<f32>, axis_u: vec4<f32>, axis_n: vec4<f32>,
    origin_mod: vec4<f32>, sun_dir: vec4<f32>, sky_light: vec4<f32>, sun_tint: vec4<f32>,
};
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var plants: texture_2d_array<f32>;
@group(1) @binding(1) var plant_sampler: sampler;
struct Input {
    @location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>, @location(3) layer: u32, @location(4) ao: f32,
};
struct Output {
    @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32, @location(2) position: vec3<f32>,
    @location(3) normal: vec3<f32>,
    // Above 1 the plant lights itself: bioluminescent fungi and crystals.
    @location(4) @interpolate(flat) emission: f32,
};
@vertex fn vs(input:Input)->Output {
    var out:Output;
    let t=camera.sun_tint.w;
    let wind=sin(input.position.x*0.9+input.position.z*0.7+t*1.8)*0.045*input.uv.y*input.uv.y;
    let p=input.position+vec3<f32>(wind,0.0,wind*0.4);
    out.clip=camera.view_proj*vec4<f32>(p,1.0);
    out.uv=input.uv;out.layer=input.layer;out.position=p;out.normal=input.normal;
    out.emission=max(input.ao-1.0,0.0);return out;
}
@fragment fn fs(input:Output)->@location(0) vec4<f32> {
    let tex=textureSample(plants,plant_sampler,input.uv,input.layer);
    if tex.a<0.5 {discard;}
    let diffuse=abs(dot(normalize(input.normal),normalize(camera.sun_dir.xyz)));
    let light=camera.sky_light.rgb*0.85+camera.sun_tint.rgb*camera.sun_dir.w*(0.35+diffuse*0.30);
    // Emissive flora ignores the night: it keeps its own cold glow.
    let pulse=0.82+0.18*sin(camera.sun_tint.w*1.7+input.position.x+input.position.z);
    let color=tex.rgb*(light+input.emission*pulse);
    let dist=distance(input.position,camera.eye_day.xyz);
    var fog=1.0-exp(-dist*camera.haze.w);
    if camera.axis_e.w>0.0 {
        fog=max(fog,smoothstep(camera.axis_e.w*0.35,camera.axis_e.w,dist));
        let fade=smoothstep(camera.axis_e.w*0.65,camera.axis_e.w,dist);
        var pattern=array<f32,16>(0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5);
        let i=u32(input.clip.x)%4u+(u32(input.clip.y)%4u)*4u;
        if fade>(pattern[i]+0.5)/16.0 {discard;}
    }
    return vec4<f32>(mix(color,camera.haze.rgb,fog),1.0);
}
