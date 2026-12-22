// Nominal scale in repeats per metre and average diffuse for tint preservation.
// Each entry corresponds to two consecutive slices in scans/coast.blocks.
const SCANS=array<vec4f,12>(
    vec4f(0.39,0.31,0.24,0.56),vec4f(0.65,0.57,0.47,0.61),
    vec4f(0.69,0.57,0.37,0.64),vec4f(0.36,0.36,0.35,0.35),
    vec4f(0.54,0.45,0.35,0.17),vec4f(0.60,0.52,0.37,0.92),
    vec4f(0.68,0.57,0.45,0.42),vec4f(0.61,0.51,0.37,0.48),
    vec4f(0.42,0.35,0.22,0.52),vec4f(0.49,0.45,0.39,0.38),
    vec4f(0.48,0.44,0.36,0.23),vec4f(0.59,0.55,0.39,0.65)
);

struct Sampled {
    tint:vec3f,
    ao:f32,
    slope:vec2f,
    rough:f32,
    metal:f32,
}

fn sample_scan(k:u32,st:vec2f,dx:vec2f,dy:vec2f)->Sampled{
    let info=SCANS[k];
    let uv=st*info.w;
    let a=textureSampleGrad(decal_map,detail_filter,uv,k*2u,dx*info.w,dy*info.w);
    let b=textureSampleGrad(decal_map,detail_filter,uv,k*2u+1u,dx*info.w,dy*info.w);
    let tint=clamp(a.rgb/info.rgb,vec3f(0.16),vec3f(1.86));
    return Sampled(tint,a.a,b.xy*2.-1.,b.z,b.w);
}

fn mix_scan(a:Sampled,b:Sampled,w:f32)->Sampled{
    return Sampled(mix(a.tint,b.tint,w),mix(a.ao,b.ao,w),mix(a.slope,b.slope,w),
                   mix(a.rough,b.rough,w),mix(a.metal,b.metal,w));
}

// Reconstruct the cotangent frame from actual projected metres so the normal
// map follows rotated planks and sloping roofs, including mirrored instances.
fn from_slope(n:vec3f,du:vec2f,dv:vec2f,p:vec3f,q:vec3f,slope:vec2f)->vec3f{
    let a=cross(q,n);
    let b=cross(n,p);
    let t=a*du.x+b*dv.x;
    let v=a*du.y+b*dv.y;
    let scale=inverseSqrt(max(1.e-19,max(dot(t,t),dot(v,v))));
    return normalize(n-(t*slope.x+v*slope.y)*scale);
}

