// The reflected camera shares the actual camera's FOV, pitch and roll. A
// surface at z = h projects to the same pixel in both views before distortion.
struct Mirrored {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) tint:vec3f,
    @location(2) normal:vec3f,
    @location(3) above:f32,
    @location(4) emission:f32,
}

fn mean_level()->f32{return flight.water.x;}

// The scenery profiler rotates all three modes on the same live scene.
fn water_mode()->f32{return select(WATER_MODE,flight.location.z,LIVE || PRESET.x!=0u);}

fn reflect_geometry(p:vec3f,n:vec3f,tint:vec3f,h:f32)->Mirrored{
    let clip=flight.vp*vec4f(p.xy,2.*h-p.z,1.);
    return Mirrored(vec4f(clip.xy*MIRROR_APERTURE,clip.zw),p,tint,n,p.z-h,0.);
}

fn reflect_model(i:Instance,h:f32)->Mirrored{
    let m=transform(i);
    let s=vec3f(length(m[0]),length(m[1]),length(m[2]));
    let p=m*vec4f(i.p,1.);
    let n=normalize(m*vec4f(i.normal/(s*s),0.));
    var reflected=reflect_geometry(p,n,i.color.rgb,h);
    reflected.emission=select(0.,1.72*abs(flight.ambient.w),finish_tag(i)==2. || finish_tag(i)==16.);
    return reflected;
}

@vertex
fn mirror_model(i:Instance)->Mirrored{return reflect_model(i,mean_level());}
@vertex
fn mirror_quay(i:Instance)->Mirrored{return reflect_model(i,flight.water.w);}

// Use the full aircraft even in FPV. The swept rotor envelope is translucent
// in the primary view and must never seal the sky in this opaque pass.
@vertex
fn mirror_airframe(i:CraftVertex,@builtin(instance_index) plane:u32)->Mirrored{
    let pose=airframe_pose(i);
    let h=select(mean_level(),flight.water.w,plane==1u);
    var image=reflect_geometry(pose.point,pose.normal,pose.color.rgb,h);
    if pose.clip.z<0. || i.swatch.w==7. {image.clip=vec4f(0.,0.,-1.,1.);}
    return image;
}

@vertex
fn relief_mirror(i:GroundVertex)->Mirrored{
    let tint=soil_tint(i.tint.rgb,soil_weights(i.normal_silt.w).x*0.68);
    var ground=reflect_geometry(i.position,ground_normal(i),tint,mean_level());
    if CLIP_CHANNEL && flight.scatter.a>0. {
        // The rough reflection samples both sides of the waterline.
        // Leave a narrow apron of bank for these taps, always above
        // the reflected eye. Keep the actual water surface unchanged.
        let clearance=max(0.,flight.eye_showcase.z-mean_level());
        let damp=1.-smoothstep(0.06,1.26,ground.above);
        ground.tint=mix(tint,vec3f(0.29,0.32,0.155),0.44*damp)*(0.91-0.18*damp);
        ground.above+=0.015+min(0.105,0.32*clearance);
    }
    return ground;
}

@fragment
fn reflection_radiance(i:Mirrored)->@location(0) vec4f{
    if i.above<0.015 {discard;}
    return reflected_color(i);
}

@fragment
fn dry_reflection(i:Mirrored)->@location(0) vec4f{
    return reflected_color(i);
}

@fragment
fn aircraft_light(i:Mirrored)->@location(0) vec4f{
    if i.above<0.015 {discard;}
    let n=normalize(i.normal);
    let at=flight.eye_showcase.xyz;
    let eye=vec3f(at.xy,2.*(i.point.z-i.above)-at.z);
    let v=normalize(eye-i.point);
    let r=reflect(-v,n);
    let sun=visibility(i.point+n*0.008);
    let key=flight.key.rgb*(1.72*sun*saturate(dot(n,flight.sun.xyz)));
    // Keep a soft underside bounce and a narrow highlight along the
    // motor bells without a second material or environment lookup.
    let sky=flight.ambient.rgb*(0.49+0.24*n.z);
    let rim=vec3f(0.044+0.25*schlick(dot(v,n)));
    let accent=flight.ambient.rgb*(0.52+0.37*r.z)+flight.key.rgb*sun*beads(r);
    let rgb=linear_rgb(i.tint)*(key+sky)+rim*accent;
    return vec4f(rgb,1.);
}

