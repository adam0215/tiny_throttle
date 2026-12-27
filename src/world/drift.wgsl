// xyz + half length, albedo + coverage, phase / flutter / age / family.
struct Debris {
    @location(0) center:vec4f,
    @location(1) tint:vec4f,
    @location(2) motion:vec4f,
}

struct Loft {
    @builtin(position) clip:vec4f,
    @location(0) st:vec2f,
    @location(1) ink:vec4f,
    @location(2) @interpolate(flat) motion:vec4f,
}

// Cloudlets and grains face the lens. A leaf has a fixed world orientation,
// a fold along the midrib and three sections from the stem to its curled tip.
@vertex
fn drift(i:Debris,@builtin(vertex_index) v:u32)->Loft{
    var center=i.center.xyz;
    if i.motion.w==4. && i.motion.y>0. {
        let m=flight.moorings[u32(i.motion.y)];
        center=float_point(m,float_rotation(m),center);
    }
    let size=i.center.w;
    let family=i.motion.w;
    let phase=i.motion.x;
    let sun=visibility(center+vec3f(0.,0.,0.016));
    let eye=normalize(flight.eye_showcase.xyz-center);
    let st=array<vec2f,6>(vec2f(0.),vec2f(1.,0.),vec2f(1.),
                         vec2f(0.),vec2f(1.),vec2f(0.,1.))[v%6u];
    let direct=flight.key.rgb*sun;
    let sky=flight.ambient.rgb*vec3f(0.37,0.42,0.48);
    var uv=st*2.-1.;
    var p=center;
    var ink=i.tint.rgb;
    if family==4. {
        // The same travelling gust drives the trees, the water and the
        // masthead telltales. A close overhead pass presses the tip down.
        let jet=rotor_jet(center);
        let wash=jet.z*(1.-smoothstep(0.13,0.64,length(jet.xy)));
        let gust=breeze(center.xy);
        let wind=gust*select(0.19,1.,length(flight.wind.xy)>0.)+jet.xy*wash;
        let lift=smoothstep(0.,0.21,length(wind));
        let heading=normalize(wind+vec2f(0.0007,0.));
        let along=normalize(vec3f(heading*(0.21+lift),lift-0.99-wash*1.6));
        let side=vec3f(-heading.y,heading.x,0.);
        let up=cross(along,side);
        let t=(st.x+f32(v/6u))/6.;
        let angle=t*9.3-(5.+10.*lift)*i.motion.z+phase;
        let ripple=sin(angle)*(0.026+lift*0.058);
        uv.x=t;
        p+=size*(along*t+side*ripple*t+up*(uv.y*0.155*(1.-t)+0.029*t*cos(angle)));
        let normal=normalize(side-along*cos(angle)*0.63);
        let cloth=mix(linear_rgb(ink),vec3f(0.92,0.87,0.72),select(0.,1.,t<0.17));
        ink=cloth*(sky+direct*(0.75+0.78*abs(dot(normal,flight.sun.xyz))));
    } else if family==3. {
        let section=v/6u;
        uv.x=st.x+f32(section%2u)-1.;
        uv.y=(st.y+f32(section/2u))*(2./3.)-1.;
        let yaw=vec3f(cos(phase),sin(phase),0.);
        let bank=sin(phase*1.73)*i.motion.y*1.21;
        let pitch=cos(phase*0.68)*i.motion.y*0.83;
        let axis=vec3f(yaw.xy*cos(pitch),sin(pitch));
        let side=cross(vec3f(0.,0.,1.),yaw);
        let width=side*cos(bank)+cross(axis,side)*sin(bank);
        let normal=cross(axis,width);
        let curl=abs(uv.x)*0.131+uv.y*uv.y*0.097;
        p+=size*(axis*uv.y+width*uv.x*0.49+normal*curl);
        let n=normalize(normal-width*sign(uv.x)*0.237-axis*uv.y*0.17);
        let back=dot(n,eye)*dot(n,flight.sun.xyz)<0.;
        let lit=abs(dot(n,flight.sun.xyz));
        let leaf=linear_rgb(ink);
        ink=leaf*(sky+direct*(0.29+lit*0.98));
        if back {ink+=leaf*direct*vec3f(0.42,0.31,0.07)*lit;}
    } else {
        let across=normalize(vec3f(flight.vp[0].x,flight.vp[1].x,flight.vp[2].x));
        let up=normalize(vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y));
        let toward=saturate(-dot(eye,flight.sun.xyz));
        let scatter=toward*toward*toward;
        let tilt=i.motion.y;
        var aspect=select(select(vec2f(1.),vec2f(1.7,0.82),family==2.),
                          vec2f(1.26,0.66),family==0.);
        if family==5. {
            let squash=i.motion.z*(0.047+0.125*abs(phase));
            aspect=vec2f(1.+squash,1.-squash);
        }
        let dir=vec2f(cos(tilt),sin(tilt));
        // Crop the almost transparent outer fifth of the dust in the
        // vertex stage. A close plume now covers 36% fewer fragments.
        if family==0. {uv*=0.80;}
        let offset=mat2x2f(dir,vec2f(-dir.y,dir.x))*(uv*aspect);
        p+=size*(across*offset.x+up*offset.y);
        let diffuse=select(0.52,0.19,family==1.);
        let light=select(1.25,1.56,family==2.);
        ink*=sky*diffuse+direct*(light+scatter*2.);
    }
    return Loft(flight.vp*vec4f(p,1.),uv,vec4f(ink,i.tint.w),i.motion);
}

