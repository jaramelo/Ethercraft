// Presentation layer only: vertex colours still come from the real planet.
struct Camera {
    vp: mat4x4<f32>, haze: vec4<f32>, eye: vec4<f32>,
    axis_e: vec4<f32>, axis_u: vec4<f32>, axis_n: vec4<f32>,
    origin_mod: vec4<f32>, sun: vec4<f32>, sky: vec4<f32>, stellar: vec4<f32>,
};
struct Planet { center_pressure: vec4<f32>, tint_time: vec4<f32>, };
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var<uniform> planet: Planet;
struct In { @location(0) pos: vec3<f32>, @location(1) color: vec3<f32>, @location(2) uv_pat: vec4<f32>, };
struct Out { @builtin(position) clip: vec4<f32>, @location(0) pos: vec3<f32>, @location(1) color: vec3<f32>, };
@vertex fn vs_main(v: In) -> Out {
    var o: Out; o.pos=v.pos; o.color=v.color; o.clip=camera.vp*vec4(v.pos,1.0); return o;
}
@vertex fn vs_air(v: In) -> Out {
    var o: Out;
    o.pos=planet.center_pressure.xyz+(v.pos-planet.center_pressure.xyz)*1.012;
    o.color=v.color; o.clip=camera.vp*vec4(o.pos,1.0); return o;
}
fn hash(p: vec3<f32>) -> f32 { return fract(sin(dot(p,vec3(127.1,311.7,74.7)))*43758.5453); }
fn noise(p: vec3<f32>) -> f32 {
    let i=floor(p); let f=fract(p); let u=f*f*(3.0-2.0*f);
    return mix(mix(mix(hash(i),hash(i+vec3(1,0,0)),u.x),mix(hash(i+vec3(0,1,0)),hash(i+vec3(1,1,0)),u.x),u.y),
               mix(mix(hash(i+vec3(0,0,1)),hash(i+vec3(1,0,1)),u.x),mix(hash(i+vec3(0,1,1)),hash(i+vec3(1)),u.x),u.y),u.z);
}
@fragment fn fs_main(v: Out) -> @location(0) vec4<f32> {
    let n=normalize(v.pos-planet.center_pressure.xyz);
    let sun=normalize(camera.sun.xyz); let view=normalize(camera.eye.xyz-v.pos);
    let day=smoothstep(-0.14,0.55,dot(n,sun));
    let q=camera.axis_e.xyz*n.x+camera.axis_u.xyz*n.y+camera.axis_n.xyz*n.z;
    let drift=planet.tint_time.w*0.0007;
    let p=q*12.0+vec3(drift,0.0,drift*0.3);
    let field=noise(p)*0.56+noise(p*2.1)*0.28+noise(p*4.3)*0.16;
    let clouds=smoothstep(0.51,0.70,field)*clamp(planet.center_pressure.w,0.0,1.0);
    var base=v.color*(0.8+noise(q*70.0)*0.24);
    let water=smoothstep(0.04,0.16,base.b-base.r);
    let glint=pow(max(dot(reflect(-sun,n),view),0.0),90.0)*water*0.5;
    let rim=pow(1.0-max(dot(n,view),0.0),3.5)*clamp(planet.center_pressure.w,0.0,1.0);
    base=mix(base,vec3(0.87,0.91,0.94),clouds*0.85);
    var color=base*(0.035+day*0.90)*camera.stellar.rgb+vec3(glint)*day;
    color=mix(color,planet.tint_time.rgb*(0.12+day*0.8),rim*0.72);
    return vec4(color,1.0);
}
@fragment fn fs_air(v: Out) -> @location(0) vec4<f32> {
    let n=normalize(v.pos-planet.center_pressure.xyz);
    let view=normalize(camera.eye.xyz-v.pos);
    let rim=pow(1.0-abs(dot(n,view)),4.0);
    let light=smoothstep(-0.2,0.4,dot(n,normalize(camera.sun.xyz)));
    return vec4(planet.tint_time.rgb*(0.25+light*0.7),rim*0.45*clamp(planet.center_pressure.w,0.0,1.0));
}