fn reflected_color(i:Mirrored)->vec4f{
    let n=normalize(i.normal);
    var key=saturate(dot(n,flight.sun.xyz));
    if key>0. {key*=visibility(i.point+n*0.068);}
    let basis=vec4f(1.,n);
    let sky=0.78*max(vec3f(0.04),vec3f(dot(basis,flight.skylight[0]),dot(basis,flight.skylight[1]),dot(basis,flight.skylight[2])));
    let delta=i.point-flight.eye_showcase.xyz;
    let color=pigment(i.tint)*(flight.ambient.rgb*sky+flight.key.rgb*(1.72*key)+i.emission);
    let distance=length(delta);
    let ray=delta/max(distance,1e-8);
    return vec4f(mix(color,airlight(ray),room_mist(ray,distance)),1.);
}

// Sky is a separate continuous field. Use it where the reflected scene runs
// off screen, including around the border of distorted reflection samples.
fn planar_light(p:vec3f,r:vec3f,quay:bool)->vec3f{
    let h=select(mean_level(),flight.water.w,quay);
    if choices().z==0u || water_mode()<2. || (!quay && flight.location.w<=0.) {
        return textureSampleLevel(dome,linear_filter,r,0.).rgb;
    }
    // Project the perturbation in world space. A screen-space shift changes
    // its length on roll, and fading to sky inside the screen reveals a band.
    // Reflect the hit itself across the *mean* plane before projecting.
    // The waves displace the ray origin as well as turning its direction.
    let origin=vec3f(p.xy,select(2.*h-p.z,h,quay));
    let direction=vec3f(r.xy,-r.z);
    var travel=4.7;
    if choices().x==0u {
        // A close aircraft subtends a larger angle than distant masts.
        // Estimate the path near the body and ease back over a rotor span.
        let body=flight.body[3].xyz-p;
        let d2=dot(body,body);
        if d2<22.09 {
            let along=max(0.,dot(body,r));
            let offset=body-along*r;
            let width=flight.mirror.x+0.102*along;
            let blend=1.-smoothstep(0.81,4.,dot(offset,offset)/(width*width));
            travel=mix(4.7,sqrt(d2),blend);
        }
    }
    let clip=flight.vp*vec4f(origin+direction*travel,1.);
    let q=0.5+vec2f(0.5,-0.5)*MIRROR_APERTURE*clip.xy/max(0.001,clip.w);
    let w=(1.-smoothstep(0.477,0.5,max(abs(q.x-0.5),abs(q.y-0.5))))*select(flight.location.w,1.,quay);
    if w<=0. {return textureSampleLevel(dome,linear_filter,r,0.).rgb;}
    let uv=vec2f(q.x,(q.y+f32(quay))*select(1.,0.5,wet_deck()));
    var t=vec4f(0.);
    if quay {
        t=textureSampleLevel(plane_light,linear_filter,uv,0.);
    }else{
        // A symmetric footprint in reflection texels survives banking without
        // following noisy screen-space derivatives across distorted masts.
        // Filter premultiplied colour and coverage together, then add sky.
        let pixel=1./vec2f(textureDimensions(plane_light));
        let u=pixel*vec2f(0.87,0.416);
        let v=pixel*vec2f(-0.416,0.87);
        t=0.25*(textureSampleLevel(plane_light,linear_filter,uv+u,0.)+
                textureSampleLevel(plane_light,linear_filter,uv-u,0.)+
                textureSampleLevel(plane_light,linear_filter,uv+v,0.)+
                textureSampleLevel(plane_light,linear_filter,uv-v,0.));
    }
    // An opaque reflected wall covers the sky completely. Avoid the cube
    // fetch there, including the large contiguous areas beneath jetties.
    if t.a*w>=1. {return t.rgb;}
    let sky=textureSampleLevel(dome,linear_filter,r,0.).rgb;
    return sky*(1.-t.a*w)+t.rgb*w;
}

struct Swell {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) slope:vec2f,
    @location(2) energy:f32,
    @location(3) gain:vec4f,
    @location(4) flow:vec4f,
}

fn shore_sample(p:vec2f,layer:vec2f)->vec4f{
    let uv=clamp(p/flight.water.y+256.,vec2f(0.),vec2f(512.));
    return textureSampleLevel(ground_light,linear_filter,(uv+0.5+513.*layer)/vec2f(textureDimensions(ground_light)),0.);
}

