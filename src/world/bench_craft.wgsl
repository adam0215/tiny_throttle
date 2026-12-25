// The workshop has its own fragment entry so macro lighting and material
// samples disappear from the flight and Studio pipelines.
struct ParkedSample {
    @location(0) color:vec4f,
    @location(1) depth:f32,
}
fn coating(s:Surface)->ParkedSample {
    let m=aircraft_coating(s,true);
    let coat=bench_material(s,m.n,m.v,m.base,m.kind,m.soft,m.metal,m.opacity);
    return ParkedSample(coat,s.clip.z);
}
@fragment fn bench_solid(s:Surface)->ParkedSample {return coating(s);}
@fragment fn bench_finish(s:Surface)->ParkedSample {return coating(s);}

const BENCH_LAMP=vec3f(0.311,0.057,0.455);

// The four quadrants of the cached self-shadow hold the lamp, daylight,
// a soft overhead source and a cool strip above the parts shelves.
fn bench_axis(i:u32)->vec3f {
    if i==0u {return normalize(BENCH_LAMP-flight.body[3].xyz);}
    if i==1u {return normalize(vec3f(0.47,1.,0.36));}
    if i==2u {return normalize(vec3f(-0.15,-0.23,1.));}
    return normalize(vec3f(-0.19,-1.,0.49));
}

fn bench_shadow(p:vec3f,i:u32)->vec3f {
    let light=bench_axis(i);
    let right=normalize(cross(vec3f(0.,0.,1.),light));
    let up=cross(light,right);
    let centre=vec2f(f32(i&1u)-0.5,0.5-f32(i>>1u));
    let ray=vec3f(dot(p,right),dot(p,up),-dot(p,light));
    return vec3f(centre,0.5)+ray/(2.*key_extent());
}

fn bench_visible(p:vec3f,n:vec3f,i:u32)->f32 {
    let q=bench_shadow(p+0.0026*key_extent()*n,i);
    let uv=q.xy*vec2f(0.5,-0.5)+0.5;
    let blocker=textureLoad(key_shadow,vec2i(uv*vec2f(textureDimensions(key_shadow))),0);
    let spread=select(0.12,0.04,i==1u);
    let width=clamp(spread*(q.z-blocker),0.00052,0.007);
    let reference_depth=q.z-0.00091;
    // The hardware comparison already filters four texels at the narrowest
    // penumbra. Only a separated blocker needs a wider kernel.
    let centre=textureSampleCompareLevel(key_shadow,filtering,uv,reference_depth);
    if width<=0.00053 {return centre;}
    let d=vec2f(0.73,0.26)*width;
    let e=vec2f(-d.y,d.x);
    return 0.2*(centre+textureSampleCompareLevel(key_shadow,filtering,uv+d,reference_depth)
                       +textureSampleCompareLevel(key_shadow,filtering,uv-d,reference_depth)
                       +textureSampleCompareLevel(key_shadow,filtering,uv+e,reference_depth)
                       +textureSampleCompareLevel(key_shadow,filtering,uv-e,reference_depth));
}

// Project a reflected ray onto the open door and the bench. These landmarks
// stay still in the coating and lens reflections while the crane moves.
fn bench_reflection(p:vec3f,r:vec3f,rough:f32)->vec3f {
    let window=p.xz+(1.76-p.y)*r.xz/max(r.y,0.001);
    let edge=abs(window-vec2f(1.44,0.169))-vec2f(1.1,1.019);
    let blur=rough*rough+0.025;
    let door=(1.-smoothstep(-blur,blur,max(edge.x,edge.y)))*smoothstep(0.,0.27,r.y);
    let sky=mix(vec3f(0.48,0.77,0.41),vec3f(1.76,2.14,2.57),
                smoothstep(-0.1-blur,0.51+blur,window.y+0.11*sin(window.x*6.)));
    let ground=p.xy+p.z*r.xy/max(-r.z,0.001);
    let mat=abs(ground-vec2f(0.095,0.))-vec2f(0.365,0.185);
    let wood=mix(vec3f(0.086,0.16,0.18),vec3f(0.28,0.151,0.069),
             smoothstep(-0.14*blur,0.14*blur,max(mat.x,mat.y)));
    let ceiling=vec3f(0.163,0.112,0.091)+vec3f(0.23,0.186,0.136)*max(0.,r.z);
    let room=mix(wood,ceiling,smoothstep(-0.14-blur,0.07+blur,r.z));
    // Narrow bright breaks between the door, lintel and shelves. At a
    // 5 mm radius these turn into vertical streaks on each motor bell.
    let shelf=strip(r,bench_axis(3u),blur*0.16)*vec3f(1.9,1.61,1.47);
    let seam=strip(r,normalize(vec3f(-0.37,0.89,-0.39)),blur*0.081)
             +0.46*strip(r,normalize(vec3f(0.36,-0.8,0.035)),blur*0.12);
    let jamb=(1.-smoothstep(0.028,0.032+blur,abs(edge.x)))
             *(1.-smoothstep(-0.11,0.,edge.y))*smoothstep(0.01,0.15,r.y);
    let strip_light=vec3f(2.83,2.38,1.96)*(seam+0.52*jamb);
    let vertical=abs(vec2f(0.56*r.x+0.828*r.y,0.24*r.x-0.971*r.y));
    let bars=1.-smoothstep(vec2f(0.017,0.007),vec2f(0.057,0.025)+blur,vertical);
    let posts=(bars.x+0.62*bars.y)*(1.-smoothstep(0.46,0.69,abs(r.z+0.071)));
    let glint=posts*vec3f(2.68,1.95,1.52);
    return (room+door*sky+shelf+strip_light+glint)/(1.+4.7*blur);
}

