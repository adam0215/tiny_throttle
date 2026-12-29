// Vertices are fixed in the frame's millimetre basis. Rotor Z stores the
// one-based shaft index with a sign for counter-rotating diagonals.
struct CraftVertex {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) swatch: vec4f,
    @location(3) rotor: vec3f,
}

@group(0) @binding(27) var key_shadow: texture_depth_2d;

const KEY = vec3f(0.49,-0.5,0.76);

fn key_extent() -> f32 {return max(60.,196.*flight.prop.y/63.5);}

fn key_space(p: vec3f) -> vec3f {
    let light = normalize(KEY);
    let right = normalize(cross(vec3f(0.,0.,1.),light));
    let up = cross(light,right);
    // Fit the static self-shadow to the aircraft, including the guard lips.
    let extent = key_extent();
    return vec3f(dot(p,right)/extent,dot(p,up)/extent,0.5-dot(p,light)/(2.*extent));
}

fn propeller(kind:f32)->bool {return kind==3. || kind== -2.;}

@vertex
fn cast_key(i: CraftVertex, @builtin(instance_index) index:u32) -> @builtin(position) vec4f {
    let bench=flight.eye_showcase.w==3.;
    if i.swatch.w== -2. || i.swatch.w==5. || i.swatch.w==7. || (!bench && i.swatch.w==3.) {
        return vec4f(0.,0.,-1.,1.);
    }
    if bench {return vec4f(bench_shadow(i.position,index),1.);}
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

fn airframe_pose(i: CraftVertex) -> Surface {
    var p = i.position;
    var n = i.normal;
    var local = i.position;
    let shaft = abs(i.rotor.z);
    if shaft > 0. {
        let id = min(u32(shaft)-1u,3u);
        let angle = flight.phase[id] * sign(i.rotor.z);
        if propeller(i.swatch.w) || i.swatch.w == 7. {
            let blurred = flight.rpm[id] >= 2400.;
            if blurred != (i.swatch.w == 7.) {
                return Surface(vec4f(0.,0.,-1.,1.),p,n,i.swatch,p,n,0u,vec3f(0.),0u);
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
    // The airframe has no baked ambient chart. Use its varying for the
    // local normal, since the instance dimensions are flat per triangle.
    return Surface(flight.vp*world,world.xyz,normal,i.swatch,local,vec3f(0.),0u,i.normal,0u);
}

@vertex
fn craft(i: CraftVertex) -> Surface {return airframe_pose(i);}

// Strip lights reflected by a rough surface. The two axes control the
// extent and softness of the highlight independently.
fn strip(r: vec3f, light: vec3f, blur: f32) -> f32 {
    let v = normalize(cross(light,vec3f(0.,0.,1.)));
    let u = cross(light,v);
    let extent = abs(vec2f(dot(r,u),dot(r,v))) - vec2f(0.09,0.61);
    let delta = max(extent,vec2f(0.));
    return exp(-dot(delta,delta)/blur) * smoothstep(0.45,0.82,dot(light,r));
}

// Anti-aliased strokes for the engraved motor ratings and pad printed cell.
fn stamp(p: vec2f,value: u32,aa: f32)->f32 {
    let d=abs(p);
    if value==0u {
        let q=d-vec2f(0.13,0.39);
        return line(length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-0.18,0.077,aa);
    }
    let bits=array<u32,10>(63u,6u,91u,79u,102u,109u,125u,7u,127u,111u)[value];
    let h=select(select(6u,0u,p.y>0.283),3u,p.y< -0.283);
    let v=select(select(4u,5u,p.y>0.),select(2u,1u,p.y>0.),p.x>0.);
    let x=abs(d.x-0.31);
    let y=abs(d.y-select(0.,0.57,d.y>0.283));
    let horizontal=length(vec2f(max(0.,d.x-0.28),y));
    let vertical=length(vec2f(x,max(0.,abs(d.y-0.285)-0.25)));
    let ink=min(select(1.,horizontal,(bits&(1u<<h))!=0u),
                select(1.,vertical,(bits&(1u<<v))!=0u));
    return line(ink,0.077,aa);
}

// The parked aircraft need their own small bind groups. Share material
// evaluation without pulling the flight lightmaps into the bench pipeline.
struct AircraftCoating {
    n: vec3f,
    v: vec3f,
    base: vec3f,
    kind: f32,
    soft: f32,
    metal: bool,
    opacity: f32,
    swatch: bool,
}

fn aircraft_coating(s: Surface,bench: bool)->AircraftCoating {
    let kind = round(s.color.w);
    let v = normalize(flight.eye_showcase.xyz-s.point);
    var n = normalize(s.normal);
    let face = abs(s.ambient);
    let p = select(select(s.local.xz,s.local.yz,face.x>face.y),s.local.xy,face.z>=max(face.x,face.y));
    let swatch=choices().x==0u && flight.finish.w>=0. && (kind==1. || kind== -1.);
    let uv = vec2f(p.x+p.y,p.y-p.x)*0.43*select(1.,flight.texture.z,swatch);
    let fade = 1.-smoothstep(0.33,1.35,length(fwidth(uv)));
    let variance = min(0.13,0.07*length(fwidth(n)));
    let print_aa=clamp(0.49*length(fwidth(p)),0.019,0.24);
    var base = s.color.rgb;
    if swatch {base=flight.finish.rgb;}
    let metal=kind==2. || kind==9. || (swatch && flight.texture.x>0.5);
    if kind==9. {
        // Anodized motor bell with lathed relief and a laser-etched index.
        let a = atan2(s.local.y,s.local.x);
        if flight.prop.y < 20. {
            // Repeat the two rows of laser engraving around the bell.
            let under = s.local.z < -6.63;
            let size = select(1.21,0.89,under);
            let row = select(702u,30000u,under);
            let x = (fract(3.*a/6.283185+0.5)-0.5)*9.35/size;
            let column = x + select(2.,2.5,under);
            let y = (s.local.z + select(5.63,7.39,under))/size;
            if column >= 0. && column < select(4.,5.,under) && abs(y)<0.82 {
                let div = array<u32,5>(10000u,1000u,100u,10u,1u)[u32(column)+select(1u,0u,under)];
                let uv_rating=vec2f(fract(column)-0.5,y);
                base += vec3f(0.59)*stamp(uv_rating,row/div%10u,print_aa/size)*fade;
            }
        } else {
            let ring = abs(s.local.z+10.2);
            let tick = fract(16.*a/3.141593+0.07*s.local.z);
            let mark = smoothstep(0.5,0.6,tick)*(1.-smoothstep(0.8,1.,ring));
            base *= 0.96 + 0.04*sin(25.*s.local.z)*fade;
            base += vec3f(0.5,0.51,0.54)*mark*fade;
        }
    }
    if kind== -3. {
        // Two opposing labels keep the rating exposed between the cage rails
        // and the heat seals, including the underside of the pouch.
        let side=face.y>face.z;
        let xy=select(vec2f(-s.local.x,s.local.y),
                      vec2f(-s.local.x*sign(s.ambient.y),s.local.z+12.34),side);
        let offset=abs(xy.x)-15.;
        let height=select(2.84,1.43,side);
        if abs(offset)<3.*height && abs(xy.y)<height {
            let d=vec2f(offset*sign(xy.x)+0.13*xy.y,xy.y)/height;
            if abs(d.x)<1.5 {
                let column=u32(floor(d.x+1.5));
                let div=array<u32,3>(100u,10u,1u)[column];
                let ink=stamp(vec2f(fract(d.x+1.5)-0.5,d.y),u32(flight.prop.w)/div%10u,print_aa/height);
                base=mix(base,vec3f(0.956,0.93,0.852),ink*fade);
            } else if abs(d.x+2.01)<0.15 || abs(d.x+2.54)<0.25 {
                base=vec3f(0.96,0.28,0.066);
            }
        }
    }
    if kind==8. && face.z>0.8 {
        // Pad print on the pack. The cells and capacity come from Freestyle.
        let xy = vec2f(s.local.y,-s.local.x-25.);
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
    let prop = propeller(kind);
    let smoke = kind== -1.;
    var blur = select(0.12,0.011,metal);
    if smoke {blur = 0.041;}
    if !bench && (kind==1. || kind==4.) {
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
    let poly=kind== -2. || kind== -4.;
    if clear || optic || prop || poly {blur=0.004;}
    let soft = select(blur,flight.finish.w*flight.finish.w,swatch)+variance;
    let plastic=select(1.,select(0.44,0.58,kind== -4.)+0.42*pow(1.-saturate(dot(v,n)),2.),poly);
    let opacity=plastic*select(1.,1.-0.68*smoothstep(600.,2400.,s.local.z),prop);
    return AircraftCoating(n,v,base,kind,soft,metal,opacity,swatch);
}

// Keep the rasterizer's four samples on thin bevels shared by two
// triangles. Depth still comes from the hardware at each sample.
struct AircraftPixel {
    @location(0) color: vec4f,
    @builtin(sample_mask) coverage: u32,
}

@fragment
fn shell(s: Surface, @builtin(sample_mask) coverage: u32) -> AircraftPixel {
    return AircraftPixel(in_flight(s, false), coverage);
}

@fragment
fn finish(s: Surface, @builtin(sample_mask) coverage: u32) -> AircraftPixel {
    return AircraftPixel(in_flight(s, true), coverage);
}

fn in_flight(s:Surface,blended:bool)->vec4f {
    if blended && round(s.color.w)==7. {
        // Time-averaged coverage of three chords around each annulus.
        return vec4f(display(s.color.rgb*0.86).rgb,rotor_coverage(length(s.local.xy)));
    }
    let m=aircraft_coating(s,false);
    let n=m.n;
    let v=m.v;
    let base=m.base;
    let kind=m.kind;
    let soft=m.soft;
    let metal=m.metal;
    let opacity=m.opacity;
    let swatch=m.swatch;
    let clear=kind==5.;
    let optic=kind==6.;
    let prop=propeller(kind);
    let smoke=kind== -1.;
    let poly=kind== -2. || kind== -4.;
    let rough=clamp(sqrt(soft),0.12,0.92);
    let metallic=select(f32(metal),flight.texture.x,swatch);
    let coat=select(0.,0.74,kind==1. || clear || prop || optic || smoke || poly);
    let sun=static_shadow(s.point,n,softness());
    var rgb=shade(s.point,n,v,linear_rgb(base),rough,metallic,coat,
                  select(0.,0.65,kind==9.),bounce(s.point,n)+electric(s.point),sun);
    if flight.immersion.x>0. {
        let incident=exp(-vec3f(1.38,0.72,0.56)*max(0.,mean_level()-s.point.z));
        rgb=water_path_light(rgb*incident,-v,distance(flight.eye_showcase.xyz,s.point));
    }
    if blended && clear {
        let film=fresnel(dot(v,n),vec3f(0.12)).x;
        return vec4f(rgb+flight.ambient.rgb*vec3f(0.02,0.06,0.13),min(0.85,film+0.33*length(rgb)));
    }
    return vec4f(rgb,select(1.,opacity,blended));
}

@fragment
fn showcase(s: Surface) -> @location(0) vec4f {
    if round(s.color.w)==7. {
        // Time-averaged coverage of three chords around each annulus.
        return vec4f(display(s.color.rgb*0.86).rgb,rotor_coverage(length(s.local.xy)));
    }
    let m=aircraft_coating(s,false);
    let n=m.n;
    let v=m.v;
    let base=m.base;
    let kind=m.kind;
    let soft=m.soft;
    let metal=m.metal;
    let opacity=m.opacity;
    let clear=kind==5.;
    let optic=kind==6.;
    let prop=propeller(kind);
    let smoke=kind== -1.;
    let poly=kind== -2. || kind== -4.;
    let r=reflect(-v,n);
    let key=normalize(KEY);
    let edge=normalize(vec3f(-0.74,0.38,0.49));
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
    if prop || poly {
        if poly {
            rgb=base*(0.25+0.53*diffuse)+spec*0.87+grazing*vec3f(0.55,0.69,0.78);
        } else {
            rgb=base*(0.24+0.81*diffuse)+spec*0.43+grazing*vec3f(0.68,0.25,0.26);
        }
    }
    if smoke {rgb+=0.08*env+0.09*saturate(dot(-n,key))*warm;}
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
        if propeller(i.swatch.w) {
            if flight.rpm[index]>=2400. {return vec4f(0.,0.,-1.,1.);}
            p=vec3f(i.rotor.xy+(p.xy-i.rotor.xy)*flight.prop.x,p.z);
        }
        let angle=flight.phase[index]*sign(i.rotor.z);
        let axis=vec2f(cos(angle),sin(angle));
        p=vec3f(mat2x2f(axis,vec2f(-axis.y,axis.x))*(p.xy-i.rotor.xy)+i.rotor.xy,p.z);
    }
    return vec4f(sun_space((flight.body*vec4f(p*0.001,0.)).xyz),1.);
}
