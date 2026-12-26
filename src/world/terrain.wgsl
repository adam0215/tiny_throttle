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
    @location(3) woodland:f32,
}
fn silt_cover(w:f32)->vec2f {
    let v=round(w*32767.)/128.;
    return vec2f(floor(v)/255.,fract(v)*(128./127.));
}
@vertex
fn relief(i:GroundVertex)->Field{
    let a=silt_cover(i.normal_silt.w);
    return Field(flight.vp*vec4f(i.position,1.),i.position,vec4f(i.normal_silt.xyz,a.x),i.tint,a.y);
}
@vertex
fn hill_shadow(i:GroundVertex)->@builtin(position) vec4f{
    return flight.light*vec4f(i.position,1.);
}
// A projection contributes at most its cosine to the fourth power. Skip
// low-weight axes, with a continuous fade so a bank cannot pop on a roll.
fn stone(p:vec3f,n:vec3f,px:vec3f,py:vec3f,gradient:ptr<function,vec3f>)->Sampled{
    let w=max(n*n*n*n-0.004,vec3f(0.));
    var total=w.z;
    var a=Sampled(vec3f(1.),1.,vec2f(0.),0.86,0.);
    if w.z>0. {
        a=sample_scan(4u,p.xy,px.xy,py.xy);
        *gradient=vec3f(a.slope.x,-a.slope.y,0.);
    }
    if w.x>0. {
        total+=w.x;
        let b=sample_scan(4u,p.yz,px.yz,py.yz);
        a=mix_scan(a,b,w.x/total);
        *gradient=mix(*gradient,vec3f(0.,b.slope.x,-b.slope.y),w.x/total);
    }
    if w.y>0. {
        total+=w.y;
        let c=sample_scan(4u,p.xz,px.xz,py.xz);
        a=mix_scan(a,c,w.y/total);
        *gradient=mix(*gradient,vec3f(c.slope.x,0.,-c.slope.y),w.y/total);
    }
    return a;
}

// Along the road the imprint is periodic, across it each lug runs
// diagonally off the wheel centre. Height, shading and collected water
// use the same cut. Filter out the cleats before they become subpixel.
fn tread(p:vec2f,track:vec4f,weight:f32,span:f32,soil:f32)->vec3f {
    let cross_track=track.b-0.5;
    let edge=abs(cross_track);
    let load=weight*(1.-smoothstep(0.139,0.211,edge));
    let forward=select(vec2f(0.,1.),vec2f(1.,0.),track.a>0.5);
    let pitch=0.212;
    let gap=smoothstep(-0.027,0.027,cross_track);
    let phase=dot(p,forward)+0.724*edge+0.052*gap+0.038*(soil-0.5);
    let q=phase-pitch*round(phase/pitch);
    let aa=0.006+0.63*span;
    let width=0.024+0.011*soil;
    let lug=1.-smoothstep(width-aa,width+aa,abs(q));
    let rim=4.*lug*(1.-lug);
    let slope=-sign(q)*rim*(0.0051/aa)*(forward+0.724*sign(cross_track)*forward.yx);
    return vec3f(slope,lug-0.23*rim)*load;
}

// Evaluate the same wheel profile as appelbacken::wheel_imprint. At very
// low altitude a screen derivative of the eight-bit height would see a
// series of small steps, even in a uniformly sloping bank.
fn bed_gradient(p:vec2f,track:vec4f,span:f32)->vec2f {
    let edge=track.b-0.5;
    let road=smoothstep(0.15,0.33,abs(track.a-0.5));
    let wide=1.-smoothstep(0.039,0.21,span);
    if wide<=0. {return vec2f(0.);}
    if road>0. {
        let tread=saturate((abs(edge)-0.072)/0.206);
        let rim=abs(edge)-0.348;
        let bank=saturate(abs(rim)/0.191);
        let grade=1.398*tread*(1.-tread)-sign(rim)*0.597*bank*(1.-bank);
        let axis=select(vec2f(1.,0.),vec2f(0.,1.),track.a>0.5);
        return -axis*(sign(edge)*grade*road*wide);
    }
    // Outside the lanes, only roots and field margins have any relief.
    let rise=smoothstep(0.008,0.053,abs(track.g-0.5))*wide;
    if rise<=0. {return vec2f(0.);}
    let q=p*FARM_MAP.xy+FARM_MAP.zw;
    let uv=vec2f(q.x+0.5,(q.y+2.5)/3.);
    let h=textureGather(1,ground_light,linear_filter,uv);
    let g=vec2f(h.y+h.z-h.w-h.x,h.x+h.y-h.z-h.w);
    return g*FARM_MAP.xy*(f32(textureDimensions(ground_light).x)*0.1075*rise);
}