fn bench_direct(n:vec3f,v:vec3f,l:vec3f,f0:vec3f,a:f32,brush:f32)->vec3f {
    let h=normalize(v+l);
    let nh=saturate(dot(n,h));
    let nl=saturate(dot(n,l));
    let nv=max(dot(n,v),0.029);
    return fresnel(dot(v,h),f0)*specular(n,h,nh,nv,nl,a,brush)*nl;
}

// Break up long highlights with the scuffs that accumulate at the tips.
// Each patch contains a different mark in the local grain direction.
fn scoring(p:vec2f,foot:f32)->f32 {
    let grid=p*vec2f(0.122,0.572);
    let rnd=hash(floor(grid));
    let q=fract(grid)-0.5;
    let width=max(0.027,0.35*foot);
    let y=q.y+q.x*(fract(rnd*41.)-0.5)*1.1+0.43*(fract(rnd*129.)-0.5);
    let taper=1.-smoothstep(0.08,0.38,abs(q.x));
    let ink=1.-smoothstep(0.,width,abs(y));
    return ink*taper*smoothstep(0.71,0.94,rnd)*min(1.,0.081/width);
}

// Nylon webbing and carbon prepreg are both woven. Alternate two-over-two
// tows on the plate and individual, rounder loops on the straps.
fn textile(uv:vec2f,foot:f32,strap:bool)->vec3f {
    let diagonal=vec2f(uv.x+uv.y,uv.y-uv.x)*0.313;
    let grid=select(diagonal,uv*vec2f(1.12,0.96),strap);
    let along=fract(dot(floor(grid),vec2f(select(0.25,0.5,strap))))<0.5;
    let uvw=select(grid,grid.yx,along);
    let t=fract(uvw.x);
    let roll=sin(3.141593*t);
    let cross=cos(3.141593*t)*sin(3.141593*fract(uvw.y));
    let thread=sin(6.283185*uvw.x*4.)*(1.-smoothstep(0.11,0.32,foot));
    let grain=hash(floor(grid));
    let bright=select(0.56,1.39,along)+grain*0.45;
    let sheen=(0.22+0.78*roll)*bright + 0.073*thread;
    let fade=1.-smoothstep(0.28,1.3,foot*select(0.46,1.08,strap));
    return mix(vec3f(0.89,0.,0.),vec3f(sheen,select(vec2f(cross,0.),vec2f(0.,cross),along)),fade);
}