fn regional(s:Surface,face:vec3f,id:u32,edit:bool,sample_mode:bool)->vec4f{
    let p=s.point;
    let delta=p-flight.eye_showcase.xyz;
    let ray=normalize(delta);
    let d=length(delta);
    let px=dpdx(p);
    let py=dpdy(p);
    let footprint=max(length(px),length(py));
    let local=s.local-vec3f(0.,0.,select(0.,2.,s.local.z>1.));
    let extent=s.size;
    let offset=local*extent;
    let color=select(s.color.rgb,flight.finish.rgb,edit);
    let roughness=select(flight.palette[id].x,flight.finish.w,edit);
    let wear=select(0.54,flight.texture.w,edit);
    let scale=select(1.,flight.texture.z,edit);
    let strength=select(1.,flight.texture.y,edit);
    let metallic=select(flight.palette[id].y,flight.texture.x,edit);
    let steel=id==15u;
    let leaf=id==18u;
    let painted=id==22u;
    let is_glass=id==11u || id==25u;
    let puddles=flight.water.w> -90. && abs(p.z-flight.water.w)<0.17 && (id==16u || id==6u) && face.z>0.85;
    let organic=leaf || id==17u || id==23u;
    let scan=array<u32,26>(7,7,7,2,7,2,10,3,10,7,2,10,7,0,1,2,3,4,5,6,7,8,0,5,9,10)[id];
    // Use physical dimensions for repeated construction modules. World space
    // ties masonry courses, paving and rain stains together across panels.
    var planar=painted_surface(p,face);
    let panel=painted_surface(offset,local);
    let span=painted_surface(extent,local);
    if id==13u || painted {
        let vertical=select(span.y>span.x,abs(face.z)<0.6,painted);
        planar=select(panel,panel.yx,vertical)+vec2f(fract(f32(s.id)*0.745),0.);
    }
    if id==19u {planar=select(panel,panel.yx,span.x<span.y);}
    if steel {
        let t=noise(planar*0.14);
        planar=mat2x2f(0.77,0.09,-0.09,0.77)*planar+vec2f(0.45*t,t);
    }
    if organic {planar+=vec2f(p.z,p.x)*0.32;}
    let uv=planar*scale;
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    let curvature=min(1.,length(fwidth(face))*2.);
    var sun=1.;
    var gi=vec3f(0.48,0.56,0.70)+0.23*face.z;
    if !sample_mode {
        sun=direct_shadow(p,face);
        gi=static_bounce(p,face,face,s.local,s.id);
    }
    var a=Sampled(vec3f(1.),1.,vec2f(0.),roughness,0.);
    if !is_glass && id!=2u && id!=12u {
        a=sample_scan(scan,uv,dx,dy);
    }
    let patina=noise(p.xy*0.127+p.z*vec2f(-0.175,0.211));
    let shade_var=1.+(patina-0.5)*wear*0.43;
    let variation=select(0.39,select(0.91,0.53,painted || steel),id>=13u || id==6u);
    var tint=color*mix(vec3f(1.),a.tint,variation)*shade_var;
    var metal=max(metallic,a.metal*0.45);
    var rough=roughness+(a.rough-0.66)*0.38;
    var wet=0.;
    let rim=(0.5-abs(local))*extent;
    let edge=max(0.,min(max(rim.x,rim.y),min(max(rim.x,rim.z),max(rim.y,rim.z))));
    if steel || painted {
        let exposure=saturate(0.38*face.z+0.5+0.8*(patina-0.53));
        let abrasion=1.-smoothstep(0.,0.018+footprint,edge+0.4*footprint);
        let flakes=0.76*(1.-a.ao)+0.54*(1.-a.tint.b)+0.4*exposure+0.45*abrasion;
        let worn=smoothstep(0.77,1.08,flakes+wear*0.39);
        let bare=select(vec3f(0.35,0.18,0.085),vec3f(0.56,0.43,0.30),painted);
        tint=mix(tint,bare*a.tint,worn);
        metal*=1.-worn;
        rough=mix(rough,0.83,worn);
    }
    if id==14u {
        let grout=smoothstep(0.22,0.49,a.tint.b-a.tint.r+0.43*(1.-a.ao));
        tint=mix(tint,vec3f(0.61,0.56,0.51)*a.tint,grout*0.79);
    }
    if puddles {
        let pool=patina*0.54+noise(p.xy*vec2f(0.33,0.72))*0.31+0.15*a.tint.g;
        wet=0.28+0.72*smoothstep(0.53,0.66,pool);
    }else if flight.water.y>0. && abs(p.z-mean_level())<0.8 && !sample_mode {
        wet=1.-smoothstep(0.08,0.47,p.z-mean_level()+0.21*(patina-0.45));
    }
    let bump=select(0.62,0.92,organic)*strength*(1.-0.96*wet);
    let n=from_slope(face,dx,dy,px,py,a.slope*bump);
    rough=clamp(mix(rough,0.09,wet)+0.24*curvature,0.078,0.98);
    let base=linear_rgb(min(tint,vec3f(1.)))*(1.-wet*0.47);
    gi*=0.35+0.65*a.ao;
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(p,base,n,rough,gi,sun,s.local.z>1.);
    }
    var lit=vec3f(0.);
    if leaf || id==23u {
        let light=dot(n,flight.sun.xyz);
        let transmission=saturate(-dot(ray,flight.sun.xyz));
        let wrap=saturate(light*0.68+0.39);
        let through=0.72*pow(1.-transmission,3.)*saturate(-light)+0.12;
        lit=base*(gi+flight.key.rgb*(sun*(1.71*wrap+through)));
    }else{
        lit=shade(p,n,-ray,base,rough,metal,wet*0.65,0.,gi,sun);
    }
    if puddles && wet>0.38 && !sample_mode {
        let mirror=planar_light(p,reflect(ray,n),n.xy*0.31,true);
        let film=fresnel(dot(-ray,n),vec3f(0.04));
        lit=mix(lit,mirror,film*wet);
    }
    if is_glass {
        let f=fresnel(dot(-ray,n),vec3f(0.045));
        let reflection=radiance(p,reflect(ray,n),rough);
        lit=mix(lit,reflection,f+0.16*(1.-f))+base*gi*0.27;
    }
    if id==12u || id==2u {lit+=base*1.72;}
    if sample_mode {return output_light(lit);}
    return output_light(mist(lit,ray,d));
}
