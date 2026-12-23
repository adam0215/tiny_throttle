// Low-frequency radiance captures are deliberately free of the viewing camera
// and aircraft. All six faces share the same world-space light projection.
fn capture_diffuse(p:vec3f,n:vec3f,swatch:vec3f) -> vec3f {
    let sunlight=visibility(p+n*0.024)*saturate(dot(n,flight.sun.xyz));
    let coord=vec3f(field_uv(p.xy),sqrt(max(0.,p.z)/field_height()));
    let gi=textureSampleLevel(irradiance,linear_filter,coord,0.);
    let b=textureSampleLevel(bent,linear_filter,coord,0.);
    let weight=field_weight(coord.xy)*(1.-smoothstep(0.9,1.,coord.z));
    let indirect=transport_light(gi,b,n,weight)+electric(p+0.16*n);
    return swatch*(indirect+flight.key.rgb*(sunlight*1.72));
}

@fragment
fn capture_surface(s: Surface) -> @location(0) vec4f {
    let base=linear_rgb(s.color.rgb);
    let diffuse=capture_diffuse(s.point,normalize(s.normal),base);
    return vec4f(select(diffuse,mix(diffuse,base*2.7,abs(flight.ambient.w)),s.color.w==2. || s.color.w==16.),1.);
}

@fragment
fn capture_ground(s:Field) -> @location(0) vec4f {
    let tint=soil_tint(s.tint.rgb,s.normal_silt.w*0.68);
    let terrain=capture_diffuse(s.point,normalize(s.normal_silt.xyz),linear_rgb(tint));
    return vec4f(mix(flight.ambient.rgb*vec3f(0.032,0.121,0.166),terrain,smoothstep(-0.2,0.,s.point.z)),1.);
}

@fragment
fn capture_background(s:Background) -> @location(0) vec4f {
    let ray=normalize(s.ray);
    let env=textureSampleLevel(dome,linear_filter,ray,0.).rgb;
    let sea=select(vec3f(0.026,0.11,0.28),vec3f(0.032,0.121,0.166),regional_scene());
    return vec4f(mix(flight.ambient.rgb*sea,env,smoothstep(-0.15,0.,ray.z)),1.);
}

struct Mip {
    @builtin(position) clip:vec4f,
    @location(0) uv:vec2f,
    @location(1) @interpolate(flat) layer:u32,
}

@vertex
fn reduce(@builtin(vertex_index) i:u32,@builtin(instance_index) layer:u32) -> Mip {
    let ndc=vec2f(f32(i&1u),f32(i>>1u))*4.-1.;
    return Mip(vec4f(ndc,0.,1.),ndc,layer);
}

fn direction(face:u32,st:vec2f)->vec3f {
    switch face {
        case 0u:{return vec3f(1.,st.y,-st.x);}
        case 1u:{return vec3f(-1.,st.y,st.x);}
        case 2u:{return vec3f(st.x,1.,-st.y);}
        case 3u:{return vec3f(st.x,-1.,st.y);}
        case 4u:{return vec3f(st,1.);}
        default:{return vec3f(-st.x,st.y,-1.);}
    }
}

@fragment
fn prefilter(i:Mip) -> @location(0) vec4f {
    let f=i.layer%6u;
    let layer=i.layer/6u;
    let d=1.6/f32(textureDimensions(local_env).x);
    var sum=vec3f(0.);
    for(var k=0u;k<9u;k++){
        let delta=vec2f(f32(k%3u)-1.,f32(k/3u)-1.)*d;
        let w=select(1.,2.,k%3u==1u)*select(1.,2.,k/3u==1u);
        sum+=w*textureSampleLevel(local_env,linear_filter,direction(f,i.uv+delta),layer,0.).rgb;
    }
    return vec4f(sum/16.,1.);
}

// Half extents and voxel masks are immutable during normal flight.
struct CaptureBox {
    eye:vec4f,
    half_size: vec4f,
}
struct ReflectionIndex {
    probes: array<CaptureBox,12>,
    masks: array<vec4u,864>,
}
@group(0) @binding(18) var<uniform> regions:ReflectionIndex;

fn local_probe(p:vec3f,r:vec3f,inv_ray:vec3f,id:u32,lod:f32) -> vec4f {
    let scope=regions.probes[id];
    let delta=p-scope.eye.xyz;
    let box=scope.half_size.xyz;
    let metric=abs(delta)/box;
    let weight=1.-smoothstep(0.72,1.,max(max(metric.x,metric.y),metric.z));
    if weight<=0. {return vec4f(0.);}
    let t=(box-sign(r)*delta)*inv_ray;
    let corrected=delta+r*max(min(min(t.x,t.y),t.z),0.05);
    return vec4f(textureSampleLevel(local_env,linear_filter,corrected,id,lod).rgb,1.)*weight;
}

fn radiance(p:vec3f,r:vec3f,rough:f32) -> vec3f {
    if choices().z==0u {return vec3f(0.);}
    let lod=clamp(rough*5.7,0.,6.);
    var sum=vec4f(0.);
    if choices().z==2u {
        let place=vec3f(field_uv(p.xy)*24.,p.z*(6./field_height()));
        let cell=vec3u(clamp(place,vec3f(0.),vec3f(23.,23.,11.)));
        let k=cell.x+24u*(cell.y+24u*cell.z);
        var mask=(regions.masks[k>>3u][(k>>1u)&3u]>>((k&1u)*16u))&4095u;
        if mask!=0u {
            let inv_ray=1./max(abs(r),vec3f(1e-5));
            sum=local_probe(p,r,inv_ray,countTrailingZeros(mask),lod);
            mask=mask&(mask-1u);
            if mask==0u && sum.w>=1. {return sum.rgb;}
            while mask!=0u {
                sum+=local_probe(p,r,inv_ray,countTrailingZeros(mask),lod);
                mask=mask&(mask-1u);
            }
            if sum.w>=1. {return sum.rgb/sum.w;}
        }
    }
    return sum.rgb+(1.-sum.w)*textureSampleLevel(local_env,linear_filter,r,0,lod).rgb;
}
