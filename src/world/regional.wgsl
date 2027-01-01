// Nominal scale in repeats per metre and average diffuse for tint preservation.
// Two slices per entry. Interior maps follow the twelve outdoor finishes.
const SCANS=array<vec4f,15>(
    vec4f(0.39,0.31,0.24,0.56),vec4f(0.65,0.57,0.47,0.61),
    vec4f(0.69,0.57,0.37,0.64),vec4f(0.36,0.36,0.35,0.35),
    vec4f(0.54,0.45,0.35,0.17),vec4f(0.60,0.52,0.37,0.92),
    vec4f(0.68,0.57,0.45,0.42),vec4f(0.61,0.51,0.37,0.48),
    vec4f(0.42,0.35,0.22,0.52),vec4f(0.49,0.45,0.39,0.82),
    vec4f(0.48,0.44,0.36,0.23),vec4f(0.59,0.55,0.39,0.65),
    vec4f(0.632,0.494,0.343,1.),vec4f(0.834,0.805,0.786,0.52),
    vec4f(0.570,0.671,0.805,2.4)
);

// The four nearby hashes live in a single repeating UNORM layer. Apply
// the cubic weights before bilinear sampling to preserve the original field.
fn weather_noise(p:vec2f)->f32{
    let t=smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return textureSampleLevel(grain_maps,detail_filter,(floor(p)+t+0.5)/256.,14,0.).x;
}

struct Sampled {
    tint:vec3f,
    ao:f32,
    slope:vec2f,
    rough:f32,
    height:f32,
}

fn unpack_scan(a:vec4f,b:vec4f,mean:vec3f)->Sampled{
    let tint=clamp(a.rgb/mean,vec3f(0.16),vec3f(1.86));
    return Sampled(tint,a.a,b.xy*2.-1.,b.z,b.w);
}

fn sample_scan(k:u32,st:vec2f,dx:vec2f,dy:vec2f)->Sampled{
    let info=SCANS[k];
    let uv=st*info.w;
    let a=textureSampleGrad(decal_map,detail_filter,uv,k*2u,dx*info.w,dy*info.w);
    let b=textureSampleGrad(decal_map,detail_filter,uv,k*2u+1u,dx*info.w,dy*info.w);
    return unpack_scan(a,b,info.rgb);
}

fn mix_scan(a:Sampled,b:Sampled,w:f32)->Sampled{
    return Sampled(mix(a.tint,b.tint,w),mix(a.ao,b.ao,w),mix(a.slope,b.slope,w),
                   mix(a.rough,b.rough,w),mix(a.height,b.height,w));
}

// Signed reciprocal basis maps a world-space displacement back to this
// face's texture coordinates, including reversed and rotated panels.
struct ReliefFrame {
    u:vec3f,
    v:vec3f,
}
fn relief_frame(n:vec3f,du:vec2f,dv:vec2f,p:vec3f,q:vec3f)->ReliefFrame{
    let a=cross(q,n);
    let b=cross(n,p);
    let det=dot(p,a);
    let inv=sign(det)/max(abs(det),1.e-14);
    return ReliefFrame((a*du.x+b*dv.x)*inv,(a*du.y+b*dv.y)*inv);
}
fn projected(f:ReliefFrame,dir:vec3f)->vec2f{
    return vec2f(dot(f.u,dir),dot(f.v,dir));
}
fn from_slope(n:vec3f,f:ReliefFrame,slope:vec2f)->vec3f{
    let inv=inverseSqrt(max(1.e-12,max(dot(f.u,f.u),dot(f.v,f.v))));
    return normalize(n+(f.u*slope.x-f.v*slope.y)*inv);
}

const RELIEF_M=array<f32,12>(0.016,0.036,0.0045,0.014,0.065,0.022,0.053,0.018,0.032,0.016,0.013,0.026);

// Match the projected texel area up to a 4:1 footprint for relief maps.
// Beyond it, widen the filter smoothly. At axes (4,1), det=4 and trace=17.
// Both measures stay invariant when the camera rolls.
fn relief_area(dx:vec2f,dy:vec2f,det:f32)->f32{
    let trace=dot(dx,dx)+dot(dy,dy);
    let size=f32(textureDimensions(decal_map).x);
    return size*size*max(abs(det),(4./17.)*trace);
}

fn height_at(k:u32,st:vec2f,lod:f32)->f32{
    return textureSampleLevel(decal_map,detail_filter,st*SCANS[k].w,k*2u+1u,lod).w;
}

