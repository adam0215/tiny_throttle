// The wet edge is a folded extension of the displaced water mesh. Sample
// the incident train just offshore; a dry height sample on the far side of
// the rock must not suppress the incoming front.
struct Breaker {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) slope:vec2f,
    @location(2) energy:f32,
    @location(3) gain:vec4f,
    @location(4) flow:vec4f,
    @location(5) lip:vec4f,
    @location(6) stretch:vec2f,
    @location(7) edge:vec2f,
}

// Horizontal reach, height, throw of the lip and air fraction. Only the
// upper rows fall forward. Both edges tuck into solid geometry or water.
const SECTION=array<vec4f,BREAKER_ROWS>(
    vec4f(-0.117,0.56,0.,0.11),
    vec4f(-0.016,0.81,0.009,0.29),
    vec4f(0.004,0.946,0.045,0.76),
    vec4f(0.027,1.,0.124,1.),
    vec4f(0.065,0.95,0.154,0.93),
    vec4f(0.083,0.79,0.142,0.88),
    vec4f(0.093,0.64,0.079,0.68),
    vec4f(0.156,0.45,0.021,0.54),
    vec4f(0.228,0.35,0.,0.46),
    vec4f(0.365,0.25,0.,0.32),
    vec4f(0.512,0.168,0.,0.23),
    vec4f(0.657,0.084,0.,0.14),
    vec4f(0.81,0.018,0.,0.05),
    vec4f(1.,-0.085,0.,0.)
);

fn profile(i:u32,span:f32,head:f32,roll:f32)->vec2f{
    let s=SECTION[i];
    return vec2f((s.x+roll*s.z)*span,s.y*head);
}

// Include vertical momentum as the front steepens, before it reaches
// maximum elevation. The same load launches free drops in runup.rs.
fn incident_load(h:f32,rise:f32,approach:f32,incidence:f32,post:bool)->f32{
    let drive=max(0.,h+0.046*rise+0.038*approach)+0.128*max(0.,rise)+0.044*max(0.,approach);
    return drive*(0.52+0.48*incidence)*select(1.95,1.21,post);
}

fn breaker_head(pulse:f32,bias:f32,post:bool)->f32{
    let lift=select(0.151,0.073,post);
    return 0.17*(1.-exp2(-9.24*lift*pulse*bias));
}