@fragment
fn airborne(i:Loft)->@location(0) vec4f{
    let uv=i.st;
    let family=i.motion.w;
    let age=i.motion.z;
    let phase=i.motion.x;
    let footprint=max(0.003,fwidth(uv.x)+fwidth(uv.y));
    let r2=dot(uv,uv);
    var color=i.ink.rgb;
    var alpha=i.ink.a;
    if family==0. {
        // Advect two scales inside each growing puff. The soft radial edge
        // blends overlapping lobes without a separate overdraw pass.
        let local=uv*2.7+phase*13.;
        let roll=weather_noise(local+vec2f(age*0.9,-age));
        let grain=weather_noise(local*2.64+roll*1.17-age*0.83);
        let edge=1.-smoothstep(0.,0.88,r2+(roll-0.5)*0.26);
        alpha*=edge*edge*(roll*0.74+grain*0.96+0.16);
    } else if family==5. {
        let detail=1.-smoothstep(0.17,0.64,footprint);
        // Air in water. A dark inner band separates the transmitted
        // centre from a narrow, bright lower arc of reflected sky.
        let s=uv+vec2f(uv.y*uv.y,uv.x*uv.x)*vec2f(0.072,0.12)*phase;
        let rr=dot(s,s);
        let rim=smoothstep(0.43,0.615,rr);
        let glint=1.-smoothstep(0.022,0.22,length(s-vec2f(-0.26+0.1*phase,0.62)));
        let arc=smoothstep(0.25,0.81,-s.y+0.14*phase*s.x);
        let sphere=0.024+(0.055+1.16*arc)*rim+2.6*glint;
        let rounded=1.-smoothstep(0.68,0.96,rr);
        let soft=mix(0.46,sphere,detail);
        color*=mix(0.62,soft,age);
        alpha*=rounded*mix(0.44,0.16+0.67*smoothstep(0.15,0.53,rr)+glint,age);
    } else if family==3. {
        let side=abs(uv.x);
        let tip=uv.y+0.11;
        let vein=uv.y-0.64*side+0.17*side*side;
        let detail=1.-smoothstep(0.043,0.198,footprint);
        let edge=sqrt(saturate(1.-uv.y*uv.y))*(0.85-0.083*tip-0.216*abs(tip));
        let teeth=0.021*sin(vein*61.)*detail;
        let stem=1.-smoothstep(0.014,0.033+footprint,side);
        let line=abs(fract(vein*3.73)-0.5);
        let veins=(1.-smoothstep(0.008,0.071+footprint,line))*detail;
        let margin=smoothstep(-footprint,footprint,edge+teeth-side);
        alpha*=max(stem,margin*smoothstep(-0.94,-0.79,uv.y));
        let speckle=weather_noise(uv*16.+phase*3.)-0.5;
        color*=0.89+stem*0.47+veins*0.21+0.079*uv.x+detail*0.26*speckle;
    } else if family==2. {
        // A drop in air reflects the sky on its upper rim. Keep the
        // integrated highlight when a bead shrinks below two pixels.
        let detail=1.-smoothstep(0.23,0.82,footprint);
        let tilt=i.motion.y;
        let up=vec2f(sin(tilt),cos(tilt));
        let y=dot(uv,up);
        let rim=smoothstep(0.23,0.88,r2)*smoothstep(-0.49,0.63,y);
        let glint=1.-smoothstep(0.01,0.19,dot(uv-0.39*up,uv-0.39*up));
        color*=mix(1.46,0.31+1.23*rim+3.46*glint,detail);
        alpha*=1.-smoothstep(0.29,1.,r2);
    } else if family<3. {
        alpha*=1.-smoothstep(0.11,1.,r2);
        color*=1.+0.73*(1.-smoothstep(0.,0.17,r2));
    }
    return vec4f(color,alpha);
}
