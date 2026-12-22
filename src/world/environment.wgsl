// Low-frequency radiance captures are deliberately free of the viewing camera
// and aircraft. All six faces share the same world-space light projection.
@fragment
fn capture_surface(s: Surface) -> @location(0) vec4f {
    let n=normalize(s.normal);
    let sunlight=visibility(s.point+n*0.024)*saturate(dot(n,flight.sun.xyz));
    let diffuse=vec3f(0.39,0.5,0.64)*(0.8+0.38*n.z)+flight.key.rgb*sunlight*1.6;
    let base=s.color.rgb*s.color.rgb;
    return vec4f(select(base*diffuse,base*2.7,s.color.w==2.),1.);
}

@fragment
fn capture_background(s:Background) -> @location(0) vec4f {
    let ray=normalize(s.ray);
    let env=textureSampleLevel(dome,linear_filter,ray,0.).rgb;
    return vec4f(mix(vec3f(0.026,0.11,0.28),env,smoothstep(-0.15,0.,ray.z)),1.);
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

// Pick one room from the floor plan. One lookup in a room's interior, two
// only in the transition band. Correct for the distance to the room walls.
fn radiance(p:vec3f,r:vec3f,rough:f32) -> vec3f {
    if flight.switches.z==0u {return vec3f(0.);}
    let lod=clamp(rough*5.7,0.,6.);
    if flight.switches.z==1u {
        return textureSampleLevel(local_env,linear_filter,r,0, lod).rgb;
    }
    let lane=select(0u,5u,p.x>30.);
    var id=lane;
    if p.y>12. {id=1u;}
    if p.y< -14. {id=select(2u,select(4u,3u,p.y< -34.),p.x>15.);}
    let delta=p-flight.probes[id].xyz;
    let inside=id!=lane;
    let box=select(vec3f(22.,11.,10.),select(vec3f(10.,6.,2.25),vec3f(2.,6.,12.),id==4u),inside);
    let metric=abs(delta)/box;
    let edge=max(max(metric.x,metric.y),metric.z);
    let weight=1.-smoothstep(0.74,1.2,edge);
    let t=(box-sign(r)*delta)/max(abs(r),vec3f(1e-5));
    let corrected=delta+r*max(min(min(t.x,t.y),t.z),0.05);
    if weight>0.999 {
        return textureSampleLevel(local_env,linear_filter,corrected,id,lod).rgb;
    }
    let distant=textureSampleLevel(local_env,linear_filter,r,0,lod).rgb;
    if weight<=0.001{return distant;}
    return mix(distant,textureSampleLevel(local_env,linear_filter,corrected,id,lod).rgb,weight);
}