fn bed_at(p:vec2f)->vec3f{
    let data=shore_sample(p,vec2f(0.));
    return vec3f(16.*(data.r+data.g/255.)-8.,(data.ba-0.5)*4.);
}
fn shore_gain(p:vec2f)->vec4f{return shore_sample(p,vec2f(1.,0.));}
fn channel_at(p:vec2f)->vec4f{return shore_sample(p,vec2f(0.,1.));}

struct GravityWave {
    direction:vec2f,
    k:f32,
    omega:f32,
    amplitude:f32,
    delay:f32,
    echo:bool,
}

struct WaveSite {
    q:vec2f,
    t:f32,
    shape:vec4f,
    shift:f32,
    dx:vec2f,
    dy:vec2f,
    grad:mat3x2f,
    jacobian:mat2x2f,
}

// The optical footprint and the breaking crest share a phase and slope.
// Accumulate both in band order. Filtering loses information, so never
// try to reconstruct the crest by dividing by a near-zero weight.
fn wave_term(wave:GravityWave,site:WaveSite)->mat2x4f{
    let angle=wave.k*(dot(site.q,wave.direction)+site.shift)-wave.omega*(site.t+wave.delay);
    let gradient=wave.k*(wave.direction+site.jacobian*wave.direction+site.grad[1]);
    let span=vec2f(dot(site.dx,gradient),dot(site.dy,gradient));
    let weight=1./(1.+0.065*dot(span,span));
    let echo=select(1.,site.shape.z,wave.echo);
    let height=site.shape.x*wave.amplitude*echo;
    let gain=site.grad[0]*echo+select(vec2f(0.),site.grad[2]*site.shape.x,wave.echo);
    let slope=gradient*(cos(angle)*height)+gain*(wave.amplitude*sin(angle));
    let variance=height*height*dot(gradient,gradient)*(1.-weight*weight)*0.5;
    let crest=vec3f(slope,sin(angle)*height);
    return mat2x4f(vec4f(crest*weight,variance),vec4f(crest,0.));
}

// A pixel integrates a small patch of the surface. Attenuate each wave
// along its projected phase gradient and carry the lost slope variance
// into the sun lobe. Geometry and foam use a zero-area footprint.
fn wave_packet(p:vec2f,t:f32,shape:vec4f,dx:vec2f,dy:vec2f,grad:mat3x2f)->mat2x4f{
    let phase=vec2f(dot(p,WARP_X),dot(p,WARP_Y));
    let q=p+WARP_SIZE*sin(phase);
    let deriv=WARP_SIZE*cos(phase);
    let jacobian=mat2x2f(WARP_X*deriv.x,WARP_Y*deriv.y);
    let shift=2.*shape.y-1.;
    return wave_sum(WaveSite(q,t,shape,shift,dx,dy,grad,jacobian));
}

fn train(p:vec2f,t:f32,shape:vec4f)->vec3f{
    return wave_packet(p,t,shape,vec2f(0.),vec2f(0.),mat3x2f())[1].xyz;
}

// Differentiate the bilinear gain, phase and echo with the same four
// samples as WaterField::sample. This runs on the water mesh. The distant
// normal field uses only the smoothly varying wave and its pixel footprint.
fn local_train(p:vec2f,t:f32)->vec3f{
    let uv=p/flight.water.y+256.;
    let at=clamp(uv,vec2f(0.),vec2f(512.));
    let tile=min(vec2i(at),vec2i(511));
    let f=at-vec2f(tile);
    let origin=tile+vec2i(513,0);
    let a=textureLoad(ground_light,origin,0).xyz;
    let b=textureLoad(ground_light,origin+vec2i(1,0),0).xyz;
    let c=textureLoad(ground_light,origin+vec2i(0,1),0).xyz;
    let d=textureLoad(ground_light,origin+vec2i(1,1),0).xyz;
    let cross_term=d-c-b+a;
    let value=a+f.x*(b-a)+f.y*(c-a+f.x*cross_term);
    let delta=select(vec2f(0.),vec2f(1./flight.water.y),uv==at);
    let scale=vec3f(1.,2.,1.);
    let gx=(b-a+f.y*cross_term)*scale*delta.x;
    let gy=(c-a+f.x*cross_term)*scale*delta.y;
    return wave_packet(p,t,vec4f(value,0.),vec2f(0.),vec2f(0.),transpose(mat2x3f(gx,gy)))[1].xyz;
}