@fragment
fn soil(i:Field)->@location(0) vec4f{
    let p=i.point;
    let px=dpdx(p);
    let py=dpdy(p);
    let span=pixel_span(px,py);
    let face=normalize(i.normal_silt.xyz);
    let delta=p-flight.eye_showcase.xyz;
    let dist=length(delta);
    let ray=normalize(delta);
    let coast=select(!CLIP_CHANNEL,flight.water.y>0. && flight.scatter.a==0.,LIVE);
    let farm=place_id()==2.;
    var weathering=0.5;
    if farm {
        // Clumps of sedge and washed earth survive at grazing angles
        // long after the individual blades have merged. Retire this
        // octave as well once the footprint spans a whole clump.
        let coverage=1.-smoothstep(0.036,0.169,span);
        if coverage>0. {
            let cell=weather_noise(p.xy*8.15+p.z*3.65);
            weathering+=(cell-0.5)*coverage;
        }
    }else{
        weathering=weather_noise(p.xy*0.047+p.z*0.05);
    }
    let field=solid_field(p*0.67);
    let variation=0.56*weathering+0.44*field.x;
    let wash=downwash(p);
    var tracks=vec4f(0.,0.5,0.5,0.5);
    if farm {tracks=traffic(p.xy,tracks);}
    let crossing=smoothstep(0.09,0.34,abs(tracks.a-0.5))*smoothstep(0.499,0.586,tracks.g);
    let rut=max(smoothstep(0.518,0.785,tracks.g),crossing*(1.-smoothstep(0.158,0.283,abs(tracks.b-0.5))));
    let bank=1.-smoothstep(0.32,0.495,tracks.g);
    let canopy=max(i.woodland,tracks.r*(1.-0.68*bank));
    let litter=smoothstep(0.308,0.835,canopy+0.29*(field.y-0.5))*(1.-0.83*wash);
    // The eroded cut rises above the wet film. Keep the line broken
    // by slumps in the bank, even where vertex grass cover is uniform.
    let lift=p.z-mean_level()+0.57*(field.y-0.5);
    let stream=select(0.,1.-smoothstep(1.05,2.57,lift),farm);
    let cut=stream*smoothstep(0.016,0.18,1.-face.z+0.079*(field.x-0.5));
    let exposed=max(max(rut,litter),max(bank,cut));
    let boundary=i.tint.a+0.58*(field.x-0.5)+0.25*(field.y-0.5)+select(0.,0.24*(weathering-0.5),farm);
    // The subsequent cubic blend has less than one percent influence
    // in the tails. Stop sampling displaced layers under dense cover.
    let lawn=saturate(saturate(boundary*1.67-0.28)*(1.-exposed)*1.096-0.048);
    let rot=mat2x2f(0.61,0.27,-0.27,0.61);
    let uv=rot*p.xy;
    var scan=Sampled(vec3f(1.),1.,vec2f(0.),0.86,0.);
    var gradient=vec3f(0.);
    if lawn<1. {
        if coast {
            scan=stone(p,face,px,py,&gradient);
        }else{
            // Fir needles and oak litter under the crown, then bare earth.
            // Sample only one substrate in a fully covered stand.
            if litter<1. {scan=sample_scan(8u,p.xy,px.xy,py.xy);}
            if litter>0. {
                let leaves=sample_scan(11u,p.xy,px.xy,py.xy);
                let cover=saturate(litter+1.36*litter*(1.-litter)*(leaves.height-scan.height));
                scan=mix_scan(scan,leaves,cover);
            }
            gradient=vec3f(scan.slope.x,-scan.slope.y,0.);
        }
    }
    if lawn>0. {
        let turf=sample_scan(5u,uv,rot*px.xy*0.79,rot*py.xy*0.79);
        let blend=smoothstep(0.,1.,lawn+1.48*lawn*(1.-lawn)*(turf.height-scan.height));
        scan=mix_scan(scan,turf,blend);
        let blades=transpose(rot)*vec2f(turf.slope.x,-turf.slope.y);
        gradient=mix(gradient,vec3f(blades*1.5,0.),blend);
    }
    let relief=1.-scan.height;
    var film=vec2f(0.);
    if flight.water.y>0. {film=film_at(p,0.76,field.x+0.2*(relief-0.5));}
    let silt=i.normal_silt.w*saturate(0.18+0.42*variation+0.60*relief);
    // Saturation follows the river and the drainage field. Pooled water
    // needs a compacted hollow, a level bed and a low spot in the scan.
    let close=1.-smoothstep(0.006,0.041,span);
    var cleat=0.;
    if farm && crossing*close>0. {
        let stamp=tread(p.xy,tracks,crossing*close,span,scan.height);
        gradient+=vec3f(stamp.xy,0.);
        cleat=stamp.z;
    }
    let pool=smoothstep(0.991,1.21,tracks.g+0.33*field.y+0.16*relief+0.12*silt+0.091*cleat)
             *rut*smoothstep(0.93,0.995,face.z)*(1.-wash);
    let wet=max(film.x*0.71+film.y*0.29,pool);
    let moss=wet*smoothstep(0.32,0.74,weathering+0.18*field.x);
    var tint=mix(i.tint.rgb,vec3f(0.29,0.32,0.155),moss*0.74);
    if farm {
        let clay=mix(vec3f(0.319,0.229,0.167),vec3f(0.558,0.435,0.331),field.x);
        let ochre=mix(clay,clay*vec3f(1.09,1.31,1.15),rut)*(1.-0.272*cleat);
        let leaves=mix(vec3f(0.321,0.236,0.181),vec3f(0.504,0.395,0.244),field.y);
        // Straw tips above cooler moss. Greys from the gravel persist
        // where a shallow cut gives way to a silted, waterlogged bank.
        let green=smoothstep(-0.027,0.041,tint.g-tint.r);
        tint*=mix(vec3f(1.),vec3f(0.92,0.92,1.19),green*lawn);
        tint=mix(tint,leaves,litter);
        tint=mix(tint,ochre,max(stream*(1.-lawn)*0.93,max(bank*0.84,rut*0.86)));
        let bed=fract(p.z*2.7+field.y*0.53+0.67*scan.height);
        let strata=smoothstep(0.03,0.23,bed)*(1.-smoothstep(0.73,1.,bed))-0.68;
        tint*=1.+strata*cut*0.47*(1.-smoothstep(0.025,0.157,span));
        gradient+=vec3f(bed_gradient(p.xy,tracks,span),0.);
    }
    let grain=0.76+0.42*variation+0.13*(field.y-0.5);
    // Pressed soil loses the red cast and broken highlights of the
    // exposed gravel. Keep individual leaves along both margins.
    if farm {
        let clay=(1.-lawn)*(1.-litter);
        let grey=dot(scan.tint,vec3f(0.29,0.57,0.14));
        scan.tint=mix(scan.tint,vec3f(grey),0.58*clay);
        gradient*=1.-0.21*clay;
    }
    var color=soil_tint(tint,silt)*mix(vec3f(1.),scan.tint,0.93-0.47*rut)*grain;
    if coast && lawn<1. {
        let rock=outcrop(p,face,field,scan.height,1.-wet,span);
        color*=mix(rock,vec3f(1.),lawn);
    }
    // Shingle remains on sloping banks, sand fills the calmer shelves.
    // Gravel reflects the same stone as the fractured parent rock.
    let grit=close*(1.-lawn)*(1.-litter);
    if grit>0. {
        let clast=microstructure(GRAVEL,p.xy*1.35,px.xy*1.35,py.xy*1.35);
        let gravel=grit*(1.-max(0.78*silt,0.49*rut));
        gradient+=vec3f(clast.x,-clast.y,0.)*(0.68*gravel);
        color*=1.+(clast.w-0.49)*gravel;
        scan.rough+=gravel*(clast.z-0.74)*0.38;
    }
    let scatter=max(litter,tracks.r*(1.-wash)*0.73);
    // Fine grains persist between the roots and in gaps in the turf.
    let fleck=micro_weight(span)*(1.-pool);
    var flecks=0.;
    if fleck>0. {
        let chips=crystals(p.xy,px.xy,py.xy);
        flecks=fleck*(chips.w-0.5);
        let soil=0.91-0.61*silt+0.11*litter;
        let weight=fleck*mix(soil,0.39,lawn);
        gradient+=vec3f(chips.x,-chips.y,0.)*weight;
        color*=1.+(chips.w-0.5)*weight;
        scan.rough+=weight*(chips.z-0.67)*0.43;
    }
    if farm && scatter*close>0. {
        // Fallen leaves use the same curled profiles as the living crown.
        // RGB is premultiplied, so fine stems survive partial coverage.
        let uv=p.xy*1.37+0.15*field;
        let cover=textureSampleLevel(grain_maps,detail_filter,uv,0,detail_lod(px.xy*1.37,py.xy*1.37));
        let lift=scatter*close;
        let ochre=mix(vec3f(0.523,0.559,0.273),vec3f(0.923,0.493,0.186),field.x);
        // Restore the torn edges at close range. The lower mips retain
        // their exact integrated coverage during flight.
        let alpha=mix(cover.a,smoothstep(0.31,0.67,cover.a+0.24*flecks),fleck);
        let scale=lift*alpha/max(0.006,cover.a);
        let leaf=ochre*cover.z+vec3f(0.023,0.027,0.011)*cover.a;
        color=color*(1.-alpha*lift)+leaf*scale*(1.+0.61*flecks);
        gradient*=1.-0.86*alpha*lift;
        gradient+=vec3f(cover.xy*2.-cover.a,0.)*(0.73*scale);
        scan.ao=mix(scan.ao,0.91,alpha*lift);
    }
    if farm {
        // Root pressure and the crown shade the junction with the soil.
        let root=bank*tracks.r;
        color*=1.-0.167*root;
        gradient*=1.-0.46*root;
    }
    let tangent=gradient-face*dot(gradient,face);
    let n=normalize(face+tangent*(1.28-0.47*wet)*(1.-0.94*pool));
    var sun=0.;
    let nl=saturate(dot(n,flight.sun.xyz));
    if nl>0. || choices().y==5u {sun=direct_shadow(p,face);}
    let gi=(bounce(p+face*0.24,n)+electric(p+face*0.16))*(0.22+0.78*scan.ao)*foot_light(p,face);
    let damp=max(film.y,max(0.53*rut,0.38*silt));
    let base=pigment(clamp(color,vec3f(0.),vec3f(1.)))*(1.-damp*0.36-0.21*pool)*(1.-0.18*wash);
    let rough=mix(mix(scan.rough,0.91,silt),0.17,wet);
    if choices().y!=0u {
        return inspect_surface(p,base,n,rough,gi,sun,dist>76.);
    }
    let light=flight.key.rgb*(sun*1.72*nl);
    var lit=base*(gi+light+reflected_web(p,face,px,py,dist));
    if wet>0. {
        let r=reflect(ray,n);
        let reflected=textureSampleLevel(dome,linear_filter,r,0.).rgb;
        let gloss=saturate(dot(r,flight.sun.xyz));
        let disk=max(0.,1.-(1.-gloss)/(0.007+rough*rough));
        let sheen=reflected*(1.-0.52*pool)+flight.key.rgb*(disk*disk*sun*1.8);
        lit=mix(lit,sheen,wet*fresnel(-dot(n,ray),vec3f(0.037)));
    }
    return output_light(mist(lit,ray,dist));
}
