@group(0) @binding(4) var linear_filter:sampler;
@group(0) @binding(5) var irradiance:texture_3d<f32>;
@group(0) @binding(6) var bent:texture_3d<f32>;
@group(0) @binding(7) var ground_light:texture_2d<f32>;
@group(0) @binding(8) var grain_maps:texture_2d_array<f32>;
@group(0) @binding(9) var detail_filter:sampler;
@group(0) @binding(10) var local_env:texture_cube_array<f32>;
@group(0) @binding(11) var dome:texture_cube<f32>;
@group(0) @binding(12) var mirrors:texture_2d<f32>;
@group(0) @binding(13) var silhouette:texture_depth_2d;

@group(0) @binding(14) var floor_sun:texture_2d<f32>;

fn neutral(c:vec3f)->vec3f{
    // Khronos PBR Neutral shoulder and highlight desaturation.
    let low=min(min(c.r,c.g),c.b);
    let color=c-select(0.04,low-6.25*low*low,low<0.08);
    let peak=max(max(color.r,color.g),color.b);
    if peak<0.76 {return color;}
    let mapped=1.-0.0576/(peak-0.52);
    return mix(color*(mapped/peak),vec3f(mapped),1.-1./(1.+0.15*(peak-mapped)));
}

// Analytic AgX base transform. Use the Rec.2020 rotated primaries from
// Blender's OCIO config and a two-sided sigmoid, without a display LUT.
// Mid grey is ten stops above the floor, 6.5 below the ceiling. Each half
// has slope 2.4 at grey and reaches its endpoint at the exposure limits.
fn agx(c:vec3f)->vec3f {
    let inset=mat3x3f(vec3f(0.544815,0.140417,0.088810),
                      vec3f(0.373787,0.754138,0.178872),
                      vec3f(0.081398,0.105445,0.732318));
    let outset=mat3x3f(vec3f(1.964887,-0.299313,-0.164353),
                       vec3f(-0.855988,1.326398,-0.238184),
                       vec3f(-0.108899,-0.027085,1.402537));
    let ev=clamp(log2(max(inset*c,vec3f(1e-6)))+2.473931,vec3f(-10.),vec3f(6.5));
    let x=ev/16.5;
    let k=select(vec3f(8.739079),vec3f(6.147197),x>vec3f(0.));
    let curve=0.489437+2.4*x*pow(1.+k*abs(x)*sqrt(abs(x)),vec3f(-2./3.));
    return saturate(outset*pow(max(curve,vec3f(0.)),vec3f(2.4)));
}

fn output_light(hdr:vec3f)->vec4f {return vec4f(max(hdr,vec3f(0.)),1.);}

fn tonemap(hdr:vec3f)->vec4f {
    let c=max(hdr*flight.key.a,vec3f(0.));
    var linear=neutral(c);
    if select(TONE,flight.air.w,LIVE)==1. {linear=agx(c);}
    if select(TONE,flight.air.w,LIVE)==2. {
        linear=textureSampleLevel(tony,linear_filter,(c/(c+1.))*(47./48.)+0.5/48.,0.).rgb;
    }
    if flight.sun.w==0. {linear=srgb(linear);}
    return vec4f(linear,1.);
}

fn field_uv(p:vec2f)->vec2f {
    let area=field_span();
    return (p-area.xy)/area.z;
}
fn field_weight(uv:vec2f)->f32{
    let d=abs(uv-0.5);
    return 1.-smoothstep(0.445,0.495,max(d.x,d.y));
}

fn sun_space(delta:vec3f)->vec3f{
    // The atlas already has the sun's right and up axes. Transform a
    // direction to omit translation, then undo the orthographic scale.
    let xy=(flight.light*vec4f(delta,0.)).xy/(0.56*flight.shadow_scale.xy);
    return vec3f(xy,0.5-dot(delta,flight.sun.xyz)/300.);
}

fn rotor_coverage(radius:f32)->f32 {
    return min(0.71,0.099/max(radius,0.08))*(1.-smoothstep(0.86,1.,radius));
}

