@group(0) @binding(4) var linear_filter:sampler;
@group(0) @binding(5) var irradiance:texture_3d<f32>;
@group(0) @binding(6) var bent:texture_3d<f32>;
@group(0) @binding(7) var ground_light:texture_2d<f32>;
@group(0) @binding(8) var grain_maps:texture_2d_array<f32>;
@group(0) @binding(9) var detail_filter:sampler;
@group(0) @binding(10) var local_env:texture_cube_array<f32>;
@group(0) @binding(11) var dome:texture_cube<f32>;
@group(0) @binding(12) var plane_light:texture_2d<f32>;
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

// Keep a non-zero slope at black so pilots can still see timber in
// backlight. Both value and slope match at the start of the shoulder.
// Grade in scene light before the roll-off, preserving emissive colours.
fn film(rgb:vec3f,y:f32,day:f32)->vec3f{
    let balance=mix(vec3f(0.94,1.,1.074),vec3f(1.043,1.,0.947),y/(0.225+y));
    let c=rgb*mix(vec3f(1.),balance,day);
    let low=min(min(c.r,c.g),c.b);
    // Give deep daylight shade a little more latitude. Preserve the
    // moonlit black point and the amber pools below lanterns at night.
    let color=c-(0.045-0.004*day)*low/(low+0.07+0.019*day);
    let peak=max(max(color.r,color.g),color.b);
    if peak<=0.60 {return color;}
    let mapped=1.-0.16/(peak-0.20);
    return mix(color*(mapped/peak),vec3f(mapped),1.-1./(1.+0.18*(peak-mapped)));
}

fn output_light(hdr:vec3f)->vec4f {return vec4f(max(hdr,vec3f(0.)),1.);}