@vertex
fn ocean(@builtin(vertex_index) id:u32,@location(0) section:vec3f)->Swell{
    let cell=vec2f(f32(id%145u),f32(id/145u))-72.;
    let axis=cell/72.;
    let r2=axis*axis;
    var offset=0.18*cell+axis*r2*(44.+1750.*r2*r2*r2);
    var xy=flight.eye_showcase.xy+offset;
    let channel_grid=CLIP_CHANNEL && flight.scatter.a>0.;
    if channel_grid {
        // The banks rise well above the highest wave before ±7 m. Snap
        // rows to the same 2 m intervals and diagonal as the ground.
        let t=f32(id/85u)*(1./12.);
        let u=f32(id%85u)*(1./6.)-7.;
        let centre=select(mix(section.x,section.y,t),section.y,id>=1020u);
        xy=vec2f(centre+u,section.z+2.*t);
        offset=xy-flight.eye_showcase.xy;
    }
    let amp=1.-smoothstep(select(7.,15.,channel_grid),23.,length(offset));
    var wave=vec3f(0.);
    if amp>0. {wave=local_train(xy,flight.location.y);}
    let p=vec3f(xy,mean_level()+wave.z*amp);
    // Resolve the three advected crests once per vertex inside the
    // dense part of the grid. The overlap covers a full ring of cells.
    var energy=0.;
    var gain=vec4f(0.);
    var flow=vec4f(0.);
    if dot(offset,offset)<select(100.,529.,channel_grid) {
        gain=shore_gain(xy);
        if channel_grid || gain.w<0.24 {flow=channel_at(xy);}
        if gain.w<0.24 {
            let t=flight.location.y;
            energy=wash(xy,t,gain,flow.xy*2.-1.,train(xy,t,gain));
        }
    }
    return Swell(flight.vp*vec4f(p,1.),p,wave.xy*amp,energy,gain,flow);
}

fn short_waves(p:vec2f,dx:vec2f,dy:vec2f)->vec4f{
    let t=flight.location.y;
    let a=textureSampleGrad(grain_maps,detail_filter,p*0.116+vec2f(0.012,-0.030)*t,8,dx*0.116,dy*0.116);
    let r=mat2x2f(0.135,0.204,-0.204,0.135);
    let b=textureSampleGrad(grain_maps,detail_filter,r*p+vec2f(-0.032,-0.027)*t,8,r*dx,r*dy);
    // Pull the second slope back through the same rotation as its UVs.
    let slope=(a.xy-0.5)+(b.xy-0.5)*r*(0.63/length(r[0]));
    return vec4f(slope,a.z+b.z-1.,a.w+b.w);
}

fn drift_at(current:vec2f)->vec2f{
    // Wind transports capillary detail across the swell. Use this same
    // offset for reflected light on hulls and refraction on the seabed.
    let t=flight.location.y;
    return current*(1.9*sin(t*0.41))+flight.wind.xy*(0.012*t);
}

// A crest focuses transmitted light, a trough focuses reflected light.
// Filter the same curvature field as the surface through the projected
// footprint and lose contrast as the capillary waves become unresolved.
fn light_web(p:vec2f,dx:vec2f,dy:vec2f,focus:f32)->f32{
    let wave=short_waves(p,1.42*dx,1.42*dy);
    let offset=abs(wave.z-focus);
    return (1.-smoothstep(0.,0.12,offset))*(1.-saturate(wave.w*1.8));
}

// A height interval on each footprint distinguishes solid hulls from
// overhanging decks. Both block light, but only the former displace water.
fn water_path(p:vec3f)->f32{
    let span=shore_sample(p.xy,vec2f(1.)).zw*16.;
    let z=p.z-mean_level();
    let bottom=max(span.x,-bed_at(p.xy).x);
    return smoothstep(-0.02,0.12,z-bottom)*smoothstep(0.,0.19,span.y-z);
}

