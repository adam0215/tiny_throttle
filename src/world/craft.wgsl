// Vertices are fixed in the frame's millimetre basis. Rotor Z stores the
// one-based shaft index with a sign for counter-rotating diagonals.
struct CraftVertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) swatch: vec4f,
    @location(3) rotor: vec3f,
}

@group(0) @binding(3) var key_shadow: texture_depth_2d;

const KEY = vec3f(0.49,-0.5,0.76);

fn key_space(p: vec3f) -> vec3f {
    let light = normalize(KEY);
    let right = normalize(cross(vec3f(0.,0.,1.),light));
    let up = cross(light,right);
    return vec3f(dot(p,right)/196.,dot(p,up)/196.,0.5-dot(p,light)/392.);
}

@vertex
fn cast_key(i: CraftVertex) -> @builtin(position) vec4f {
    if i.swatch.w==3. || i.swatch.w==5. || i.swatch.w==7. {return vec4f(0.,0.,-1.,1.);}
    return vec4f(key_space(i.position),1.);
}

fn key_visibility(p: vec3f) -> f32 {
    let k=key_space(p);
    let uv=k.xy*vec2f(0.5,-0.5)+0.5;
    var total=0.;
    for(var i=0u;i<9u;i++) {
        let f=f32(i);
        let angle=f*2.4;
        let delta=vec2f(cos(angle),sin(angle))*sqrt(f)*0.00155;
        total+=textureSampleCompareLevel(key_shadow,filtering,uv+delta,k.z-0.0025);
    }
    return total/9.;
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
                return Surface(vec4f(0.,0.,-1.,1.),p,n,i.swatch,p,n,0u,vec3f(0.));
            }
            let delta = p.xy-i.rotor.xy;
            local = vec3f(delta / flight.prop.y,flight.rpm[id]);
            p = vec3f(i.rotor.xy+delta*flight.prop.x,p.z);
        }
        if i.swatch.w==9. { local = p-vec3f(i.rotor.xy,0.); }
        let a = vec2f(cos(angle),sin(angle));
        let spin = mat2x2f(a,vec2f(-a.y,a.x));
        p = vec3f(spin * (p.xy-i.rotor.xy) + i.rotor.xy, p.z);
        n = vec3f(spin * n.xy,n.z);
    }
    let world = flight.body * vec4f(0.001*p,1.);
    let normal = (flight.body * vec4f(n,0.)).xyz;
    return Surface(flight.vp*world,world.xyz,normal,i.swatch,local,i.normal,0u,vec3f(0.));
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
    let swatch=choices().x==0u && flight.finish.w>=0. && kind==1.;
    let uv = vec2f(p.x+p.y,p.y-p.x)*0.43*select(1.,flight.texture.z,swatch);
    let fade = 1.-smoothstep(0.33,1.35,length(fwidth(uv)));
    let variance = min(0.13,0.07*length(fwidth(n)));
    var base = s.color.rgb;
    if kind==7. {
        // Time-averaged coverage of three chords around each annulus.
        let radius=length(s.local.xy);
        let coverage=rotor_coverage(radius);
        return vec4f(display(base*0.86).rgb,coverage);
    }
    if swatch {base=flight.finish.rgb;}
    let metal=kind==2. || kind==9. || (swatch && flight.texture.x>0.5);
    if kind==9. {
        // Anodized motor bell with lathed relief and a laser-etched index.
        let a = atan2(s.local.y,s.local.x);
        let ring = abs(s.local.z+10.2);
        let tick = fract(16.*a/3.141593+0.07*s.local.z);
        let mark = smoothstep(0.5,0.6,tick)*(1.-smoothstep(0.8,1.,ring));
        base *= 0.96 + 0.04*sin(25.*s.local.z)*fade;
        base += vec3f(0.5,0.51,0.54)*mark*fade;
    }
    if kind==8. && face.z>0.8 {
        // Pad print on the pack. The cells and capacity come from Freestyle.
        let xy = vec2f(-s.local.y,s.local.x+25.);
        let label = abs(xy.x)<14. && abs(xy.y)<13.;
        if label {
            base=vec3f(0.065,0.074,0.085);
            let d=xy-vec2f(0.,1.);
            let number=u32(flight.prop.w);
            let index=u32(clamp(floor(2.+d.x/6.),0.,3.));
            let value=(number/array<u32,4>(1000u,100u,10u,1u)[index])%10u;
            let unit=vec2f((d.x-6.*(f32(index)-1.5))/5.3,d.y/5.5);
            if abs(unit.y)<0.85 && abs(unit.x)<0.5 {
                base+=vec3f(0.86)*digit(unit,value);
            }
            if xy.y>7. && xy.y<10. && abs(xy.x)<11. {base=vec3f(0.77,0.06,0.1);}
            if xy.y< -6. && xy.y> -9. && abs(xy.x)<11. {
                base+=vec3f(0.49)*step(0.12,fract((xy.x+11.)*flight.prop.z/22.));
            }
        }
    }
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
        base *= mix(1.,shine,fade)*select(1.,1.+flight.texture.w*0.19*tow*fade,swatch);
        if kind==1. {
            let axis = select(flight.body[0].xyz,flight.body[1].xyz,crosswise);
            n = normalize(n+axis*(0.058*tow*fade*select(1.,flight.texture.y,swatch)));
            blur=0.052;
        } else {
            blur=0.26;
        }
    }
    if clear || optic || prop {blur=0.004;}
    let r = reflect(-v,n);
    let key = normalize(KEY);
    let edge = normalize(vec3f(-0.74,0.38,0.49));
    let soft = select(blur,flight.finish.w*flight.finish.w,swatch)+variance;
    let opacity=select(1.,1.-0.68*smoothstep(600.,2400.,s.local.z),prop);
    if flight.eye_showcase.w==0. {
        let rough=clamp(sqrt(soft),0.12,0.92);
        let metallic=select(f32(metal),flight.texture.x,swatch);
        let coat=select(0.,0.74,kind==1. || clear || prop || optic);
        let sun=static_shadow(s.point,n,softness());
        let rgb=shade(s.point,n,v,linear_rgb(base),rough,metallic,coat,
                      select(0.,0.65,kind==9.),bounce(s.point,n)+electric(s.point),sun);
        if clear {
            let film=fresnel(dot(v,n),vec3f(0.12)).x;
            return vec4f(rgb+flight.ambient.rgb*vec3f(0.02,0.06,0.13),min(0.85,film+0.33*length(rgb)));
        }
        return vec4f(rgb,opacity);
    }
    let warm = vec3f(1.,0.87,0.73);
    let cool = vec3f(0.64,0.79,1.);
    let light = strip(r,key,soft)*warm+strip(r,edge,soft)*cool*1.35
        + strip(r,normalize(vec3f(0.19,0.97,0.18)),soft)*vec3f(0.85,0.93,1.)*0.68;
    let grazing = pow(1.-saturate(dot(n,v)),4.);
    var lit = 1.;
    if !prop && !clear {
        let local = transpose(mat3x3f(flight.body[0].xyz,flight.body[1].xyz,flight.body[2].xyz))*(s.point-flight.body[3].xyz)*1000.;
        lit=key_visibility(local);
    }
    let direct = saturate(dot(n,key))*lit;
    let diffuse = vec3f(0.31,0.34,0.41)+n.z*0.16+0.71*direct*warm+0.61*saturate(dot(n,edge))*cool;
    let env = vec3f(0.18,0.23,0.3)+0.27*smoothstep(-0.1,0.6,r.z);
    let side = strip(r,normalize(vec3f(0.99,-0.18,0.04)),soft*0.72);
    let spec = (light+side*vec3f(0.79,0.85,0.97)*0.72)/(1.+8.*soft);
    var rgb = base*diffuse + (0.18+0.53*grazing)*spec + grazing*env*0.53;
    if metal {
        let horizon = exp(-12.*abs(r.z+0.15));
        rgb=base*(env+spec*1.55+0.31*diffuse+0.22*horizon)+grazing*(0.25+spec)*0.48;
    }
    if prop {
        rgb=base*(0.24+0.81*diffuse)+spec*0.43+grazing*vec3f(0.68,0.25,0.26);
    }
    if optic {rgb=base+vec3f(0.1,0.3,0.6)*grazing+spec*0.12;}
    if clear {
        let coating=mix(vec3f(0.21,0.65,0.94),vec3f(0.62,0.21,0.85),saturate(0.55+r.z));
        let reflection=spec*0.46+env*0.31+coating*(0.13+0.51*grazing);
        return vec4f(display(reflection).rgb,clamp(0.11+0.62*grazing+0.33*length(spec),0.,0.74));
    }
    rgb *= 0.66+0.34*lit;
    return vec4f(display(rgb).rgb,opacity);
}

@vertex
fn cast_sun(i:CraftVertex)->@builtin(position) vec4f {
    if i.swatch.w==5. || i.swatch.w==7. {return vec4f(0.,0.,-1.,1.);}
    var p=i.position;
    if abs(i.rotor.z)>0. {
        let index=u32(abs(i.rotor.z))-1u;
        if i.swatch.w==3. {
            if flight.rpm[index]>=2400. {return vec4f(0.,0.,-1.,1.);}
            p=vec3f(i.rotor.xy+(p.xy-i.rotor.xy)*flight.prop.x,p.z);
        }
        let angle=flight.phase[index]*sign(i.rotor.z);
        let axis=vec2f(cos(angle),sin(angle));
        p=vec3f(mat2x2f(axis,vec2f(-axis.y,axis.x))*(p.xy-i.rotor.xy)+i.rotor.xy,p.z);
    }
    return vec4f(sun_space((flight.body*vec4f(p*0.001,0.)).xyz),1.);
}