fn tonemap(hdr:vec3f)->vec4f {
    let c=max(hdr*flight.key.a,vec3f(0.));
    // A gentle scene-linear contrast pivot at middle grey for daylight.
    // Keep the black point and the night adaptation of the flight camera.
    let y=dot(c,vec3f(0.2126,0.7152,0.0722));
    let daylight=1.-flight.solar.w;
    // Limit chroma in deep shade, where the neutral curve removes the
    // shared RGB component and can turn a dim leaf almost pure green.
    let shade=0.006/(0.06+y);
    let graded=mix(c,vec3f(y),daylight*shade)*(1.+daylight*0.20*(y-0.18)/(y+0.42));
    var linear=neutral(graded);
    if select(TONE,flight.air.w,LIVE)==3. {linear=film(graded,y,daylight);}
    if select(TONE,flight.air.w,LIVE)==1. {linear=agx(graded);}
    if select(TONE,flight.air.w,LIVE)==2. {
        linear=textureSampleLevel(tony,linear_filter,(graded/(graded+1.))*(47./48.)+0.5/48.,0.).rgb;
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
    let span=0.56*clamp(flight.prop.y/63.5,0.28,1.);
    let xy=(flight.light*vec4f(delta,0.)).xy/(span*flight.shadow_scale.xy);
    return vec3f(xy,0.5-dot(delta,flight.sun.xyz)/300.);
}

fn rotor_coverage(radius:f32)->f32 {
    if flight.prop.y<20. {
        // The small clear tri-blade has a broad mid-chord and a square tip.
        let chord=0.075+0.12*sin(2.76*radius);
        return min(0.42,0.47*chord/max(radius,0.11))*(1.-smoothstep(0.96,1.,radius));
    }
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
    // Reject the whole 12 m shadow column before projecting onto its
    // square. A 0.4 m radius encloses the 0.28 m half-width diagonal.
    let axis=dot(delta,flight.sun.xyz);
    if axis>0.001 || axis< -12.001 || dot(delta,delta)-axis*axis>0.16 {return 1.;}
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
    // The entire kitchen spans sixteen metres in the sun atlas. Keep the
    // receiver within one texel of its casing or the rails appear to float.
    let offset=select(0.012,0.003,place_id()==4.);
    let uvz=(flight.light*vec4f(p+n*offset,1.)).xyz;
    let edge=max(abs(uvz.x),abs(uvz.y));
    if edge>=1. {return 1.;}
    let uv=uvz.xy*vec2f(0.5,-0.5)+0.5;
    let visible=penumbra_visibility(uv,uvz.z,softness,n);
    return mix(visible,1.,smoothstep(0.965,1.,edge));
}

fn direct_shadow(p:vec3f,n:vec3f)->f32{
    let sun=static_shadow(p,n,softness());
    if sun==0. {return 0.;}
    return sun*airframe_visibility(p);
}

// In the kitchen the room occupies the central 6.5 m of a square 10 m
// receiver. Use the spare strips for the dining table, island and both
// worktops. The origin of each strip is shared by the bake and the lookup.
const FURNITURE_Y=4.05;
const RANGE_Y=7.49;
const SINK_X=8.23;

fn kitchen_point(uv:vec2f)->vec3f {
    let p=(uv-0.5)*10.;
    if p.y>3.32 {
        return vec3f(p.x,p.y-FURNITURE_Y,select(0.75,0.925,p.x>0.));
    }
    if p.y< -4.18 {return vec3f(p.x,p.y+RANGE_Y,0.925);}
    if p.y< -3.32 {return vec3f(p.y+SINK_X,p.x,0.925);}
    return vec3f(p,0.);
}

// Six 32 m strips cover the promenade at 96 texels per metre. Adjacent
// strips share half a metre and align to identical texel centres, even
// in the half-resolution preview. The filter never crosses into a new row.
const QUAY_STEP=31.5;
fn quay_offset(row:f32)->vec2f {
    return (row-2.5)*vec2f(QUAY_STEP,-flight.receiver.w/6.);
}

// Resolve the PCF kernel once for the largest receiver. The moving silhouette
// stays independent and Studio can still scrub penumbra width live.
@fragment
fn resolve_floor(i:Mip)->@location(0) f32{
    let uv=i.uv*vec2f(0.5,-0.5)+0.5;
    var p=vec3f(flight.receiver.xy+(uv-0.5)*flight.receiver.w,flight.receiver.z);
    if place_id()==3. {p+=vec3f(quay_offset(floor(uv.y*6.)),0.);}
    if place_id()==4. {p=kitchen_point(uv);}
    return static_shadow(p,vec3f(0.,0.,1.),1.);
}

fn floor_shadow(p:vec3f,uv:vec2f)->f32{
    if softness()!=1. || any(abs(uv-0.5)>vec2f(0.499)) {
        return direct_shadow(p,vec3f(0.,0.,1.));
    }
    let sun=textureSampleLevel(floor_sun,linear_filter,uv,0.).x;
    if sun==0. {return 0.;}
    return sun*airframe_visibility(p);
}

fn deck_shadow(p:vec3f)->f32 {
    var xy=p.xy-flight.receiver.xy;
    if place_id()==3. {
        xy-=quay_offset(clamp(floor(xy.x/QUAY_STEP)+3.,0.,5.));
    }
    return floor_shadow(p,xy/flight.receiver.w+0.5);
}

// Only surfaces on the actual receiver plane can share its irradiance.
fn surface_shadow(p:vec3f,n:vec3f)->f32{
    if place_id()==4. && n.z>0.99999 {
        if abs(p.z)<0.0001 && abs(p.y)<3.27 {
            return floor_shadow(p,p.xy*0.1+0.5);
        }
        let high=abs(p.z-0.925)<0.0001;
        if abs(p.y)<0.68 && ((abs(p.z-0.75)<0.0001 && p.x< -1.) || (high && p.x>0.1 && p.x<3.)) {
            return floor_shadow(p,vec2f(p.x,p.y+FURNITURE_Y)*0.1+0.5);
        }
        if high && p.y>2.54 && p.y<3.28 {
            return floor_shadow(p,vec2f(p.x,p.y-RANGE_Y)*0.1+0.5);
        }
        if high && p.x>4.10 && p.x<4.83 {
            return floor_shadow(p,vec2f(p.y,p.x-SINK_X)*0.1+0.5);
        }
    }else if place_id()!=3. && select(FLOOR_MAP,flight.receiver.w>0.,LIVE) && abs(p.z-flight.receiver.z)<0.004 && n.z>0.99999 {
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