// Invert the UV Jacobian before reading height. The scans have at most
// 0.155 RMS displacement (scripts/pack-surfaces). A half-pixel full range
// therefore moves the typical sample by under 0.08 pixels. Fade the first
// step in continuously and refine only appreciable measured offsets.
fn surface_uv(k:u32,st:vec2f,dx:vec2f,dy:vec2f,det:f32,shift:vec2f,lod:f32)->vec2f{
    let offset=vec2f(shift.x*dy.y-shift.y*dy.x,dx.x*shift.y-dx.y*shift.x);
    let range2=dot(offset,offset)/max(1e-18,det*det);
    if range2<=0.25 {return st;}
    let h=(height_at(k,st,lod)-0.5)*smoothstep(0.25,1.44,range2);
    let travel=range2*h*h;
    if travel<0.16 {return st+shift*h;}
    let h2=height_at(k,st+shift*h,lod)-0.5;
    return st+shift*mix(h,h2,0.61*smoothstep(0.16,0.81,travel));
}

// Premultiplying support elevation by visibility keeps filtered contact
// heights stable at the edge of a footprint and over blank texels.
fn foot_light(p:vec3f,n:vec3f)->vec3f{
    // The dry indoor scene uses a separate mapping on its four work surfaces.
    if place_id()==4. {return vec3f(1.);}
    let uv=p.xy*4./1026.+0.5;
    if n.z<0.44 || any(abs(uv-0.5)>vec2f(0.499)) {return vec3f(1.);}
    let a=textureSampleLevel(ground_light,linear_filter,vec2f(uv.x,0.5+uv.y*0.5),0.);
    let height=dot(a.xy,vec2f(256.,1.))*(64./257.)/max(a.z,0.001)-4.;
    let gap=height-p.z;
    let shade=a.z*smoothstep(-0.15,-0.025,gap)*(1.-smoothstep(0.,0.71,gap));
    let warm=a.w-0.5*a.z;
    return vec3f(1.)-shade*(vec3f(0.77)-vec3f(0.18,0.035,-0.15)*warm);
}

// The major axis of a projected pixel stays constant during a pure roll.
// The longer of the two screen derivatives alone can shrink by 29 percent
// at 45 degrees and bring parallax or grit in and out of view.
fn pixel_span(dx:vec3f,dy:vec3f)->f32{
    let xx=dot(dx,dx);
    let yy=dot(dy,dy);
    let spread=length(vec2f(xx-yy,2.*dot(dx,dy)));
    return sqrt(0.5*(xx+yy+spread));
}

// Wet film reaches the waterline. The reflected light can reach higher
// boards and facades without running the three wave-height evaluations.
const DRY=0u;
const CAUSTICS=1u;
const SHORE=2u;
const DECK=3u;

