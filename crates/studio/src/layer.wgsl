@group(0) @binding(0) var panel: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex fn screen(@builtin(vertex_index) i: u32) -> Vertex {
    let uv = vec2f(f32(i&1u),f32(i>>1u))*2.;
    return Vertex(vec4f(uv*vec2f(2.,-2.)+vec2f(-1.,1.),0.,1.),uv);
}

@fragment fn paint(i: Vertex) -> @location(0) vec4f {
    // The panel fills the height, but its text keeps the same scale on both axes.
    let size = vec2f(textureDimensions(panel));
    let aspect = dpdx(i.uv.x) / dpdy(i.uv.y);
    let uv = vec2f(i.uv.x, (i.uv.y-0.5)*aspect*size.x/size.y+0.5);
    let pixel = textureSampleLevel(panel, filtering, uv, 0.);
    return vec4f(mix(vec3f(0.005,0.009,0.015),pixel.rgb,pixel.a),1.);
}

struct Guide {
    @builtin(position) clip:vec4f,
    @location(0) accent:f32,
}
@vertex fn guide(@location(0) clip:vec4f,@location(1) accent:f32)->Guide {
    return Guide(clip,accent);
}
@fragment fn highlight(i:Guide)->@location(0) vec4f {
    if i.accent==0. {return vec4f(0.85,0.96,1.,1.);}
    return vec4f(1.,0.46,0.055,i.accent);
}
