@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;

struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) local: vec2f,
    @location(3) shape: vec3f,
};

@vertex fn sprite(@builtin(vertex_index) id: u32,
    @location(0) rect: vec4f, @location(1) uv: vec4f,
    @location(2) color: vec4f, @location(3) shape: vec4f) -> Vertex {
    let v = array(vec2f(0,0),vec2f(1,0),vec2f(0,1),vec2f(0,1),vec2f(1,0),vec2f(1,1))[id];
    return Vertex(vec4f(rect.xy+v*rect.zw,0,1),uv.xy+v*uv.zw,color,(v-0.5)*shape.xy,shape.xyz);
}

fn hash(p: vec2f) -> f32 {
    var v = fract(p.xyx * vec3f(0.1031,0.103,0.0973));
    v += dot(v,v.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}

// A brief loss of signal on impact, then two drifting bands of broken lines.
// Only the noise moves. The overall exposure stays steady during the countdown.
fn interference(i: Vertex) -> vec4f {
    let t = i.color.r;
    let seed = floor(t * 30.);
    let p = (i.local / i.shape.xy + 0.5) * vec2f(1280.,720.);
    let y = floor(p.y);
    let sweep = abs(fract(y/360. - t*0.68 + 0.13) - 0.5);
    let burst = exp(-8.*t);
    let line = hash(vec2f(y,seed));
    let band = 1.-smoothstep(0.005,0.075,sweep);
    let grain = hash(vec2f(floor(p.x*0.65)+seed*31.,y));
    let specks = smoothstep(0.82,1.,grain) * (0.08 + 0.47*band + 0.36*burst);
    let dropout = step(0.95,line)*smoothstep(0.4,0.7,hash(vec2f(floor(p.x/42.),y+seed)));
    let noise = specks + dropout*(0.07 + 0.23*band) + 0.016*line;
    return vec4f(vec3f(0.003,0.006,0.011) + noise*vec3f(0.68,0.84,1.), 0.68+0.12*burst);
}

@fragment fn paint(i: Vertex) -> @location(0) vec4f {
    if i.shape.z < -2.5 {return interference(i);}
    if i.shape.z < -1.5 {
        let x = i.local.x / i.shape.x + 0.5;
        let left = select(0.08,0.38,i.color.a>0.85);
        let fade = 1.-smoothstep(left,0.72,x);
        return vec4f(i.color.rgb,i.color.a*fade);
    }
    if i.shape.z<0. {return i.color*textureSampleLevel(atlas,linear_sampler,i.uv/vec2f(textureDimensions(atlas)),0.);}
    let q = abs(i.local)-i.shape.xy*0.5+i.shape.z;
    let d = length(max(q,vec2f(0)))+min(max(q.x,q.y),0.)-i.shape.z;
    return vec4f(i.color.rgb,i.color.a*saturate(0.5-d));
}