// Evaluate the reflected solar path backwards. Reject a dry, shaded or
// occluded source before evaluating the animated caustic. The height term
// in the Jacobian keeps the projected mesh stable on vertical receivers.
fn reflected_web(p:vec3f,n:vec3f,dx:vec3f,dy:vec3f,d:f32)->vec3f{
    let z=p.z-mean_level();
    if water_mode()<1. || z<0. || z>3.9 || d>55. || n.z>0.72 {return vec3f(0.);}
    let sun=flight.sun.xyz;
    let incoming=vec3f(sun.xy,-sun.z);
    let incidence=dot(incoming,n);
    if incidence<=0. || sun.z<0.065 {return vec3f(0.);}
    let gradient=sun.xy/sun.z;
    let q=p.xy+gradient*z;
    let field=shore_gain(q);
    if field.x<0.012 || bed_at(q).x<=0. {return vec3f(0.);}
    let lift=vec3f(q,mean_level()+0.062);
    let channel=channel_at(q);
    var visible=visibility(lift)*(1.-channel.z);
    if visible<=0. {return vec3f(0.);}
    let end=p+n*0.07;
    visible*=water_path(mix(lift,end,0.28))*water_path(mix(lift,end,0.62))*water_path(mix(lift,end,0.86));
    if visible<=0. {return vec3f(0.);}
    let wave=train(q,flight.location.y,field);
    let bend=wave.xy*(2.5+z)-gradient*wave.z;
    let drift=drift_at(channel.xy*2.-1.);
    let focus=light_web(q+bend-drift,dx.xy+gradient*dx.z,dy.xy+gradient*dy.z,-0.24/(0.6+z));
    let fade=(1.-smoothstep(1.45,3.9,z))*(1.-smoothstep(34.,55.,d));
    let flux=incidence*visible*fade*(0.024+focus*sqrt(field.x)*1.61)/(1.+z*0.62);
    return flight.key.rgb*vec3f(0.63,0.89,1.)*flux;
}

// All three waterlines use the same point, refraction and echo. Sample
// only their elevations. The film needs no normals or pixel variance.
struct TideSite {
    q:vec2f,
    shift:f32,
    echo:f32,
    time:f32,
}

// One phase per wave. Recover both previous elevations by rotating
// sin/cos through the fixed time offsets emitted with the spectrum.
fn height_term(wave:GravityWave,site:TideSite,lag:vec4f)->vec3f{
    let phase=wave.k*(dot(site.q,wave.direction)+site.shift)-wave.omega*(site.time+wave.delay);
    let height=wave.amplitude*select(1.,site.echo,wave.echo);
    let s=sin(phase);
    return vec3f(s,s*lag.xy+cos(phase)*lag.zw)*height;
}

fn water_marks(p:vec2f,t:f32,f:vec4f)->vec3f{
    let phase=vec2f(dot(p,WARP_X),dot(p,WARP_Y));
    let q=p+WARP_SIZE*sin(phase);
    return height_sum(TideSite(q,2.*f.y-1.,f.z,t))*f.x;
}

// Reconstruct the recent wet front from the same deterministic train as
// the flight kernel. Capillary uptake and evaporation differ by substrate.
fn wet_front(p:vec2f,z:f32,t:f32,f:vec4f,wick:f32,grain:f32)->vec2f{
    let contact=0.018+0.061*f.x+0.03*grain;
    let capillary=0.05+wick*(0.211+0.154*f.x)+0.117*grain;
    // The echo, like the gain, is UNORM. The present mark bounds the
    // maximum from below, and neither delayed mark can exceed a crest.
    // Outside this interval both smoothsteps have already saturated.
    let bound=MAX_RISE*f.x+0.00001;
    if z>max(contact+0.044+bound,capillary+0.49*bound) {return vec2f(0.);}
    if z<min(contact-bound,0.018-0.49*bound) {return vec2f(1.);}
    let marks=water_marks(p,t,f);
    let high=max(marks.x,max(marks.y-0.011,marks.z-0.027));
    let film=1.-smoothstep(contact,contact+0.044,z-high);
    let damp=1.-smoothstep(0.018,capillary,z-high*0.49);
    return vec2f(film,damp);
}

fn film_at(p:vec3f,wick:f32,grain:f32)->vec2f{
    let z=p.z-mean_level();
    if water_mode()<1. || abs(z)>0.88 {return vec2f(0.);}
    let f=shore_gain(p.xy);
    if bed_at(p.xy).x< -0.92 {return vec2f(0.);}
    return wet_front(p.xy,z,flight.location.y,f,wick,grain);
}

