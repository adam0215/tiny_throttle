// Vertices are fixed in the frame's millimetre basis. Rotor Z stores the
// one-based shaft index with a sign for counter-rotating diagonals.
struct CraftVertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) swatch: vec4f,
    @location(3) rotor: vec3f,
}

@vertex
fn craft(i: CraftVertex) -> Surface {
    var p = i.position;
    var n = i.normal;
    var local = i.position;
    let shaft = abs(i.rotor.z);
    if shaft > 0. {
        let id = min(u32(shaft)-1u,3u);
        let angle = flight.phase[id] * sign(i.rotor.z);
        if i.swatch.w == 3. || i.swatch.w == 7. {
            let blurred = flight.rpm[id] >= 2400.;
            if blurred != (i.swatch.w == 7.) {
                return Surface(vec4f(0.,0.,-1.,1.),p,n,i.swatch,p,n);
            }
            let delta = p.xy-i.rotor.xy;
            local = vec3f(delta / flight.prop.y,flight.rpm[id]);
            p = vec3f(i.rotor.xy+delta*flight.prop.x,p.z);
        }
        let a = vec2f(cos(angle),sin(angle));
        let spin = mat2x2f(a,vec2f(-a.y,a.x));
        p = vec3f(spin * (p.xy-i.rotor.xy) + i.rotor.xy, p.z);
        n = vec3f(spin * n.xy,n.z);
    }
    let world = flight.body * vec4f(0.001*p,1.);
    let normal = (flight.body * vec4f(n,0.)).xyz;
    return Surface(flight.vp*world,world.xyz,normal,i.swatch,local,i.normal);
}

// Strip lights reflected by a rough surface. The two axes control the
// extent and softness of the highlight independently.
fn strip(r: vec3f, light: vec3f, blur: f32) -> f32 {
    let v = normalize(cross(light,vec3f(0.,0.,1.)));
    let u = cross(light,v);
    let extent = abs(vec2f(dot(r,u),dot(r,v))) - vec2f(0.09,0.61);
    let delta = max(extent,vec2f(0.));
    return exp(-dot(delta,delta)/blur) * smoothstep(0.45,0.82,dot(light,r));
}

@fragment
fn finish(s: Surface) -> @location(0) vec4f {
    let kind = round(s.color.w);
    let v = normalize(flight.eye_showcase.xyz-s.point);
    var n = normalize(s.normal);
    let face = abs(s.size);
    let p = select(select(s.local.xz,s.local.yz,face.x>face.y),s.local.xy,face.z>=max(face.x,face.y));
    let uv = vec2f(p.x+p.y,p.y-p.x)*0.43;
    let fade = 1.-smoothstep(0.33,1.35,length(fwidth(uv)));
    let variance = min(0.13,0.07*length(fwidth(n)));
    var base = s.color.rgb;
    if kind==7. {
        // Time-averaged coverage of three chords around each annulus.
        let radius=length(s.local.xy);
        let coverage=min(0.71,0.099/max(radius,0.08))*(1.-smoothstep(0.86,1.,radius));
        return vec4f(display(base*0.86).rgb,coverage);
    }
    let metal = kind==2.;
    let clear = kind==5.;
    let optic = kind==6.;
    let prop = kind==3.;
    var blur = select(0.12,0.011,metal);
    if kind==1. || kind==4. {
        // 2-over-2 twill. Fade to the average before subpixel strands alias.
        let w = select(uv,p*1.7,kind==4.);
        let crosswise = fract(dot(floor(w),vec2f(0.25))) < 0.5;
        let fiber = select(w.x,w.y,crosswise);
        let tow = sin(6.283185*fiber);
        let shine = select(0.83,1.13,crosswise)+0.12*tow+0.07*sin(31.41593*fiber);
        base *= mix(1.,shine,fade);
        if kind==1. {
            let axis = select(flight.body[0].xyz,flight.body[1].xyz,crosswise);
            n = normalize(n+axis*(0.058*tow*fade));
            blur=0.052;
        } else {
            blur=0.26;
        }
    }
    if clear || optic || prop {blur=0.004;}
    let r = reflect(-v,n);
    let key = normalize(vec3f(0.49,-0.5,0.76));
    let edge = normalize(vec3f(-0.74,0.38,0.49));
    let soft = blur+variance;
    let warm = vec3f(1.,0.87,0.73);
    let cool = vec3f(0.64,0.79,1.);
    let light = strip(r,key,soft)*warm+strip(r,edge,soft)*cool*1.35
        + strip(r,normalize(vec3f(0.19,0.97,0.18)),soft)*vec3f(0.85,0.93,1.)*0.68;
    let grazing = pow(1.-saturate(dot(n,v)),4.);
    let studio = flight.eye_showcase.w>0.;
    let lit = select(visibility(s.point+n*0.012),1.,studio);
    let direct = saturate(dot(n,select(flight.sun.xyz,key,studio)))*lit;
    let diffuse = vec3f(0.31,0.34,0.41)+n.z*0.16+0.71*direct*warm+0.61*saturate(dot(n,edge))*cool;
    let env = vec3f(0.18,0.23,0.3)+0.27*smoothstep(-0.1,0.6,r.z);
    let spec = light/(1.+8.*soft);
    var rgb = base*diffuse + (0.18+0.53*grazing)*spec + grazing*env*0.53;
    if metal {
        rgb=base*(env+spec*1.3+0.23*diffuse)+grazing*(0.25+spec)*0.48;
    }
    if prop {
        rgb=base*(0.36+0.72*diffuse)+spec*0.54+grazing*vec3f(0.64,0.33,0.31);
    }
    if optic {rgb=base+vec3f(0.1,0.3,0.6)*grazing+spec*0.12;}
    if clear {
        let reflection=spec*0.85+env*0.22+vec3f(0.08,0.18,0.26)*grazing;
        return vec4f(display(reflection).rgb,clamp(0.12+0.72*grazing+0.6*length(spec),0.,0.92));
    }
    let opacity=select(1.,1.-0.68*smoothstep(600.,2400.,s.local.z),prop);
    return vec4f(display(rgb).rgb,opacity);
}
