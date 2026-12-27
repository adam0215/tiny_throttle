// xyz + age, surface normal + ejection speed, carrier velocity + gravity.
// Resolve the sub-grid leading lip only during ejection. The live field
// carries the outgoing front and receives the returning drops.
fn contact_wave(p:vec2f,footprint:f32)->vec3f{
    let source=flight.splash[0];
    let speed=flight.splash[1].w;
    if speed<=0. {return vec3f(0.);}
    let age=source.w;
    let delta=p-source.xy-flight.splash[2].xy*(age/(1.+age*3.));
    let radius=length(delta);
    let size=flight.splash[3].w;
    let front=0.11*size+age*(0.62+speed*0.32);
    let d=radius-front;
    let scale=saturate(speed*0.51)*(1.-smoothstep(0.057,0.235,age));
    let fade=(1.-smoothstep(0.015,0.088,footprint))*scale;
    let phase=d/(0.042*size+0.03*age);
    let crest=fade/(1.+phase*phase*0.16);
    return vec3f(delta/max(0.04,radius)*(sin(phase)*crest*0.29),crest);
}

struct Bead {
    @builtin(position) clip:vec4f,
    @location(0) st:vec2f,
    @location(1) ink:vec4f,
    @location(2) @interpolate(flat) sheet:u32,
}

// A coherent rim in the first tenth of a second, before the ballistic
// droplets separate. Adjacent segments evaluate the same two endpoints.
fn crown(st:vec2f,index:u32)->Bead{
    let source=flight.splash[0];
    let lift=flight.splash[1];
    let carrier=flight.splash[2];
    let t=source.w;
    if t>=0.24 {return Bead(vec4f(0.,0.,-1.,1.),vec2f(0.),vec4f(0.),1u);}
    let shape=flight.splash[3];
    let a=(f32(index%CROWN_SECTIONS)+st.x)*(6.2831853/f32(CROWN_SECTIONS));
    let v=(f32(index/CROWN_SECTIONS)+st.y)/f32(CROWN_ROWS);
    let phase=a+dot(source.xy,vec2f(0.13,0.27));
    let bell= -0.084*cos(4.*a+0.31)+0.045*sin(3.*phase);
    let tongue=bell+0.051*sin(7.*phase)+0.071*sin(13.*phase+1.6)+0.047*sin(21.*phase-0.7);
    let lip=0.043*sin(33.*phase+0.74*sin(7.*phase));
    let axis=shape.xyz;
    let side=cross(lift.xyz,axis);
    let dir=axis*cos(a)+side*sin(a);
    // The thin sheet flares at the moving lip. Its root continues to
    // spread over the cavity while the high fingers start to fall.
    let h=t*((0.70+tongue+lip)*lift.w-0.5*carrier.w*t);
    let span=t*lift.w;
    let radius=(0.101+0.14*bell)*shape.w+span*(0.41+0.19*v+0.13*v*v*v+0.41*tongue+0.34*lip*v);
    let height=mix(-0.027,h,v)+span*v*(1.-v)*(0.18-lip);
    let p=source.xyz+carrier.xyz*t+dir*radius+lift.xyz*height;
    let eye=normalize(flight.eye_showcase.xyz-p);
    let tangent=cross(lift.xyz,dir);
    let tilt=mix(0.13,0.74,v*v)+0.29*tongue;
    let panel=normalize(dir-lift.xyz*tilt+tangent*(0.16*sin(17.*phase)+2.*lip));
    let rim=pow(1.-abs(dot(eye,panel)),3.);
    let r=reflect(-eye,panel);
    let sun=visibility(p);
    let glitter=pow(saturate(dot(r,flight.sun.xyz)),38.);
    let sky=textureSampleLevel(dome,linear_filter,r,1.15).rgb;
    let color=sky*(0.33+0.29*rim)+flight.ambient.rgb*vec3f(0.14,0.23,0.28)
        +flight.key.rgb*(0.11+0.21*rim+0.83*glitter)*sun;
    let tear=0.14+0.045*sin(8.*phase)+0.025*sin(29.*phase);
    let alpha=smoothstep(0.,0.016,t)*smoothstep(0.,0.033*shape.w,h)*(1.-smoothstep(tear*0.59,tear+0.026,t));
    return Bead(flight.vp*vec4f(p,1.),vec2f(phase,v),vec4f(color,alpha),1u);
}