// Solve z(t) + depth(xy(t)) = 0 against the static height field. Bound
// every correction and fall back at vertical banks and opaque obstacles.
fn trace_bed(p:vec3f,ray:vec3f,bed:vec3f)->vec3f{
    let z=p.z-mean_level();
    let guess=max(0.,bed.x+z)/max(0.35,-ray.z);
    var t=guess;
    var field=bed_at(p.xy+ray.xy*t);
    for(var step=0;step<2;step++){
        let residual=z+ray.z*t+field.x;
        let derivative=ray.z+dot(ray.xy,field.yz);
        if derivative> -0.17 || abs(residual)<0.012 {break;}
        t=clamp(t-clamp(residual/derivative,-1.2,1.2),0.,6.);
        field=bed_at(p.xy+ray.xy*t);
    }
    let error=abs(z+ray.z*t+field.x);
    let hit=p.xy+ray.xy*t;
    let blocked=channel_at(mix(hit,p.xy,0.5)).z;
    let trust=(1.-smoothstep(0.035,0.21,error))*(1.-smoothstep(0.15,0.66,blocked));
    return vec3f(mix(p.xy,hit,trust),mix(guess,t,trust));
}

// Breakers leave a tail. Reconstruct three earlier samples along the
// current, so time and energy remain continuous across camera and LOD cuts.
fn wash(p:vec2f,t:f32,field:vec4f,drift:vec2f,f:vec3f)->f32{
    let last=train(p-drift*0.49,t-0.49,field);
    let old=train(p-drift*1.17,t-1.17,field);
    let slope=length(f.xy)+0.4*length(last.xy);
    let rise=max(0.,f.z-last.z)+0.58*max(0.,last.z-old.z);
    let force=4.8*slope+4.*rise+length(drift)*0.27;
    return smoothstep(0.17,0.66,force)*(1.-smoothstep(0.,2.8,16.*field.w));
}