@vertex
fn runup(@builtin(vertex_index) id:u32,
    @location(0) a:vec4f, @location(1) face_a:vec4f,
    @location(2) b:vec4f, @location(3) face_b:vec4f)->Breaker {
    let second=(id&1u)!=0u;
    let edge=select(a,b,second);
    let point=edge.xy;
    let out=edge.zw;
    let face=select(face_a,face_b,second);
    let climb=face.xy;
    let post=face.z>0.;
    let t=flight.location.y;
    let range=distance(flight.eye_showcase.xyz,vec3f(point,mean_level()));
    let weight=(1.-smoothstep(5.5,BREAKER_REACH,range))*face.w;
    let incoming=BANDS[0].direction;
    let facing=dot(-out,incoming);
    let incidence=smoothstep(-0.88,1.,facing);
    let gauge=point+out*select(BANK_GAUGE,POST_GAUGE,post);
    // A pressure maximum travels from the upstream face around the
    // post. The reflected front then runs out across the incoming wave.
    let i=id/2u;
    let u=SECTION[i];
    let delay=select(0.,min(0.32,face.z*1.35)*(1.-incidence),post);
    let extent=select(0.55,0.33,post);
    let lag=BREAK_DELAY+extent*max(0.,u.x)*1.24;
    let wave=elevation(gauge,t-delay-lag);
    let wake=disturbance(gauge);
    let approach=dot(wave.xy+wake.xy,out);
    let inflow=incident_load(wave.z,wave.w,approach,incidence,post);
    let surge=max(0.,wake.z*1.18+0.033*dot(wake.xy,out));
    let force=inflow+surge;

    // Break the line into travelling tongues, with a shorter scale at
    // the lip. The tooth pattern is carried by the local orbital motion.
    let sweep=dot(point,vec2f(7.5,5.3))-3.72*t+2.13*out.y+28.*wave.z;
    let skew=dot(point,vec2f(-33.1,26.4))+4.1*t+1.6*sin(sweep)+0.91*out.x;
    let ragged=0.68*sin(sweep)+0.43*sin(skew)
        +0.18*sin(dot(point,vec2f(53.6,50.5))-7.01*t+skew*0.4+1.5*out.x);
    let impact=smoothstep(0.002,0.026,force);
    let jet=smoothstep(0.25,1.43,ragged)*impact;
    let pulse=1.-exp2(-force*51.);
    let head=weight*breaker_head(pulse,0.96+0.31*ragged*u.w+0.32*jet,post);
    let drain=smoothstep(-0.04,0.09,-wave.w);
    let span=extent*(0.78+0.25*drain+0.056*ragged);
    let roll=smoothstep(0.006,0.052,head)*(0.19+0.72*drain+0.42*jet);
    let section=profile(i,span,head,roll);
    let tangent=profile(min(BREAKER_ROWS-1u,i+1u),span,head,roll)-profile(max(1u,i)-1u,span,head,roll);
    // Turn the fast part of the crest around the post. The foot of
    // the sheet stays fixed, even when the flow is almost tangential.
    let along=incoming+facing*out;
    let slide=along*select(0.,2.1*head*u.z,post);
    let at=point+out*section.x+slide+climb*(wave.z+wake.z+section.y);
    let base=local_train(at,t);
    let h=base.z+disturbance(at).z;
    // Sink the unloaded profile completely below the grid. A second
    // reflective skin at slack water would leave a bright ring.
    let raised=weight*smoothstep(0.,0.012,head);
    let z=h+section.y-mix(0.018,0.,raised)-0.011*smoothstep(0.56,1.,u.x);
    let p=vec3f(at,mean_level()+z);
    let slope=normalize(vec2f(-tangent.y,tangent.x+dot(climb,out)*tangent.y));
    let normal=vec3f(out*slope.x,slope.y);
    let edge_weight=raised*u.w;
    let air=saturate(0.46*pulse+0.30*jet+0.37*impact+0.145*ragged);
    let lip=vec4f(raised*(normal-vec3f(0.,0.,1.)),edge_weight*air);
    let gain=shore_gain(at);
    let flow=channel_at(at);
    let energy=saturate(9.3*length(base.xy)+0.97*abs(wave.w)+0.27*length(flow.xy*2.-1.));
    let stretch=out*(section.y*0.86);
    return Breaker(flight.vp*vec4f(p,1.),p,base.xy,energy,gain,flow,lip,stretch,vec2f(u.w,impact));
}

struct Sheets {
    @location(0) color:vec4f,
    @builtin(sample_mask) mask:u32,
}

@fragment
fn white_water(i:Breaker)->Sheets {
    let dx=dpdx(i.point);
    let dy=dpdy(i.point);
    let raw=cross(dy,dx);
    let normal=i.lip.xyz+vec3f(0.,0.,1.);
    let side=raw*inverseSqrt(max(1.e-24,dot(raw,raw)));
    let height=length(i.stretch);
    let shape=normalize(mix(normal,side,0.31*smoothstep(0.001,0.023,height)));
    let gain=smoothstep(0.005,0.052,height)*i.edge.y;
    let skin=gain*smoothstep(0.59,1.,i.edge.x);
    // A dense sheet at the root thins into holes and beads at the lip.
    // Filter the void fraction back to its mean below pixel resolution.
    let t=flight.location.y;
    let q=i.point-vec3f(0.21*i.stretch,t*0.16);
    let coarse=solid_field(q*vec3f(48.,48.,35.));
    let fine=solid_field(q*vec3f(118.,118.,84.));
    let pores=0.43*coarse.x+0.19*coarse.y+0.25*fine.x+0.13*fine.y;
    let aa=1.-smoothstep(0.0018,0.0105,pixel_span(dx,dy));
    let holes=smoothstep(0.27,0.61,pores);
    let air=i.lip.w*(1.+gain*aa*(0.39*holes+0.17*fine.y-0.37));
    let lip=vec4f(shape-vec3f(0.,0.,1.),air);
    let color=water_light(i.point,i.slope,i.energy,dx.xy,dy.xy,i.clip.xy,i.gain,i.flow,lip,i.stretch);
    let coverage=saturate(1.-skin*mix(0.24,1.3*(1.-holes),aa));
    let taps=u32(round(f32(SHEET_SAMPLES)*coverage));
    return Sheets(output_light(color),(1u<<taps)-1u);
}