// The returning column starts on the measured upward crossing. Its tip
// and detached beads are ballistic, the neck stays attached to the pool.
fn recoil(st:vec2f,index:u32)->Bead{
    let base=flight.rebound[0];
    let launch=flight.rebound[1];
    let t=base.w;
    let g=flight.splash[2].w;
    let gravity=vec3f(0.,0.,g);
    let height=t*(launch.z-0.5*g*t);
    let fill=smoothstep(0.,0.012,height);
    if index>=144u {
        let v=textureLoad(ground_light,vec2i(256+i32(index-144u),2052),0);
        let a=6.2831853*v.x;
        let dir=vec3f(cos(a),sin(a),0.);
        let at=max(0.,t-v.w*0.042);
        let velocity=launch.xyz*(0.85+0.43*v.z)+dir*((0.05+v.y*0.23)*launch.z);
        let p=base.xyz+at*(velocity-gravity*(0.5*at));
        let axis=normalize(velocity-gravity*at+0.0001);
        let side=normalize(cross(flight.eye_showcase.xyz-p,axis)+0.0001);
        let radius=launch.w*(0.035+0.11*v.y*v.y);
        let q=p+radius*(axis*st.y*1.74+side*st.x);
        let hue=flight.ambient.rgb*vec3f(0.18,0.27,0.34)+flight.key.rgb*(0.22+0.46*v.z)*visibility(p);
        let alpha=fill*smoothstep(0.,0.018,at)*(1.-smoothstep(1.25,2.,t*g/launch.z));
        return Bead(flight.vp*vec4f(q,1.),st,vec4f(hue,alpha),0u);
    }
    let uv=0.5*(st+1.);
    let a=(f32(index%16u)+uv.x)*(6.2831853/16.);
    let v=(f32(index/16u)+uv.y)/9.;
    let rim=vec2f(cos(a),sin(a));
    let fluting=0.16*sin(5.*a+v*5.)+0.09*sin(7.*a-v*11.);
    let waist=1.-v;
    let pulse=1.+0.21*sin(15.*v-26.*t+fluting*2.);
    let r=launch.w*pulse*(1.+fluting)*(1.51*waist*waist+0.34*sqrt(waist));
    let twist=vec2f(0.10,-0.057)*launch.w*sin(v*8.-t*12.)*v;
    let centre=base.xyz+vec3f(launch.xy*(t*v)+twist,mix(-0.027,height,v));
    let p=centre+vec3f(rim*r,0.);
    let n=normalize(vec3f(rim,waist*(0.61+fluting)+0.22));
    let ray=normalize(p-flight.eye_showcase.xyz);
    let sky=textureSampleLevel(dome,linear_filter,reflect(ray,n),1.2).rgb;
    let light=flight.key.rgb*visibility(p);
    let hue=sky*0.21+flight.ambient.rgb*vec3f(0.12,0.21,0.24)+light*(0.08+0.17*v);
    return Bead(flight.vp*vec4f(p,1.),vec2f(a,v),vec4f(hue,fill),2u);
}

// A short ribbon stretches along the ballistic tangent, narrowing as each
// jet separates into drops. Each jet keeps its own azimuth and launch time.
@vertex
fn eject(@builtin(vertex_index) vertex:u32,@builtin(instance_index) index:u32)->Bead{
    let source=flight.splash[0];
    let lift=flight.splash[1];
    let ambient=flight.splash[2];
    let st=array<vec2f,6>(vec2f(-1.,-1.),vec2f(1.,-1.),vec2f(1.,1.),
                         vec2f(-1.,-1.),vec2f(1.,1.),vec2f(-1.,1.))[vertex];
    if index>=SPRAY_COUNT {return recoil(st,index-SPRAY_COUNT);}
    let sheet=CROWN_SECTIONS*CROWN_ROWS;
    if index<sheet {return crown(0.5*st+0.5,index);}
    let launch=textureLoad(ground_light,vec2i(256+i32(index-sheet),2052),0);
    let seed=launch.y;
    let angle=6.2831853*launch.x;
    let x=flight.splash[3].xyz;
    let y=cross(lift.xyz,x);
    let dir=cos(angle)*x+sin(angle)*y;
    let at=source.w-0.058*launch.w;
    let t=max(0.,at);
    let up=0.4+seed*0.6;
    let speed=lift.w*(0.61+0.69*launch.z);
    let velocity=ambient.xyz+speed*(lift.xyz*up+dir*sqrt(max(0.,1.-up*up)));
    let gravity=vec3f(0.,0.,ambient.w);
    let along=normalize(velocity-gravity*t+0.0001);
    let point=source.xyz+dir*(0.086*flight.splash[3].w)+(velocity-gravity*(0.5*t))*t;
    let ray=normalize(flight.eye_showcase.xyz-point);
    let across=normalize(cross(ray,along)+0.00001);
    let scatter=fract(launch.z*5.31+launch.x*2.7);
    let size=(0.00084+0.0048*scatter*scatter)*saturate(lift.w*0.8)*sqrt(flight.splash[3].w);
    let length=size*(1.24+3.1*(1.-smoothstep(0.,0.17,t)));
    let p=point+across*(st.x*size)+along*(st.y*length);
    let alpha=smoothstep(0.,0.015,at)*(1.-smoothstep(0.44,0.93,t));
    let hue=flight.ambient.rgb*vec3f(0.17,0.255,0.31)+flight.key.rgb*(0.16+0.68*seed)*visibility(point);
    return Bead(flight.vp*vec4f(p,1.),st,vec4f(hue,alpha),0u);
}

@fragment
fn spray(i:Bead)->@location(0) vec4f{
    if i.sheet==2u {
        let foam=0.69+0.25*sin(i.st.x*11.+i.st.y*16.)+0.14*sin(i.st.x*17.-i.st.y*22.);
        return vec4f(i.ink.rgb*(0.63+0.57*foam),i.ink.a*(0.41+0.31*foam));
    }
    if i.sheet==1u {
        let v=i.st.y;
        let angle=i.st.x;
        let age=flight.splash[0].w;
        let seam=sin(23.*angle+v*1.6)+0.61*sin(39.*angle-v*3.);
        let fibre=sin(angle*77.+2.*seam-v*2.7+age*7.);
        let thin=smoothstep(0.022,0.126,age);
        let hole=smoothstep(0.99,1.64,seam+0.54*fibre+thin)*smoothstep(0.07,0.64,v);
        let rim=smoothstep(0.83,0.985,v);
        let bead=1.+0.26*fibre+0.16*seam;
        let color=i.ink.rgb*(0.65+0.44*rim+0.16*fibre)+vec3f(0.27,0.33,0.36)*rim*bead;
        let alpha=(0.45+0.34*rim+0.13*fibre)*(1.-0.16*thin);
        return vec4f(color,i.ink.a*alpha*(1.-hole));
    }
    let coverage=1.-smoothstep(0.32,1.,dot(i.st,i.st));
    let glint=1.-smoothstep(0.,0.33,length(i.st-vec2f(-0.2,0.4)));
    return vec4f(i.ink.rgb*(1.+glint),coverage*i.ink.a*0.8);
}
