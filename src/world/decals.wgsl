// Baked from world-space strokes. One lookup combines signed normal XY,
// additive roughness and the albedo multiplier.
@group(0) @binding(20) var decal_map: texture_2d_array<f32>;

fn floor_decal(p:vec2f,dx:vec2f,dy:vec2f) -> vec4f {
    let uv=(p-vec2f(-50.,-68.))/128.;
    let border=max(abs(uv.x-0.5),abs(uv.y-0.5));
    if border>=0.5 { return vec4f(0.,0.,0.,1.); }
    let raw=textureSampleGrad(decal_map,linear_filter,uv,0,dx/128.,dy/128.);
    let wear=(raw-vec4f(128./255.))*(1.-smoothstep(0.49,0.5,border));
    return vec4f(wear.xyz,1.+wear.w);
}
