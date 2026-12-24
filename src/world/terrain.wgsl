struct Horizon {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) radiance:vec3f,
    @location(2) canopy:vec2f,
}

@vertex
fn ridge(@location(0) p:vec3f,@location(1) rgb:vec3f,@location(2) canopy:vec2f)->Horizon{
    var shade=1.;
    if !regional_scene() {
        let sun=flight.sun.xyz;
        let shadow=weather(vec3f(p.xy*0.001+sun.xy*((2.55-p.z*0.001)/max(0.05,sun.z)),2.55));
        shade=1.-shadow*0.29;
    }
    return Horizon(flight.vp*vec4f(p,1.),p,rgb*shade,canopy);
}

@fragment
fn peaks(i:Horizon)->@location(0) vec4f {
    let dx=dpdx(i.canopy);
    let dy=dpdy(i.canopy);
    if i.canopy.x>1. {
        let uv=vec2f(fract(i.canopy.x),i.canopy.y);
        let mask=textureSampleGrad(grain_maps,linear_filter,uv,u32(i.canopy.x),dx,dy);
        if mask.a<0.015 {return vec4f(0.);}
        var tree=i;
        tree.radiance*=1.81*mask.b/mask.a;
        return vec4f(horizon_light(tree).rgb,saturate(mask.a*1.14));
    }
    return horizon_light(i);
}

@fragment
fn capture_peaks(i:Horizon)->@location(0) vec4f {
    return horizon_light(i);
}

fn horizon_light(i:Horizon)->vec4f {
    let v=i.point-flight.eye_showcase.xyz;
    let ray=normalize(v);
    if regional_scene() {
        // Match the near-field extinction at the mesh join. Beyond it,
        // haze grows linearly in optical depth to preserve successive ridges.
        let d=length(v);
        let local=room_mist(ray,min(462.,d));
        let distant=exp(-0.00158*max(0.,d-462.)*flight.air.x);
        let fog=1.-(1.-local)*distant;
        let grain=noise(i.point.xy*0.113+i.point.zz*vec2f(0.142,0.038));
        let shade=1.+(grain-0.5)*0.43*(1.-smoothstep(680.,1450.,d));
        return output_light(mix(i.radiance*shade,airlight(ray),fog));
    }
    let fog=1.-exp(-length(v)*0.00115*flight.air.x);
    let rock=i.point.xy*0.27+i.point.z*vec2f(0.1,0.035);
    let strata=noise(rock)+0.47*noise(rock*3.43);
    let frost=smoothstep(80.,160.,i.point.z+24.*strata);
    let slope=i.radiance*(0.78+0.31*strata)+flight.ambient.rgb*frost*0.17*strata;
    return output_light(mix(slope,airlight(ray),fog));
}

fn soil_tint(tint:vec3f,silt:f32)->vec3f{
    return tint*mix(vec3f(1.),vec3f(0.80,0.77,0.68),silt);
}
struct GroundVertex {
    @location(0) position:vec3f,
    @location(1) normal_silt:vec4f,
    @location(2) tint:vec4f,
}
struct Field {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) normal_silt:vec4f,
    @location(2) tint:vec4f,
    @location(3) cover:f32,
}
// Match land::packed_soil. Unpack before the rasterizer mixes vertices.
fn soil_weights(packed:f32)->vec2f{
    let bits=u32(round(packed*32767.));
    return vec2f(f32(bits&255u)/255.,f32(bits>>8u)/127.);
}
@vertex
fn relief(i:GroundVertex)->Field{
    let weights=soil_weights(i.normal_silt.w);
    return Field(flight.vp*vec4f(i.position,1.),i.position,vec4f(i.normal_silt.xyz,weights.x),i.tint,weights.y);
}
@vertex
fn hill_shadow(i:GroundVertex)->@builtin(position) vec4f{
    return flight.light*vec4f(i.position,1.);
}
// The same metres drive the near and far tiles. Preserve continuous mip
// gradients across mixture boundaries and project onto steep faces only.
fn stone(layer:u32,p:vec3f,n:vec3f,px:vec3f,py:vec3f,gradient:ptr<function,vec3f>)->Sampled{
    let w=n*n*n*n;
    var a=sample_scan(layer,p.xy,px.xy,py.xy);
    // Transport each projection's OpenGL slope into the same world frame
    // before blending. In particular a cliff has a vertical derivative.
    *gradient=vec3f(a.slope.x,-a.slope.y,0.);
    if w.x+w.y>0.001 {
        let b=sample_scan(layer,p.yz,px.yz,py.yz);
        let c=sample_scan(layer,p.xz,px.xz,py.xz);
        let clad=mix_scan(b,c,w.y/(w.x+w.y));
        let total=w.x+w.y+w.z;
        let u=vec3f(0.,b.slope.x,-b.slope.y);
        let v=vec3f(c.slope.x,0.,-c.slope.y);
        *gradient=(*gradient*w.z+u*w.x+v*w.y)/total;
        a=mix_scan(a,clad,(w.x+w.y)/total);
    }
    return a;
}

