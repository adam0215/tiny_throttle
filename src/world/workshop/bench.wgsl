// The set uses the aircraft builder's millimetres. Convert to metres only
// when projecting into the same depth buffer as the selected airframe.
struct Camera {
    vp: mat4x4f,
    eye: vec4f,
    frame: vec4f,
    animation: vec4f,
    open: mat4x4f,
    close: mat4x4f,
}
struct Point {
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) paint: vec4f,
    @location(3) st: vec3f,
}
struct Sample {
    @builtin(position) clip: vec4f,
    @location(0) p: vec3f,
    @location(1) n: vec3f,
    @location(2) paint: vec4f,
    @location(3) st: vec3f,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var lamp_map: texture_depth_2d;
@group(0) @binding(2) var blocker: sampler_comparison;
@group(0) @binding(3) var material: texture_2d_array<f32>;
@group(0) @binding(4) var grain: sampler;
@group(0) @binding(5) var scene: texture_2d<f32>;
@group(0) @binding(6) var clearance: texture_depth_2d;
@group(0) @binding(7) var lens_depth: texture_2d<f32>;
@group(0) @binding(8) var<uniform> projector: vec4f;
@group(0) @binding(9) var sun_map: texture_depth_2d;

@group(0) @binding(10) var table_light: texture_2d<f32>;
@group(0) @binding(11) var lens_filter: sampler;
@group(0) @binding(12) var soft_scene: texture_2d<f32>;

const LAMP = vec3f(311.,57.,455.);
const DOWN = vec3f(0.,0.,-1.);
const LIGHT = vec3f(0.47,1.,0.36);
const TABLE = vec2f(900.,450.);

fn shadow(p:vec3f,l:vec3f)->vec3f {
    return vec3f((p.xy-p.z*l.xy/l.z)/TABLE,0.75-p.z/740.);
}

@vertex fn cast_key(i:Point)->@builtin(position) vec4f {
    if i.paint.w==5. || i.paint.w==7. {return vec4f(0.,0.,-1.,1.);}
    let p=i.p+projector.xyz;
    // Looking up through the worktop retains the lowest surface of every
    // object. Flip one axis to keep back faces instead of front faces.
    if projector.w==1. {
        return vec4f(p.xy*vec2f(-1.,1.)/TABLE,(p.z+4.)/256.,1.);
    }
    return vec4f(shadow(p,select(LAMP,LIGHT,projector.w==2.)),1.);
}

fn contact(p:vec3f)->f32 {
    if abs(p.x)>871. || abs(p.y)>431. {return 1.;}
    let uv=0.5-p.xy/(2.*TABLE);
    let reach=mix(38.,16.,smoothstep(134.,184.,p.x));
    var total=0.;
    for(var k=0;k<18;k++) {
        let a=2.4*f32(k);
        let t=f32(k)/17.;
        let r=0.52+t*t*reach*0.52;
        total+=textureSampleCompareLevel(clearance,blocker,uv+vec2f(cos(a),sin(a))*r/(2.*TABLE),(p.z+5.7+2.6*r)/256.);
    }
    return 0.065+0.935*pow(total/18.,1.61);
}

@vertex fn craft(i:Point)->Sample {
    return Sample(camera.vp*vec4f(i.p*0.001,1.),i.p,i.n,i.paint,i.st);
}

// Keep each shadow tap independent. On Metal, folding the spiral
// at compile time also avoids evaluating sin and cos per pixel.
fn offset(k:f32)->vec2f {
    return vec2f(cos(2.4*k),sin(2.4*k))*sqrt(k*0.091);
}

fn visible(map:texture_depth_2d,source:vec3f,p:vec3f,n:vec3f,softness:f32)->f32 {
    let q=shadow(p+n*0.57,source);
    if max(abs(q.x),abs(q.y))>0.977 {return 1.;}
    let uv=q.xy*vec2f(0.5,-0.5)+0.5;
    let depth=textureLoad(map,vec2i(uv*vec2f(textureDimensions(map))),0);
    let extent=clamp((q.z-depth)*740.,0.,67.);
    let scale=select(0.,mix(15.,6.4,smoothstep(134.,184.,p.x)),p.z<=3.1 && n.z>0.85);
    let penumbra=(0.51+max(extent,scale)*softness)/(2.*TABLE);
    let ref_z=q.z-0.001;
    let total=textureSampleCompareLevel(map,blocker,uv,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(1.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(2.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(3.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(4.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(5.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(6.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(7.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(8.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(9.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(10.)*penumbra,ref_z)+
              textureSampleCompareLevel(map,blocker,uv+offset(11.)*penumbra,ref_z);
    return total/12.;
}

// The two broad receivers never move. Integrate their three independent
// shadows once in bench space, including the 3 mm step onto the ESD mat.
@fragment fn imprint(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let xy=(pixel.xy/vec2f(textureDimensions(lamp_map))-0.5)*(2.*TABLE);
    let mat=all(abs(xy-vec2f(95.,0.))<vec2f(365.,185.));
    let p=vec3f(xy,select(0.,3.,mat));
    let up=vec3f(0.,0.,1.);
    let lamp=visible(lamp_map,LAMP,p,up,0.11);
    let sun=visible(sun_map,LIGHT,p,up,0.075);
    let to_lamp=LAMP-p;
    let key=normalize(to_lamp);
    let cone=smoothstep(0.49,0.95,dot(key,normalize(LAMP)));
    let power=1.53*cone*cone*min(1.53,310000./dot(to_lamp,to_lamp))*lamp;
    let window=daylight(p-vec3f(0.,0.,1.),p);
    let mottled=noise(vec2f(window.z*0.011,p.y*0.002));
    let spill=window.y*(0.31+1.24*smoothstep(0.39,0.87,mottled))*sun;
    let irradiance=vec3f(0.11,0.15,0.23)*0.94+vec3f(1.,0.78,0.53)*power*key.z
                    +vec3f(1.34,1.12,0.81)*spill*normalize(LIGHT).z;
    var occlusion=contact(p);
    if !mat {
        let edge=max(abs(p.x-95.)-365.,abs(p.y)-185.);
        occlusion*=0.46+0.54*smoothstep(0.,8.,edge);
        occlusion*=0.15+0.85*smoothstep(88.,122.,length(p.xy-vec2f(673.,265.)));
    }
    let indirect=mix(0.17,1.,0.52*lamp+0.48*sun);
    return vec4f(sqrt(0.25*irradiance*occlusion),indirect*occlusion);
}

fn hash(p:vec2f)->f32 {
    var a=fract(vec3f(p.xyx)*vec3f(0.1031,0.103,0.0973));
    a+=dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z);
}
fn noise(p:vec2f)->f32 {
    let i=floor(p);
    let f=smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return mix(mix(hash(i),hash(i+vec2f(1.,0.)),f.x),
               mix(hash(i+vec2f(0.,1.)),hash(i+1.),f.x),f.y);
}
fn ink(d:f32, w:f32, aa:f32)->f32 {
    return 1.-smoothstep(w-aa,w+aa,abs(d));
}
fn swatch(uv:vec2f,layer:i32,level:f32)->vec4f {
    return textureSampleLevel(material,grain,uv,layer,level);
}

fn linear(c:vec3f)->vec3f {
    return pow(max(c,vec3f(0.)),vec3f(2.2));
}

// Intersection length of the view segment with the daylight prism through
// the open garage door. Map the far plane to the same physical aperture.
fn daylight(a:vec3f,b:vec3f)->vec3f {
    let slope=vec2f(0.47,0.36);
    let u=a.xz+(1760.-a.y)*slope;
    let v=b.xz+(1760.-b.y)*slope;
    let delta=v-u+vec2f(0.0001);
    let t0=(vec2f(340.,-850.)-u)/delta;
    let t1=(vec2f(2540.,1188.)-u)/delta;
    let near=max(min(t0,t1),vec2f(0.));
    let far=min(max(t0,t1),vec2f(1.));
    let lo=max(near.x,near.y);
    let hi=min(far.x,far.y);
    let thickness=max(0.,hi-lo);
    // Two bands of hard sun through the garden canopy.
    let l=(vec2f(615.,1038.)-u.x)/delta.x;
    let r=(vec2f(775.,1136.)-u.x)/delta.x;
    let bands=max(vec2f(0.),min(max(l,r),vec2f(hi))-max(min(l,r),vec2f(lo)));
    let lit=smoothstep(340.,445.,v.x)*(1.-smoothstep(1120.,1188.,v.y));
    return vec3f(thickness*0.17+bands.x+bands.y,lit,v.x);
}
fn workshop(p:vec3f)->vec3f {
    let uv=vec2f(0.626,0.476)+p.xz/vec2f(5840.,-3286.);
    // The crane's wider entry sees the sides on panoramic displays.
    // Ease into the dark wings without mirroring the garden threshold.
    let fringe=max(abs(uv-0.5)-0.37,vec2f(0.));
    let coord=clamp(uv,vec2f(0.13),vec2f(0.87))
        +sign(uv-0.5)*0.13*(1.-exp(-fringe/0.13));
    let outside=max(fringe-0.13,vec2f(0.));
    let shimmer=vec2f(sin(p.z*0.008+camera.animation.x),cos(p.x*0.013+camera.animation.x*0.64));
    let foliage=smoothstep(0.756,0.797,coord.x)*(1.-smoothstep(0.43,0.71,coord.y));
    let wall=linear(swatch(clamp(coord+shimmer*foliage*0.00087,vec2f(0.002),vec2f(0.998)),0,0.).rgb);
    let sunlight=smoothstep(0.714,0.763,uv.x);
    return wall*mix(0.66,2.1,sunlight)*exp(-17.*length(outside));
}

// Broad workshop reflections use a blurred sample of the same back wall.
// The garage aperture and task lamp form the other two light sources.
fn panel(r:vec3f,axis:vec3f,w:f32,h:f32,soft:f32)->f32 {
    let x=normalize(cross(axis,DOWN));
    let y=cross(axis,x);
    let d=max(abs(vec2f(dot(r,x),dot(r,y)))-vec2f(w,h),vec2f(0.));
    return exp(-dot(d,d)/(0.0005+soft*soft*0.16))*smoothstep(0.38,0.96,dot(r,axis));
}

fn specular(r:vec3f,rough:f32,key:vec3f,sun:vec3f)->vec3f {
    let uv=clamp(vec2f(0.62,0.46)+r.xz*vec2f(0.46,-0.43),vec2f(0.03),vec2f(0.97));
    let image=linear(swatch(uv,0,1.1+rough*6.).rgb);
    let lamp=pow(saturate(dot(r,key)),8./(0.025+rough*rough));
    let portal=panel(r,normalize(vec3f(-0.49,0.77,0.48)),0.24,0.08,rough);
    let fill=panel(r,normalize(vec3f(0.19,-0.87,0.42)),0.082,0.48,rough);
    let rim=panel(r,sun,0.1,0.49,rough);
    let edge=panel(r,normalize(vec3f(-0.89,-0.42,0.14)),0.03,0.26,rough);
    return image*1.35+vec3f(1.,0.68,0.46)*(lamp*14.+rim*3.5)+vec3f(1.,0.88,0.69)*portal*2.7
        +vec3f(0.83,0.91,1.)*(fill*2.7+edge*4.9);
}

fn illuminate(i:Sample,eye:vec3f,window:vec3f)->vec3f {
    let p=i.p;
    let view=normalize(eye-p);
    var n=normalize(i.n);
    let kind=round(i.paint.w);
    var base=i.paint.rgb;
    let uv=select(select(p.xz,p.yz,abs(n.x)>abs(n.y)),p.xy,abs(n.z)>0.6);
    let aa=max(0.03,length(fwidth(uv))*0.33);
    let level=log2(aa*2.15);
    let label_level=log2(max(1.,length(fwidth(i.st.xy))*1550.));
    if kind==17. {
        let beneath=exp(-0.0024*max(0.,abs(p.x)-740.)-0.0048*max(0.,p.z+1120.));
        return workshop(p)*(1.-0.89*beneath);
    }
    let metal=kind==12.;
    var rough=select(0.47,0.17,metal);
    if kind==10. {
        let u=uv/vec2f(915.,-915.)+vec2f(0.465,0.714);
        let timber=swatch(u,2,level+1.);
        let micro=swatch(u,3,level+1.);
        base=timber.rgb*vec3f(1.05,1.08,1.18)*timber.a;
        let scratches=noise(vec2f(uv.x*0.16,uv.y*1.6))-0.5;
        let slope=(micro.xy-0.5)*vec2f(1.12,-1.12);
        n=normalize(n+select(vec3f(slope.x,0.,slope.y),vec3f(slope,0.),abs(n.z)>0.7));
        rough=clamp(micro.z*0.675+scratches*0.13,0.18,0.76);
    }
    if kind==11. && n.z>0.8 {
        let u=(uv-vec2f(95.,0.))/vec2f(730.,-370.)+0.5;
        base=swatch(u,1,level+2.).rgb*1.33;
        let coarse=noise(uv*1.85)-0.5;
        let grainy=hash(floor(uv*6.8))-0.5;
        let wear=noise(uv*0.061)-0.5;
        let fine=1.-smoothstep(0.12,0.4,aa);
        let score=ink(fract(uv.x*0.12+uv.y*0.043)-0.5,0.013,aa*0.12);
        base*=1.+0.078*wear+0.128*coarse+0.17*grainy*fine+0.07*score*smoothstep(0.18,0.38,wear);
        n=normalize(n+vec3f(coarse,grainy*fine,0.)*0.135);
        rough=0.52+0.09*coarse;
    }
    if (kind==10. || kind==11.) && p.z<3.1 && n.z>0.8 {
        // Radiance and contact in worktop space. Only the fine normal
        // response and the reflection of the softboxes move with the eye.
        let baked=textureSampleLevel(table_light,grain,p.xy/(2.*TABLE)+0.5,0.);
        let direct=4.*baked.rgb*baked.rgb;
        let key=normalize(LAMP-p);
        let sun=normalize(LIGHT);
        let r=reflect(-view,n);
        let uv_wall=clamp(vec2f(0.62,0.46)+r.xz*vec2f(0.46,-0.43),vec2f(0.03),vec2f(0.97));
        let wall=swatch(uv_wall,0,1.1+rough*6.).rgb;
        let lamp=pow(saturate(dot(r,key)),8./(0.025+rough*rough));
        let rim=panel(r,sun,0.1,0.49,rough);
        let portal=panel(r,normalize(vec3f(-0.49,0.77,0.48)),0.24,0.08,rough);
        let sheen=wall*wall*1.16+vec3f(1.,0.68,0.46)*(lamp*14.+rim*3.5)
            +vec3f(1.,0.88,0.69)*portal*2.7;
        let nv=1.-saturate(dot(view,n));
        let fresnel=0.038+0.962*nv*nv*nv*nv*nv;
        let relief=1.+dot(n.xy,key.xy+sun.xy*0.34);
        return linear(base)*direct*relief+sheen*(fresnel*(1.-rough*0.77)*0.86*baked.a);
    }
    if kind==19. {
        let bar=step(0.36,hash(vec2f(floor(uv.x*1.6),2.)));
        base*=1.-0.56*bar*step(fract(uv.y/12.),0.35);
    }
    if kind==20. {
        base*=0.9+0.1*sin(uv.x*6.+uv.y*5.);
    }
    if kind==14. {rough=0.215;}
    if kind==25. {rough=0.165;}
    if kind==21. || kind==22. {
        base=swatch(i.st.xy,4,label_level).rgb;
        rough=0.32;
    }
    if kind==24. {
        let worn=swatch(uv*0.002,3,level+1.).w;
        let edge=pow(1.-abs(n.y),3.);
        base=mix(base,vec3f(0.51,0.29,0.18),smoothstep(0.55,0.79,worn+edge*0.13));
        rough=0.47;
    }
    if kind>11. {
        let scuff=noise(uv*1.58)-0.5;
        let brushed=hash(floor(uv*vec2f(0.15,10.)))-0.5;
        base*=1.+0.086*scuff;
        rough+=0.076*scuff+0.044*brushed;
        n=normalize(n+vec3f(scuff,brushed,0.)*0.046);
    }
    let to_lamp=LAMP-p;
    let key=normalize(to_lamp);
    let cone=smoothstep(0.49,0.95,dot(key,normalize(LAMP)));
    let sun=normalize(LIGHT);
    let shadowed=visible(lamp_map,LAMP,p,n,0.11);
    let daylight_weight=visible(sun_map,LIGHT,p,n,0.075);
    let key_power=1.53*cone*cone*min(1.53,310000./max(1000.,dot(to_lamp,to_lamp)))*shadowed;
    let t=camera.animation.x;
    let mottled=noise(vec2f(window.z*0.011+sin(t*0.19)*0.07,p.y*0.002+cos(t*0.37)*0.052));
    let spill=window.y*(0.31+1.24*smoothstep(0.39,0.87,mottled))*daylight_weight;
    let under=1.-0.93*smoothstep(0.,354.,-p.z);
    let sky=vec3f(0.11,0.15,0.23)*(0.67+0.27*n.z)*under;
    let soft=vec3f(1.,0.78,0.53)*key_power;
    let rim=vec3f(1.34,1.12,0.81)*spill;
    let brdf=saturate(dot(n,key))*soft+saturate(dot(n,sun))*rim;
    let r=reflect(-view,n);
    let sheen=specular(r,rough,key,sun);
    let pigment=linear(base);
    let spec=select(vec3f(0.038),pigment,metal);
    let fresnel=mix(spec,vec3f(1.),pow(1.-saturate(dot(view,n)),5.));
    let glint=select(0.86,1.85,kind==25. || kind==14.);
    let indirect=mix(0.17,1.,0.52*shadowed+0.48*daylight_weight);
    let reflection=fresnel*sheen*(1.-rough*0.77)*indirect*glint;
    var c=pigment*(sky+brdf)+reflection;
    if metal {
        let edge=pow(1.-saturate(dot(n,view)),2.);
        c=reflection+pigment*(sky*0.51+brdf*0.112+0.072*smoothstep(-0.1,0.3,r.z))+edge*0.085;
    }
    if kind==15. {c=pigment*4.4;}
    if kind==26. {
        let radial=length(p-LAMP);
        c=vec3f(1.,0.56,0.24)*mix(13.,0.95,smoothstep(0.,104.,radial));
    }
    if kind==22. {c=pigment*2.05+reflection*0.42;}
    if kind==24. {c*=0.41+0.58*smoothstep(-247.,-71.,p.z);}
    return c;
}

struct LensSample {
    @location(0) radiance:vec4f,
    @location(1) depth:f32,
}
@fragment fn surface(i:Sample)->LensSample {
    let p=i.p;
    let eye=camera.eye.xyz*1000.;
    let window=daylight(eye,p);
    var c=illuminate(i,eye,window);
    // In-scattering from the open door and the warm desk shade.
    let sun=normalize(LIGHT);
    let ray=normalize(p-eye);
    let dist=length(p-eye);
    let closest=eye+ray*clamp(dot(LAMP-eye,ray),0.,dist);
    let halo=length(closest-LAMP);
    let reaches=select(0.0,1.0,dot(p-LAMP,LAMP)<0. || length(p-eye)>length(LAMP-eye)+60.);
    c+=vec3f(1.,0.93,0.76)*window.x*min(dist,3300.)*0.00013*pow(saturate(0.51+0.49*dot(ray,sun)),3.);
    // Project the ray onto the plane normal to the lamp. Approximate
    // the cone by its Gaussian section at closest approach. Integrating
    // that section between the eye and the surface avoids marching in air.
    let axis=normalize(LAMP);
    let h0=dot(LAMP-eye,axis);
    let slope=dot(ray,axis);
    let u=LAMP-eye-axis*h0;
    let v=ray-axis*slope;
    let speed2=max(0.0001,dot(v,v));
    let mid=clamp(dot(u,v)/speed2,0.,dist);
    let h=max(0.,h0-mid*slope);
    let width=48.+0.19*h;
    let radial=u-v*mid;
    let sigma=width*inverseSqrt(speed2+0.037);
    let t=vec2f(mid,dist-mid)/sigma;
    let integral=dot(t*inverseSqrt(t*t+1.57),vec2f(1.2533))*sigma;
    let fog=integral*exp(-0.004*h-0.5*dot(radial,radial)/(width*width))*smoothstep(0.,55.,h);
    c+=vec3f(1.,0.69,0.36)*(0.000352*fog+reaches*0.37*exp(-halo*0.009));
    return LensSample(vec4f(c,1.),i.clip.z);
}

@vertex fn reduce(@builtin(vertex_index) id:u32)->@builtin(position) vec4f {
    return vec4f(select(-1.,3.,id==1u),select(-1.,3.,id==2u),0.,1.);
}

// Four bilinear taps integrate a 3x3 neighbourhood. The moving shutter
// and the out-of-focus iris can then use broad, overlapping footprints.
@fragment fn prefilter(@builtin(position) point:vec4f)->@location(0) vec4f {
    let size=vec2f(textureDimensions(scene));
    let uv=point.xy/ceil(size/3.);
    let d=vec2f(0.667)/size;
    let e=d*vec2f(1.,-1.);
    return 0.25*(textureSampleLevel(scene,lens_filter,uv+d,0.)+
                 textureSampleLevel(scene,lens_filter,uv-d,0.)+
                 textureSampleLevel(scene,lens_filter,uv+e,0.)+
                 textureSampleLevel(scene,lens_filter,uv-e,0.));
}

fn iris(image:texture_2d<f32>,uv:vec2f,r:vec2f)->vec3f {
    let x=vec2f(r.x,0.);
    let y=r*vec2f(0.5,0.866);
    let z=r*vec2f(-0.5,0.866);
    let ring=textureSampleLevel(image,lens_filter,uv+x,0.).rgb+
             textureSampleLevel(image,lens_filter,uv-x,0.).rgb+
             textureSampleLevel(image,lens_filter,uv+y,0.).rgb+
             textureSampleLevel(image,lens_filter,uv-y,0.).rgb+
             textureSampleLevel(image,lens_filter,uv+z,0.).rgb+
             textureSampleLevel(image,lens_filter,uv-z,0.).rgb;
    return (ring+1.5*textureSampleLevel(image,lens_filter,uv,0.).rgb)/7.5;
}

// Project ten points on one golden-angle spiral through the moving
// pupil. Resolve the lens footprint once so the sampler is uniform
// over the exposure and every tap can start independently.
fn shutter(image:texture_2d<f32>,uv:vec2f,delta:vec2f,aperture:vec2f)->vec3f {
    const turn=mat2x2f(-0.73737,0.67549,-0.67549,-0.73737);
    const a=vec2f(0.577,0.411);
    const b=turn*a;
    const c=turn*b;
    const d=turn*c;
    const e=turn*d;
    const f=turn*e;
    const g=turn*f;
    const h=turn*g;
    const i=turn*h;
    const j=turn*i;
    let color=textureSampleLevel(image,lens_filter,uv+aperture*a,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+delta+aperture*b,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+2.*delta+aperture*c,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+3.*delta+aperture*d,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+4.*delta+aperture*e,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+5.*delta+aperture*f,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+6.*delta+aperture*g,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+7.*delta+aperture*h,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+8.*delta+aperture*i,0.).rgb+
              textureSampleLevel(image,lens_filter,uv+9.*delta+aperture*j,0.).rgb;
    return color*0.1;
}

@fragment fn focus(@builtin(position) point:vec4f)->@location(0) vec4f {
    let size=vec2f(textureDimensions(scene));
    let uv=point.xy/size;
    // Reverse infinite depth is near / distance. The thin-lens circle of
    // confusion is proportional to |1 - focal distance / pixel distance|.
    let z=textureLoad(lens_depth,vec2i(point.xy),0).r;
    let distance=camera.animation.z;
    let coc=abs(1.-distance*z/0.007);
    let blur=mix(0.0045,0.0095,camera.frame.w)*smoothstep(0.135,0.62,coc);
    let radius=size.y*blur;
    var c:vec3f;
    // Both endpoints are projections of the same visible world-space
    // point during one shutter exposure. A slide across the bench gives
    // larger streaks on the near tools than on the wall behind them.
    var path=vec2f(0.);
    if camera.animation.y>0. {
        let clip=vec4f((uv-0.5)*vec2f(2.,-2.),z,1.);
        let a=camera.open*clip;
        let b=camera.close*clip;
        path=(b.xy/max(0.1,b.w)-a.xy/max(0.1,a.w))*vec2f(0.5,-0.5)*size;
    }
    if dot(path,path)>1. {
        // Clip the exposure interval at the edges of the sensor. Sampling
        // a clamped border pixel repeatedly would drag a solid stripe.
        let step=abs(path)+0.0001;
        let before=select(size-point.xy,point.xy,path>vec2f(0.))/step;
        let after=select(point.xy,size-point.xy,path>vec2f(0.))/step;
        let lo=-min(0.5,min(before.x,before.y));
        let hi=min(0.5,min(after.x,after.y));
        let broad=dot(path,path)>144. || radius>2.6;
        let step_uv=(hi-lo)*0.1*path/size;
        let start=uv+lo*path/size+step_uv*hash(floor(point.xy));
        if broad {
            c=shutter(soft_scene,start,step_uv,radius/size);
        } else {
            c=shutter(scene,start,step_uv,radius/size);
        }
    } else if radius>2.6 {
        c=iris(soft_scene,uv,0.72*radius/size);
    } else if radius>0.35 {
        c=iris(scene,uv,0.74*radius/size);
    } else {
        c=textureLoad(scene,vec2i(point.xy),0).rgb;
    }
    let off=(uv-0.5)*1.31;
    c*=vec3f(1.,0.984,0.963)*max(0.34,1.-0.49*dot(off,off))*(0.94+0.042*camera.animation.w);
    let mapped=(c*(2.51*c+0.03))/(c*(2.43*c+0.59)+0.14);
    return vec4f(saturate(mapped),1.);
}

struct Mote {
    @builtin(position) clip:vec4f,
    @location(0) uv:vec2f,
    @location(1) glow:f32,
}
@vertex fn eject(@builtin(vertex_index) corner:u32,@builtin(instance_index) index:u32)->Mote {
    let seed=f32(index);
    let a=hash(vec2f(seed,0.11));
    let b=hash(vec2f(seed,0.26));
    let c=hash(vec2f(seed,0.79));
    let t=camera.animation.x;
    let drift=vec3f(0.026*sin(7.*b+0.89*t),0.018*cos(18.*a+0.74*t),0.029*sin(9.*a+1.26*t));
    let spread=select(vec3f(1.62,1.4,0.92),vec3f(0.76,0.55,0.34),index>1400u);
    let p=vec3f(a-0.43,b-0.35,c)*spread+drift;
    let uv=array<vec2f,6>(vec2f(-1.,1.),vec2f(-1.,-1.),vec2f(1.,-1.),
                         vec2f(-1.,1.),vec2f(1.,-1.),vec2f(1.,1.))[corner];
    let d=LAMP-p*1000.;
    let weight=smoothstep(0.62,0.98,dot(normalize(d),normalize(LAMP)));
    let shaft=daylight(p*1000.,p*1000.+vec3f(0.,0.,1.)).x;
    let light=(weight+shaft*0.41)*smoothstep(0.1,0.56,distance(camera.eye.xyz,p));
    var clip=camera.vp*vec4f(p,1.);
    let radius=(0.00048+0.0012*a*b)*max(0.68,camera.frame.w)*min(1.,clip.w*2.33);
    clip=vec4f(clip.xy+uv*radius*vec2f(length(camera.vp[1].xy),1.9),clip.zw);
    return Mote(clip,uv,light*(0.33+0.37*c));
}
@fragment fn dust(i:Mote)->@location(0) vec4f {
    return vec4f(1.,0.9,0.7,i.glow*(1.-smoothstep(0.,1.,dot(i.uv,i.uv))));
}