fn regional(s:Surface,face:vec3f,id:u32,edit:bool,sample_mode:bool,exposure:u32)->vec4f{
    let deck=exposure==DECK;
    let p=s.point;
    let delta=p-flight.eye_showcase.xyz;
    let d=length(delta);
    let ray=delta/max(d,1e-8);
    let px=dpdx(p);
    let py=dpdy(p);
    let footprint=pixel_span(px,py);
    // Let the rough indirect lobe take over once a pixel spans multiple
    // centimetres. Preserve polished metal, glass and planar water.
    let distant=smoothstep(0.018,0.065,footprint)*smoothstep(8.,26.,d);
    let local=s.local-vec3f(0.,0.,select(0.,2.,s.local.z>1.));
    let extent=s.size;
    let offset=local*extent;
    let color=select(s.color.rgb,flight.finish.rgb,edit);
    // Only timber shares a finish with the bark chart. Keep garden
    // shading out of the other specialised interior pipelines.
    let bough=!deck && id==13u && s.local.z< -1.;
    if place_id()==4. && !sample_mode && !edit && id!=11u && id!=18u && id!=25u && !bough {
        return interior(s,face,id,deck);
    }
    let roughness=select(flight.palette[id].x,flight.finish.w,edit);
    let wear=select(0.54,flight.texture.w,edit);
    let scale=select(1.,flight.texture.z,edit);
    let strength=select(1.,flight.texture.y,edit);
    let conductor=(METALS & (1u<<id))!=0u;
    let metallic=select(select(0.,flight.palette[id].y,conductor),flight.texture.x,edit);
    let steel=id==15u;
    let leaf=id==18u;
    let bark=bough;
    let painted=id==22u;
    let is_glass=id==11u || id==25u;
    let yard=place_id()==1. && !edit && !sample_mode;
    let puddles=(id==16u || id==6u) && (deck || (wet_deck() && abs(p.z-flight.water.w)<0.17 && face.z>0.85));
    let organic=leaf || id==17u || id==23u;
    let scan=array<u32,26>(7,7,7,2,7,2,10,3,10,7,2,10,7,0,1,2,3,4,5,6,7,8,0,5,9,10)[id];
    // Use physical dimensions for repeated construction modules. World space
    // ties masonry courses, paving and rain stains together across panels.
    var planar=painted_surface(p,face);
    // The local position of a curved hull can be closer to its stem
    // than its side. Project boards on the actual tangent plane.
    let plane=cross(dpdx(offset),dpdy(offset));
    let panel=painted_surface(offset,plane);
    let span=painted_surface(extent,plane);
    if id==13u || painted {
        let vertical=select(span.y>span.x,abs(face.z)<0.6,painted);
        let board=select(select(panel,panel.yx,vertical),offset.xy,deck);
        planar=board+vec2f(fract(f32(receiver_id(s))*0.745),0.);
    }
    if id==19u {planar=select(panel,panel.yx,span.x<span.y);}
    // Let courses bow gently through the joins between street sections.
    if id==24u {
        planar+=vec2f(0.089,0.052)*sin(planar.yx*vec2f(1.13,0.76)+planar*0.19);
    }
    if steel {
        let t=weather_noise(planar*0.14);
        planar=mat2x2f(0.77,0.09,-0.09,0.77)*planar+vec2f(0.45*t,t);
    }
    if organic {planar+=vec2f(p.z,p.x)*0.32;}
    let uv=select(planar,s.local.xy,bark)*scale;
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    let det=dx.x*dy.y-dx.y*dy.x;
    let area=relief_area(dx,dy,det);
    let nx=dpdx(face);
    let ny=dpdy(face);
    let curvature=min(1.,2.5*sqrt(dot(nx,nx)+dot(ny,ny)));
    var occlusion=0.;
    var basis=ReliefFrame(vec3f(scale,0.,0.),vec3f(0.,scale,0.));
    if !deck {basis=relief_frame(face,dx,dy,px,py);}
    // Keep the paint skin far thinner than the chipped plaster it samples.
    let lacquer=yard && (id==0u || id==4u);
    let depth=select(RELIEF_M[scan],0.0014,lacquer)*strength;
    let relief=depth*(1.-smoothstep(0.52,2.4,footprint/max(depth,0.00001)))*(1.-smoothstep(6.,16.,d));
    var a=Sampled(vec3f(1.),1.,vec2f(0.),roughness,0.5);
    if bark {
        let grain=textureSampleGrad(grain_maps,detail_filter,uv,11,dx,dy);
        let fissure=1.-grain.w;
        let lichen=smoothstep(0.56,0.82,weather_noise(p.xy*1.27+p.z*0.931)+0.137*face.z);
        let hue=mix(vec3f(1.11,1.103,1.083),vec3f(1.18,1.46,1.072),lichen);
        let tint=hue*(0.446+0.844*grain.z);
        a=Sampled(tint,1.-0.49*fissure,grain.xy*2.-1.,0.913,grain.w);
    }else if !is_glass && id!=2u && id!=12u {
        var st=uv;
        let info=SCANS[scan];
        let rate=info.w;
        let lod=0.5*log2(max(1.,area*rate*rate));
        if relief>0.0001 {
            let eye=projected(basis,-ray)/max(0.30,-dot(ray,face));
            st=surface_uv(scan,uv,dx,dy,det,eye*relief,lod);
        }
        // Filter height, colour and slope over the same projected area.
        // Ground and interior scans retain their own directional filtering.
        let albedo=textureSampleLevel(decal_map,detail_filter,st*rate,scan*2u,lod);
        let detail=textureSampleLevel(decal_map,detail_filter,st*rate,scan*2u+1u,lod);
        a=unpack_scan(albedo,detail,info.rgb);
        let nl=dot(face,flight.sun.xyz);
        if relief>0.0001 && nl>0. && a.height+0.54*nl<0.985 {
            let advance=projected(basis,flight.sun.xyz)*depth*0.54;
            let block=height_at(scan,st+advance,lod)-a.height-0.54*nl;
            occlusion=0.74*smoothstep(0.015,0.19,block)*relief/depth;
        }
    }
    let patina=weather_noise(p.xy*0.127+p.z*vec2f(-0.175,0.211));
    let shade_var=1.+(patina-0.5)*wear*0.43;
    let variation=select(0.39,select(0.91,0.53,painted || steel),id>=13u || id==6u);
    var tint=color*mix(vec3f(1.),a.tint,variation)*shade_var;
    var metal=metallic;
    var rough=roughness+(a.rough-0.66)*0.38;
    var wet=0.;
    var damp=0.;
    var contact=1.;
    let rim=(0.5-abs(local))*extent;
    let edge=max(0.,min(max(rim.x,rim.y),min(max(rim.x,rim.z),max(rim.y,rim.z))));
    // The green evacuation diffusers share the enamel sheet's bottom row.
    if yard && id==2u && s.color.g>2.*s.color.r && extent.x>2.*extent.z && abs(local.y)>0.475 {
        let label=vec2f(0.5+select(local.x,-local.x,local.y>0.),0.5-local.z);
        let uv=(vec2f(66.,194.)+label*vec2f(156.,60.))/256.;
        let lod=clamp(log2(max(1.,footprint*160./extent.x)),0.,4.);
        let print=textureSampleLevel(grain_maps,detail_filter,uv,15,lod).x;
        tint=mix(color,vec3f(0.971,1.,0.93),print);
    }
    if yard && scan==2u {
        // The 1x1 tail of the steel scan is (86,84), a large constant
        // slope. Restore a level average at every mip before lighting.
        a.slope+=vec2f(0.328,0.338);
    }
    if lacquer {
        let rain=yard_runoff(p,face,footprint);
        tint=color*(0.92+0.12*rain.x+0.08*patina-0.115*rain.y)*mix(vec3f(1.),a.tint,0.21);
        tint=pitted(tint,a,edge,rain,footprint,patina);
        rough=roughness+0.29*(rain.x-0.5)+0.15*rain.y+0.14*rain.z;
        a.slope=(a.slope+vec2f(0.046,0.066))*0.31;
        let tag=round(s.color.w);
        if id==0u && tag>=11. && tag<=14. && abs(local.y)>0.475 {
            tint=plate_print(s,tag,local,rain,footprint,color);
            rough=0.361+0.24*rain.y;
        }
        if face.z>0.85 && p.z>7. && p.z<7.045 {
            let paint=apron_field(p.xy);
            let flake=weather_noise(p.xy*15.3);
            let margin=1.-smoothstep(0.,0.029+footprint,edge+0.51*footprint);
            let abrasion=0.49*a.height+rain.x*0.25+0.26*flake+0.17*paint.b+0.143*margin;
            let voids=smoothstep(0.538,0.727,abrasion);
            let crumb=saturate(0.955-0.91*voids-0.75*rain.z-0.218*paint.a);
            let foundation=select(vec3f(0.282,0.289,0.297),vec3f(0.459,0.453,0.438),p.y>0. && p.y<41.);
            tint=mix(foundation,color,crumb)*(0.77+rain.x*0.207+0.093*flake);
            rough=0.58+0.24*voids;
            contact=1.-0.74*paint.g;
        }
    }
    if yard && id==7u {
        // Scuffed rubber blooms dusty grey, darkens under spray.
        let film=yard_runoff(p,face,footprint);
        let dust=smoothstep(0.31,0.66,film.x-0.143*film.y+0.162*face.z);
        tint=mix(tint,vec3f(0.243,0.241,0.219),dust*0.44);
        rough=0.657+0.16*dust+0.11*(a.rough-0.58);
        a.slope*=0.43;
    }
    if id==24u {
        // Sand fills low joints. Traffic scours the crowns clean while
        // sheltered joints along the long kerbs collect organic matter.
        let joint=saturate(0.94*(1.-a.ao)+0.62*(1.-a.tint.g)+0.47*(0.5-a.height));
        let margin=select(rim.x,rim.y,extent.x>extent.y);
        let shelter=1.-smoothstep(0.,0.17+0.29*patina,margin);
        let growth=shelter*smoothstep(0.46,0.96,patina+0.29*joint);
        let sand=mix(vec3f(0.88,0.85,0.79),vec3f(0.39,0.47,0.25),growth);
        let mineral=mix(vec3f(0.90,0.98,1.08),vec3f(1.09,1.,0.92),patina);
        tint=color*mix(mineral*mix(vec3f(1.),a.tint,0.69),sand,joint*0.77);
        a.ao=mix(a.ao,1.,0.47*joint);
        a.slope*=0.63-0.23*joint;
        rough=max(rough,0.76+0.15*joint);
    }
    if painted && abs(face.z)<0.6 && extent.z>0.38 {
        // Long, intermittent runs in the grain end in a wider splash
        // zone at the foot of the boards.
        let run=weather_noise(vec2f(dot(p.xy,vec2f(4.63,5.17)),p.z*0.442));
        let splash=1.-smoothstep(0.,0.13+0.34*run,(local.z+0.5)*extent.z);
        let stain=splash*(0.47+0.53*run)+0.31*smoothstep(0.68,0.92,run);
        tint*=1.-stain*vec3f(0.23,0.19,0.26)*wear;
        rough+=0.09*stain;
    }
    if id==19u {
        let fired=smoothstep(0.24,0.84,0.71*patina+0.29*a.tint.r);
        tint*=mix(vec3f(0.85,0.88,0.97),vec3f(1.14,1.21,1.02),fired);
        tint*=0.79+0.21*a.ao;
    }
    if yard && (id==3u || id==5u || id==10u) {
        let brushed=yard_runoff(p,face,footprint);
        let polish=saturate(0.53+0.69*(a.height-0.5)+0.73*(patina-0.5)+0.29*face.z);
        let corrosion=smoothstep(0.44,0.92,0.49*brushed.x+0.61*brushed.y+0.42*brushed.z-0.18*polish);
        let steel_color=mix(tint,vec3f(0.468,0.496,0.508),polish*0.23);
        tint=mix(steel_color,vec3f(0.346,0.198,0.113)*a.tint,corrosion);
        rough=clamp(roughness+0.32*(brushed.x-0.43)+0.32*corrosion-0.15*polish,0.194,0.914);
        a.slope*=0.34+0.412*corrosion;
        metal*=0.83-0.71*corrosion;
        // A wheel keeps a narrow bright crown polished along each rail.
        if id==10u && extent.x>100. && extent.y<0.24 && abs(p.z-7.)<0.06 {
            let taper=abs(local.y)*2.;
            let clean=1.-smoothstep(0.43,0.91,taper+0.21*(brushed.x-0.5));
            let oxide=vec3f(0.391,0.229,0.143)*mix(0.64,1.12,brushed.x);
            tint=mix(oxide,vec3f(0.662,0.666,0.654),0.84*clean);
            rough=mix(0.69,0.316+0.11*brushed.y,clean);
            metal=mix(0.22,0.83,clean);
            a.slope*=vec2f(1.-clean*0.91,1.-clean*0.29);
        }
    }
    if yard && steel {
        let rain=yard_runoff(p,face,footprint);
        let coat=ship_paint(color,a,rain,patina,edge,footprint,wear);
        tint=coat.tint;
        metal=coat.metal;
        rough=coat.rough;
        a.slope*=0.71;
    }else if steel || painted {
        let exposure=saturate(0.38*face.z+0.5+0.8*(patina-0.53));
        let abrasion=1.-smoothstep(0.,0.018+footprint,edge+0.4*footprint);
        let flakes=0.76*(1.-a.ao)+0.54*(1.-a.tint.b)+0.4*exposure+0.45*abrasion;
        let worn=smoothstep(0.77,1.08,flakes+wear*0.39);
        let bare=select(vec3f(0.35,0.18,0.085),vec3f(0.56,0.43,0.30),painted);
        tint=mix(tint,bare*a.tint,worn);
        metal*=1.-worn;
        rough=mix(rough,0.83,worn);
        if steel && !edit {
            // Oxide insulates bare metal. Only truly exposed alloy returns
            // the bright narrow lobe, especially in grazing skylight.
            let scale_rust=smoothstep(0.075,0.53,a.tint.r-a.tint.b);
            metal*=0.80-0.64*scale_rust;
            rough=max(rough,0.51+0.21*scale_rust+0.09*(1.-a.ao));
            a.slope*=0.58;
        }
    }
    if yard && id==14u {
        let rain=yard_runoff(p,face,footprint);
        tint=yard_brick(color,a,rain,patina,(0.5-local.z)*extent.z);
    }else if id==14u {
        let grout=smoothstep(0.22,0.49,a.tint.b-a.tint.r+0.43*(1.-a.ao));
        tint=mix(tint,vec3f(0.61,0.56,0.51)*a.tint,grout*0.79);
    }
    if yard && id==6u && abs(face.z)<0.6 {
        tint=cast_wall(p,face,local,extent,footprint,color,a,patina);
        a.slope*=0.58;
    }
    let apron=deck && yard;
    if apron {
        let surface=apron_finish(p.xy,color,a,id==6u,patina,footprint);
        tint=surface.pigment;
        rough=surface.rough;
        a.slope=surface.slope;
        wet=surface.wet;
        damp=surface.damp;
        contact=surface.ambient;
    }
    if id==6u || id==16u || id==24u {
        // Exposed aggregate is much smaller than the parent scan. Project
        // its slopes back with the inverse rotation instead of adding XY.
        let close=1.-smoothstep(0.002,0.012,footprint);
        if close>0. {
            let r=mat2x2f(1.38,1.18,-1.18,1.38);
            // A scaled rotation multiplies both the area and the trace
            // by the same squared length. Reuse the unrotated footprint.
            let lod=0.5*log2(max(1.,area*dot(r[0],r[0])));
            let grit=textureSampleLevel(decal_map,detail_filter,r*uv,7,lod);
            let aggregate=grit.w-0.5;
            a.slope+=transpose(r)*(grit.xy-0.5)*(close*0.78);
            tint*=1.+close*select(0.28,0.59,apron)*aggregate;
            rough+=close*0.25*(grit.z-0.6);
        }
        if !apron {rough=max(rough,0.79+0.12*(patina-0.5));}
        if face.z>0.93 && id==6u && min(extent.x,extent.y)>5. {
            let size=vec2f(6.14,4.52);
            let joint=(fract((p.xy+vec2f(0.71,0.83))/size+0.5)-0.5)*size;
            let chip=select(0.,smoothstep(0.44,0.82,1.-a.height),apron);
            let width=0.005+0.012*(1.-a.height)+0.021*chip*chip;
            let aa=max(footprint,0.002);
            let channel=(1.-smoothstep(vec2f(width-aa),vec2f(width+aa),abs(joint)))*min(1.,width/aa);
            tint*=1.-(0.43+0.29*chip)*max(channel.x,channel.y);
            a.slope-=sign(joint)*channel*0.51;
        }
    }
    if puddles && !apron {
        let pool=patina*0.49+weather_noise(p.xy*vec2f(0.33,0.72))*0.31+0.20*(1.-a.height);
        // Capillary staining extends outside the optically flat part.
        wet=smoothstep(0.606,0.704,pool);
        damp=smoothstep(0.48,0.64,pool);
    }else if exposure==SHORE && flight.water.y>0. && abs(p.z-mean_level())<0.8 && !sample_mode {
        let porous=select(0.52,0.94,painted || id==13u || id==6u);
        let film=film_at(p,select(porous,0.16,metallic>0.4),patina-a.height*0.19);
        wet=film.x;
        damp=film.y;
        if yard && abs(face.z)<0.74 {
            // Persistent staining above the moving wet meniscus. Salt
            // deposits sit above the algae, following vertical rust runs.
            let salt=yard_runoff(p,face,footprint);
            let line=p.z-mean_level()-0.156*(salt.x-0.5)-0.039*a.height-0.071*salt.y;
            let weed=1.-smoothstep(0.024,0.193,line);
            let crust=(1.-smoothstep(0.012,0.107,abs(line-0.147)))*salt.y;
            let tarnish=mix(vec3f(0.16,0.197,0.135),vec3f(0.39,0.328,0.164),salt.x);
            tint=mix(tint,tarnish,weed*(0.39+0.15*salt.y));
            tint=mix(tint,vec3f(0.67,0.636,0.502),crust*0.379);
            rough+=crust*0.36;
        }
    }
    let bump=select(0.88,1.22,organic || id==6u || id==16u)*strength*(1.-0.98*wet);
    let detail_n=from_slope(face,basis,a.slope*bump);
    // Normals facing away from the pilot should not become pinpricks of
    // sky. Fade perturbations close to the geometric horizon.
    let g=smoothstep(0.,0.35,-dot(face,ray));
    var n=normalize(mix(face,detail_n,0.24+0.76*g));
    if yard && is_glass {
        let window=yard_glass(s,n,local,footprint);
        n=window.n;
        rough+=0.24*window.dirt;
        tint=mix(tint,vec3f(0.447,0.487,0.452),0.53*window.dirt);
        tint*=0.69+0.41*window.age;
    }
    rough=clamp(mix(rough-0.14*damp,0.096,wet)+0.24*curvature,0.078,0.98);
    let variance=distant*smoothstep(0.43,0.61,rough)*(1.-saturate(metal*8.));
    rough+=max(0.,0.74-rough)*variance;
    let base=pigment(min(tint,vec3f(1.)))*(1.-damp*0.27)*(1.-wet*0.24);
    var gi=vec3f(0.48,0.56,0.70)+0.23*face.z;
    if !sample_mode {
        gi=surface_bounce(s,face,face,deck);
        if !apron {gi*=foot_light(p,face);}
    }
    gi*=(0.24+0.76*a.ao)*clamp(1.+0.26*(a.height-0.5),0.81,1.11);
    // Narrow members can straddle two dark volume cells while still
    // receiving fill from the floor. Bound that second bounce by the SH
    // irradiance and modulate it by cavity visibility.
    let ceiling=0.36*flight.ambient.rgb*vec3f(flight.skylight[0].x,flight.skylight[1].x,flight.skylight[2].x);
    let fill=ceiling*(0.78-0.26*face.z)*a.ao;
    gi+=max(fill-gi,vec3f(0.))*0.74;
    // Test the final relief normal. Translucent finishes and the shadow
    // inspector still need visibility on the side facing away from the sun.
    var sun=1.;
    if !sample_mode && (leaf || id==23u || is_glass || choices().y==5u || dot(n,flight.sun.xyz)>0.) {
        if deck {
            sun=deck_shadow(p);
        }else{
            sun=surface_shadow(p,face);
        }
    }
    if sun>0.02 {sun*=1.-occlusion;}
    if !sample_mode {gi+=electric(p+face*0.16);}
    gi*=contact;
    if yard && !deck {
        let outdoor=saturate(0.28+0.77*face.z);
        gi=gi*vec3f(1.09,1.13,1.16)+(0.021+0.038*outdoor)*flight.ambient.rgb;
    }
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(p,base,n,rough,gi,sun,abs(s.local.z)>2.99 || s.local.z>1.);
    }
    var lit=vec3f(0.);
    if leaf || id==23u {
        let light=dot(n,flight.sun.xyz);
        let transmission=saturate(-dot(ray,flight.sun.xyz));
        let wrap=saturate(light*0.68+0.39);
        let through=0.72*(1.-transmission)*(1.-transmission)*(1.-transmission)*saturate(-light)+0.12;
        lit=base*(gi+flight.key.rgb*(sun*(1.71*wrap+through)));
    }else if is_glass {
        let f=fresnel(dot(-ray,n),vec3f(0.045));
        let outward=reflect(ray,n);
        var reflection=radiance(p,outward,rough);
        if choices().z!=0u {
            // The broad probe sees the opaque frame. Return skylight lost
            // to self-occlusion on thin glazing, weighted by local exposure.
            let sky=textureSampleLevel(dome,linear_filter,outward,rough*3.).rgb;
            let open=smoothstep(0.06,0.42,gi.b+0.21*sun);
            let coverage=smoothstep(-0.34,0.23,outward.z)*open;
            reflection=mix(reflection,sky,0.63*coverage);
        }
        let interior=base*(gi+0.068)*1.31;
        let front=f+0.236*(1.-f);
        lit=mix(interior,reflection,front)+base*gi*0.36;
    }else{
        // The puddle has one air interface. Its specular reflection comes
        // from the planar pass, which also includes nearby occluders.
        let direct=flight.key.rgb*(sun*1.72*saturate(dot(n,flight.sun.xyz)));
        if puddles && wet>=0.985 {
            lit=base*(gi+direct);
        }else{
            // A broad reflection is easiest to see in shade. Keep the low
            // cutoff there and on metal. In bright diffuse light the last
            // percent of the lobe can use the local irradiance instead.
            let diffuse=dot(base*(direct+gi),vec3f(0.2126,0.7152,0.0722));
            let probe_min=0.001+0.009*smoothstep(0.02,0.155,diffuse)*(1.-metal);
            lit=shade_layer(p,n,-ray,base,rough,metal,0.,0.,gi,sun,probe_min);
        }
    }
    if puddles && wet>0.001 && !sample_mode {
        let mirror=planar_light(p,reflect(ray,n),true);
        let film=fresnel(dot(-ray,n),vec3f(0.0204));
        lit=mix(lit,mirror,film*wet);
    }
    if apron {lit*=mix(0.27+0.73*contact,1.,sun*0.57);}
    if id==12u || id==2u {lit+=base*(1.72*lamp_output(p));}
    if sample_mode {return output_light(lit);}
    if exposure==SHORE || exposure==CAUSTICS {lit+=base*reflected_web(p,face,px,py,d);}
    return output_light(mist(lit,ray,d));
}


