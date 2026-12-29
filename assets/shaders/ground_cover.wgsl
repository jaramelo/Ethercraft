// needs sunlight.wgsl
// Crossed cutout vegetation. Transparent pixels never write depth.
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
    @location(5) clouds: f32,
};
@vertex fn vs(input:Input)->Output {
    var out:Output;
    let t=camera.sun_tint.w;
    // 0 at the root, the species' suppleness at the tip (see the mesh).
    let bend=max(length(input.normal)-1.0,0.0);
    let at=input.position;
    let sway=sin(at.x*0.9+at.z*0.7+t*1.8)*0.05;
    // Gust fronts cross the field, their edges broken by a slower wave.
    let front=0.5+0.5*sin(at.x*0.11+at.z*0.07-t*0.9+sin(at.z*0.06-at.x*0.03)*1.7);
    let gust=front*front*front*0.26;
    var p=at+vec3<f32>(sway+gust,-gust*0.35,(sway+gust)*0.5)*bend;
    // Stems part around whoever walks through.
    // shortcut: follows the camera, so third person parts nothing under the body.
    let away=at.xz-camera.eye_day.xz;
    let d=length(away);
    if d<1.0 && abs(at.y-camera.eye_day.y)<2.6 {
        let push=(1.0-d)*0.45*min(bend,1.0);
        p+=vec3<f32>(away.x/max(d,0.05)*push,-push*0.6,away.y/max(d,0.05)*push);
    }
    out.clip=camera.view_proj*vec4<f32>(p,1.0);
    out.uv=input.uv;out.layer=input.layer;out.position=p;out.normal=input.normal;
    out.clouds=cloud_light(at);
    out.emission=max(input.ao-1.0,0.0);return out;
}
@fragment fn fs(input:Output)->@location(0) vec4<f32> {
    var tex=textureSample(plants,plant_sampler,input.uv,input.layer&0xffffu);
    if tex.a<0.5 {discard;}
    let tint=input.layer>>16u;
    // Species colour on leaves only: petals, caps and stalks keep theirs.
    if tint!=0u && tex.g>tex.r && tex.g>tex.b {
        let leaf=pow(vec3<f32>(f32(tint>>11u)/31.0,f32((tint>>5u)&63u)/63.0,f32(tint&31u)/31.0),vec3<f32>(2.2));
        tex=vec4<f32>(leaf*dot(tex.rgb,vec3<f32>(0.3,0.6,0.1))*4.5,tex.a);
    }
    let diffuse=abs(dot(normalize(input.normal),normalize(camera.sun_dir.xyz)));
    let seen=sun_visibility(input.position,vec3<f32>(0.0,1.0,0.0))*input.clouds;
    // Against the sun a blade lights up from inside.
    let sight=normalize(input.position-camera.eye_day.xyz);
    let through=pow(max(dot(sight,normalize(camera.sun_dir.xyz)),0.0),3.0)*0.8;
    let light=camera.sky_light.rgb*0.95+camera.sun_tint.rgb*camera.sun_dir.w*seen*(0.40+diffuse*0.35+through*vec3<f32>(1.1,1.15,0.6));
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
