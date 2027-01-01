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
    reflected.emission=select(0.,1.72*lamp_output(p),finish_tag(i)==2. || finish_tag(i)==16.);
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
fn planar_light(p:vec3f,r:vec3f,quay:bool,path:f32)->vec3f{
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
    var travel=path;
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
            travel=mix(path,sqrt(d2),blend);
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
    return mat2x4f(vec4f(crest*weight,variance),vec4f(crest,-wave.omega*height*cos(angle)));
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

// Bilinear complex amplitudes. Keep this gather identical to the fixed
// tick, including the phase derivatives on the two sides of a piling.
fn inside_basin(q:vec2f)->bool{
    return place_id()==3. && all(q>=vec2f(0.)) && all(q<vec2f(BASIN_SIZE-1));
}

fn response_grid(q:vec2f)->mat3x4f{
    let base=vec2i(q)+vec2i(0,2180);
    let uv=fract(q);
    let a=textureLoad(ground_light,base,0);
    let b=textureLoad(ground_light,base+vec2i(1,0),0);
    let c=textureLoad(ground_light,base+vec2i(0,1),0);
    let d=textureLoad(ground_light,base+vec2i(1,1),0);
    let mixed=d-c-b+a;
    let value=a+uv.x*(b-a)+uv.y*(c-a+uv.x*mixed);
    let scale=RETURN_STEP*255./BASIN_GRID;
    return mat3x4f((b-a+mixed*uv.y)*scale,(c-a+mixed*uv.x)*scale,
                    (value*255.-128.)*RETURN_STEP);
}

fn return_phase(t:f32)->vec4f{
    let a=RETURN_RATE*t;
    return vec4f(cos(a),sin(a)).xzyw;
}

fn returning(p:vec2f,t:f32)->vec3f{
    let uv=(p-BASIN_ORIGIN)/BASIN_GRID;
    if !inside_basin(uv) {return vec3f(0.);}
    return return_phase(t)*response_grid(uv);
}

// Differentiate the bilinear gain, phase and echo with the same four
// samples as WaterField::sample. This runs on the water mesh. The distant
// normal field uses only the smoothly varying wave and its pixel footprint.
fn elevation(p:vec2f,t:f32)->vec4f{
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
    var h=wave_packet(p,t,vec4f(value,0.),vec2f(0.),vec2f(0.),transpose(mat2x3f(gx,gy)))[1];
    let cell=(p-BASIN_ORIGIN)/BASIN_GRID;
    if inside_basin(cell) {
        let response=response_grid(cell);
        let phase=return_phase(t);
        let speed=dot(response[2],phase.yxwz*RETURN_RATE.xxyy*vec4f(-1.,1.,-1.,1.));
        h+=vec4f(phase*response,speed);
    }
    return h;
}

fn local_train(p:vec2f,t:f32)->vec3f{
    return elevation(p,t).xyz;
}

// Local height, slope and advected air. The pressure solver has a fixed
// world-space cell size and never depends on the viewer or pixel density.
fn disturbance(p:vec2f)->vec4f{
    if flight.wake.w==0. {return vec4f(0.);}
    let q=(p-flight.wake.xy)*flight.wake.z;
    if any(q<vec2f(0.)) || any(q>vec2f(95.)) {return vec4f(0.);}
    let uv=(q+vec2f(0.5,2052.5))/vec2f(textureDimensions(ground_light));
    let f=textureSampleLevel(ground_light,linear_filter,uv,0.);
    return vec4f((f.xyz*255.-128.)*(vec3f(0.5,0.5,0.0625)/127.),f.w)*flight.wake.w;
}

@vertex
fn ocean(@builtin(vertex_index) id:u32,@location(0) section:vec3f)->Swell{
    let cell=vec2f(f32(id%145u),f32(id/145u))-72.;
    let axis=cell/72.;
    let r2=axis*axis;
    var offset=0.105*cell+axis*r2*(39.+1750.*r2*r2*r2);
    var xy=flight.eye_showcase.xy+offset;
    let channel_grid=CLIP_CHANNEL && flight.scatter.a>0.;
    if !channel_grid && place_id()==3. {
        let x=id%SEA_SIDE;
        let y=id/SEA_SIDE;
        let a=flight.lattice[x/2u];
        let b=flight.lattice[y/2u];
        xy=vec2f(select(a.x,a.z,(x&1u)!=0u),select(b.y,b.w,(y&1u)!=0u));
        offset=xy-flight.eye_showcase.xy;
    }
    if channel_grid {
        // The banks rise well above the highest wave before ±7 m. Snap
        // rows to the same 2 m intervals and diagonal as the ground.
        let t=f32(id/85u)*(1./12.);
        let u=f32(id%85u)*(1./6.)-7.;
        let centre=select(mix(section.x,section.y,t),section.y,id>=1020u);
        xy=vec2f(centre+u,section.z+2.*t);
        offset=xy-flight.eye_showcase.xy;
    }
    let amp=1.-smoothstep(select(12.,15.,channel_grid),23.,length(offset));
    var wave=vec3f(0.);
    if amp>0. {wave=local_train(xy,flight.location.y);}
    let p=vec3f(xy,mean_level()+(wave.z+disturbance(xy).z)*amp);
    // Resolve the three advected crests once per vertex inside the
    // dense part of the grid. The overlap covers a full ring of cells.
    var energy=0.;
    var gain=vec4f(0.);
    var flow=vec4f(0.);
    if dot(offset,offset)<select(484.,529.,channel_grid) {
        gain=shore_gain(xy);
        flow=channel_at(xy);
        // Small buoy cuts can lie between the coarse shoreline samples.
        let uv=(xy-BASIN_ORIGIN)/BASIN_GRID;
        var edge=gain.w<0.18;
        if !edge && inside_basin(uv) {
            let at=uv+vec2f(0.5,2180.5+f32(BASIN_SIZE.y));
            edge=textureSampleLevel(ground_light,linear_filter,at/vec2f(textureDimensions(ground_light)),0.).z<0.74;
        }
        if edge {
            let t=flight.location.y;
            energy=wash(xy,t,gain,flow.xy*2.-1.,wave);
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
    let wave=train(q,flight.location.y,field)+returning(q,flight.location.y)+disturbance(q).xyz;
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
    let times=vec3f(t,t-0.42,t-1.11);
    var marks=height_sum(TideSite(q,2.*f.y-1.,f.z,t))*f.x;
    let cell=(p-BASIN_ORIGIN)/BASIN_GRID;
    if inside_basin(cell) {
        // Marks only need the height. Let the sampler interpolate the
        // coefficients. The flight normal still uses the four-tap gather.
        let uv=(cell+vec2f(0.5,2180.5))/vec2f(textureDimensions(ground_light));
        let v=(textureSampleLevel(ground_light,linear_filter,uv,0.)*255.-128.)*RETURN_STEP;
        marks+=vec3f(dot(v,return_phase(times.x)),dot(v,return_phase(times.y)),dot(v,return_phase(times.z)));
    }
    return marks;
}

fn transient_mark(p:vec2f)->f32{
    if flight.wake.w==0. {return -0.25;}
    let q=((p-flight.wake.xy)*flight.wake.z-1.)/3.;
    if any(q<vec2f(0.)) || any(q>vec2f(31.)) {return -0.25;}
    let uv=(q+vec2f(96.5,2052.5))/vec2f(textureDimensions(ground_light));
    return textureSampleLevel(ground_light,linear_filter,uv,0.).x*(0.5*flight.wake.w)-0.25;
}

// Reconstruct the recent wet front from the same deterministic train as
// the flight kernel. Capillary uptake and evaporation differ by substrate.
fn climbed_marks(marks:vec3f)->vec3f {
    if place_id()!=1. && place_id()!=3. {return marks;}
    // Incident pressure drives a thin film above the waterline. Leave
    // progressively less gloss at the two older, draining high-water marks.
    let head=1.-exp2(-max(marks,vec3f(0.))*95.);
    return marks+head*vec3f(0.069,0.055,0.026);
}

fn wet_front(p:vec2f,z:f32,t:f32,f:vec4f,wick:f32,grain:f32)->vec2f{
    let contact=0.018+0.061*f.x+0.03*grain;
    let capillary=0.05+wick*(0.211+0.154*f.x)+0.117*grain;
    // The echo, like the gain, is UNORM. The present mark bounds the
    // maximum from below, and neither delayed mark can exceed a crest.
    // Outside this interval both smoothsteps have already saturated.
    let inside=flight.wake.w>0. && all(abs(p-flight.wake.xy-vec2f(3.))<=vec2f(3.));
    let bound=MAX_RISE*f.x+0.00001+select(0.,RETURN_LIMIT,place_id()==3.)+select(0.,0.25*flight.wake.w,inside);
    let upper=bound+select(0.,0.069,place_id()==1. || place_id()==3.);
    if z>max(contact+0.044+upper,capillary+0.49*upper) {return vec2f(0.);}
    if z<min(contact-bound,0.018-0.49*bound) {return vec2f(1.);}
    let marks=climbed_marks(water_marks(p,t,f));
    let high=max(max(marks.x+disturbance(p).z,transient_mark(p)),max(marks.y-0.011,marks.z-0.027));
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

// Air collects where water piles up against a wall or opposing crests
// steepen. The old elevation follows the local current. Its load survives
// the following trough, including on an arbitrary seek in Studio.
fn wash(p:vec2f,t:f32,field:vec4f,drift:vec2f,f:vec3f)->f32{
    let a=p-drift*0.36;
    let b=p-drift*0.93;
    let last=train(a,t-0.36,field)+returning(a,t-0.36);
    let old=train(b,t-0.93,field)+returning(b,t-0.93);
    let rise=max(0.,f.z-last.z)+0.48*max(0.,last.z-old.z);
    let compression=length(f.xy)+0.52*length(last.xy);
    return saturate(6.7*compression+12.*rise+0.27*length(drift));
}

fn bubble_patch(p:vec2f,detail:f32)->vec4f{
    let scale=1./vec2f(textureDimensions(ground_light));
    let uv=fract(p)*127.+vec2f(128.5,2052.5);
    let cell=textureSampleLevel(ground_light,linear_filter,uv*scale,0.);
    let flecks=0.29*cell.y+0.46*cell.z+0.36*cell.w;
    var pores=0.;
    var rim=0.;
    if detail>0. {
        // Rotate the much smaller caps across the raft. Both populations
        // travel in the same material coordinates as the large windows.
        let q=vec2f(dot(p,vec2f(3.017,1.473)),dot(p,vec2f(-1.473,3.017)));
        let cap=fract(q)*127.+vec2f(608.5,2052.5);
        let bead=textureSampleLevel(ground_light,linear_filter,cap*scale,0.);
        pores=detail*(0.56*bead.x+0.38*bead.z-0.21);
        rim=detail*(0.48*bead.y+0.79*bead.w-0.18);
    }
    return vec4f(cell.x,flecks,pores,rim);
}

// A filtered pair of high and low bytes gives a submillimetre material
// displacement without an extra texture or a filterable half-float format.
fn foam_travel(q:vec2f,second:f32)->vec2f{
    let texel=clamp(q,vec2f(0.),vec2f(31.))+vec2f(96.5,2084.5+32.*second);
    let uv=texel/vec2f(textureDimensions(ground_light));
    let bytes=textureSampleLevel(ground_light,linear_filter,uv,0.);
    return (bytes.xy*256.+bytes.zw)*(255./65536.)-0.5;
}

// Far from the quad, reconstruct the drift at two ages. In the local grid
// sample the two integrated flow maps. Each is reset at a zero of its
// weight, so a change of direction carries the pores around with the foam.
fn froth(p:vec2f,flow:vec2f,t:f32,amount:f32,foot:f32,h:f32,tracer:f32)->f32{
    let detail=1.-smoothstep(0.006,0.055,foot);
    let average=0.62*smoothstep(0.09,0.86,amount);
    if detail<=0. || amount<0.015 {return average;}
    let age=fract(t*0.44+vec2f(0.,0.5))-0.5;
    let at=p+vec2f(h,-h)*0.017;
    let drift=flow*2.27;
    let caps=1.-smoothstep(0.0015,0.009,foot);
    let a=bubble_patch((at-age.x*drift)*1.76,caps);
    let b=bubble_patch((at-age.y*drift)*1.76+vec2f(0.39,0.87),caps);
    var holes=mix(a,b,abs(age.x)*2.);
    if tracer>0.002 {
        let q=((p-flight.wake.xy)*flight.wake.z-1.)/3.;
        let x=bubble_patch((p-foam_travel(q,0.))*1.76,caps);
        let y=bubble_patch((p-foam_travel(q,1.))*1.76+vec2f(0.39,0.87),caps);
        let phase=fract(floor(t*60.+0.0001)/36.);
        let first=0.5-0.5*cos(6.2831853*phase);
        holes=mix(holes,mix(y,x,first),smoothstep(0.002,0.042,tracer));
    }
    let fill=amount+0.36*holes.x+0.43*holes.y+0.24*h+0.33*holes.w-0.14*holes.z;
    // Thin margins break into bright caps. In thick patches leave dark
    // aerated windows and shade the interiors below the glinting rims.
    let gap=1.-smoothstep(0.015,0.39,holes.x+0.31*holes.y+0.16*h);
    let scatter=0.42+0.45*holes.y+0.13*holes.x+0.56*holes.w-0.39*holes.z;
    let white=smoothstep(0.71,1.045,fill)*scatter*(1.-0.76*gap);
    let margins=0.34*smoothstep(0.05,0.46,holes.w)*smoothstep(0.56,0.94,fill);
    return mix(average,max(white,margins)*smoothstep(0.02,0.44,amount),detail);
}

// A short capillary-gravity train below each disc. At k=144 rad/m,
// sqrt(g*k + sigma*k^3/rho) is about 40.4 rad/s. The pressure solver
// handles wavelengths longer than the grid pitch. Fade at Nyquist.
fn capillary_rings(p:vec2f,t:f32,grain:f32,foot:f32)->vec2f{
    var slope=vec2f(0.);
    for(var i=0u;i<4u;i++){
        let jet=flight.discs[i];
        let d=p-jet.xy;
        let r2=dot(d,d)*jet.z*jet.z;
        if jet.w>0. && r2<12.25 {
            let r=length(d);
            let u=r*jet.z;
            let phase=r*144.-t*40.4+f32(i)*2.4+3.1*grain;
            let turn=sin(21.*d.x+29.*d.y+f32(i)*2.1-9.2*t);
            let envelope=(1.-smoothstep(0.9,3.5,u))/(0.57+u*u);
            slope+=d*(jet.z*jet.w*envelope*sin(phase+1.6*turn));
        }
    }
    return slope*(0.133*(1.-smoothstep(0.007,0.022,foot)));
}

// The ray starts in water. Attenuate red over a shorter path than green
// and blue, with the same coefficients as the view from above.
// Three samples along the eye ray. Project each back through the
// refracted sun direction onto the same moving capillary pattern used
// above the waterline. The in-scattered light follows those shafts.
fn shaft_light(ray:vec3f,d:f32,sun:vec3f)->f32{
    let fall=sun.xy/sun.z;
    let eye=flight.eye_showcase.xy+flight.immersion.x*fall;
    let t=flight.location.y;
    let shift=t*vec2f(0.012,-0.030);
    let at=eye*0.116+shift;
    let path=(ray.xy-ray.z*fall)*min(3.,d)*0.116;
    let a=textureSampleLevel(grain_maps,detail_filter,at+path*0.17,8,2.1).z;
    let b=textureSampleLevel(grain_maps,detail_filter,at+path*0.48,8,2.8).z;
    let c=textureSampleLevel(grain_maps,detail_filter,at+path*0.82,8,3.3).z;
    return smoothstep(0.29,0.70,0.44*a+0.33*b+0.23*c);
}

fn water_path_light(color:vec3f,ray:vec3f,d:f32)->vec3f{
    let depth=flight.immersion.x;
    let trans=exp(-vec3f(1.38,0.72,0.56)*d);
    let lateral=flight.sun.xy*0.7502;
    let sunlight=vec3f(lateral,sqrt(1.-dot(lateral,lateral)));
    let forward=saturate(dot(ray,sunlight));
    let glow=0.025+0.27*forward+0.91*pow(forward,13.);
    let focus=shaft_light(ray,d,sunlight);
    let light=flight.ambient.rgb*(0.68+0.57*ray.z)
        +flight.key.rgb*(0.08+glow*(0.28+1.77*focus));
    let haze=flight.scatter.rgb*light*exp(-0.54*depth);
    return mix(haze,color,trans);
}

// In the near clip interval the mesh may miss the lens entirely. Close
// that gap against the local tangent at the eye. Fully submerged terrain
// tiles also use this background when culled from the land pass.
fn below_horizon(ray:vec3f)->vec3f{
    let eye=flight.eye_showcase.xyz;
    let up=normalize(vec3f(-flight.immersion.zw,1.));
    let cosine=dot(ray,up);
    if cosine>0.66 {
        let refraction=refract(ray,-up,1.333);
        if dot(refraction,refraction)>0. {
            let sky=textureSampleLevel(dome,linear_filter,refraction,0.35).rgb;
            return water_path_light(sky,ray,flight.immersion.x/cosine);
        }
    }
    let bottom=max(0.03,eye.z-mean_level()+flight.immersion.y);
    if ray.z< -0.035 && bottom< -6.*ray.z {
        let d=bottom/(-ray.z);
        let xz=(eye.xy+ray.xy*d)*0.32;
        let silt=textureSampleLevel(decal_map,detail_filter,xz,8,1.+d*0.66).rgb;
        let light=flight.ambient.rgb*0.65+flight.key.rgb*0.34;
        let tint=silt*light*exp(-vec3f(1.12,0.67,0.52)*flight.immersion.y);
        return water_path_light(tint,ray,d);
    }
    return water_path_light(vec3f(0.),ray,18.);
}

// Snell's window. Beyond the critical angle the underside is a mirror.
// Compute both polarization terms at the water-to-air interface.
fn underside(p:vec3f,ray:vec3f,n:vec3f,d:f32,air:f32)->vec3f{
    let eta=1.333;
    let c=saturate(dot(ray,n));
    let cos2=1.-eta*eta*(1.-c*c);
    let bounce=reflect(ray,n);
    let deep=flight.scatter.rgb*(flight.ambient.rgb+0.31*flight.key.rgb)*(0.55+0.37*bounce.z);
    var color=deep;
    if cos2>0. {
        let out=sqrt(cos2);
        let s=(eta*c-out)/(eta*c+out);
        let t=(c-eta*out)/(c+eta*out);
        let r=0.5*(s*s+t*t);
        let dir=eta*ray+(out-eta*c)*n;
        let sky=textureSampleLevel(dome,linear_filter,dir,0.18).rgb;
        let edge=1.-smoothstep(0.09,0.45,dir.z);
        let coast=mix(sky,radiance(p,dir,0.085),edge*0.89);
        let sun=flight.key.rgb*(8.*(1.-smoothstep(0.0045,0.009,length(dir-flight.sun.xyz))));
        color=mix(coast+sun,deep,r);
    }
    let white=flight.ambient.rgb*0.24+flight.key.rgb*0.28;
    return water_path_light(mix(color,white,saturate(air)),ray,d);
}

fn water_light(p:vec3f,slope:vec2f,energy:f32,dx:vec2f,dy:vec2f,pixel:vec2f,gain:vec4f,flow_at:vec4f,lip:vec4f,stretch:vec2f)->vec3f{
    let delta=p-flight.eye_showcase.xyz;
    let dist=length(delta);
    let ray=normalize(delta);
    // The stream's 1/6 m grid oversamples both 2 m flow maps. Hand
    // them back to the pixel shader before the first coarse section.
    let channel_grid=CLIP_CHANNEL && flight.scatter.a>0.;
    var field=gain;
    var flow=flow_at;
    if dist>7. {
        let w=smoothstep(7.,14.,dist);
        field=mix(gain,shore_gain(p.xy),w);
        flow=mix(flow_at,channel_at(p.xy),w);
    }
    let current=flow.xy*2.-1.;
    let bed=bed_at(p.xy);
    let time=flight.location.y;
    let current_shift=drift_at(current);
    // The short ripples and foam travel with the orbit of the long
    // waves. Carry the same displacement into the mip footprint.
    let orbit=stretch+select(vec2f(0.),0.113*slope,place_id()==1. || place_id()==3.);
    let wet=p.xy-orbit;
    let sx=dx-dpdx(orbit);
    let sy=dy-dpdy(orbit);
    let sample=short_waves(wet-current_shift,1.42*sx,1.42*sy);
    let footprint=pixel_span(vec3f(dx,0.),vec3f(dy,0.));
    // Only the stream keeps uniform spacing past 4 m. Keep the
    // variance calculation for grazing footprints in both grids.
    var waves:mat2x4f;
    let first=select(8.5,10.,channel_grid);

    if dist>first || footprint>0.042 {
        waves=wave_packet(p.xy,time,field,dx,dy,mat3x2f());
    }
    let packet=waves[0];
    let swell=mix(slope,packet.xy,smoothstep(first,first+8.,dist));
    let calm=0.23+0.77*field.x;
    let channel=shore_sample(p.xy,vec2f(1.));
    var bank=channel.xy*2.-1.;
    var reach=field.w*16.;
    var response=0.;
    let uv=(p.xy-BASIN_ORIGIN)/BASIN_GRID;
    if inside_basin(uv) && dist<48. {
        let coords=uv+vec2f(0.5,2180.5+f32(BASIN_SIZE.y));
        let local=textureSampleLevel(ground_light,linear_filter,coords/vec2f(textureDimensions(ground_light)),0.);
        let w=(1.-smoothstep(34.,48.,dist))*(1.-smoothstep(0.66,0.98,local.z));
        bank=mix(bank,local.xy*2.-1.,w);
        response=w*local.w;
        reach=mix(reach,max(0.,local.z*4.-0.078),w);
    }
    // An incident wave and a weaker dispersive wake at nearby wet edges.
    // Both are local slopes, below the bandwidth of the contact surface.
    let edge=1.-smoothstep(0.12,2.4,reach);
    let wash_phase=reach*13.4-time*8.15+sample.z*1.72;
    let runup=smoothstep(0.0,0.71,energy+9.*(p.z-mean_level()));
    let eddy=(bank+current*0.3)*sin(wash_phase)*edge*(0.012+0.035*runup)*calm;
    // The lee surface carries short ripples even between widely spaced swells.
    let steep=saturate(0.46+10.*(p.z-mean_level()));
    // Wind streaks break up the short ripples over sheltered water.
    // Leave the physical wave packet and the returning wake intact.
    var streak=0.5;
    if place_id()==1. {
        let q=wet-current_shift;
        let lanes=mat2x2f(0.855,-0.519,0.519,0.855)*q;
        streak=smoothstep(0.37,0.73,weather_noise(lanes*vec2f(0.37,0.101)-vec2f(0.028,0.064)*time)+0.086*sample.z);
    }
    var bend=sample.xy*((0.061+0.158*streak)*calm+0.035*edge*runup)+swell*(0.86+0.43*steep)+eddy;
    if flight.wind.w>0. && footprint<0.022 &&
        (flight.discs[0].w+flight.discs[1].w+flight.discs[2].w+flight.discs[3].w)>0. {
        bend+=capillary_rings(p.xy,time,sample.z,footprint);
    }
    let transient=disturbance(p.xy);
    let impact=contact_wave(p.xy,footprint);
    // Air and steep short fronts excite much smaller ripples. Use the
    // advected tracer, so their roughness outlives the pressure source.
    let stirred=saturate(6.*length(transient.xy)+0.87*transient.w);
    let ripple=(transient.xy+0.36*stirred*sample.xy)*(1.-smoothstep(0.04,0.19,footprint));
    let fold=smoothstep(0.001,0.031,length(stretch));
    var jet=vec2f(0.);
    if fold>0. {
        let rapids=short_waves(3.2*wet-1.6*current_shift,3.2*sx,3.2*sy);
        jet=fold*(0.87*rapids.xy+0.34*sample.xy);
    }
    let n=normalize(vec3f(-bend-ripple-impact.xy*0.56-jet,1.)+lip.xyz);
    if flight.immersion.x>0. {
        let bubbles=transient.w*(1.72+0.71*sample.z)+0.4*impact.z;
        return underside(p,ray,n,dist,bubbles);
    }
    let r=reflect(ray,n);
    let reflectance=fresnel(abs(dot(-ray,n)),vec3f(0.0204+0.031*fold));
    // Estimate a short reflected path against the local tangent plane
    // of the waterline. A mast reflected across open water is far away.
    // The bottom of a piling reflected just in front of it barely moves.
    let toward=-dot(r.xy,bank);
    let near_face=smoothstep(0.08,0.51,toward)*(1.-smoothstep(0.34,1.6,reach));
    let entry=max((reach+0.018)/max(toward,0.12),(0.019+mean_level()-p.z)/max(0.12,r.z));
    let travel=mix(4.7,min(4.7,entry),select(0.,near_face,place_id()==3.));
    let mirror=planar_light(p,r,false,travel);
    let incident=direct_shadow(p,vec3f(0.,0.,1.));
    var sea=flight.scatter.rgb*(1.-0.65*flow.w);
    if place_id()==1. {
        let pool=1.-0.43*edge-0.178*flow.z;
        sea*=mix(vec3f(0.59,0.796,0.82),vec3f(1.48,1.28,1.012),streak)*pool;
    }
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
    if fold>0. && choices().z!=0u && water_mode()>=2. && flight.location.w>0. {
        // The underside of a curling sheet can see the pier through
        // a few centimetres of water. Its mirror already contains the
        // wet wall. Reproject a point just above the waterline into it.
        let through=refract(ray,n,0.7502);
        let at=p.xy+through.xy*0.047-stretch*0.25;
        let clip=flight.vp*vec4f(at,mean_level()-0.039-abs(p.z-mean_level())*0.36,1.);
        let q=0.5+vec2f(0.5,-0.5)*MIRROR_APERTURE*clip.xy/max(0.001,clip.w);
        let uv=vec2f(q.x,q.y*select(1.,0.5,wet_deck()));
        let wall=textureSampleLevel(plane_light,linear_filter,uv,0.);
        let open=1.-smoothstep(0.465,0.5,max(abs(q.x-0.5),abs(q.y-0.5)));
        let clear=fold*open*(0.62-0.43*lip.w)*flight.location.w;
        body=body*(1.-wall.a*clear)+wall.rgb*vec3f(0.58,0.79,0.88)*clear;
    }
    let half=normalize(flight.sun.xyz-ray);
    // Variance of the linearised normal over one square pixel. This term
    // handles resolved wave curvature, packet.w the unresolved spectrum.
    let nx=dpdx(n);
    let ny=dpdy(n);
    let variance=(dot(nx,nx)+dot(ny,ny))/12.;
    let broadening=sqrt(max(0.,packet.w)+variance)+0.031*calm*smoothstep(0.12,1.,footprint);
    let rough=0.025+0.077*sample.a*calm+broadening+0.058*stirred;
    let sun=rough*rough/ggx_denominator(n,half,saturate(dot(n,half)),rough,0.);
    let spark=flight.key.rgb*min(6.,sun*0.025)*incident;
    let lit=body*(flight.ambient.rgb*vec3f(0.25,0.39,0.48)+electric(p)+flight.key.rgb*incident*0.77);
    // More light reaches the eye through the thin, backlit edge of
    // a crest than through the hollow between two successive ridges.
    let back=saturate(dot(ray,flight.sun.xyz)+0.26);
    let beam=saturate(-dot(n.xy,flight.sun.xy)*2.1)*steep*calm;
    let glow=fold*(0.24+0.52*lip.w)*(0.93+0.73*sample.z);
    let veil=(stirred*transient.w+glow+beam*(0.083+0.36*back))*vec3f(0.038,0.135,0.151)*(incident+0.37);
    let color=mix(lit+veil,mirror,reflectance)+spark;
    let front=1.-smoothstep(0.015,0.46+0.18*sample.z,reach);
    let load=mix(energy,saturate(9.*length(packet.xy)+10.*packet.z),smoothstep(11.,17.,dist));
    let across=abs(dot(bank,swell));
    // A front rolling up a wall and a short breaker over a shoal leave
    // different traces. The old crests re-enter the receding edge as streaks.
    let spray_load=select(load,0.84*load,place_id()==3. || place_id()==1.);
    let scour=saturate(spray_load*(0.78+0.4*response)+3.73*across+0.19*sample.z+0.15*response*runup);
    let surge=0.075+0.42*runup+0.09*sample.z;
    let tongue=1.-smoothstep(0.03,max(0.06,surge),reach);
    let collision=(0.55*front+0.45*tongue)*min(0.89,0.108+scour*0.68)
        *smoothstep(0.031,0.28,scour+0.07*runup);
    let choppy=place_id()==1. || place_id()==3.;
    let threshold=select(vec3f(0.064,0.132,0.035),vec3f(0.136,0.265,0.038),choppy);
    let crest=smoothstep(threshold.x,threshold.y,length(swell)+threshold.z*steep)*steep;
    let shoal=(1.-smoothstep(0.045,0.53,bed.x))*smoothstep(0.009,0.052,length(swell)+0.012*runup);
    let bubbles=max(max(collision,lip.w),0.63*crest+0.64*shoal)*(1.-smoothstep(22.,52.,dist));
    let drift=current+swell*0.41+bank*(front*(0.076-0.17*runup));
    // Air fraction is an optical density. A longer grazing path scatters
    // more light. Keep the low-load perimeter porous as a patch thins.
    let path=1./max(0.42,abs(dot(ray,n)));
    let air=1.-exp2(-transient.w*(2.39+0.86*path));
    let frothiness=mix(max(bubbles,max(impact.z*0.57,air)),0.13+0.68*lip.w,fold);
    let film=froth(wet,drift,time,frothiness,footprint,sample.z,transient.w*(1.-fold));
    var foam=film*(1.-0.14*fold);
    foam=max(foam,impact.z*(0.22+0.47*sample.z));
    let milk=flight.ambient.rgb*vec3f(0.23,0.28,0.32)*(1.-0.5*flow.w)+flight.key.rgb*(0.54*incident);
    let fringe=front*front*(1.-foam);
    let slope_light=1.-fold*0.48*(1.-saturate(dot(n,flight.sun.xyz)));
    return mist(mix(color*(1.-0.19*fringe),milk*slope_light,saturate(foam)),ray,dist,pixel);
}

@fragment
fn sea_surface(i:Swell)->@location(0) vec4f{
    let dx=dpdx(i.point.xy);
    let dy=dpdy(i.point.xy);
    if water_mode()<1. {return output_light(flight.scatter.rgb);}
    return output_light(water_light(i.point,i.slope,i.energy,dx,dy,i.clip.xy,i.gain,i.flow,vec4f(0.),vec2f(0.)));
}
