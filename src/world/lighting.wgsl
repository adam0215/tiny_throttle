@group(0) @binding(4) var linear_filter:sampler;
@group(0) @binding(5) var irradiance:texture_3d<f32>;
@group(0) @binding(6) var bent:texture_3d<f32>;
@group(0) @binding(7) var ground_light:texture_2d<f32>;
@group(0) @binding(8) var grain_maps:texture_2d_array<f32>;
@group(0) @binding(9) var detail_filter:sampler;
@group(0) @binding(10) var local_env:texture_cube_array<f32>;
@group(0) @binding(11) var dome:texture_cube<f32>;
@group(0) @binding(12) var tony:texture_3d<f32>;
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

fn agx(c:vec3f)->vec3f {
    // Rec.709 approximation, log2 exposure range -12.47 .. 4.03 stops.
    let inset=mat3x3f(vec3f(0.84248,0.04233,0.04237),vec3f(0.07843,0.87847,0.07843),vec3f(0.07922,0.07917,0.87914));
    let outset=mat3x3f(vec3f(1.19688,-0.05290,-0.05297),vec3f(-0.09802,1.15190,-0.09804),vec3f(-0.09903,-0.09896,1.15107));
    let x=saturate((log2(max(inset*c,vec3f(0.00001)))+12.47393)/16.5);
    let x2=x*x;
    let y=x2*x2*(15.5*x2-40.14*x+31.96)+x2*(-6.868*x+0.4298)+0.1191*x-0.00232;
    return pow(saturate(outset*y),vec3f(2.2));
}

fn output_light(hdr:vec3f)->vec4f {
    let c=max(hdr*flight.key.a,vec3f(0.));
    var linear=neutral(c);
    if select(TONE,flight.air.w,LIVE)==1. {linear=agx(c);}
    if select(TONE,flight.air.w,LIVE)==2. {
        linear=textureSampleLevel(tony,linear_filter,(c/(c+1.))*(47./48.)+0.5/48.,0.).rgb;
    }
    if flight.sun.w==0. {linear=pow(max(linear,vec3f(0.)),vec3f(1./2.2));}
    return vec4f(linear,1.);
}

fn field_uv(p:vec2f)->vec2f {return (p+vec2f(80.,96.))/192.;}
fn field_weight(uv:vec2f)->f32{
    let d=abs(uv-0.5);
    return 1.-smoothstep(0.445,0.495,max(d.x,d.y));
}

fn bounce(p:vec3f,n:vec3f)->vec3f {
    let coord=vec3f(field_uv(p.xy),sqrt(max(0.,p.z)/48.));
    let gi=textureSampleLevel(irradiance,linear_filter,coord,0.);
    let b=textureSampleLevel(bent,linear_filter,coord,0.);
    let weight=field_weight(coord.xy)*(1.-smoothstep(0.90,1.,coord.z));
    let hemisphere=mix(vec3f(0.065,0.139,0.26),vec3f(0.53,0.68,0.90),0.5+0.5*n.z);
    let sky=(0.22+0.78*gi.a)*(0.42+0.58*b.a)*(0.91+0.14*dot(n,b.rgb*2.-1.));
    return mix(hemisphere,hemisphere*sky+gi.rgb*1.65,weight*flight.air.y);
}

fn sun_space(delta:vec3f)->vec3f{
    let axis=normalize(cross(vec3f(0.,0.,1.),flight.sun.xyz));
    let up=cross(flight.sun.xyz,axis);
    return vec3f(dot(delta,axis)/0.28,dot(delta,up)/0.28,0.5-dot(delta,flight.sun.xyz)/300.);
}

fn airframe_visibility(p:vec3f)->f32 {
    if choices().x!=0u {return 1.;}
    let s=sun_space(p-flight.body[3].xyz);
    if max(abs(s.x),abs(s.y))>=1. || s.z<0.5 || s.z>0.54 {return 1.;}
    let uv=s.xy*vec2f(0.5,-0.5)+0.5;
    let blur=0.001+(s.z-0.5)*0.43;
    var a=0.;
    for(var k=0;k<4;k++){
        let offset=(vec2f(f32(k%2),f32(k/2))-0.5)*blur;
        a+=textureSampleCompareLevel(silhouette,filtering,uv+offset,s.z-0.000015);
    }
    return mix(0.25*a,1.,smoothstep(0.501,0.54,s.z));
}

