// Nominal scale in repeats per metre and average diffuse for tint preservation.
// Two slices per entry. Interior maps follow the twelve outdoor finishes.
const SCANS=array<vec4f,15>(
    vec4f(0.39,0.31,0.24,0.56),vec4f(0.65,0.57,0.47,0.61),
    vec4f(0.69,0.57,0.37,0.64),vec4f(0.36,0.36,0.35,0.35),
    vec4f(0.54,0.45,0.35,0.17),vec4f(0.60,0.52,0.37,0.92),
    vec4f(0.68,0.57,0.45,0.42),vec4f(0.61,0.51,0.37,0.48),
    vec4f(0.42,0.35,0.22,0.52),vec4f(0.495,0.488,0.481,0.15625),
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

// Ground atlas in surfaces/ground.rs. Remove the resolved slope energy
// after filtering. The remaining variance broadens the specular lobe.
fn ground_detail(t:vec4f)->vec4f{
    let slope=t.xy*2.-1.;
    return vec4f(slope,sqrt(max(0.04,t.z-0.42*dot(slope,slope))),t.w-0.5);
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

// Deep mortar, split stone and overlapping tiles need a second height
// intersection and a horizon test. Fine grain retains the displacement,
// slope, AO and angular fade without following the ray into a second grain.
fn deep_relief(k:u32)->bool{
    return k==1u || k==4u || k==6u || k==9u;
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
    if !deep_relief(k) || travel<0.16 {return st+shift*h;}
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
    let a=textureSampleLevel(ground_light,linear_filter,vec2f(uv.x,(1.+uv.y)*1026./f32(textureDimensions(ground_light).y)),0.);
    let height=dot(a.xy,vec2f(256.,1.))*(64./257.)/max(a.z,0.001)-4.;
    let gap=height-p.z;
    let core=a.z*(1.22-0.22*a.z);
    let shade=core*smoothstep(-0.16,-0.025,gap)*(1.-smoothstep(0.,0.63,gap));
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

// The main promenade has 38 bays between the end piles. Stagger the
// boards in whole joist pitches. Each board gets one of the 13 individual
// strips in the timber scan, independent end grain and a pair of fixings.
// Derivatives come from the continuous deck, never a jump between strips.
fn jetty_board(p:vec2f,dx:vec2f,dy:vec2f,foot:f32)->Sampled {
    let pitch=vec2f((172.-0.44)/(38.*8.),3.91/22.);
    let grid=(p+vec2f(85.78,1.955))/pitch;
    let row=floor(grid.y);
    let offset=hash(vec2f(row,0.371));
    let span=5.+floor(5.*offset);
    let start=grid.x+floor(fract(27.17*offset)*span);
    let board=start/span;
    let seed=hash(vec2f(floor(board),row));
    let flip=select(1.,-1.,seed>0.5);
    let st=fract(vec2f(board,grid.y))-0.5;
    let strip=floor(fract(seed*9.39)*13.);
    let uv=vec2f(st.x*flip+fract(seed*17.53),(strip+0.78*st.y)/13.);
    let size=pitch*vec2f(span,1.);
    let rate=vec2f(1.,0.78/13.)/size;
    let area=relief_area(dx*rate,dy*rate,(dx.x*dy.y-dx.y*dy.x)*rate.x*rate.y);
    let lod=0.5*log2(max(1.,area));
    let a=textureSampleLevel(decal_map,detail_filter,uv,0,lod);
    let b=textureSampleLevel(decal_map,detail_filter,uv,1,lod);
    let wood=unpack_scan(a,b,SCANS[0].rgb);
    let edge=(0.5-abs(st))*size;
    let aa=max(vec2f(0.0004),sqrt(dx*dx+dy*dy));
    let slot=vec2f(0.002,0.0032);
    let gap=saturate((slot-edge)/aa+0.5)*min(vec2f(1.),2.*slot/aa);
    let shoulder=saturate((slot+0.003-edge)/aa+0.5)*min(vec2f(1.),0.011/aa);
    let seam=max(gap.x,gap.y);
    let fade=1.-smoothstep(0.022,0.17,foot);
    let nail=vec2f((fract(grid.x+0.5)-0.5)*pitch.x,edge.y-0.032);
    let screw=1.-smoothstep(0.002,0.006+foot,length(nail));
    let fastener=screw*min(1.,0.008/max(0.001,foot))*fade;
    let silver=vec3f(1.05,1.04,1.02)+vec3f(-0.15,-0.05,0.10)*(seed-0.5);
    let tone=mix(vec3f(1.),wood.tint*silver*(0.89+0.20*seed),fade);
    let tint=tone*(1.-0.55*seam-0.46*fastener);
    let bevel=0.25*shoulder*sign(st)*vec2f(1.,-1.);
    let slope=wood.slope*vec2f(flip,1.)*fade*0.68+bevel;
    return Sampled(tint,mix(1.,wood.ao,fade)*(1.-0.56*seam),slope,
        mix(0.69,wood.rough,fade)+0.08*seam-0.18*fastener,0.5-0.31*seam);
}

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
    let puddles=(id==16u || id==6u) && (deck || (wet_deck() && abs(p.z-flight.water.w)<0.17 && face.z>0.85));
    let organic=leaf || id==17u || id==23u;
    let scan=array<u32,26>(7,7,7,2,7,2,10,3,10,7,2,10,7,0,1,2,3,4,5,6,7,8,0,5,9,10)[id];
    // Use physical dimensions for repeated construction modules. World space
    // ties masonry courses, paving and rain stains together across panels.
    let patina=weather_noise(p.xy*0.127+p.z*vec2f(-0.175,0.211));
    var planar=painted_surface(p,face);
    if id==16u {
        // A continuous low-frequency displacement bends the crack network
        // across the quay. Keep the aggregate in real world coordinates.
        planar+=vec2f(0.73,-0.51)*(patina-0.5)+0.183*sin(planar.yx*vec2f(0.539,0.71));
    }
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
        // Long, shallow deflections carry the bond across the bends. The
        // changes in pitch are small enough to preserve a dressed kerb.
        planar+=vec2f(0.133,0.097)*sin(planar.yx*vec2f(0.33,0.48)+planar*0.135);
        planar+=vec2f(0.12,-0.108)*(weather_noise(planar*0.207)-0.5);
    }
    if steel {
        let t=weather_noise(planar*0.14);
        planar=mat2x2f(0.77,0.09,-0.09,0.77)*planar+vec2f(0.45*t,t);
    }
    if organic {planar+=vec2f(p.z,p.x)*0.32;}
    // Chart 13 stores metres from the baler's axis. Wrap the stems in
    // ten whole repeats. The end grain follows the rolled windrow,
    // one revolution every twelve centimetres, from either side.
    let cloth=place_id()==2. && id==20u && s.local.z< -1.;
    let bale=place_id()==2. && id==23u && s.local.z< -1.;
    var winding=0.;
    var cut=0.;
    var chaff=vec2f(0.);
    var gap=0.;
    var core=0.;
    var uv=select(planar,s.local.xy,bark || cloth)*scale;
    if bale {
        let r=length(s.local.xy);
        let turns=atan2(s.local.y,s.local.x+1e-6)*0.15915494;
        let axial=s.local.z+select(2.,4.,s.local.z< -3.);
        let wobble=weather_noise(s.local.xy*15.3+axial*7.9)-0.5;
        let seam=weather_noise(s.local.xy*39.4-axial*14.1)-0.5;
        cut=smoothstep(0.547,0.641,abs(axial));
        core=1.-smoothstep(0.095,0.43,r);
        winding=r/0.12-turns+wobble*0.28+seam*0.089;
        // Continue through the pressed shoulder without splitting a
        // triangle at the join between the barrel and the end grain.
        let across=axial+sign(axial)*cut*(0.707-r)+wobble*0.016+seam*0.005;
        uv=vec2f(turns*10.+seam*0.045,across*2.85);
        gap=0.69*wobble+0.31*seam;
        chaff=vec2f(3.6*s.local.x-1.6*s.local.y+1.86*axial+0.21*wobble,3.8*s.local.y+2.32*s.local.x-2.37*axial+0.074*seam);
    }
    var dx=dpdx(uv);
    var dy=dpdy(uv);
    let cross_x=dpdx(chaff);
    let cross_y=dpdy(chaff);
    if bale {
        // The branch cut of atan2 is not a change of mip level.
        dx.x-=10.*round(dx.x/10.);
        dy.x-=10.*round(dy.x/10.);
    }
    let det=dx.x*dy.y-dx.y*dy.x;
    let area=relief_area(dx,dy,det);
    let nx=dpdx(face);
    let ny=dpdy(face);
    let curvature=min(1.,2.5*sqrt(dot(nx,nx)+dot(ny,ny)));
    var occlusion=0.;
    var basis=ReliefFrame(vec3f(scale,0.,0.),vec3f(0.,scale,0.));
    if !deck {basis=relief_frame(face,dx,dy,px,py);}
    let depth=RELIEF_M[scan]*strength;
    let relief=depth*(1.-smoothstep(0.52,2.4,footprint/max(depth,0.00001)))*(1.-smoothstep(6.,16.,d));
    var a=Sampled(vec3f(1.),1.,vec2f(0.),roughness,0.5);
    if deck && id==13u {
        a=jetty_board(offset.xy,dx,dy,footprint);
    }else if cloth {
        // Warp and weft stay attached as the cloth moves. Attenuate each
        // independently as the corresponding thread becomes subpixel.
        let rate=vec2f(572.,494.);
        let span=sqrt(dx*dx+dy*dy)*rate;
        let thread=sin(uv*rate*6.2831853)*(1.-smoothstep(vec2f(0.17),vec2f(0.49),span));
        let slub=weather_noise(uv*vec2f(23.,117.))-0.5;
        a=Sampled(vec3f(1.+0.056*slub+0.022*thread.x*thread.y),1.,thread*0.095,0.87,0.5);
    }else if bale {
        let straw=ground_detail(textureSampleGrad(grain_maps,detail_filter,uv,19,dx,dy));
        let loose=ground_detail(textureSampleGrad(grain_maps,detail_filter,chaff,19,cross_x,cross_y));
        let roll=abs(fract(winding+0.5)-0.5);
        let groove=cut*(1.-smoothstep(0.004,0.125,roll))*(1.-smoothstep(0.009,0.054,footprint));
        let share=clamp(0.217+0.473*core+0.38*gap,0.08,0.89);
        let stems=mix(straw.w,loose.w,share)+0.163*gap;
        let hue=vec3f(0.957,0.986,1.04)+stems*vec3f(1.05,1.42,1.76)+0.058*cut;
        a=Sampled(hue*(1.-0.115*groove),1.-0.12*groove,straw.xy*0.58+loose.xy*0.26,straw.z,0.5);
    }else if bark {
        let grain=textureSampleGrad(grain_maps,detail_filter,uv,11,dx,dy);
        let fissure=1.-grain.w;
        let lichen=smoothstep(0.56,0.82,weather_noise(p.xy*1.27+p.z*0.931)+0.137*face.z);
        let hue=mix(vec3f(1.11,1.103,1.083),vec3f(1.18,1.46,1.072),lichen);
        var tint=hue*(0.446+0.844*grain.z);
        var slope=grain.xy*2.-1.;
        if place_id()==2. && color.r>0.497 && color.b>0.403 {
            // Silvery peeling bands and interrupted horizontal lenticels
            // wrap the trunk. Keep their height in metres across forks.
            let band=vec2f((p.x+p.y*0.68)*2.1,(p.z+0.018*grain.z)*8.7);
            let flecks=weather_noise(band*vec2f(4.4,6.45));
            let marks=weather_noise(band)+0.24*(flecks-0.5)+0.117*grain.z;
            let flakes=smoothstep(0.804,0.971,marks)*(1.-smoothstep(0.014,0.086,footprint));
            let slits=smoothstep(0.739,0.92,flecks)*(1.-smoothstep(0.004,0.021,footprint));
            tint=mix(vec3f(0.918+0.37*grain.z),tint,0.247)*(1.-0.652*flakes-0.304*slits);
            slope*=0.29+flakes+0.38*slits;
        }
        a=Sampled(tint,1.-0.49*fissure,slope,0.913,grain.w);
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
        if deep_relief(scan) && relief>0.0001 && nl>0. && a.height+0.54*nl<0.985 {
            let advance=projected(basis,flight.sun.xyz)*depth*0.54;
            let block=height_at(scan,st+advance,lod)-a.height-0.54*nl;
            occlusion=0.74*smoothstep(0.015,0.19,block)*relief/depth;
        }
    }
    let shade_var=1.+(patina-0.5)*wear*0.43;
    let variation=select(0.39,select(0.91,0.53,painted || steel),id>=13u || id==6u);
    var tint=color*mix(vec3f(1.),a.tint,variation)*shade_var;
    var metal=metallic;
    var rough=roughness+(a.rough-0.66)*0.38;
    var wet=0.;
    var damp=0.;
    let rim=(0.5-abs(local))*extent;
    let edge=max(0.,min(max(rim.x,rim.y),min(max(rim.x,rim.z),max(rim.y,rim.z))));
    if id==24u {
        // Sand fills low joints. Traffic scours the crowns clean while
        // sheltered joints along the long kerbs collect organic matter.
        let joint=1.-smoothstep(0.20,0.505,a.height);
        let margin=select(rim.x,rim.y,extent.x>extent.y);
        let shelter=1.-smoothstep(0.,0.17+0.34*patina,margin);
        let weather=weather_noise(planar*vec2f(0.89,1.47));
        let growth=shelter*smoothstep(0.33,0.92,0.68*weather+0.32*patina+0.31*joint);
        let wheel=abs(abs(offset.y+0.15*(patina-0.5))-0.725);
        let lane=face.z>0.96 && abs(extent.y-3.858)<0.001;
        let traffic=select(0.,(1.-smoothstep(0.077,0.368+footprint,wheel))*(1.-joint),lane);
        let mineral=mix(vec3f(0.88,0.959,1.052),vec3f(1.094,1.027,0.958),0.7*patina+0.3*weather);
        tint=color*mineral*mix(vec3f(1.),a.tint,0.87)*(1.-0.091*traffic);
        tint=mix(tint,vec3f(0.245,0.287,0.162)*a.tint.g,growth*(0.26+0.54*joint));
        a.slope*=0.88-0.21*traffic;
        rough=0.717+0.163*joint-0.155*traffic+0.12*(weather-0.5);
        if place_id()==3. && face.z>0.95 {
            // The gutter is recessed 22 mm. Water lingers between the
            // low stones and drains towards it from the cambered street.
            let gutter=abs(extent.y-0.364)<0.001;
            let fall=select(0.19,smoothstep(0.79,1.93,abs(offset.y)),lane);
            let catchment=select(0.49*fall,0.711,gutter);
            let moisture=smoothstep(0.467,0.848,catchment+0.28*weather+0.19*patina+0.126*joint);
            damp=moisture;
            wet=moisture*moisture*(0.269+0.41*joint);
        }
    }
    if id==19u {
        let fired=smoothstep(0.24,0.84,0.71*patina+0.29*a.tint.r);
        tint*=mix(vec3f(0.85,0.88,0.97),vec3f(1.14,1.21,1.02),fired);
        tint*=0.79+0.21*a.ao;
    }
    if steel || painted {
        // Water follows gravity across folds. Collect dirt at the skirting,
        // chips on exposed arrises and intermittent trails below the lip.
        let wall=(1.-abs(face.z))*smoothstep(0.17,0.63,extent.z);
        let foot=max(0.,offset.z+0.5*extent.z);
        let head=max(0.,0.5*extent.z-offset.z);
        let u=dot(p.xy,vec2f(0.823,1.174));
        let run=weather_noise(vec2f(u*5.42+0.24*patina,p.z*0.582));
        let edge_aa=1.-smoothstep(0.005,0.082,footprint);
        let splash=wall*(1.-smoothstep(0.,0.109+0.411*run,foot));
        let streak=wall*smoothstep(0.52,0.82,run)*(1.-smoothstep(0.,0.26+2.03*run,head));
        let edge_wear=(1.-smoothstep(0.,0.024+footprint,edge))*edge_aa;
        let chips=0.79*(1.-a.ao)+0.43*(1.-a.tint.b);
        let age=0.65*patina+0.35*run;
        if steel {
            let oxide=smoothstep(0.068,0.61,a.tint.r-a.tint.b);
            let scar=0.42*edge_wear+0.41*splash+0.34*streak+0.271*oxide;
            let damage=chips*0.49+0.627*age+scar+0.43*wear;
            let worn=smoothstep(1.092,1.337,damage);
            // A sealed marine enamel, an exposed primer and porous rust.
            // Suppress the rusty hue of the scan under the intact paint.
            let chalk=0.82+0.156*a.tint.g+0.069*(1.-age);
            let skin=color*chalk*shade_var;
            let bleed=smoothstep(0.908,1.217,damage)*0.47;
            let primer=mix(skin,vec3f(0.417,0.254,0.149)*a.tint,bleed);
            let scale=mix(vec3f(0.514,0.274,0.131),vec3f(0.293,0.149,0.082),age);
            tint=mix(primer,scale*a.tint,worn)*(1.-0.192*splash-0.119*streak);
            // Paint, primer and iron oxide are all dielectric.
            metal=0.;
            rough=mix(0.463+0.19*age,0.87,worn)+0.07*(1.-a.ao);
            a.slope*=0.35+0.476*worn;
        }else{
            let dry=0.44*age+0.291*max(0.,face.z)+wear*0.284;
            let worn=smoothstep(0.81,1.07,chips+dry+edge_wear*0.426+splash*0.29);
            let wood=mix(vec3f(0.381,0.294,0.19),vec3f(0.614,0.563,0.467),patina);
            tint=mix(tint,wood*a.tint,worn);
            tint*=1.-(splash+streak*0.51)*vec3f(0.249,0.205,0.272);
            rough=mix(rough,0.829,worn)+0.077*splash;
        }
        if edit {
            rough=roughness+(a.rough-0.66)*0.38;
            metal=metallic;
        }
    }
    if id==14u {
        let grout=smoothstep(0.22,0.49,a.tint.b-a.tint.r+0.43*(1.-a.ao));
        tint=mix(tint,vec3f(0.61,0.56,0.51)*a.tint,grout*0.79);
    }
    if id==6u || id==16u || id==24u {
        let minimum=0.79+0.12*(patina-0.5);
        let close=1.-smoothstep(0.002,0.012,footprint);
        if close>0. && id==24u {
            let r=mat2x2f(1.38,1.18,-1.18,1.38);
            let lod=0.5*log2(max(1.,area*dot(r[0],r[0])));
            let grit=textureSampleLevel(decal_map,detail_filter,r*uv,7,lod);
            a.slope+=transpose(r)*(grit.xy-0.5)*(close*0.78);
            tint*=1.+close*0.28*(grit.w-0.5);
            rough+=close*0.25*(grit.z-0.6);
        }
        if id!=24u {rough=max(rough,minimum);}
        if close>0. && id!=24u {
            // Rotate the small aggregate away from the underlying scan.
            // One filtered lookup for either material, also on wet decks.
            let r=mat2x2f(0.8,0.6,-0.6,0.8);
            let rate=select(2.42,3.31,id==6u);
            let layer=select(15,16,id==6u);
            let texels=f32(textureDimensions(grain_maps).x)/f32(textureDimensions(decal_map).x);
            // The very fine stones on asphalt can cross a pixel in one roll.
            // Filter a 1.4× wider footprint and retain their normal variance.
            let width=select(1.,1.4,id==16u);
            let area_scale=rate*texels*width;
            let lod=0.5*log2(max(1.,area*area_scale*area_scale));
            let grain_uv=select(uv,painted_surface(p,face)*scale,id==16u);
            let grit=ground_detail(textureSampleLevel(grain_maps,detail_filter,r*grain_uv*rate,layer,lod));
            // OpenGL slopes have inverted V on both sides of the rotation.
            a.slope+=r*grit.xy*(close*0.84);
            tint*=1.+close*0.61*grit.w;
            rough=mix(rough,grit.z,close*0.58);
        }
        // The kart track is laid in overlapping runs along local X. The
        // worn line follows the bend, with loose stone at the margins.
        if id==16u && place_id()==2. && face.z>0.93 {
            let track=abs(offset.y+0.67*(patina-0.5));
            let rub=1.-smoothstep(0.13,0.64+footprint,abs(track-0.68));
            let weight=rub*wear*(0.52+0.73*patina)*(1.-smoothstep(0.09,0.43,footprint));
            a.slope*=1.-0.38*weight;
            tint*=1.-0.21*weight;
            rough-=0.16*weight;
        }
        if face.z>0.93 && id==6u && min(extent.x,extent.y)>5. {
            let size=vec2f(6.14,4.52);
            let joint=(fract((p.xy+vec2f(0.71,0.83))/size+0.5)-0.5)*size;
            let width=0.005+0.012*(1.-a.height);
            let aa=max(footprint,0.002);
            let channel=(1.-smoothstep(vec2f(width-aa),vec2f(width+aa),abs(joint)))*min(1.,width/aa);
            // Porous edges retain a wider stain than the expansion gap.
            let margin=min(abs(joint.x),abs(joint.y));
            let stain=1.-smoothstep(0.,0.046+0.15*patina,margin+0.5*aa);
            tint*=1.-0.43*max(channel.x,channel.y)-stain*wear*vec3f(0.17,0.20,0.24);
            rough+=0.08*stain*wear;
            a.slope-=sign(joint)*channel*0.51;
        }
    }
    if puddles {
        let pool=patina*0.49+weather_noise(p.xy*vec2f(0.33,0.72))*0.31+0.20*(1.-a.height);
        // Capillary staining extends outside the optically flat part.
        wet=smoothstep(0.606,0.704,pool);
        damp=smoothstep(0.48,0.64,pool);
    }else if exposure==SHORE && flight.water.y>0. && abs(p.z-mean_level())<0.8 && !sample_mode {
        let porous=select(0.52,0.94,painted || id==13u || id==6u);
        let film=film_at(p,select(porous,0.16,metallic>0.4),patina-a.height*0.19);
        wet=max(wet,film.x);
        damp=max(damp,film.y);
        // Capillary staining follows individual planks and the grain of
        // the jetty piles. Gloss follows the shorter-lived wet front.
        if id==13u && place_id()==3. && p.z<mean_level()+0.4 {
            let streak=weather_noise(p.xy*15.3+vec2f(2.84,-1.23)*p.z);
            let band=0.107+0.12*streak+0.09*(a.height-0.44)+0.05*(patina-0.5);
            let exposure_height=p.z-mean_level()-0.028*wet;
            let stain=1.-smoothstep(band-0.046,band+0.042,exposure_height);
            tint*=mix(vec3f(1.),vec3f(0.674,0.758,0.604)+0.21*(streak-0.5),stain);
            damp=max(damp,stain*0.83);
        }
    }
    let bump=select(0.88,1.22,organic || id==6u || id==16u)*strength*(1.-0.98*wet);
    let detail_n=from_slope(face,basis,a.slope*bump);
    // Normals facing away from the pilot should not become pinpricks of
    // sky. Fade perturbations close to the geometric horizon.
    let g=smoothstep(0.,0.35,-dot(face,ray));
    let n=normalize(mix(face,detail_n,0.24+0.76*g));
    rough=clamp(mix(rough-0.14*damp,0.096,wet)+0.24*curvature,0.078,0.98);
    let variance=distant*smoothstep(0.405,0.596,rough)*(1.-saturate(metal*8.));
    rough+=max(0.,0.74-rough)*variance;
    let base=pigment(min(tint,vec3f(1.)))*(1.-damp*0.27)*(1.-wet*0.24);
    var gi=vec3f(0.48,0.56,0.70)+0.23*face.z;
    var access=1.;
    if !sample_mode {
        let contact=foot_light(p,face);
        access=contact.g;
        gi=surface_bounce(s,face,n,deck)*contact;
    }
    gi*=(0.24+0.76*a.ao)*clamp(1.+0.26*(a.height-0.5),0.81,1.11);
    // Narrow members can straddle two dark volume cells while still
    // receiving fill from the floor. Bound that second bounce by the SH
    // irradiance and modulate it by cavity visibility.
    let ceiling=0.36*flight.ambient.rgb*vec3f(flight.skylight[0].x,flight.skylight[1].x,flight.skylight[2].x);
    // Reflected skylight cannot bypass a contact at the base of a prop.
    let fill=ceiling*(0.83-0.24*face.z)*(a.ao*access);
    gi+=max(fill-gi,vec3f(0.))*0.74;
    // Test the final relief normal. Translucent finishes and the shadow
    // inspector still need visibility on the side facing away from the sun.
    var sun=1.;
    if !sample_mode && (leaf || cloth || id==23u || is_glass || choices().y==5u || dot(n,flight.sun.xyz)>0.) {
        if deck {
            sun=deck_shadow(p);
        }else if cloth {
            let side=select(-face,face,dot(face,flight.sun.xyz)>0.);
            sun=surface_shadow(p+side*0.023,side);
        }else{
            sun=surface_shadow(p,face);
        }
    }
    if sun>0.02 {sun*=1.-occlusion;}
    if !sample_mode {gi+=electric(p+face*0.16);}
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(p,base,n,rough,gi,sun,abs(s.local.z)>2.99 || s.local.z>1.);
    }
    var lit=vec3f(0.);
    if cloth {
        let cosine=dot(n,flight.sun.xyz);
        let back=saturate(-cosine)*(0.24+0.22*saturate(dot(ray,flight.sun.xyz)));
        let wrap=saturate(0.84*cosine+0.16);
        let fuzz=1.-saturate(-dot(ray,n));
        lit=base*(gi+flight.key.rgb*(sun*(1.61*wrap+back)))+0.112*fuzz*fuzz*gi;
    }else if leaf || id==23u {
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
            reflection=airframe_reflection(p,outward,rough,reflection);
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
            lit=shade_layer(p,n,-ray,base,rough,metal,0.,0.,gi,sun,access*(0.24+0.76*a.ao),id==3u || id==5u || id==10u);
        }
    }
    if puddles && wet>0.001 && !sample_mode {
        let mirror=planar_light(p,reflect(ray,n),true,4.7);
        let film=fresnel(dot(-ray,n),vec3f(0.0204));
        lit=mix(lit,mirror*access,film*wet);
    }
    if id==12u || id==2u {lit+=base*(1.72*abs(flight.ambient.w));}
    if sample_mode {return output_light(lit);}
    if exposure==SHORE || exposure==CAUSTICS {lit+=base*reflected_web(p,face,px,py,d);}
    return output_light(mist(lit,ray,d,s.clip.xy));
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
    let n=normalize(s.normal)*select(1.,-1.,inside);
    let cos_i=saturate(dot(-ray,n));
    let rough=select(flight.palette[11].x,flight.finish.w,edit);
    let fres=fresnel(cos_i,vec3f(0.042)).x;
    let absorption=select(0.195,0.11,inside)/max(0.51,cos_i);
    let alpha=fres+(1.-fres)*absorption;
    let r=reflect(ray,n);
    let sky=textureSampleLevel(dome,linear_filter,r,rough*3.).rgb;
    let light=mix(radiance(s.point,r,rough),sky,0.44*smoothstep(-0.4,0.6,r.z));
    let haze=tint*(0.14*flight.ambient.rgb+bounce(s.point+0.12*n,n));
    let color=mix(haze,airframe_reflection(s.point,r,rough,light),fres/alpha);
    return vec4f(mist(color,ray,length(delta),s.clip.xy),alpha);
}
@fragment fn inside_pane(s:Surface)->@location(0) vec4f{return pane(s,true);}
@fragment fn outside_pane(s:Surface)->@location(0) vec4f{return pane(s,false);}