// These entry points keep the finish constant without forking shading or
// giving up the inspector's live tint, wear and lighting edits.
fn fixed_finish(s:Surface,id:u32,exposure:u32)->vec4f{
    let edit=LIVE && flight.finish.w>=0. && id==flight.selected.x;
    let face=select(distant_normal(s),vec3f(0.,0.,1.),exposure==DECK);
    return regional(s,face,id,edit,false,exposure);
}
@fragment fn cement(s:Surface)->@location(0) vec4f{return fixed_finish(s,6u,DRY);}
@fragment fn timber(s:Surface)->@location(0) vec4f{return fixed_finish(s,13u,DRY);}
@fragment fn brick(s:Surface)->@location(0) vec4f{return fixed_finish(s,14u,DRY);}
@fragment fn oxidised(s:Surface)->@location(0) vec4f{return fixed_finish(s,15u,DRY);}
@fragment fn paving(s:Surface)->@location(0) vec4f{return fixed_finish(s,16u,DRY);}
@fragment fn setts(s:Surface)->@location(0) vec4f{return fixed_finish(s,24u,DRY);}
@fragment fn granite(s:Surface)->@location(0) vec4f{return fixed_finish(s,17u,DRY);}
@fragment fn tiles(s:Surface)->@location(0) vec4f{return fixed_finish(s,19u,DRY);}
@fragment fn cladding(s:Surface)->@location(0) vec4f{return fixed_finish(s,22u,DRY);}
@fragment fn glazing(s:Surface)->@location(0) vec4f{return fixed_finish(s,11u,DRY);}
@fragment fn bare_steel(s:Surface)->@location(0) vec4f{return fixed_finish(s,3u,DRY);}
@fragment fn enamel(s:Surface)->@location(0) vec4f{return fixed_finish(s,4u,DRY);}
@fragment fn zinc(s:Surface)->@location(0) vec4f{return fixed_finish(s,10u,DRY);}
@fragment fn rubber(s:Surface)->@location(0) vec4f{return fixed_finish(s,7u,DRY);}
@fragment fn beam(s:Surface)->@location(0) vec4f{return fixed_finish(s,13u,CAUSTICS);}
@fragment fn weatherboard(s:Surface)->@location(0) vec4f{return fixed_finish(s,22u,CAUSTICS);}
@fragment fn quay(s:Surface)->@location(0) vec4f{return fixed_finish(s,6u,SHORE);}
@fragment fn pier(s:Surface)->@location(0) vec4f{return fixed_finish(s,13u,SHORE);}
@fragment fn ironwork(s:Surface)->@location(0) vec4f{return fixed_finish(s,15u,SHORE);}
@fragment fn apron(s:Surface)->@location(0) vec4f{return fixed_finish(s,16u,SHORE);}
@fragment fn shore_granite(s:Surface)->@location(0) vec4f{return fixed_finish(s,17u,SHORE);}
@fragment fn boathouse(s:Surface)->@location(0) vec4f{return fixed_finish(s,22u,SHORE);}
@fragment fn landing(s:Surface)->@location(0) vec4f{return fixed_finish(s,24u,SHORE);}
@fragment fn level_cement(s:Surface)->@location(0) vec4f{return fixed_finish(s,6u,DECK);}
@fragment fn level_paving(s:Surface)->@location(0) vec4f{return fixed_finish(s,16u,DECK);}
@fragment fn level_timber(s:Surface)->@location(0) vec4f{return fixed_finish(s,13u,DECK);}

