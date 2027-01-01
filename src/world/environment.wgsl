// Low-frequency radiance captures are deliberately free of the viewing camera
// and aircraft. All six faces share the same world-space light projection.
fn capture_diffuse(p:vec3f,n:vec3f,swatch:vec3f) -> vec3f {
    let indoor=place_id()==4.;
    let sunlight=visibility(p+n*select(0.024,0.003,indoor))*saturate(dot(n,flight.sun.xyz));
    let coord=vec3f(field_uv(p.xy),sqrt(max(0.,p.z)/field_height()));
    let gi=textureSampleLevel(irradiance,linear_filter,coord,0.);
    let b=textureSampleLevel(bent,linear_filter,coord,0.);
    let weight=field_weight(coord.xy)*(1.-smoothstep(0.9,1.,coord.z));
    // Narrow brass fittings reflect the same window-lit walls as the pilot.
    var bounce_light=transport_light(gi,b,n,weight);
    if indoor {bounce_light=room_light(p,n,bounce_light).rgb;}
    let indirect=bounce_light+electric(p+select(0.16,0.07,indoor)*n);
    var radiance_rgb=swatch*(indirect+flight.key.rgb*(sunlight*1.72));
    if indoor {radiance_rgb*=garden_exposure(p);}
    return radiance_rgb;
}

@fragment
fn capture_surface(s: Surface) -> @location(0) vec4f {
    let base=linear_rgb(s.color.rgb);
    let tag=round(s.color.w);
    if place_id()==4. && tag==16. && s.point.z<2. {return vec4f(base*3.7,1.);}
    let diffuse=capture_diffuse(s.point,normalize(s.normal),base);
    return vec4f(select(diffuse,mix(diffuse,base*2.7,min(lamp_output(s.point),1.)),tag==2. || tag==16.),1.);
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
    var env=textureSampleLevel(dome,linear_filter,ray,0.).rgb;
    if place_id()==4. {env*=1.+flight.ambient.r*2.7;}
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

// The previous level is sampled as cubes for seamless edges. Write the
// next level as independent layers in the same order as the camera faces.
@group(0) @binding(29) var rough_env:texture_storage_2d_array<rgba16float,write>;
@compute @workgroup_size(8,8,1)
fn prefilter(@builtin(global_invocation_id) p:vec3u) {
    let size=textureDimensions(rough_env);
    if any(p.xy>=size) {return;}
    let uv=(vec2f(p.xy)+0.5)/vec2f(size)*vec2f(2.,-2.)+vec2f(-1.,1.);
    let f=p.z%6u;
    let layer=p.z/6u;
    let d=1.6/f32(textureDimensions(local_env).x);
    var sum=vec3f(0.);
    for(var k=0u;k<9u;k++){
        let delta=vec2f(f32(k%3u)-1.,f32(k/3u)-1.)*d;
        let w=select(1.,2.,k%3u==1u)*select(1.,2.,k/3u==1u);
        sum+=w*textureSampleLevel(local_env,linear_filter,direction(f,uv+delta),layer,0.).rgb;
    }
    textureStore(rough_env,vec2i(p.xy),i32(p.z),vec4f(sum/16.,1.));
}

// Half extents and axis masks are immutable during normal flight.
struct CaptureBox {
    eye:vec4f,
    half_size: vec4f,
}
struct ReflectionIndex {
    probes: array<CaptureBox,12>,
    masks: array<vec4u,768>,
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
        let uvw=vec3f(field_uv(p.xy),p.z*(0.5/field_height()));
        let cell=vec3u(clamp(uvw*1024.,vec3f(0.),vec3f(1023.)));
        let x=regions.masks[cell.x>>2u][cell.x&3u];
        let y=regions.masks[256u+(cell.y>>2u)][cell.y&3u];
        let z=regions.masks[512u+(cell.z>>2u)][cell.z&3u];
        var mask=x&y&z;
        let inv_ray=1./max(abs(r),vec3f(1e-5));
        for(var i=0u;i<12u;i++){
            if mask==0u {break;}
            sum+=local_probe(p,r,inv_ray,countTrailingZeros(mask),lod);
            mask=mask&(mask-1u);
        }
        if sum.w>=1. {return sum.rgb/sum.w;}
    }
    return sum.rgb+(1.-sum.w)*textureSampleLevel(local_env,linear_filter,r,0,lod).rgb;
}

@group(0) @binding(3) var airframes:texture_3d<f32>;

// Only rays inside the angular extent of the nearby aircraft visit its
// volume. The broadest lobes already integrate it down to the probe colour.
fn airframe_reflection(p:vec3f,r:vec3f,rough:f32,background:vec3f)->vec3f{
    if choices().x!=0u || flight.mirror.w==0. || rough>=0.36 {return background;}
    let delta=flight.body[3].xyz-p;
    let radius=flight.mirror.x;
    let along=dot(delta,r);
    let miss=delta-r*along;
    let cone=rough*rough*along/radius;
    if along<0. || along>radius*72. || dot(miss,miss)>radius*radius || cone>1.3 {
        return background;
    }

    // Measure t from closest approach, in cell units. This keeps the ray
    // stable even for a tiny guarded quad at the edge of a large window.
    let basis=mat3x3f(flight.body[0].xyz,flight.body[1].xyz,flight.body[2].xyz);
    let size=vec3f(textureDimensions(airframes));
    let box=vec3f(size.xy,size.x*0.5);
    let origin=box*vec3f(0.5,0.5,0.375)-(miss*basis)*flight.mirror.y;
    let dir=r*basis;
    let inv=1./select(dir,vec3f(1e-6),abs(dir)<vec3f(1e-6));
    let lo=-origin*inv;
    let hi=(box-origin)*inv;
    let a=min(lo,hi);
    let b=max(lo,hi);
    var t=max(max(a.x,a.y),max(a.z,-along*flight.mirror.y))+0.001;
    let end=min(b.x,min(b.y,b.z));
    var ink=vec4f(0.);
    let offset=vec3f(0.,0.,flight.mirror.z);
    let texel=1./size;
    // One trilinear lookup integrates all eight neighbours. Keep the taps
    // inside this aircraft's slab, including across grazing silhouettes.
    for(var i=0u;i<62u;i++){
        if t>=end {break;}
        let at=clamp(origin+dir*t,vec3f(0.5),box-0.5);
        let sample=textureSampleLevel(airframes,linear_filter,(at+offset)*texel,0.);
        let opacity=saturate(0.93-1.85*sample.a);
        ink+=vec4f(sample.rgb*sample.rgb,1.)*((1.-ink.w)*opacity);
        if ink.w>0.969 {break;}
        // Convert the distance above the occupancy range to a conservative
        // Euclidean skip. Subtract the boundary uncertainty on all axes.
        t+=max(0.875,(255.*sample.a-136.)*0.144337);
    }
    if ink.w<0.005 {return background;}
    let light=flight.ambient.rgb*0.68+flight.key.rgb*(0.62*visibility(flight.body[3].xyz));
    let weight=(1.-smoothstep(0.08,1.3,cone))*(1.-smoothstep(48.,72.,along/radius));
    return background+(ink.rgb*light-background*ink.a)*(weight*(1.-smoothstep(0.27,0.36,rough)));
}