// Project the receiver back onto the real rotor plane. Only the spinning
// envelopes need fractional transmission. Slow blades use the depth map.
fn rotor_transmission(delta:vec3f)->f32 {
    let normal=flight.body[2].xyz;
    let denom=dot(normal,flight.sun.xyz);
    if abs(denom)<0.001 {return 1.;}
    let t= -dot(delta,normal)/denom;
    if t<0. {return 1.;}
    let p=delta+t*flight.sun.xyz;
    let xy=vec2f(dot(p,flight.body[0].xyz),dot(p,flight.body[1].xyz));
    let index=2u*u32(xy.x<0.)+u32(xy.y<0.);
    if flight.rpm[index]<2400. {return 1.;}
    let radius=length(abs(xy)-flight.effects.zw)/(0.001*flight.prop.y*flight.prop.x);
    return 1.-rotor_coverage(radius);
}

fn airframe_visibility(p:vec3f)->f32 {
    if choices().x!=0u {return 1.;}
    let delta=p-flight.body[3].xyz;
    // A 12 m long projection with two 0.28 m half-extents.
    if dot(delta,delta)>145. {return 1.;}
    let s=sun_space(delta);
    if max(abs(s.x),abs(s.y))>=1. || s.z<0.5 || s.z>0.54 {return 1.;}
    let uv=s.xy*vec2f(0.5,-0.5)+0.5;
    let blur=0.001+(s.z-0.5)*0.43;
    var a=0.;
    for(var k=0;k<4;k++){
        let offset=(vec2f(f32(k%2),f32(k/2))-0.5)*blur;
        a+=textureSampleCompareLevel(silhouette,filtering,uv+offset,s.z-0.000015);
    }
    return mix(0.25*a*rotor_transmission(delta),1.,smoothstep(0.501,0.54,s.z));
}

fn static_shadow(p:vec3f,n:vec3f,softness:f32)->f32{
    let uvz=(flight.light*vec4f(p+n*0.012,1.)).xyz;
    let edge=max(abs(uvz.x),abs(uvz.y));
    if edge>=1. {return 1.;}
    let uv=uvz.xy*vec2f(0.5,-0.5)+0.5;
    let visible=penumbra_visibility(uv,uvz.z,softness);
    return mix(visible,1.,smoothstep(0.965,1.,edge));
}

fn direct_shadow(p:vec3f,n:vec3f)->f32{
    return static_shadow(p,n,softness())*airframe_visibility(p);
}

// Resolve the PCF kernel once for the largest receiver. The moving silhouette
// stays independent and Studio can still scrub penumbra width live.
@fragment
fn resolve_floor(i:Mip)->@location(0) f32{
    let uv=i.uv*vec2f(0.5,-0.5)+0.5;
    let p=vec3f(flight.receiver.xy+(uv-0.5)*flight.receiver.w,flight.receiver.z);
    return static_shadow(p,vec3f(0.,0.,1.),1.);
}

fn floor_shadow(p:vec3f,uv:vec2f)->f32{
    if softness()!=1. || any(abs(uv-0.5)>vec2f(0.499)) {
        return direct_shadow(p,vec3f(0.,0.,1.));
    }
    return textureSampleLevel(floor_sun,linear_filter,uv,0.).x*airframe_visibility(p);
}

// Only surfaces on the actual receiver plane can share its irradiance.
fn surface_shadow(p:vec3f,n:vec3f)->f32{
    if select(FLOOR_MAP,flight.receiver.w>0.,LIVE) && abs(p.z-flight.receiver.z)<0.004 && n.z>0.99999 {
        return floor_shadow(p,(p.xy-flight.receiver.xy)/flight.receiver.w+0.5);
    }
    return direct_shadow(p,n);
}

fn inspect_surface(p:vec3f,base:vec3f,n:vec3f,rough:f32,gi:vec3f,sun:f32,far:bool)->vec4f{
    switch choices().y {
        case 1u:{return vec4f(base,1.);}
        case 2u:{return vec4f(0.5*n+0.5,1.);}
        case 3u:{return vec4f(vec3f(rough),1.);}
        case 4u:{return vec4f(gi,1.);}
        case 5u:{return vec4f(vec3f(sun),1.);}
        case 6u:{
            let uvw=vec3f(field_uv(p.xy),sqrt(max(0.,p.z)/field_height()));
            let cell=abs(fract(uvw*vec3f(textureDimensions(irradiance)))-0.5);
            let density=textureSampleLevel(bent,linear_filter,uvw,0.).a;
            return vec4f(mix(vec3f(1.,0.22,0.02),vec3f(0.04,0.38,0.7),density)*(1.-0.6*step(0.46,max(cell.x,cell.y))),1.);
        }
        default:{return vec4f(select(vec3f(0.13,0.75,0.27),vec3f(0.29,0.18,0.95),far),1.);}
    }
}