// A thin sheet in front of actual geometry. Ordinary sealed windows still
// use the opaque finish, as do the lower-resolution probe captures. Source
// alpha encodes Fresnel loss plus extinction on the path through the glass.
fn pane(s:Surface,inside:bool)->vec4f{
    let edit=LIVE && flight.finish.w>=0. && flight.selected.x==11u;
    let tint=linear_rgb(select(s.color.rgb,flight.finish.rgb,edit));
    let delta=s.point-flight.eye_showcase.xyz;
    let ray=normalize(delta);
    var n=normalize(s.normal)*select(1.,-1.,inside);
    let yard=place_id()==1. && !edit;
    var dirt=0.;
    var density=select(0.195,0.11,inside);
    var rough=select(flight.palette[11].x,flight.finish.w,edit);
    if yard {
        let local=s.local-vec3f(0.,0.,select(0.,2.,s.local.z>1.));
        let span=pixel_span(dpdx(s.point),dpdy(s.point));
        let window=yard_glass(s,n,local,span);
        n=window.n;
        dirt=window.dirt;
        density=0.058+0.29*dirt+0.081*window.age;
        rough=0.085+0.269*dirt;
    }
    let cos_i=saturate(dot(-ray,n));
    let fres=fresnel(cos_i,vec3f(0.042)).x;
    let absorption=density/max(0.51,cos_i);
    let alpha=fres+(1.-fres)*absorption;
    let r=reflect(ray,n);
    let sky=textureSampleLevel(dome,linear_filter,r,rough*3.).rgb;
    let light=mix(radiance(s.point,r,rough),sky,0.44*smoothstep(-0.4,0.6,r.z));
    let residue=mix(tint,vec3f(0.224,0.205,0.159),0.73*dirt);
    let haze=residue*(0.14*flight.ambient.rgb+bounce(s.point+0.12*n,n));
    let color=mix(haze,light,fres/alpha);
    return vec4f(mist(color,ray,length(delta)),alpha);
}
@fragment fn inside_pane(s:Surface)->@location(0) vec4f{return pane(s,true);}
@fragment fn outside_pane(s:Surface)->@location(0) vec4f{return pane(s,false);}