fn bench_material(s:Surface,normal:vec3f,v:vec3f,base:vec3f,kind:f32,
                  soft:f32,metal:bool,opacity:f32)->vec4f {
    let local=(s.point-flight.body[3].xyz)*1000.;
    let scale=clamp(57./flight.prop.y,1.,2.92);
    let uv=painted_surface(local,normal)*scale;
    let cell=length(fwidth(uv));
    let curvature=min(1.,length(fwidth(normal)));
    let fine=1.-smoothstep(0.19,0.86,cell);
    let grain=(noise(uv*2.75)-0.5)*fine;
    let mould=noise(uv*0.48)-0.5;
    let finger=noise(uv*0.197)-0.5;
    let grooves=(noise(uv*vec2f(0.37,4.6))-0.5)*fine;
    let rib=sin(local.z*24.)*(1.-smoothstep(0.055,0.19,cell));
    let coat=kind== -1. || kind==1.;
    let glass=kind==5. || kind== -2. || kind== -4.;
    let lens=kind==5. || kind==6.;
    let brushed=kind==9.;
    let tooth=select(grain,grooves,metal);
    let relief=select(0.078,0.013,glass || lens);
    var bump=relief*vec3f(tooth,mould*0.42+grain,tooth+0.23*rib);
    var finish=sqrt(soft)+tooth*0.072+0.051*mould+0.046*finger;
    var dye=base*(1.+0.053*mould+0.086*grain+0.023*rib);
    let speck=smoothstep(0.68,0.91,grain+0.5);
    let scar=scoring(uv,cell);
    var dust=(0.092*speck+0.23*scar)*smoothstep(-0.16,0.49,mould-finger);
    if kind==1. || kind==4. {
        let strap=kind==4.;
        let yarn=textile(uv,cell,strap);
        let cross_section=abs(normal.z)<0.6 && !strap;
        if cross_section {
            let strata=sin(10.43*local.z)*(1.-smoothstep(0.2,0.63,cell));
            dye=vec3f(0.269,0.264,0.26)*(1.+0.18*strata+0.14*grooves);
            bump.z+=0.12*strata;
        } else {
            dye=select(vec3f(0.272,0.265,0.26),vec3f(0.214,0.201,0.197),strap)
                 *yarn.x*(1.+0.29*grain);
            let u=select(vec3f(1.,0.,0.),vec3f(0.,1.,0.),abs(normal.x)>0.78);
            let warp=normalize(cross(normal,u));
            bump+=select(0.11,0.24,strap)*(yarn.y*warp+yarn.z*cross(normal,warp));
        }
        finish=select(0.248,0.58,strap)+0.085*grain;
        dust+=0.17*speck+0.09*scar;
    }
    if kind==3. || kind== -2. {
        let blade=kind==3.;
        let reach=length(s.local.xy);
        let angle=atan2(s.local.y,s.local.x);
        let polar=vec2f(reach,angle*0.73)*flight.prop.y;
        let tip=smoothstep(0.71,1.,reach);
        let lip=smoothstep(0.23,0.86,1.-abs(normal.z));
        let scratch=scoring(polar*vec2f(0.64,1.),cell);
        let touch=saturate(0.84*tip+1.23*lip+curvature);
        let wear=saturate((touch+0.27)*(scratch+0.33*scar+0.27*speck));
        if blade {
            dye=vec3f(0.554,0.104,0.119)*(0.94+0.119*mould+0.133*finger);
            dye+=vec3f(0.116,0.135,0.112)*touch*(1.+0.61*grain);
        }
        dust+=wear*0.87+speck*0.08;
        finish=0.132+0.131*wear+0.064*mould+0.092*finger;
        bump*=0.51;
    }
    if kind== -5. || kind==8. {
        // The soft foil pouches telegraph through stretched glossy shrink film.
        let crease=noise(uv*vec2f(0.186,0.062))-0.5;
        let edge=pow(abs(sin((local.z-9.83)*0.518)),10.);
        bump=vec3f(finger,crease,mould*0.28+edge)*0.231;
        finish=0.129+0.092*crease+0.075*finger;
        dust+=0.19*speck+0.28*scar;
    }
    if kind== -6. {
        // Fused filament on printed camera cradles.
        let course=sin((local.z*0.906-local.x*0.423)*17.);
        let ridge=course*(1.-smoothstep(0.17,0.49,cell));
        bump.z+=0.16*ridge;
        dye*=0.86+0.086*ridge;
        finish=0.36+0.123*grain;
        dust+=0.31*speck+0.56*scar+0.17*curvature;
    }
    if brushed {
        finish=0.183+0.082*grooves+0.033*finger;
        dust+=0.32*speck+0.17*scar;
    }
    if lens {dust=0.;}
    let n=normalize(normal+bump);
    // A pixel can span a bevel or several facets of the rotor hub. Widen
    // the lobe with unresolved normal variance to suppress glitter in motion.
    let rough=clamp(sqrt(finish*finish+0.122*curvature)+0.149*dust,0.057,0.81);
    let colour=linear_rgb(saturate(mix(dye,vec3f(0.82,0.765,0.679),saturate(dust))));
    let nv=saturate(dot(n,v));
    let f0=select(vec3f(select(0.035,0.051,coat || glass)),colour,metal);
    let edge=fresnel(nv,f0);
    let to_lamp=BENCH_LAMP-s.point;
    let key=normalize(to_lamp);
    let power=min(1.65,0.31/max(0.001,dot(to_lamp,to_lamp)));
    let lamp_shadow=bench_visible(local,normal,0u);
    let daylight=bench_visible(local,normal,1u);
    let canopy=bench_visible(local,normal,2u);
    let bounce_light=bench_visible(local,normal,3u);
    let sun=bench_axis(1u);
    let lamp=vec3f(1.,0.78,0.53)*1.7*power*lamp_shadow;
    let window=vec3f(1.34,1.12,0.81)*0.41*daylight;
    let ao=0.24+0.19*(lamp_shadow+daylight+canopy+bounce_light);
    let up=vec3f(0.201,0.181,0.176)*(1.+0.28*n.z);
    let mat=vec3f(0.122,0.173,0.154)*saturate(-n.z);
    let sky=(up+mat+0.115*saturate(dot(n,bench_axis(3u))))*ao;
    let bounce=vec3f(0.384,0.289,0.216)*(0.26+0.74*bounce_light);
    let irradiance=sky+lamp*saturate(dot(n,key))+window*saturate(dot(n,sun))
                   +bounce*saturate(dot(n,bench_axis(3u)));
    let r=reflect(-v,n);
    let environment=bench_reflection(s.point,r,rough)*(0.4+0.6*ao);
    let brush=select(0.,0.43,brushed);
    let a=rough*rough;
    let key_spec=bench_direct(n,v,key,f0,sqrt(a*a+0.0026),brush);
    let sky_spec=bench_direct(n,v,sun,f0,sqrt(a*a+0.007),brush);
    let fill=bench_direct(n,v,bench_axis(3u),f0,sqrt(a*a+0.059),brush);
    let spec=lamp*key_spec+window*sky_spec+bounce*fill+environment*edge*(1.-0.71*rough);
    let diffuse=colour*(1.-edge)*irradiance*select(1.,0.127,metal);
    var color=diffuse+spec;
    if kind== -1. {
        // A little light passes through the thin, smoke-coloured PP guard.
        color+=colour*0.55*(lamp*saturate(-dot(n,key))+window*saturate(-dot(n,sun)));
        return vec4f(color,0.944+0.056*schlick(nv));
    }
    if kind==3. {
        // A polished, slightly translucent edge on the moulded red blades.
        let rim=pow(1.-nv,2.)+0.39*curvature;
        let scatter=saturate(-dot(n,key))*lamp_shadow;
        color+=vec3f(0.168,0.049,0.039)*(0.31*rim+0.29*scatter);
    }
    if kind==4. {color+=0.097*irradiance*pow(1.-nv,3.)+0.033*speck*irradiance;}
    if kind==6. {color=0.33*colour+spec*0.064;}
    if kind==5. {
        // Coated lens cover. The weak, differently coloured secondary
        // glint comes from the back surface of the same element.
        let glint=pow(saturate(dot(r,key)),390.);
        let ghost=pow(saturate(dot(r,normalize(key+vec3f(-0.18,0.08,0.13)))),290.);
        let coat_tint=mix(vec3f(0.079,0.051,0.091),vec3f(0.044,0.078,0.067),saturate(r.y+0.39));
        let tint=coat_tint*(0.12+min(environment,vec3f(0.83))*0.073+0.31*schlick(nv));
        let flare=glint*vec3f(0.81,0.527,0.462)+ghost*vec3f(0.123,0.076,0.257);
        let alpha=saturate(0.18+0.42*schlick(nv)+glint+ghost);
        return vec4f((flare+tint)/alpha,alpha);
    }
    if glass {
        let film=schlick(nv);
        let highlight=max(spec.x,max(spec.y,spec.z));
        // In the thicker pressed hub there is appreciably more scatter.
        let thick=kind== -4.;
        let density=select(0.355,0.51,thick);
        let scatter=select(0.149,0.29,thick);
        let alpha=clamp(density+0.67*film+1.25*highlight,0.,0.96);
        let body=colour*scatter*(0.45+0.35*ao+0.2*irradiance);
        return vec4f((spec+body)/max(alpha,0.18),alpha);
    }
    return vec4f(color,opacity);
}
