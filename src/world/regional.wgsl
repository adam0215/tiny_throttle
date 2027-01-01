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
    // The trace bounds the longest axis. Once the whole footprint
    // fits in a texel the anisotropic walk resolves to the same base tap.
    let size=f32(textureDimensions(decal_map).x)*info.w;
    if (dot(dx,dx)+dot(dy,dy))*size*size<1. {
        let a=textureSampleLevel(decal_map,detail_filter,uv,k*2u,0.);
        let b=textureSampleLevel(decal_map,detail_filter,uv,k*2u+1u,0.);
        return unpack_scan(a,b,info.rgb);
    }
    let a=textureSampleGrad(decal_map,detail_filter,uv,k*2u,dx*info.w,dy*info.w);
    let b=textureSampleGrad(decal_map,detail_filter,uv,k*2u+1u,dx*info.w,dy*info.w);
    return unpack_scan(a,b,info.rgb);
}

// Polished stock has little relief. Filter its colour and roughness
// together over the pixel area, avoiding independent anisotropic walks.
fn planed_scan(k:u32,st:vec2f,x:vec2f,y:vec2f)->Sampled{
    let info=SCANS[k];
    let det=x.x*y.y-x.y*y.x;
    let lod=0.5*log2(max(1.,relief_area(x,y,det)*info.w*info.w));
    let a=textureSampleLevel(decal_map,detail_filter,st*info.w,k*2u,lod);
    let b=textureSampleLevel(decal_map,detail_filter,st*info.w,k*2u+1u,lod);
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
    let a=textureSampleLevel(ground_light,linear_filter,vec2f(uv.x,(1.+uv.y)*(1026./f32(textureDimensions(ground_light).y))),0.);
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

// Last 1024 rows of the chart atlas. Bilinear interpolation of signed
// distances preserves the location of a thin contact through a bank.
fn apron_field(p:vec2f)->vec4f {
    let xy=(p+vec2f(136.,76.))*8.;
    let dims=vec2f(textureDimensions(charts));
    let st=(xy+vec2f(0.,dims.y-1024.))/dims;
    let field=textureSampleLevel(charts,linear_filter,st,0.);
    let edge=min(xy,vec2f(2048.,1024.)-xy);
    let coverage=smoothstep(0.5,12.,min(edge.x,edge.y));
    return mix(vec4f(1.,0.,0.,0.),field,coverage);
}

// Finishes 11..14 select the rows of the plate sheet. Mirroring the back
// keeps the enamel legible on either face of a free-standing sign.
fn plate_print(s:Surface,tag:f32,local:vec3f,rain:vec3f,span:f32,color:vec3f)->vec3f {
    let uv=vec2f(0.5+select(local.x,-local.x,local.y>0.),0.5-local.z);
    var size=vec2f(256.,64.);
    var origin=vec2f(0.,(tag-11.)*64.);
    if tag==13. {
        size.x=84.;
        origin.x=84.*(step(0.,s.point.x)+step(26.,s.point.x));
    }
    if tag==14. {size.x=64.;}
    let density=size/s.size.xz;
    let lod=log2(max(1.,span*max(density.x,density.y)));
    let st=(origin+2.+uv*(size-4.))/256.;
    let ink=textureSampleLevel(grain_maps,detail_filter,st,PLATES,min(2.5,lod));
    let ivory=vec3f(0.896,0.876,0.774);
    let dark=vec3f(0.081,0.091,0.078);
    let lettering=select(ivory,dark,tag==12. || tag==14.);
    let accent=select(dark,vec3f(0.982,0.668,0.115),tag==14.);
    let faded=1.-0.29*rain.z-0.18*rain.y;
    let strength=faded*(1.-smoothstep(3.,5.5,lod));
    let sign=mix(color,accent,ink.y*strength);
    let printed=mix(sign,lettering,max(ink.x,0.84*ink.z)*strength);
    return mix(printed,vec3f(0.395,0.299,0.225),ink.w)*(0.862+0.19*rain.x);
}

fn regional(s:Surface,face:vec3f,id:u32,edit:bool,sample_mode:bool,exposure:u32)->vec4f{
    let deck=exposure==DECK;
    // Only timber shares a finish with the bark chart. Keep garden
    // shading out of the other specialised interior pipelines.
    let bough=!deck && id==13u && s.local.z< -1.;
    if place_id()==4. && !sample_mode && !edit && id!=11u && id!=18u && id!=25u && !bough {
        return interior(s,face,id,deck);
    }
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
    let local=s.local;
    let extent=s.size;
    let offset=local*extent;
    let color=select(s.color.rgb,flight.finish.rgb,edit);
    let roughness=select(flight.palette[id].x,flight.finish.w,edit);
    let wear=select(0.54,flight.texture.w,edit);
    let scale=select(1.,flight.texture.z,edit);
    let strength=select(1.,flight.texture.y,edit);
    let conductor=(METALS & (1u<<id))!=0u;
    let metallic=select(select(0.,flight.palette[id].y,conductor),flight.texture.x,edit);
    let stock=unpack4x8unorm(s.stock);
    let seed=stock.x;
    let rain=stock.y;
    let age=stock.z;
    let role=s.stock>>24u;
    let cavity=saturate(4.*(s.color.w-round(s.color.w)));
    let steel=id==15u;
    let sheet=id==10u;
    let machine=role==MACHINERY;
    let canvas=(id==4u || id==8u) && role==LINEN;
    let vinyl=id==7u && role==VINYL;
    let plated=id==9u && !edit;
    let container=role==BOX_STEEL;
    let timber=id==13u && !bough;
    let leaf=id==18u;
    let bark=bough;
    let painted=id==22u;
    let is_glass=id==11u || id==25u;
    let puddles=(id==16u || id==6u) && (deck || (wet_deck() && abs(p.z-flight.water.w)<0.17 && face.z>0.85));
    let turf=id==23u && role==TURF;
    let organic=leaf || id==17u || id==23u;
    let scan=array<u32,26>(7,7,7,2,7,2,10,3,10,7,2,10,7,0,1,2,3,4,5,6,7,8,0,5,9,10)[id];
    // Use physical dimensions for repeated construction modules. World space
    // ties masonry courses, paving and rain stains together across panels.
    var field:vec2f;
    if puddles {
        // Keep the original quay drainage in world space. The second,
        // finer grade follows the rail beds, independently of the scans.
        field=vec2f(weather_noise(p.xy*0.127+p.z*vec2f(-0.175,0.211)),
                    weather_noise(p.xy*vec2f(0.33,0.72)));
    }else{
        field=solid_field(p*select(0.197,0.67,id==17u || bark));
    }
    let patina=field.x;
    let lane=id==24u && face.z>0.96 && abs(extent.y-3.858)<0.001;
    var planar=painted_surface(p,face);
    if id==16u {
        // Bend the cracks analytically. An 8-bit displacement would step
        // several millimetres and turn the UV derivatives into bright dots.
        planar+=vec2f(0.21,-0.17)*sin(planar.yx*vec2f(0.539,0.71)+planar*0.183);
    }
    // The local position of a curved hull can be closer to its stem
    // than its side. Project boards on the actual tangent plane.
    let plane=stock_plane(offset);
    let panel=painted_surface(offset,plane);
    let span=painted_surface(extent,plane);
    // Thirteen boards in scan 0. The centre of board zero lies on V=0.
    // Keep a narrow member on one board, free of false grooves through
    // a handrail, window frame or pile. Decks use full physical widths.
    let board_rate=13.*SCANS[0].w;
    let boardwalk=face.z>0.85 && min(extent.x,extent.y)>0.42;
    let siding=painted && abs(face.z)<0.6 && extent.z>0.38;
    if timber || painted {
        let vertical=select(span.y>span.x,abs(face.z)<0.6,painted);
        let board=select(select(panel,panel.yx,vertical),offset.xy,deck);
        let width=select(span.y,span.x,vertical);
        let member=board.y*min(1.,0.87/max(0.01,width*board_rate));
        let v=select(member,board.y,boardwalk || siding);
        planar=vec2f(board.x+3.12*seed,v+floor(12.99*seed)/board_rate);
    }
    if id==19u {planar=select(panel,panel.yx,span.x<span.y);}
    // Let courses bow gently through the joins between street sections.
    if id==24u {
        // Long, shallow deflections carry the bond across the bends. The
        // changes in pitch are small enough to preserve a dressed kerb.
        planar+=vec2f(0.133,0.097)*sin(planar.yx*vec2f(0.33,0.48)+planar*0.135);
        planar+=vec2f(0.05,-0.045)*sin(dot(planar,vec2f(0.713,-0.384))-1.39);
        // Long blocks are laid across the road in staggered rows.
        if lane {planar=planar.yx*vec2f(0.73,1.07);}
    }
    if steel || sheet {
        // The tall side of the folded shell carries rain downwards. Lock
        // its UV to the object so corrugations don't switch projection.
        if container || role==ROOF_SHEET {
            planar=select(offset.xz,offset.yz,abs(local.x)>0.478);
            if role==ROOF_SHEET || abs(plane.z)>max(abs(plane.x),abs(plane.y)) {
                planar=offset.xy;
            }
        }
        planar+=vec2f(seed,seed*2.7);
    }
    if leaf || id==17u {planar+=vec2f(p.z,p.x)*0.32;}
    if id==23u && !turf {planar=select(panel,panel.yx,span.x<span.y);}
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
    // Smooth coatings have subpixel displacement. Spend their saved
    // height reads on the layered response of the actual coating.
    let planks=(timber || painted) && (boardwalk || siding);
    let deep=((timber || painted) && !planks) || id==14u || id==19u;
    let depth=select(0.,RELIEF_M[scan]*strength,deep);
    let relief=depth*(1.-smoothstep(0.52,2.4,footprint/max(depth,0.00001)))*(1.-smoothstep(6.,16.,d));
    var a=Sampled(vec3f(1.),1.,vec2f(0.),roughness,0.5);
    let near=1.-smoothstep(0.007,0.039,footprint);
    let micro=micro_weight(footprint);
    var granite=vec3f(0.);
    // Dressed quay caps and stair treads share the granite scan. Only
    // natural stone carries glacial wear, cross joints and coastal turf.
    let bedrock=id==17u && (role==OUTCROP || edit);
    if bedrock {
        a=stone(p*scale,face,px*scale,py*scale,field,footprint*scale,&granite);
    }else if id==17u {
        a=planed_scan(scan,uv,dx,dy);
        if near>0. {
            let chips=microstructure(GRAVEL,uv*1.71,dx*1.71,dy*1.71);
            a.tint*=1.+0.53*near*(chips.w-0.5);
            a.slope+=chips.xy*(0.43*near);
            a.rough=mix(a.rough,chips.z,0.41*near);
        }
    }else if deck && id==13u {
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
    }else if id==24u {
        let view=vec3f(projected(basis,-ray),-dot(face,ray));
        let sun=vec3f(projected(basis,flight.sun.xyz),dot(face,flight.sun.xyz));
        let kerb=select(0.5-abs(local.x),0.5-abs(local.y),extent.x>extent.y);
        a=cobbles(uv,dx,dy,footprint,view,sun,field,kerb*min(extent.x,extent.y),&occlusion);
    }else if bark {
        // Whole repeats on either side of the cylindrical seam, even on
        // pale, horizontally flaking birch and the finer bark of a limb.
        let birch=place_id()==2. && color.r>0.497 && color.b>0.403;
        let rate=select(vec2f(1.),vec2f(1.,3.1),birch);
        let grain=textureSampleGrad(grain_maps,detail_filter,uv*rate,11,dx*rate,dy*rate);
        let fissure=1.-grain.w;
        let bloom=solid_field(p*vec3f(6.7,6.7,4.1));
        let above=p.z-bitcast<f32>(s.stock);
        let damp_root=1.-smoothstep(0.05,0.68,above+0.29*(bloom.y-0.5)-0.17*fissure);
        let habitat=0.46*field.y+0.54*bloom.x+0.18*face.z+0.21*fissure+0.25*damp_root;
        var tint=vec3f(1.16,1.144,1.125)*(0.14+1.276*grain.z)*(0.62+0.37*patina+0.28*bloom.y);
        var slope=grain.xy*2.-1.;
        var crust=habitat;
        if near>0. {
            let fibre=microstructure(STRAW,uv.yx*3.,dx.yx*3.,dy.yx*3.);
            tint*=1.+near*(fibre.w-0.49)*0.55;
            slope-=fibre.yx*(near*0.39);
            crust+=near*0.37*(fibre.w-0.49);
            if birch {
                let split=smoothstep(0.38,0.68,fissure+0.23*(0.5-fibre.w));
                tint*=1.-0.67*split*near;
            }
        }
        if birch && footprint<0.086 {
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
        let lichen=smoothstep(0.69,0.914,crust)*(1.-0.79*fissure);
        let moss=mix(vec3f(1.57,1.87,1.44),vec3f(0.89,1.71,0.78),damp_root);
        tint=mix(tint,moss*(0.51+0.63*grain.z),lichen*0.86);
        tint*=1.-0.21*damp_root;
        if micro>0. {
            // Small scales break across every growth furrow, even on the
            // fibrous roots. A full winding still crosses an integer tile.
            let rate=vec2f(11.,6.2);
            let scale=microstructure(GRAVEL,uv*rate,dx*rate,dy*rate);
            let grain=micro*(scale.w-0.5);
            tint*=1.+grain*(0.66+0.67*lichen);
            slope+=scale.xy*(0.57*micro);
        }
        a=Sampled(tint,1.-0.51*fissure,slope,0.913-0.14*damp_root,grain.w);
    }else if turf {
        // Mown verges share the soil scan with the fields. Expose a
        // narrow cut edge where the sod meets the granite kerb.
        a=planed_scan(5u,uv,dx,dy);
        let rim_turf=(0.5-abs(local.xy))*extent.xy;
        let edge=1.-smoothstep(0.021,0.22+0.32*field.y,min(rim_turf.x,rim_turf.y));
        let sod=saturate(0.47*edge+0.87*(1.-abs(face.z))+0.19*(a.height-0.5));
        a.tint*=mix(vec3f(0.96,0.89,1.14),vec3f(0.82,0.56,0.47),sod);
        a.ao*=1.-0.49*sod;
    }else if id==23u {
        let straw=microstructure(STRAW,uv*1.93,dx*1.93,dy*1.93);
        a=Sampled(vec3f(0.47+straw.w),0.68+0.31*straw.w,straw.xy,straw.z,straw.w);
    }else if canvas || vinyl {
        // Sailcloth and the truck seat use the same physical weave and
        // hide as the interior, at a coarser scale for outdoor stock.
        let pitch=select(6.7,17.4,canvas);
        let layer=select(HIDE,WEAVE,canvas);
        let cloth=microstructure(layer,uv*pitch+seed,dx*pitch,dy*pitch);
        a=Sampled(vec3f(0.52+cloth.w),0.84+0.29*cloth.w,cloth.xy*0.76,cloth.z,cloth.w);
    }else if id==7u || id==4u || id==3u || id==5u || sheet || plated {
        let layer=select(1u,3u,id==4u || id==7u);
        let pitch=select(3.1,0.81,sheet);
        let top=microstructure(layer,uv*pitch,dx*pitch,dy*pitch);
        a=Sampled(vec3f(0.65+0.7*top.w),1.,top.xy*0.29,top.z,top.w);
    }else if !is_glass && id!=2u && id!=12u {
        var st=uv;
        let info=SCANS[scan];
        let rate=info.w;
        var lod=0.5*log2(max(1.,area*rate*rate));
        if planks && near>0. {
            // The analytic cut below replaces the scan's soft, compressed
            // joint. Keep the centre of each board on its original swatch.
            let v=uv.y*board_rate;
            st.y-=(v-round(v))*(0.16*near/board_rate);
            lod=max(lod,0.42*near);
        }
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
    let scan_gain=select(0.91,0.53,painted || steel || id==6u)-select(0.,0.22*near,planks);
    let variation=select(0.39,scan_gain,id>=13u || id==6u);
    var tint=color*mix(vec3f(1.),a.tint,variation)*shade_var;
    if id==6u {
        // Old lime paste is less mottled than the general rubble scan.
        // Fine aggregate stays sharp where the cement has been worn away.
        let paste=0.76*micro;
        tint=mix(tint,color*shade_var,paste)*(0.971+0.098*field.y);
        a.ao=mix(a.ao,0.93,paste);
        a.slope*=0.76;
    }
    var metal=metallic;
    var rough=select(roughness+(a.rough-0.66)*0.38,a.rough,id==17u);
    // Root mats follow the contact between an exposed slab and the
    // hillside. The depth atlas also holds dry land up to eight metres.
    if bedrock && role==OUTCROP && extent.x>2. && face.z>0.53 && !sample_mode &&
       (place_id()==1. || place_id()==3.) && flight.water.y>0. && p.z>0.83 && p.z<8. {
        let gap=p.z-mean_level()+bed_at(p.xy).x;
        if gap<0.51 {
            let fibre=solid_field(p*3.47);
            let broken=gap+0.28*(fibre.x-0.5)+0.26*(a.height-0.5);
            let trap=(1.-smoothstep(0.035,0.28,broken))*smoothstep(0.53,0.79,face.z);
            let mat=trap*smoothstep(0.83,1.56,p.z)*(1.-smoothstep(7.5,8.,p.z));
            let dry=smoothstep(0.24,0.86,field.y+0.27*(fibre.y-0.5));
            let earth=mix(vec3f(0.24,0.30,0.116),vec3f(0.461,0.375,0.179),dry);
            tint=mix(tint,earth*(0.62+0.71*fibre.y+0.76*(a.height-0.5)),mat);
            a.ao*=1.-0.19*mat;
            rough=mix(rough,0.91,mat);
            granite*=1.+mat;
        }
    }
    // The green evacuation diffusers share the enamel sheet's bottom row.
    if place_id()==1. && id==2u && s.color.g>2.*s.color.r && extent.x>2.*extent.z && abs(local.y)>0.475 {
        let label=vec2f(0.5+select(local.x,-local.x,local.y>0.),0.5-local.z);
        let uv=(vec2f(66.,194.)+label*vec2f(156.,60.))/256.;
        let lod=clamp(log2(max(1.,footprint*160./extent.x)),0.,4.);
        let print=textureSampleLevel(grain_maps,detail_filter,uv,PLATES,lod).x;
        tint=mix(color,vec3f(0.971,1.,0.93),print);
    }
    if place_id()==1. && id==0u && abs(local.y)>0.475 {
        let tag=round(s.color.w);
        if tag>=11. && tag<=14. {
            tint=plate_print(s,tag,local,vec3f(patina,field.y,age),footprint,color);
            rough=0.361+0.24*field.y;
        }
    }
    var wet=0.;
    var damp=0.;
    let rim=(0.5-abs(local))*extent;
    let edge=edge_distance(rim);
    let abrasion=1.-smoothstep(0.,0.023+footprint,edge+0.49*footprint);
    let bottom=max(0.,(local.z+0.5)*extent.z);
    let sky=saturate(0.44+0.41*face.z+0.4*(patina-0.5))*rain;
    let faded=wear*age*sky;
    if !bark && !leaf && !is_glass && id!=2u && id!=12u {
        tint*=1.+(seed-0.5)*0.128*wear;
    }
    if id==24u {
        rough=a.rough;
        let joint=1.-smoothstep(0.31,0.63,a.height);
        if lane {
            let wheel=abs(abs(offset.y+0.15*(patina-0.5))-0.725);
            let traffic=(1.-smoothstep(0.077,0.368+footprint,wheel))*(1.-joint);
            tint*=1.-0.091*traffic;
            a.slope*=1.-0.21*traffic;
            rough-=0.155*traffic;
        }
        if place_id()==3. && face.z>0.95 {
            // Water drains towards the 22 mm drop from street to gutter.
            let gutter=abs(extent.y-0.364)<0.001;
            let fall=select(0.19,smoothstep(0.79,1.93,abs(offset.y)),lane);
            let catchment=select(0.49*fall,0.711,gutter);
            let moisture=smoothstep(0.467,0.848,catchment+0.28*field.y+0.19*patina+0.126*joint);
            damp=moisture;
            wet=moisture*moisture*(0.269+0.41*joint);
        }
    }
    if timber || painted {
        var chip=0.;
        var pin=Fastener();
        var joint=0.;
        var wood_tone=1.;
        if deck {
            // The promenade's joints and fixings are on its own joist
            // grid. Only close, open pores carry on across a board.
            chip=0.61*max(0.,0.5-a.height);
        }else if planks {
            // Register all eight rows of fixings with the actual seams,
            // half a board from the boundary of the scanned repeat.
            let pitch=vec2f(1./1.92,board_rate/8.);
            let st=uv*pitch+vec2f(-3.12*seed*pitch.x,0.5/8.);
            let far=vec4f(0.,0.,0.68,0.48);
            var section=far;
            if near>0. {section=mix(far,microstructure(BOARDS,st,dx*pitch,dy*pitch),near);}
            let dark=max(0.,0.48-section.w);
            let check=1.-smoothstep(0.13,0.41,section.w);
            let stain=check*smoothstep(0.28,0.6,section.z);
            tint*=1.+(section.w-0.486)*0.87;
            tint=mix(tint,vec3f(0.242,0.129,0.078),stain*0.52);
            a.ao*=1.-0.42*dark;
            a.slope=a.slope*(0.63-0.46*near)+section.xy*(0.73-0.54*near);
            rough+=0.54*(section.z-0.68);
            chip=dark*1.35;
            if near>0. {
                // In a 2 mm cut a steep view sees the bed. A grazing view
                // sees the side of the upper board. Work in physical metres
                // so that the bevel stays sharp under magnification.
                let v=uv.y*board_rate;
                let slot=(v-round(v))/board_rate;
                let gap=0.5/board_rate-abs(slot);
                let aa=0.00006+0.57*max(abs(dx.y),abs(dy.y));
                let width=0.00142+0.00161*chip+0.00089*field.y;
                let seam=1.-smoothstep(width-aa,width+aa,gap);
                joint=seam*min(1.,width/aa)*near;
                let lip=1.-smoothstep(width,width+0.0026+aa,gap);
                a.slope.y-=sign(slot)*lip*(1.-seam)*near*0.93;
                if joint>0. {
                    let along=dot(basis.v,-ray);
                    let wall=smoothstep(0.,width*2.,0.014*abs(along));
                    a.slope.y=mix(a.slope.y,-sign(along)*2.1,joint*wall);
                    a.ao*=1.-joint*(0.81-0.47*wall);
                }
                if footprint<0.005 {
                    pin=nail(st.x,slot,board_rate,footprint,seed,section.z);
                    a.slope+=pin.slope;
                }
            }
        }else{
            // Keep the same log's axis and core on both sides of each
            // gradient, even when a helper pixel falls off the timber.
            let st=log_frame(offset,extent,seed);
            let side=1.-2.*vec2f(vec2u(s.clip.xy)&vec2u(1u));
            let u=side.x*(log_frame(offset+dpdx(s.local)*extent*side.x,extent,seed)-st);
            let v=side.y*(log_frame(offset+dpdy(s.local)*extent*side.y,extent,seed)-st);
            if near>0. {
                let grain=microstructure(RINGS,st,u,v);
                let end=1.-smoothstep(0.015,0.28,(abs(u.x)+abs(v.x))/max(footprint,1e-7));
                let radial=relief_frame(face,u,v,px,py);
                let slope=from_slope(face,radial,grain.xy)-face;
                a.slope+=projected(basis,slope)*vec2f(0.42,-0.42)*near;
                tint*=1.+near*(grain.w-0.5)*(1.12+0.94*end);
                rough+=near*(grain.z-0.54)*0.37;
                chip+=max(0.,0.45-grain.w);
            }
        }
        if micro>0. {
            let fibre=pores(uv,dx,dy);
            let weight=micro*select(0.84,0.481+0.44*chip,painted);
            wood_tone=1.+(fibre.w-0.494)*weight;
            a.slope+=fibre.xy*(0.61*weight);
            rough+=0.42*weight*(fibre.z-0.53);
            // Paint breaks first over open vessels. A continuous scar
            // should still have small islands of pigment. Let the same
            // fibres decide both its outline and the lifted edge normal.
            chip+=micro*(0.47-fibre.w+0.38*(fibre.z-0.56));
        }
        let salt=select(0.,1.-smoothstep(0.43,3.8,p.z-mean_level()),place_id()==3.);
        let bleach=saturate(0.52*faded+0.165*salt*rain);
        let sunwood=vec3f(0.68,0.627,0.551)*mix(vec3f(1.),a.tint,0.47-0.23*micro);
        if painted {
            var splash=0.;
            if siding {
                // A red mineral distemper is more porous and scatters
                // a broader highlight than the oil paint on the trim.
                let ochre=smoothstep(0.17,0.38,color.r-max(color.g,color.b));
                rough+=ochre*(0.092+0.079*age);
                let run=weather_noise(vec2f(dot(p.xy,vec2f(4.63,5.17)),p.z*0.442));
                splash=(1.-smoothstep(0.,0.14+0.43*run,bottom))*(0.47+0.53*run);
                let stain=(splash+0.38*smoothstep(0.68,0.92,run))*rain;
                tint*=1.-stain*vec3f(0.27,0.22,0.32);
                rough+=0.09*stain;
            }
            let damage=0.56*(1.-a.ao)+0.41*(1.-a.tint.b)+chip+0.39*abrasion+0.31*splash;
            let exposure=damage+age*wear*0.57+0.16*field.y+0.23*pin.oxide;
            let lost=smoothstep(0.67,1.08,exposure);
            let wood=mix(vec3f(0.572,0.418,0.29)*a.tint,sunwood,bleach);
            // The film is thinner than a millimetre. Keep the line of
            // pale lifted pigment on the painted side of the recess.
            let peel=micro*4.*lost*(1.-lost);
            a.slope*=1.+1.47*peel;
            a.ao*=1.-0.16*micro*lost;
            tint=mix(tint+(bleach+peel)*vec3f(0.125,0.095,0.072),wood,lost);
            rough=mix(rough,0.83,lost);
        }else{
            tint=mix(tint,sunwood,bleach);
            rough-=0.075*abrasion;
        }
        tint*=wood_tone*(1.-0.465*joint);
        if planks {
            let head=mix(vec3f(0.45,0.469,0.487),vec3f(0.271,0.151,0.087),age);
            tint=mix(tint,head,pin.head)*(1.-0.396*pin.oxide);
            rough=mix(rough,0.32+0.33*age,pin.head);
            metal=mix(metal,1.-0.72*age,pin.head);
        }
    }
    if id==19u {
        let fired=smoothstep(0.24,0.84,0.71*patina+0.29*a.tint.r);
        tint*=mix(vec3f(0.85,0.88,0.97),vec3f(1.14,1.21,1.02),fired);
        tint*=0.79+0.21*a.ao;
    }
    if steel || sheet {
        // Runoff starts at the welds and their fixing holes. A dry
        // rolled seam remains a shallow ridge even under a canopy.
        let span_m=min(span.x,span.y);
        let plate=sheet || container || span_m>0.29;
        var streak=0.;
        var bright=0.;
        var fixing=Fastener();
        if plate && footprint<0.064 {
            let pitch=select(vec2f(0.68,0.88),vec2f(0.96,0.26),role==ROOF_SHEET);
            let seam=microstructure(FLASHING,uv*pitch,dx*pitch,dy*pitch);
            let weight=1.-smoothstep(0.019,0.064,footprint);
            streak=smoothstep(0.14,0.88,seam.w)*weight;
            bright=(1.-smoothstep(0.19,0.35,seam.z))*weight;
            a.slope+=seam.xy*(0.77*weight);
            if footprint<0.009 {
                fixing=bolt(uv*pitch,pitch,footprint);
            }
        }
        var scuff=abrasion;
        var leak=0.;
        if container {
            // Door bars on the +X end of the 40-foot box and the 37
            // pressed folds on the long sides (art/container.py).
            let door=smoothstep(0.462,0.49,local.x);
            let bar=abs(abs(abs(offset.y)-0.556)-0.276);
            let lock=door*(1.-smoothstep(0.022,0.11,bar));
            let proud=smoothstep(0.467,0.492,abs(local.y));
            let rail=1.-smoothstep(0.02,0.23,rim.z);
            let impact=1.-smoothstep(0.08,0.64,bottom);
            scuff=max(scuff,saturate((0.18+rail*0.56+impact*0.35)*proud+0.62*lock));
            leak=rain*max(lock,rail*0.37);
        }
        let run=streak*(0.38+rain*0.62);
        if steel {
            // Primer, cold steel and insulating iron oxide have different
            // roughness and conductivity. Paint itself is a dielectric.
            let scale_rust=smoothstep(0.081,0.57,a.tint.r-a.tint.b);
            let scratch=0.59*(1.-a.ao)+0.35*(1.-a.tint.b)+0.18*(1.-a.height)+0.35*cavity;
            // Paint survives on the broad face longer than on the
            // folded ribs, lower rails and handled locks. Keep the
            // primer visible on newer boxes before oxide takes over.
            let intact=select(0.,(0.27+0.49*(1.-age))*(1.-scuff),container);
            let breakage=scratch+0.48*scuff+0.28*scale_rust+0.22*field.y+0.32*run-intact;
            var flakes=0.;
            var score=0.;
            if micro>0. {
                // Mill scale lifts the edge of a chip. Keep the primer
                // distinct from both the remaining paint and the rust.
                let oxide=crystals(uv,dx,dy);
                flakes=micro*(oxide.w-0.5);
                // Broken mill scale scatters more than the rolled base.
                // Thin tool scores cut through the paint before rusting.
                let k=(seed-0.5)*0.084;
                let scratch_axis=mat2x2f(3.9,9.3*k,0.,9.3);
                let cut=scratch_axis*uv+vec2f(0.,0.008*flakes);
                let scratch=microstructure(1u,cut,scratch_axis*dx,scratch_axis*dy);
                // Scores catch on the exposed folds first. Break up long
                // passes where intact enamel covers the rolled steel.
                let nick=saturate(0.125+0.68*scuff+0.31*scale_rust-0.47*flakes);
                score=micro*smoothstep(0.116,0.271,0.5-scratch.w)*nick;
                a.slope*=1.-0.65*micro;
                a.slope+=oxide.xy*micro*(0.66+0.76*scale_rust)+scratch.xy*(0.43*micro*nick);
                rough+=micro*(0.47*(oxide.z-0.67)+0.23*(scratch.z-0.5)*nick);
            }
            let loss=smoothstep(0.69,1.03,breakage+age*wear*0.44+flakes*0.47+score*0.43);
            let through=smoothstep(0.33,0.96,loss);
            let rust=saturate((0.69*scale_rust+0.52*rain+0.24*leak-0.36*scuff)*through+run*0.86);
            let iron=mix(vec3f(0.31,0.326,0.319),vec3f(0.614,0.617,0.598),scuff);
            // Red hydrated oxide survives around a chip. Older crust
            // darkens towards the pitted centre of exposed metal.
            let bloom=saturate(0.213+0.86*patina+1.04*flakes+0.28*field.y-0.59*rust*loss);
            let oxide=mix(vec3f(0.168,0.103,0.076),vec3f(0.536,0.321,0.165),bloom);
            let primer=vec3f(0.53,0.415,0.326);
            let coated=mix(tint,color*(0.964+0.07*patina),saturate(intact*1.72));
            let paint_color=coated*(1.-0.14*leak)+faded*(1.-cavity)*vec3f(0.106,0.105,0.091);
            tint=mix(paint_color,mix(primer,iron,through),loss);
            tint=mix(tint,oxide*clamp(a.tint,vec3f(0.76),vec3f(1.15)),rust);
            tint*=1.+(0.29+0.39*rust)*flakes-0.23*score;
            // Chalking leaves the broad panels matte. Polishing at a
            // lock or a folded lip also tightens the reflection lobe.
            let enamel=max(rough,mix(0.64+0.082*age,0.41,scuff));
            rough=mix(enamel+0.13*loss,0.314,through);
            rough=mix(rough,0.879,rust);
            metal=metallic*max(bright,through)*(1.-rust);
            a.slope*=0.71;
            if micro>0. {
                // A lifted perimeter around the thinner, scored centre.
                let rim=4.*loss*(1.-loss);
                let recess=0.00029*through+0.00011*score-0.00016*rim;
                a.slope+=cut_slope(recess,dx,dy)*micro;
                a.ao*=1.-0.21*micro*(through+0.61*rim);
            }
        }else{
            let dirt=saturate(run+0.38*(1.-patina)*age+0.24*scuff);
            tint*=1.-0.24*dirt;
            tint+=faded*vec3f(0.15,0.144,0.114);
            tint=mix(tint,vec3f(0.414,0.209,0.084),0.73*run);
            rough+=0.25*dirt;
            metal*=1.-0.83*run;
        }
        if fixing.head+fixing.oxide>0. {
            let corrosion=age*(0.42+0.48*rain);
            let zinc=mix(vec3f(0.557,0.569,0.58),vec3f(0.304,0.207,0.137),corrosion);
            tint=mix(tint,zinc*(0.81+0.42*a.height),fixing.head)*(1.-0.29*fixing.oxide);
            rough=mix(rough,0.31+corrosion*0.46,fixing.head);
            metal=mix(metal,0.91-0.81*corrosion,fixing.head);
            a.slope=a.slope*(1.-0.79*fixing.head)+fixing.slope;
        }
    }
    if machine && (steel || sheet || id==3u || id==4u || id==5u) {
        let polish=max(abrasion,saturate(0.35*curvature+0.33*face.z))*(1.-cavity);
        let recess=saturate(1.-a.ao+0.27*(1.-a.height)+0.59*cavity);
        let grease=smoothstep(0.31,0.71,recess+0.24*patina)*(1.-polish);
        // Rolled edges expose fresh steel. A thin oil film on darkened
        // steel still reflects the surrounding workshop in the recess.
        let iron=vec3f(0.69,0.713,0.731);
        let bare=select(0.,0.24*(1.-cavity),id==3u || id==5u);
        tint=mix(tint,iron,0.46*polish+bare);
        tint=mix(tint,vec3f(0.137,0.111,0.089),0.71*grease);
        rough=mix(rough,0.283,max(grease,polish));
        metal=max(metal,polish*0.85)*(1.-grease);
    }
    if plated {
        // Copper, brass and zinc fittings share the older building trim
        // swatch. Patina and green enamel interrupt conductivity.
        let patina_mask=smoothstep(0.047,0.213,color.g-color.r+0.12*(field.y-0.5));
        metal=0.83*(1.-patina_mask);
        rough=0.391+0.44*(a.rough-0.49)+0.29*patina_mask-0.13*abrasion;
        tint*=1.+(a.tint-1.)*0.38;
    }
    if canvas {
        rough=0.83+0.16*(a.rough-0.7);
        tint=mix(tint,vec3f(0.84,0.762,0.655),0.26*faded);
    }else if vinyl {
        rough=a.rough-0.16*abrasion;
        tint*=1.+abrasion*0.17;
    }else if id==7u {
        // Dust embedded in rubber. Clean tread ridges are smoother.
        let grit=(1.-a.height)*(0.33+patina*0.37);
        tint+=grit*vec3f(0.105,0.092,0.066);
        rough=0.72+0.12*grit-0.19*abrasion;
    }
    if id==14u {
        let grout=smoothstep(0.22,0.49,a.tint.b-a.tint.r+0.43*(1.-a.ao));
        tint=mix(tint,vec3f(0.61,0.56,0.51)*a.tint,grout*0.79);
    }
    if id==6u || id==16u {
        // The large aggregate belongs to a solid volume. Varying the
        // section through a cut exposes the same stones on adjoining faces.
        let mineral=id==6u;
        if near>0. {
            // Coarser road stone, smaller aggregate in a 14 mm mix.
            // Cement buries most of each chip, leaving a broken rim.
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
            let stones=ground_detail(textureSampleLevel(grain_maps,detail_filter,r*grain_uv*rate,layer,lod));
            // OpenGL slopes have inverted V on both sides of the rotation.
            let grit=vec4f(r*stones.xy,stones.z,stones.w+0.5);
            let clast=grit.w-0.496;
            // The broad normal of the scan becomes the substrate as its
            // individual pores leave the resolving range of the source.
            a.slope*=1.-micro*0.63;
            a.slope+=grit.xy*(near*select(0.77,0.43,mineral));
            tint*=1.+near*select(0.94,0.63,mineral)*clast;
            if id==6u {
                let stone=smoothstep(0.042,0.21,clast)*micro;
                tint+=vec3f(0.049,0.044,0.041)*stone;
            }
            if id==16u {
                let stone=smoothstep(0.18,0.39,clast)*micro;
                tint+=vec3f(0.095,0.089,0.083)*stone;
            }
            rough+=near*0.28*(grit.z-0.73);
            if mineral && !deck {
                let fleck=solid_field(p*27.3);
                let grain=smoothstep(0.53,0.85,fleck.x+0.32*clast);
                let pit=1.-smoothstep(0.08,0.31,fleck.y+0.24*a.height);
                let weight=near*(1.-smoothstep(0.009,0.027,footprint));
                tint*=1.+(0.17*grain-0.44*pit-0.045)*weight;
            }
        }
        rough=max(rough,0.763+0.127*(patina-0.5));
        if micro>0. {
            let gravel=crystals(uv,dx,dy);
            let fleck=gravel.w-0.5;
            let binder=select(1.,0.53+0.47*smoothstep(0.22,0.82,a.height),id==6u);
            let gain=micro*binder;
            tint*=1.+gain*fleck*0.97;
            a.slope+=gravel.xy*(gain*select(0.81,0.53,mineral));
            rough+=0.41*gain*(gravel.z-0.67);
            let scale_cut=select(0.624,0.96,id==6u);
            let crack=fracture(uv*scale_cut,dx*scale_cut,dy*scale_cut,footprint*scale_cut,fleck);
            let bare=select(0.57,1.,id==6u);
            let depth=micro*bare*dot(crack,vec2f(0.62,0.155));
            tint*=1.-depth;
            a.ao*=1.-0.49*depth;
            a.slope+=cut_slope(0.00146*depth,dx,dy)*micro;
            rough+=0.177*depth;
        }
        if id==6u && face.z<0.7 {
            let run=weather_noise(vec2f(dot(p.xy,vec2f(3.12,3.55)),p.z*0.46));
            let leach=smoothstep(0.56,0.97,run+0.28*(1.-a.ao));
            let fault=max(0.,0.66-a.height-0.31*a.ao);
            let spall=saturate(0.64*abrasion+fault+0.22*field.y);
            tint+=vec3f(0.143,0.136,0.114)*(rain*leach);
            tint*=1.-0.37*spall*age;
            // Poured walls retain formwork seams and rows of tie holes.
            // Filter both against the projected pixel width on fast passes.
            if place_id()==1. && max(extent.x,extent.y)>2. && extent.z>=1.55 {
                let st=painted_surface(p,face);
                let pitch=vec2f(2.42,0.93);
                let joints=abs(fract((st-vec2f(0.24,0.11))/pitch+0.5)-0.5)*pitch;
                let seam=(1.-smoothstep(0.,0.009+footprint,min(joints.x,joints.y)))*min(1.,0.014/max(0.001,footprint));
                let tie=length(joints-vec2f(0.385,0.213));
                let hole=(1.-smoothstep(0.009,0.023+footprint,tie))*min(1.,0.025/max(0.001,footprint));
                tint*=1.-0.19*seam-0.64*hole;
            }
            rough+=0.12*spall;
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
    }
    var apron_access=1.;
    if puddles {
        // The rotor jet lifts dust. Drainage still sets the extent of the puddle.
        var yard=vec4f(rain,0.,0.,0.);
        if place_id()==1. {
            yard=traffic(p.xy,vec4f(1.,0.,0.,0.));
        }
        // Preserve the outer roads and their repairs. Tyres leave tighter
        // curves where the forklifts turn inside the plate shop.
        var clearance=1.;
        var polish=0.;
        var spill=0.;
        if place_id()==1. && !sample_mode {
            let apron=apron_field(p.xy);
            let support=saturate(1.94*apron.g);
            let foot=1.-smoothstep(0.177,0.274+0.119*support,apron.r);
            apron_access=(1.-0.76*apron.g)*(1.-foot*(0.21+0.37*support));
            let rails=abs(abs(p.y-20.)-5.);
            let rust=(1.-smoothstep(0.08,0.49+0.44*patina,rails))*(1.-smoothstep(66.,68.,abs(p.x-8.)));
            let edge_stain=1.-smoothstep(0.2,0.69,apron.r);
            spill=saturate(0.53*edge_stain*(0.43+0.57*support)+rust+0.14*apron.g)*(0.41+patina);
            tint*=1.-spill*vec3f(0.169,0.298,0.38);
            clearance=smoothstep(0.23,0.64,apron.r);
            yard.y=max(yard.y,apron.b);
            polish=apron.a;
        }
        let track=smoothstep(0.1,0.89,yard.y+0.27*(a.height-0.5));
        let repair=smoothstep(0.26,0.69,yard.z+0.38*(a.height-0.5));
        let oil=smoothstep(0.13,0.63,yard.w+0.24*(field.y-0.5));
        let path=track*(1.-0.42*repair);
        tint*=1.-0.21*path-0.19*repair;
        tint=mix(tint,tint*vec3f(0.29,0.263,0.211),oil);
        a.slope*=1.-0.39*repair-0.31*path-0.18*polish;
        // A roof excludes direct rain, but runoff still reaches the
        // deeper basins along the rails. Oil alone never forms a mirror.
        // Tyres compact the aggregate and fresh patches shed water.
        let basin=dot(field,vec2f(0.49,0.31));
        let supply=mix(yard.x,1.,smoothstep(0.52,0.61,basin));
        let pool=basin+0.2*(1.-a.height)+0.062*track-0.084*repair+0.049*spill-0.068*polish;
        wet=smoothstep(0.606,0.704,pool)*supply*clearance;
        damp=smoothstep(0.48,0.64,pool)*supply;
        rough=mix(rough-0.17*path-0.128*repair-0.095*polish-0.109*spill,0.244,oil);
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
        let z=p.z-mean_level()+0.13*(a.height-0.5)+0.17*(field.y-0.5);
        let sea=place_id()==1. || place_id()==3.;
        let algae=(1.-smoothstep(0.083,0.34,z))*smoothstep(0.17,0.75,patina+0.23*(1.-a.ao));
        let salt=select(0.,1.-smoothstep(0.018,0.137,abs(z-0.32)),sea && !bedrock);
        tint=mix(tint,vec3f(0.184,0.242,0.119)*a.tint,algae*0.84);
        tint+=vec3f(0.239,0.226,0.183)*salt*(1.-0.83*wet)*porous;
        metal*=1.-algae;
        rough+=0.15*salt;
    }
    if edit && (painted || steel) {
        rough=roughness+(a.rough-0.66)*0.38;
        metal=metallic;
    }
    if is_glass && near>0. && !sample_mode {
        let reach=1.-smoothstep(0.0015,0.009,footprint);
        if reach>0. {rough+=0.36*handling(uv,dx,dy,seed)*reach;}
    }
    let bump=select(0.88,1.22,organic || id==6u || id==16u || bark)*strength*(1.-0.98*wet);
    var detail_n=from_slope(face,basis,a.slope*bump);
    if bedrock {
        let tangent=granite-face*dot(granite,face);
        detail_n=normalize(detail_n+tangent*bump*(1.-0.31*micro));
    }
    // Normals facing away from the pilot should not become pinpricks of
    // sky. Fade perturbations close to the geometric horizon.
    let g=smoothstep(0.,0.35,-dot(face,ray));
    let n=normalize(mix(face,detail_n,0.24+0.76*g));
    rough=clamp(mix(rough-0.14*damp,0.096,wet)+0.24*curvature,0.078,0.98);
    let variance=distant*smoothstep(0.405,0.596,rough)*(1.-saturate(metal*8.));
    rough+=max(0.,0.74-rough)*variance;
    let base=pigment(clamp(tint,vec3f(0.),vec3f(1.)))*(1.-damp*0.27)*(1.-wet*0.24);
    var gi=vec3f(0.48,0.56,0.70)+0.23*face.z;
    var access=1.;
    if !sample_mode {
        var contact=min(foot_light(p,face),vec3f(apron_access));
        // At a tilted face the ground fills (1 - cos(theta)) / 2 of the
        // diffuse hemisphere. Limit that occlusion to a patch of bank under
        // the stone, even beyond the central contact atlas.
        if bedrock && role==OUTCROP && flight.water.y>0. &&
           extent.x<2.4 && face.z<0.76 && abs(p.z-mean_level())<7.9 {
            let bed=bed_at(p.xy);
            let up=normalize(vec3f(bed.yz,1.));
            let height=max(0.,p.z-mean_level()+bed.x)*up.z;
            let radius=max(0.055,0.41*extent.z);
            let disk=radius*radius/(height*height+radius*radius);
            let hidden=0.5*(1.-dot(face,up))*disk*(1.-smoothstep(0.31,0.76,face.z));
            contact=min(contact,vec3f(1.-0.91*hidden));
        }
        access=contact.g;
        gi=surface_bounce(s,face,n,deck)*contact;
    }
    gi*=(0.24+0.76*a.ao)*clamp(1.+0.26*(a.height-0.5),0.81,1.11);
    // Narrow members can straddle two dark volume cells while still
    // receiving fill from the floor. Bound that second bounce by the SH
    // irradiance and modulate it by cavity visibility.
    let ceiling=0.36*flight.ambient.rgb*vec3f(flight.skylight[0].x,flight.skylight[1].x,flight.skylight[2].x);
    var fill=ceiling*(0.78-0.26*face.z)*a.ao;
    if bark {
        // Light returned from the leaves above reaches the outer ridges
        // of a shaded trunk, with much less fill inside bark fissures.
        fill+=flight.ambient.rgb*vec3f(0.081,0.097,0.065)*a.height*a.ao;
    }
    if exposure==SHORE {
        // Open water returns cool diffuse light beneath the pier. The
        // contribution vanishes with height and on upward-facing boards.
        let lift=1.-smoothstep(0.16,1.97,p.z-mean_level());
        fill+=ceiling*vec3f(0.38,0.92,1.18)*lift*(1.-face.z);
    }
    // Reflected skylight cannot bypass a contact at the base of a prop.
    gi+=max(fill*access-gi,vec3f(0.))*0.74;
    // Test the final relief normal. Translucent finishes and the shadow
    // inspector still need visibility on the side facing away from the sun.
    // A steep chip cannot see through the back of its own panel. Fade
    // along the geometric terminator before the perturbed slope turns
    // towards the light. Thin leaves and glass transmit from either side.
    let transmit=leaf || cloth || (id==23u && !turf) || is_glass || choices().y==5u;
    var sun=select(smoothstep(-0.02,0.12,dot(face,flight.sun.xyz)),1.,transmit);
    if !sample_mode && sun>0. && (transmit || dot(n,flight.sun.xyz)>0.) {
        if deck {
            sun*=deck_shadow(p);
        }else if cloth {
            let side=select(-face,face,dot(face,flight.sun.xyz)>0.);
            sun*=surface_shadow(p+side*0.023,side);
        }else{
            sun*=surface_shadow(p,face);
        }
    }
    if sun>0.02 {sun*=1.-occlusion;}
    if !sample_mode {gi+=electric(p+face*0.16);}
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(p,base,n,rough,gi,sun,reduced_profile(s));
    }
    var lit=vec3f(0.);
    if cloth {
        let cosine=dot(n,flight.sun.xyz);
        let back=saturate(-cosine)*(0.24+0.22*saturate(dot(ray,flight.sun.xyz)));
        let wrap=saturate(0.84*cosine+0.16);
        let fuzz=1.-saturate(-dot(ray,n));
        lit=base*(gi+flight.key.rgb*(sun*(1.61*wrap+back)))+0.112*fuzz*fuzz*gi;
    }else if leaf || (id==23u && !turf) {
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
    if id==12u || id==2u {lit+=base*(1.72*lamp_output(p));}
    if sample_mode {return output_light(lit);}
    if exposure==SHORE || exposure==CAUSTICS {lit+=base*reflected_web(p,face,px,py,d);}
    return output_light(mist(lit,ray,d,s.clip.xy));
}


// These entry points keep the finish constant without forking shading or
// giving up the inspector's live tint, wear and lighting edits.
fn fixed_finish(s:Surface,id:u32,exposure:u32)->vec4f{
    let edit=LIVE && flight.finish.w>=0. && id==flight.selected.x;
    var face=vec3f(0.,0.,1.);
    if exposure!=DECK {face=distant_normal(s);}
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
// As on the shoreline, keep the rasterizer's mask on narrow boards.
// Compute gradients before testing coverage so the whole quad participates.
@fragment
fn weatherboard(s: Surface, @builtin(sample_mask) coverage: u32) -> @location(0) vec4f {
    let color = fixed_finish(s,22u,CAUSTICS);
    return select(color, vec4f(0.), coverage == 0u);
}
@fragment fn buoy_skin(s:Surface)->@location(0) vec4f{return fixed_finish(s,0u,SHORE);}
@fragment fn wet_steel(s:Surface)->@location(0) vec4f{return fixed_finish(s,3u,SHORE);}
@fragment fn wet_enamel(s:Surface)->@location(0) vec4f{return fixed_finish(s,4u,SHORE);}
@fragment fn fender(s:Surface)->@location(0) vec4f{return fixed_finish(s,7u,SHORE);}
@fragment fn wet_zinc(s:Surface)->@location(0) vec4f{return fixed_finish(s,10u,SHORE);}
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

struct Glaze {
    n:vec3f,
    dirt:f32,
    age:f32,
}

// Rolled sheet glass bows gently between the glazing bars. Use the actual
// three rows and eight leaves of the factory sash (art/fanlight.py), so
// stains terminate at the sill even where a top light has swung out.
fn yard_glass(s:Surface,n:vec3f,local:vec3f)->Glaze {
    var cell=vec2f(0.);
    var rim=vec2f(1.);
    if s.size.x>9. && s.size.z>4. && s.size.y<1. {
        let u=local.x*(11.67/1.425)+4.;
        let z=local.z*4.74;
        let row=step(-0.608,z)+step(1.103,z);
        let sill=select(select(-2.219,-0.527,row>0.),1.17,row>1.);
        cell=vec2f(floor(u),row);
        rim=vec2f((0.5-abs(fract(u)-0.5))*1.425,z-sill);
    }
    let age=hash(cell+vec2f(0.018,0.247)*f32(receiver_id(s)%1009u));
    // The long axis follows gravity, independent of the pilot's bank.
    let st=painted_surface(s.point,n);
    let film=vec2f(weather_noise(st*1.41),weather_noise(st*vec2f(13.7,1.73)));
    let rain=smoothstep(0.55,0.91,film.y+0.12*age);
    let settle=1.-smoothstep(0.06,0.23+0.21*rain,min(rim.y,1.97*rim.x));
    let dirt=saturate(0.29*age+0.32*rain+0.39*settle+0.26*film.x);
    let bow=(film.x-0.5)*0.041+(age-0.5)*0.029;
    let normal=normalize(n+vec3f(n.y*bow,-n.x*bow,0.031*(film.y-0.5)));
    return Glaze(normal,dirt,age);
}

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
    var finish=select(flight.palette[11].x,flight.finish.w,edit);
    if yard {
        let local=s.local-vec3f(0.,0.,select(0.,2.,s.local.z>1.));
        let window=yard_glass(s,n,local);
        n=window.n;
        dirt=window.dirt;
        density=0.058+0.29*dirt+0.081*window.age;
        finish=0.085+0.269*dirt;
    }
    let cos_i=saturate(dot(-ray,n));
    let uv=painted_surface(s.point,n);
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    var grease=0.;
    let reach=1.-smoothstep(0.0018,0.009,sqrt(dot(dx,dx)+dot(dy,dy)));
    if reach>0. && !inside {
        let accessible=1.-smoothstep(1.38,1.91,(s.local.z+0.5)*s.size.z);
        grease=handling(uv,dx,dy,unpack4x8unorm(s.stock).x)*reach*accessible;
    }
    let rough=clamp(finish+0.47*grease,0.04,0.91);
    let fres=fresnel(cos_i,vec3f(0.042)).x;
    let absorption=(density+0.109*grease)/max(0.51,cos_i);
    let alpha=fres+(1.-fres)*absorption;
    let r=reflect(ray,n);
    let sky=textureSampleLevel(dome,linear_filter,r,rough*3.).rgb;
    let light=mix(radiance(s.point,r,rough),sky,0.44*smoothstep(-0.4,0.6,r.z));
    let residue=mix(tint,vec3f(0.224,0.205,0.159),0.73*dirt);
    let haze=residue*(0.14*flight.ambient.rgb+bounce(s.point+0.12*n,n));
    let color=mix(haze,airframe_reflection(s.point,r,rough,light),fres/alpha);
    return vec4f(mist(color,ray,length(delta),s.clip.xy),alpha);
}
@fragment fn inside_pane(s:Surface)->@location(0) vec4f{return pane(s,true);}
@fragment fn outside_pane(s:Surface)->@location(0) vec4f{return pane(s,false);}
