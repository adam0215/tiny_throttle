// xyz + age, surface normal + ejection speed, carrier velocity + gravity.
// A flight contact is the sole source. The optical ring has no collision.
fn contact_wave(p:vec2f,footprint:f32)->vec3f{
    let source=flight.splash[0];
    let speed=flight.splash[1].w;
    if speed<=0. {return vec3f(0.);}
    let age=source.w;
    let delta=p-source.xy-flight.splash[2].xy*(age/(1.+age*3.));
    let radius=length(delta);
    let front=0.11+age*(0.62+speed*0.32);
    let d=radius-front;
    let scale=saturate(speed*0.51)*(1.-smoothstep(0.06,1.35,age));
    let fade=(1.-smoothstep(0.015,0.088,footprint))*scale;
    let phase=d/(0.042+0.03*age);
    let crest=fade/(1.+phase*phase*0.16);
    return vec3f(delta/max(0.04,radius)*(sin(phase)*crest*0.29),crest);
}

struct Bead {
    @builtin(position) clip:vec4f,
    @location(0) st:vec2f,
    @location(1) ink:vec4f,
}

// A short ribbon stretches along the ballistic tangent, narrowing as each
// jet separates into drops. Each jet keeps its own azimuth and launch time.
@vertex
fn eject(@builtin(vertex_index) vertex:u32,@builtin(instance_index) index:u32)->Bead{
    let source=flight.splash[0];
    let lift=flight.splash[1];
    let ambient=flight.splash[2];
    let pin=vec2f(f32(index),1.37);
    let seed=hash(pin);
    let rank=fract(f32(index)*0.618034);
    let angle=6.283185*rank;
    let x=normalize(cross(vec3f(0.,1.,0.),lift.xyz));
    let y=cross(lift.xyz,x);
    let dir=cos(angle)*x+sin(angle)*y;
    let at=source.w-0.058*hash(pin.yx);
    let t=max(0.,at);
    let up=0.4+seed*0.6;
    let speed=lift.w*(0.73+0.27*hash(pin+2.));
    let velocity=ambient.xyz+speed*(lift.xyz*up+dir*sqrt(max(0.,1.-up*up)));
    let gravity=vec3f(0.,0.,ambient.w);
    let along=normalize(velocity-gravity*t+0.0001);
    let point=source.xyz+dir*0.086+(velocity-gravity*(0.5*t))*t;
    let ray=normalize(flight.eye_showcase.xyz-point);
    let across=normalize(cross(ray,along)+0.00001);
    let size=(0.002+0.008*hash(pin+5.))*saturate(lift.w*0.8);
    let length=size*(1.35+6.*(1.-smoothstep(0.,0.17,t)));
    let st=array<vec2f,6>(vec2f(-1.,-1.),vec2f(1.,-1.),vec2f(1.,1.),
                         vec2f(-1.,-1.),vec2f(1.,1.),vec2f(-1.,1.))[vertex];
    let p=point+across*(st.x*size)+along*(st.y*length);
    let alpha=smoothstep(0.,0.015,at)*(1.-smoothstep(0.44,0.93,t));
    let hue=flight.ambient.rgb*vec3f(0.17,0.255,0.31)+flight.key.rgb*(0.16+0.68*seed)*visibility(point);
    return Bead(flight.vp*vec4f(p,1.),st,vec4f(hue,alpha));
}

@fragment
fn spray(i:Bead)->@location(0) vec4f{
    let coverage=1.-smoothstep(0.32,1.,dot(i.st,i.st));
    let glint=1.-smoothstep(0.,0.33,length(i.st-vec2f(-0.2,0.4)));
    return vec4f(i.ink.rgb*(1.+glint),coverage*i.ink.a*0.8);
}