@fragment
fn soil(i:Field)->@location(0) vec4f{
    let p=i.point;
    let px=dpdx(p);
    let py=dpdy(p);
    let face=normalize(i.normal_silt.xyz);
    let delta=p-flight.eye_showcase.xyz;
    let dist=length(delta);
    let ray=normalize(delta);
    let coast=select(!CLIP_CHANNEL,flight.water.y>0. && flight.scatter.a==0.,LIVE);
    let weathering=weather_noise(p.xy*0.047+p.z*0.05);
    let detail=weather_noise(p.xy*0.53+p.z*0.17);
    let variation=0.56*weathering+0.44*detail;
    let boundary=i.tint.a+0.37*(detail-0.5);
    let lawn=clamp(boundary*1.52-0.19,0.,1.);
    let rot=mat2x2f(0.61,0.27,-0.27,0.61);
    let uv=rot*p.xy;
    var scan=Sampled(vec3f(1.),1.,vec2f(0.),0.86,0.);
    var gradient=vec3f(0.);
    // Dissolve the baked boundary in world space. Keep the end points
    // exact so pure stands and pure sand can skip the underlying scans.
    let cover=smoothstep(0.04,0.96,i.cover+1.4*i.cover*(1.-i.cover)*(detail-0.5));
    let beach=place_id()==3.;
    if lawn<1. {
        if cover<1. {
            if coast {
                scan=stone(4u,p,face,px,py,&gradient);
            }else{
                scan=sample_scan(8u,p.xy,px.xy,py.xy);
                gradient=vec3f(scan.slope.x,-scan.slope.y,0.);
            }
        }
        if cover>0. {
            var top=Sampled(vec3f(1.),1.,vec2f(0.),0.85,0.5);
            if !beach {
                top=sample_scan(11u,p.xy,px.xy,py.xy);
            }
            // Let the film and diffuse tint persist beyond the last visible
            // needles or crests. Derivatives are taken before branching.
            let close=1.-smoothstep(0.007,0.032,pixel_span(px,py));
            if close>0. {
                let rate=select(1.64,1.13,beach);
                let layer=select(18,17,beach);
                let drift=vec2f(0.13,-0.091)*detail+vec2f(-0.19,0.35)*weathering;
                let grit=ground_detail(textureSampleGrad(grain_maps,detail_filter,p.xy*rate+drift,layer,px.xy*rate,py.xy*rate));
                let dye=select(vec3f(0.91,0.54,0.19),vec3f(0.81,0.78,0.73),beach);
                top.tint*=1.+dye*(grit.w*close);
                top.slope+=grit.xy*close;
                top.rough=mix(top.rough,grit.z,close*0.79);
                top.height+=grit.w*close*0.41;
            }
            scan=mix_scan(scan,top,cover);
            gradient=mix(gradient,vec3f(top.slope.x,-top.slope.y,0.),cover);
        }
    }
    if lawn>0. {
        let turf=sample_scan(5u,uv,rot*px.xy,rot*py.xy);
        let blend=smoothstep(0.,1.,lawn+1.23*lawn*(1.-lawn)*(turf.height-scan.height));
        scan=mix_scan(scan,turf,blend);
        let blades=transpose(rot)*vec2f(turf.slope.x,-turf.slope.y);
        gradient=mix(gradient,vec3f(blades*1.5,0.),blend);
    }
    // A second, oblique projection breaks up periodic silhouettes without
    // introducing a stochastic choice into fast flight.
    let axis=vec2f(-0.027,0.043);
    let broad=textureSampleGrad(decal_map,detail_filter,p.xy*0.048+p.z*axis,select(22,8,coast),px.xy*0.048+px.z*axis,py.xy*0.048+py.z*axis);
    let grain=0.74+0.32*variation+0.29*(broad.g-0.32);
    let film=film_at(p,0.76,detail+0.2*(0.5-scan.height));
    let wet=film.x*0.71+film.y*0.29;
    let moss=wet*smoothstep(0.32,0.74,weathering+0.18*detail)*(1.-cover);
    let tint=mix(i.tint.rgb,vec3f(0.29,0.32,0.155),moss*0.74);
    // Cohesive dirt settles into the low parts of the scanned surface.
    // The catchment is baked in metres, so a change of mip cannot move it.
    let silt=i.normal_silt.w*saturate(0.78+0.42*variation-0.60*scan.height);
    let deposit=soil_tint(tint,silt);
    var color=deposit*mix(vec3f(1.),scan.tint,0.87)*grain;
    if coast && lawn<1. && cover<1. {
        // Mineral bands run through the outcrop, continuing around corners.
        // Lichen gathers on dry ledges, leaving the wash zone bare.
        let exposed=(1.-lawn)*(1.-wet)*(1.-cover);
        let band=dot(p,vec3f(0.241,-0.421,0.884))+0.59*detail+0.35*broad.b;
        let quartz=1.-smoothstep(0.008,0.104,abs(fract(band*0.453)-0.5));
        let growth=detail+0.33*(1.-scan.height)+0.23*face.z+0.43*(broad.g-0.5);
        let lichen=smoothstep(0.93,1.26,growth)*exposed;
        color*=1.+0.19*exposed*quartz;
        color=mix(color,vec3f(0.473,0.466,0.277)*scan.tint,0.62*lichen);
    }
    let tangent=gradient-face*dot(gradient,face);
    let n=normalize(face+tangent*(1.12-0.42*wet));
    var sun=0.;
    if dot(n,flight.sun.xyz)>0. || choices().y==5u {sun=direct_shadow(p,face);}
    let gi=(bounce(p+face*0.24,n)+electric(p+face*0.16))*(0.31+0.69*scan.ao)*foot_light(p,face);
    let base=pigment(min(color,vec3f(1.)))*(1.-film.y*0.36);
    let rough=mix(mix(scan.rough,0.91,silt),0.21,wet);
    if choices().y!=0u {
        return inspect_surface(p,base,n,rough,gi,sun,dist>76.);
    }
    let light=flight.key.rgb*(sun*1.72*saturate(dot(n,flight.sun.xyz)));
    var lit=base*(gi+light+reflected_web(p,face,px,py,dist));
    // Resolve the sun on the mineral grains and waxy needles without
    // tracing local probes. Cap the wet lobe for subpixel slopes.
    if cover>0. && sun>0. {
        let h=normalize(flight.sun.xyz-ray);
        let nv=max(0.025,dot(n,-ray));
        let nl=saturate(dot(n,flight.sun.xyz));
        let lobe=specular(n,h,saturate(dot(n,h)),nv,nl,max(0.15,rough*rough),0.);
        let f=0.034+0.966*schlick(dot(-ray,h));
        lit+=light*(lobe*f*cover*(1.-lawn));
    }
    if wet>0. {
        let reflected=textureSampleLevel(dome,linear_filter,reflect(ray,n),0.).rgb;
        lit=mix(lit,reflected,wet*0.77*fresnel(-dot(n,ray),vec3f(0.037)));
    }
    return output_light(mist(lit,ray,dist));
}