fn static_shadow(p:vec3f,n:vec3f,softness:f32)->f32{
    let uvz=(flight.light*vec4f(p+n*0.012,1.)).xyz;
    let edge=max(abs(uvz.x),abs(uvz.y));
    if edge>=1. {return 1.;}
    let uv=uvz.xy*vec2f(0.5,-0.5)+0.5;
    let z=uvz.z-0.000055;
    var visible=textureSampleCompareLevel(atlas,filtering,uv,z);
    if softness>0. {
        let dim=textureDimensions(atlas);
        let blocker=textureLoad(atlas,vec2i(uv*vec2f(dim)),0);
        let w=clamp((z-blocker)*409.*0.00465,0.044,0.24)*softness/vec2f(216.,184.);
        let a=vec2f(0.91,0.38)*w;
        let b=vec2f(-0.38,0.91)*w;
        visible=(visible*2.+textureSampleCompareLevel(atlas,filtering,uv+a,z)
            +textureSampleCompareLevel(atlas,filtering,uv-a,z)
            +textureSampleCompareLevel(atlas,filtering,uv+b,z)
            +textureSampleCompareLevel(atlas,filtering,uv-b,z))/6.;
    }
    return mix(visible,1.,smoothstep(0.965,1.,edge));
}

fn direct_shadow(p:vec3f,n:vec3f)->f32{
    return static_shadow(p,n,flight.air.z)*airframe_visibility(p);
}

// Resolve the PCF kernel once for the largest receiver. The moving silhouette
// stays independent and Studio can still scrub penumbra width live.
@fragment
fn resolve_floor(i:Mip)->@location(0) f32{
    let uv=i.uv*vec2f(0.5,-0.5)+0.5;
    let p=vec3f(uv*192.-vec2f(80.,96.),0.);
    return static_shadow(p,vec3f(0.,0.,1.),1.);
}

fn floor_shadow(p:vec3f,uv:vec2f)->f32{
    if flight.air.z!=1. || any(abs(uv-0.5)>vec2f(0.499)) {
        return direct_shadow(p,vec3f(0.,0.,1.));
    }
    return textureSampleLevel(floor_sun,linear_filter,uv,0.).x*airframe_visibility(p);
}

fn fresnel(c:f32,f0:vec3f)->vec3f{
    let t=1.-saturate(c);
    return f0+(1.-f0)*t*t*t*t*t;
}

// Cook-Torrance with Schlick visibility. Roughness is widened by the footprint
// of the surface normal so that fine highlights survive minification.
fn shade(p:vec3f,n:vec3f,v:vec3f,base:vec3f,rough:f32,metal:f32,coat:f32,indirect:vec3f,sun:f32)->vec3f{
    let l=flight.sun.xyz;
    let h=normalize(v+l);
    let nl=saturate(dot(n,l));
    let nv=max(dot(n,v),0.025);
    let nh=saturate(dot(n,h));
    let f0=mix(vec3f(0.04),base,metal);
    let a=rough*rough;
    let d=nh*nh*(a*a-1.)+1.;
    let k=0.5*a;
    let vis=0.25/((nv*(1.-k)+k)*(nl*(1.-k)+k));
    let spec=vis*a*a/max(d*d,0.00001)*fresnel(dot(h,v),f0);
    let direct=flight.key.rgb*(sun*nl*1.72);
    let f=fresnel(nv,f0);
    let env=radiance(p,reflect(-v,n),rough);
    let glint=coat*0.07*pow(nh,280.);
    // Keep view vectors, shadow depths and the GGX denominator in full
    // precision. Only mix bounded RGB radiance at the narrower width.
    let diffuse=LightRgb((1.-metal)*base)*LightRgb(1.-f);
    let specular=LightRgb(spec+glint)*LightRgb(direct);
    let reflected=LightRgb(env)*LightRgb(f*(1.-0.62*rough));
    return vec3f(diffuse*(LightRgb(indirect)+LightRgb(direct))+specular+reflected);
}

fn inspect_surface(p:vec3f,base:vec3f,n:vec3f,rough:f32,gi:vec3f,sun:f32,far:bool)->vec4f{
    switch choices().y {
        case 1u:{return vec4f(base,1.);}
        case 2u:{return vec4f(0.5*n+0.5,1.);}
        case 3u:{return vec4f(vec3f(rough),1.);}
        case 4u:{return vec4f(gi,1.);}
        case 5u:{return vec4f(vec3f(sun),1.);}
        case 6u:{
            let uvw=vec3f(field_uv(p.xy),sqrt(max(0.,p.z)/48.));
            let cell=abs(fract(uvw*vec3f(textureDimensions(irradiance)))-0.5);
            let density=textureSampleLevel(bent,linear_filter,uvw,0.).a;
            return vec4f(mix(vec3f(1.,0.22,0.02),vec3f(0.04,0.38,0.7),density)*(1.-0.6*step(0.46,max(cell.x,cell.y))),1.);
        }
        default:{return vec4f(select(vec3f(0.13,0.75,0.27),vec3f(0.29,0.18,0.95),far),1.);}
    }
}