fn water_light(p:vec3f,slope:vec2f,energy:f32,dx:vec2f,dy:vec2f,pixel:vec2f,gain:vec4f,flow_at:vec4f)->vec3f{
    let delta=p-flight.eye_showcase.xyz;
    let dist=length(delta);
    let ray=normalize(delta);
    // The stream's 1/6 m grid oversamples both 2 m flow maps. Hand
    // them back to the pixel shader before the first coarse section.
    let channel_grid=CLIP_CHANNEL && flight.scatter.a>0.;
    var field=gain;
    var flow=flow_at;
    if !channel_grid || dist>20. {
        let w=select(1.,smoothstep(20.,22.,dist),channel_grid);
        field=mix(gain,shore_gain(p.xy),w);
        flow=mix(flow_at,channel_at(p.xy),w);
    }
    let current=flow.xy*2.-1.;
    let bed=bed_at(p.xy);
    let time=flight.location.y;
    let current_shift=drift_at(current);
    let sample=short_waves(p.xy-current_shift,1.42*dx,1.42*dy);
    let footprint=pixel_span(vec3f(dx,0.),vec3f(dy,0.));
    // Only the stream keeps uniform spacing past 4 m. Keep the
    // variance calculation for grazing footprints in both grids.
    var waves:mat2x4f;
    let first=select(4.,10.,channel_grid);
    let far_wash=select(4.,17.,channel_grid);
    if dist>first || footprint>select(0.008,0.036,channel_grid) {
        waves=wave_packet(p.xy,time,field,dx,dy,mat3x2f());
    }
    let packet=waves[0];
    let swell=mix(slope,packet.xy,smoothstep(first,first+8.,dist));
    let calm=0.083+0.917*field.x;
    let channel=shore_sample(p.xy,vec2f(1.));
    let bank=channel.xy*2.-1.;
    let reach=field.w*16.;
    // An incident wave and a weaker dispersive wake at nearby wet edges.
    // Both are local slopes, below the bandwidth of the contact surface.
    let edge=1.-smoothstep(0.12,2.4,reach);
    let wash_phase=reach*11.7+time*5.61+sample.z*1.72;
    let eddy=(bank+current*0.3)*sin(wash_phase)*edge*0.021*(field.x+length(current));
    var bend=sample.xy*0.096*calm+swell+eddy;
    let jet=rotor_jet(p);
    if jet.z>0. {
        let radius=length(jet.xy);
        let ceiling=channel.w*16.;
        let open=smoothstep(-0.02,0.07,ceiling+mean_level()-flight.body[3].z);
        // Disturb the short capillary rings with the incident slope and the
        // oblique jet. Only this optical band responds to the rotors.
        let phase=radius*39.-time*23.+dot(jet.xy,flight.body[2].xy)*6.7;
        let wake=(1.-smoothstep(0.14,1.4,radius))*sin(phase+2.3*sample.z+dot(bend,jet.xy)*22.);
        // The narrow annulus below the props carries most of the chop.
        // Outside it the falling sheet spreads and loses radial pressure.
        let falloff=1./(1.+3.8*radius*radius);
        bend+=jet.xy*(0.153*wake*jet.z*open*falloff);
    }
    let impact=contact_wave(p.xy,footprint);
    let n=normalize(vec3f(-bend-impact.xy,1.));
    let r=reflect(ray,n);
    let reflectance=fresnel(dot(-ray,n),vec3f(0.0204));
    let mirror=planar_light(p,r,false);
    let incident=direct_shadow(p,vec3f(0.,0.,1.));
    let sea=flight.scatter.rgb*(1.-0.65*flow.w);
    var body=sea;
    if bed.x<4.4 {
        let refracted=refract(ray,n,0.7502);
        let hit=trace_bed(p,refracted,bed);
        let transmittance=exp(-vec3f(1.38,0.72,0.56)*hit.z);
        let bottom=textureSampleGrad(decal_map,detail_filter,hit.xy*0.32,8,dx*0.32,dy*0.32);
        // Trace the *sun* back through the mean surface at the bed hit.
        // The view ray can enter in sunlight and land in a pier's shadow.
        let solar=refract(-flight.sun.xyz,vec3f(0.,0.,1.),0.7502);
        let depth=max(0.,-refracted.z*hit.z+mean_level()-p.z);
        let entrance=hit.xy+solar.xy*(depth/solar.z);
        let path=channel_at(entrance);
        let open=smoothstep(0.,0.09,bed_at(entrance).x)*(1.-path.z);
        var gain=0.47;
        // A shaded or blocked entrance contributes no focused sunlight.
        // Skip both filtered capillary layers under piers and hulls.
        if open>0. {
            let lit=open*visibility(vec3f(entrance,mean_level()+0.03));
            if lit>0. {
                let drift=drift_at(path.xy*2.-1.);
                let light=light_web(entrance+swell*depth-drift,dx,dy,0.28/(0.55+depth));
                gain+=lit*(0.35+light*1.85);
            }
        }
        let rock=pigment(bottom.rgb)*vec3f(0.90,1.17,1.19)*gain;
        body=mix(sea,rock,transmittance);
    }
    let half=normalize(flight.sun.xyz-ray);
    // Variance of the linearised normal over one square pixel. This term
    // handles resolved wave curvature, packet.w the unresolved spectrum.
    let nx=dpdx(n);
    let ny=dpdy(n);
    let variance=(dot(nx,nx)+dot(ny,ny))/12.;
    let broadening=sqrt(max(0.,packet.w)+variance)+0.031*calm*smoothstep(0.12,1.,footprint);
    let rough=0.025+0.077*sample.a*calm+broadening;
    let sun=rough*rough/ggx_denominator(n,half,saturate(dot(n,half)),rough,0.);
    let spark=flight.key.rgb*min(6.,sun*0.025)*incident;
    let lit=body*(flight.ambient.rgb*vec3f(0.25,0.39,0.48)+electric(p)+flight.key.rgb*incident*0.77);
    let color=mix(lit,mirror,reflectance)+spark;
    var foam=0.;
    if field.w<0.2 && dist<110. {
        var power=energy;
        if dist>far_wash {
            power=mix(energy,wash(p.xy,time,field,current,waves[1].xyz),smoothstep(far_wash,far_wash+4.,dist));
        }
        foam=smoothstep(0.36,0.94,power+sample.z*0.68)*power;
        foam*=1.-smoothstep(60.,110.,dist);
    }
    foam=max(foam,impact.z*(0.39+0.52*sample.z));
    let bubbles=flight.ambient.rgb*vec3f(0.65,0.76,0.73)*(0.28+0.65*incident);
    return mist(mix(color,bubbles,foam),ray,dist,pixel);
}

@fragment
fn sea_surface(i:Swell)->@location(0) vec4f{
    let dx=dpdx(i.point.xy);
    let dy=dpdy(i.point.xy);
    if water_mode()<1. {return output_light(flight.scatter.rgb);}
    return output_light(water_light(i.point,i.slope,i.energy,dx,dy,i.clip.xy,i.gain,i.flow));
}
