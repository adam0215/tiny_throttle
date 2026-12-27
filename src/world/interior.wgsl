// Planed and oiled wood. There is one flat, uninterrupted flight surface
// below the furniture. Solve the parquet directly in metres on its top.
fn parquet_axis(v:vec2f)->vec2f {
    return vec2f(v.x+v.y,v.x-v.y)*0.70710678;
}

fn parquet(p:vec2f,dx:vec2f,dy:vec2f)->vec4f {
    // At 45° a 420 × 70 mm stave covers six adjacent grid squares.
    // The following six in the same diagonal run the other way.
    let width=0.07;
    let q=parquet_axis(p)/width;
    let cell=floor(q);
    let sum=cell.x+cell.y;
    let run=sum-12.*floor(sum/12.);
    let across=run>=6.;
    let start=cell-select(vec2f(run,0.),vec2f(0.,run-6.),across);
    let local=q-start;
    let st=select(local,local.yx,across)*width;
    let x=parquet_axis(dx);
    let y=parquet_axis(dy);
    let u=select(x,x.yx,across);
    let v=select(y,y.yx,across);
    let aa=max(vec2f(0.00005),abs(u)+abs(v));
    let offset=hash(start);
    let pitch=vec2f(1./1.04,1./0.58);
    let uv=st*pitch+vec2f(offset,fract(offset*7.9));
    let oak=sample_scan(12u,uv.yx,(u*pitch).yx,(v*pitch).yx);
    // Filter the shallow round-over and hairline joint separately so seams
    // narrower than a pixel retain the weight of the visible wood.
    let size=vec2f(0.42,width);
    let edge=min(st,size-st);
    let joint=saturate((0.00043-edge)/aa+0.5)*min(vec2f(1.),0.00086/aa);
    let lip=saturate((0.0016-edge)/aa+0.5)*min(vec2f(1.),0.0032/aa);
    let groove=max(joint.x,joint.y);
    let slope=oak.slope.yx*vec2f(-0.33,0.33)+0.16*lip*sign(st-0.5*size);
    let world=parquet_axis(select(slope,slope.yx,across));
    let grain=(offset-0.5)*0.186+(oak.tint.g-1.)*0.91+select(-0.025,0.025,across);
    let contrast=1.-smoothstep(0.019,0.080,max(aa.x,aa.y));
    return vec4f(world,0.372+(oak.rough-0.53)*0.72+groove*0.18,grain*contrast-groove*0.45);
}

// The dry ground-light binding stores one channel per support plane.
// Only the supporting surface receives that shade, never the objects on it.
fn furniture_shadow(p:vec3f,n:vec3f)->f32 {
    if n.z<0.92 {return 1.;}
    let gap=abs(vec4f(p.z)-vec4f(0.,0.75,0.925,0.18));
    let weight=1.-smoothstep(vec4f(0.001),vec4f(0.005),gap);
    if all(weight==vec4f(0.)) {return 1.;}
    let contact=textureSampleLevel(ground_light,linear_filter,p.xy/10.+0.5,0.);
    return 1.-dot(1.-contact,weight);
}

// Projected solid angle of an opening. A disk with the same clear area
// limits the estimate close to the window. Sizes follow koket/room.rs.
fn aperture(d:vec3f,n:vec3f,depth:f32,radius2:f32)->f32 {
    let d2=dot(d,d);
    return radius2*max(depth,0.)*max(dot(d,n),0.)/max(0.001,d2*(d2+radius2));
}

// Down-facing task lights under the two runs of wall cabinets and the
// extractor. Keep their short throw local to the counter and splashback.
fn down_light(d:vec3f,n:vec3f)->f32 {
    let range2=dot(d,d)+0.042;
    return max(d.z,0.)*max(dot(d,n),0.)/(range2*range2);
}

// Match the ceramic shades in furniture.rs. The table lamp is larger
// than the pair over the island. The shade confines each pool of light.
fn pendant_light(p:vec3f,n:vec3f)->f32 {
    if p.z<=0. || p.z>1.883 {return 0.;}
    let pair=down_light(vec3f(2.262,0.08,1.883)-p,n)
            +down_light(vec3f(0.938,0.08,1.883)-p,n);
    let table=down_light(vec3f(-2.51,0.08,1.796)-p,n);
    return (0.19*pair+0.29*table)*smoothstep(0.,0.74,p.z);
}

fn counter_lamps(p:vec3f,n:vec3f)->vec3f {
    if p.y<2.55 || p.z>1.62 || p.x<0.90 || p.x>4.35 || p.z<0.90 {return vec3f(0.);}
    let rim=smoothstep(2.55,2.7,p.y)*smoothstep(0.90,0.925,p.z);
    let strips=down_light(vec3f(clamp(p.x,0.94,1.55),3.004,1.446)-p,n)
              +down_light(vec3f(clamp(p.x,2.89,4.15),3.004,1.446)-p,n);
    let spots=down_light(vec3f(1.882,2.848,1.612)-p,n)
             +down_light(vec3f(2.558,2.848,1.612)-p,n);
    return vec3f(1.,0.795,0.605)*(rim*(0.082*strips+0.156*spots));
}

// RGB stores irradiance, W is the fraction of unblocked room light.
fn room_light(p:vec3f,n:vec3f,bounce_light:vec3f)->vec4f {
    let gap=vec3f(4.8,3.25,1.525)-abs(p-vec3f(0.,0.,1.525));
    if any(gap < vec3f(-0.2)) {return vec4f(bounce_light,1.);}
    let front=p.y+3.33;
    let windows=aperture(vec3f(-2.87,-3.33,1.645)-p,n,front,1.11)
        +aperture(vec3f(-0.20,-3.33,1.54)-p,n,front,1.04)
        +aperture(vec3f(2.65,-3.33,1.645)-p,n,front,1.27)
        +aperture(vec3f(4.88,-0.02,1.80)-p,n,4.88-p.x,0.93);
    // Perpendicular surfaces cut off a short arc of the hemisphere. Leave
    // the wall's own plane out of the distance term, including on the floor.
    let edge=(1.-n*n)/(1.+max(gap,vec3f(0.))*8.);
    let cavity=(1.-0.615*edge.x)*(1.-0.615*edge.y)*(1.-0.615*edge.z);
    // Blue daylight enters through the glass. Keep the low oak bounce
    // and pendant pools warm without tinting the entire room amber.
    let warm=vec3f(0.051,0.041,0.032)*(1.-0.43*n.z);
    let sky=vec3f(0.894,1.036,1.235)*windows;
    let bounced=vec3f(0.51,0.48,0.44)*bounce_light;
    let bulbs=vec3f(1.,0.62,0.27)*pendant_light(p,n);
    return vec4f((flight.ambient.rgb*(warm+sky)+bounced)*cavity+counter_lamps(p,n)+bulbs,cavity);
}

// The pilot's eyes are adapted to the interior. Carry the brighter
// garden through both the window and its reflection in polished stone.
fn garden_exposure(p:vec3f)->vec3f {
    let outside=smoothstep(0.15,0.48,max(p.x-4.8,-p.y-3.25));
    return 1.+vec3f(4.5,3.8,2.5)*(outside*flight.ambient.r);
}

// Project both walls of windows onto glossy finishes. Match the actual
// mullions and soften the reflected edge with the angular specular width.
fn casement(p:vec3f,r:vec3f,rough:f32)->f32 {
    let end=(4.90-p.x)/max(r.x,0.001);
    let side=(3.33+p.y)/max(-r.y,0.001);
    let t=min(end,side);
    if t<0. || t>21. {return 0.;}
    let q=p+t*r;
    let width=max(0.008,t*rough*rough*0.49);
    var edge=vec2f(1.095,0.699)-abs(q.yz-vec2f(-0.02,1.8));
    var bars=min(abs(abs(q.y+0.02)-0.365),abs(q.z-2.073));
    if side<end {
        let u=min(abs(q.x+2.87),min(abs(q.x+0.20),abs(q.x-2.65)));
        edge=vec2f(0.887-u,0.854-abs(q.z-1.645));
        bars=min(abs(u-0.293),abs(q.z-1.89));
    }
    let clear=smoothstep(-width,width,min(edge.x,edge.y));
    return clear*(1.-saturate((0.035+width-bars)/(2.*width))*min(1.,0.065/width));
}

// A planed face has a unit orthogonal grain frame in metres. Convert
// the two slope components to a height difference across the pixel first.
// Project this difference directly, avoiding a second tangent basis.
// Keep the full frame for curved growth rings and oblique marble veins.
fn grain_gradient(n:vec3f,slope:vec2f,dx:vec2f,dy:vec2f,px:vec3f,py:vec3f)->vec3f {
    let a=cross(py,n);
    let b=cross(n,px);
    let det=dot(px,a);
    let cut=slope*vec2f(1.,-1.);
    return (a*dot(dx,cut)+b*dot(dy,cut))*(sign(det)/max(1.e-14,abs(det)));
}

fn interior(s:Surface,face:vec3f,id:u32,deck:bool)->vec4f {
    let p=s.point;
    let delta=p-flight.eye_showcase.xyz;
    let distance=length(delta);
    let ray=delta/max(distance,1e-8);
    let px=dpdx(p);
    let py=dpdy(p);
    let spec=flight.palette[id].xy;
    let metal=select(0.,spec.y,(METALS & (1u<<id))!=0u);
    var rough=spec.x;
    var tint=s.color.rgb;
    var n=face;
    var coat=0.;
    var brush=0.;
    let stock=unpack4x8unorm(s.stock);
    let seed=stock.x;
    let role=s.stock>>24u;
    let cavity=saturate(4.*(s.color.w-round(s.color.w)));
    let local=s.local*s.size;
    let plane=stock_plane(local);
    let surface=painted_surface(local,plane);
    let span=painted_surface(s.size,plane);
    let across=span.y>span.x;
    let grain=select(surface,surface.yx,across);
    // Differentiate the continuous stock before selecting a face. An
    // adjacent fragment can choose another projection on a rounded rim.
    let u=painted_surface(dpdx(local),plane);
    let v=painted_surface(dpdy(local),plane);
    let dx=select(u,u.yx,across);
    let dy=select(v,v.yx,across);
    var grain_slope=vec2f(0.);
    let size=pixel_span(px,py);
    let close=1.-smoothstep(0.0025,0.012,size);
    let normal_change=length(fwidth(face));
    let rim=0.5*s.size-abs(local);
    let edge=edge_distance(rim);
    let lip=1.-smoothstep(0.0007,0.006+size,edge+0.43*size);
    let textile=(id==6u && role==LINEN) || (id==7u && (role==LINEN || role==PLAIN));
    let plant=(id==0u || id==6u) && role==PLANT_POT && tint.g>max(tint.r,tint.b);
    let fired=id==4u || id==19u || (role==POTTERY && id==6u);

    if deck || (id==13u && face.z>0.999 && s.size.x>=9. && abs(p.z)<0.001) {
        let oak=parquet(p.xy,px.xy,py.xy);
        let wash=downwash(p);
        tint*=1.+oak.w*vec3f(0.96,1.09,1.22)-0.051*wash;
        n=normalize(face+vec3f(oak.xy,0.));
        rough=oak.z-0.097*wash;
        coat=0.065;
    }else if id==13u || id==22u {
        // Follow a log through all six cut faces of a rail. Veneer adds
        // longitudinal pores to the sides. End grain is the radial field.
        // Wide oak panels are glued from quarter-sawn staves. Keep the
        // seed and pith of each stave on the vertical cut as well.
        var piece=local;
        var phase=seed;
        let oil=id==13u;
        if oil && s.size.y>0.24 && s.size.x>s.size.y && s.size.z<0.064 {
            let count=round(s.size.y/0.144);
            let strip=clamp(floor((local.y/s.size.y+0.5)*count),0.,count-1.);
            piece.y-=s.size.y*((strip+0.5)/count-0.5);
            phase=fract(seed+strip*0.618034);
        }
        let st=log_frame(piece,s.size,phase);
        let ds=dpdx(st);
        let dt=dpdy(st);
        let end=1.-smoothstep(0.015,0.28,(abs(ds.x)+abs(dt.x))/max(size,1e-7));
        let shift=fract(phase*vec2f(3.811,7.321));
        let pitch=vec2f(1./0.52,1./1.59);
        let deflection=0.019*abs(st.y-phase)+grain.x*0.062*(phase-0.5);
        let oak=planed_scan(12u,grain.yx*pitch+shift+vec2f(deflection,0.),dx.yx*pitch,dy.yx*pitch);
        let grain_scale=select(0.119,0.68,oil);
        let wood=1.-0.89*end;
        var slope=oak.slope.yx*(-grain_scale*0.55*wood);
        tint*=1.+(oak.tint-1.)*grain_scale*wood;
        tint*=1.+(phase-0.5)*select(0.032,0.131,oil)-0.085*end*grain_scale;
        rough=select(0.432,0.359,oil)+0.51*(oak.rough-0.53)*wood;
        if close>0. {
            let fibre=microstructure(RINGS,st,ds,dt);
            let weight=grain_scale*close;
            tint*=1.+weight*(fibre.w-0.5)*(0.98+1.01*end);
            rough+=weight*(fibre.z-0.56)*0.41;
            let radial=relief_frame(face,ds,dt,px,py);
            n=from_slope(face,radial,fibre.xy*weight*0.43);
        }
        let resolved=micro_weight(size)*grain_scale*wood;
        if resolved>0. {
            let fibre=pores(grain+shift,dx,dy);
            tint*=1.+(fibre.w-0.5)*resolved*0.83;
            slope+=fibre.xy*resolved*0.27;
            rough+=0.41*(fibre.z-0.53)*resolved;
        }
        let rub=lip*(0.39+0.61*seed);
        tint=mix(tint,vec3f(0.77,0.59,0.395),rub*select(0.32,0.11,oil));
        grain_slope=slope;
        rough-=0.075*rub;
        coat=select(0.08,0.047,oil);
    }else if id==17u {
        // A common oblique section keeps veins continuous through the
        // basin cut-out, the front arris and the upstand.
        let axis=vec2f(-0.478,0.851);
        let uv=p.xy+p.z*axis;
        let x=px.xy+px.z*axis;
        let y=py.xy+py.z*axis;
        let stone=planed_scan(13u,uv,x,y);
        let mineral=solid_field(p*3.13);
        let vein=microstructure(MARBLE,uv*1.17+0.057*mineral,1.17*x,1.17*y);
        let seam=saturate(0.47-0.42*mineral.x+0.64*(1.-stone.tint.g));
        tint*=stone.tint*(1.+(vein.w-0.52)*(0.35+seam)+0.085*(mineral.y-0.5));
        n=from_slope(face,relief_frame(face,x,y,px,py),vein.xy*0.068);
        rough=0.244+0.36*(stone.rough-0.46)+0.28*(vein.z-0.32);
        let fleck=micro_weight(size);
        if fleck>0. {
            let calcite=crystals(uv,x,y);
            tint*=1.+(calcite.w-0.5)*(0.103+0.22*seam)*fleck;
            rough+=0.23*(calcite.z-0.67)*fleck;
        }
        let rim_wear=lip*(0.32+0.68*mineral.x);
        tint*=1.-0.094*rim_wear;
        rough+=0.097*rim_wear;
        coat=0.102;
        if face.z>0.92 {rough-=0.052*downwash(p);}
    }else if textile {
        let weave=planed_scan(14u,grain,dx,dy);
        tint*=1.+0.82*(weave.tint-1.);
        var slope=weave.slope*0.47;
        let fibre=1.-smoothstep(0.00039,0.0023,size);
        if fibre>0. {
            let yarn=microstructure(WEAVE,grain*36.+seed,dx*36.,dy*36.);
            tint*=1.+(yarn.w-0.5)*0.72*fibre;
            slope+=yarn.xy*(0.68*fibre);
        }
        grain_slope=slope;
        rough=0.82+0.22*(weave.rough-0.5);
    }else if id==7u && role==BOOKBINDING {
        let hide=microstructure(HIDE,grain*9.+seed,dx*9.,dy*9.);
        let burnish=lip*(0.73+0.54*hide.w);
        tint*=1.+(hide.w-0.5)*0.84+burnish*0.18;
        rough=hide.z-0.23*burnish;
        grain_slope=hide.xy*0.45;
    }else if (id==7u || id==6u) && role==PAPER {
        // The narrow edge shows layers only while the fibres are resolved.
        let pitch=vec2f(2.3,25.);
        let pages=microstructure(1u,grain*pitch+seed,dx*pitch,dy*pitch);
        tint*=1.+(pages.w-0.5)*0.48-0.097*lip;
        rough=0.78+0.14*(pages.z-0.5);
    }else if plant {
        let veins=microstructure(STRAW,grain*13.+seed,dx*13.,dy*13.);
        tint*=1.+(veins.w-0.5)*0.29;
        grain_slope=veins.xy*0.18;
        rough=0.36+0.24*(veins.z-0.77);
        coat=0.06;
    }else if id==6u && !fired {
        let fleck=microstructure(2u,grain*2.7+seed,dx*2.7,dy*2.7);
        let scale=select(1.,0.42,role==PLANT_POT);
        tint*=1.+0.17*(fleck.w-0.5)*scale;
        grain_slope=fleck.xy*(0.19*scale);
        rough=0.77+0.32*(fleck.z-0.57);
    }else if metal>0. {
        let cut=microstructure(1u,grain*8.+seed,dx*8.,dy*8.);
        let brass=tint.r-tint.b>0.16;
        let contact=select(lip,0.75+0.25*lip,role==HANDLED_METAL)*(1.-cavity);
        let scale=select(0.31,0.24,brass);
        rough=scale+0.46*(cut.z-0.5)-0.076*contact;
        if close>0. && role==HANDLED_METAL {
            rough+=handling(grain,dx,dy,seed)*0.39*close;
        }
        let patina=(1.-contact)*smoothstep(0.32,0.78,cut.z+0.15*(seed-0.5)+0.38*cavity);
        tint*=1.+(cut.w-0.5)*0.42-select(vec3f(0.04),vec3f(0.17,0.12,0.04),brass)*patina;
        grain_slope=cut.xy*0.25;
        brush=select(0.68,0.36,brass);
    }else if fired {
        let porcelain=role==POTTERY;
        let pitch=select(6.37,11.75,porcelain);
        let speckle=microstructure(GLAZE,grain*pitch+seed,dx*pitch,dy*pitch);
        let clay=id==6u;
        // The much thinner enamel on appliances has a smooth, closed
        // finish. Oil from hands breaks up its reflection instead.
        let enamel=role==HANDLED_METAL;
        let depth=select(select(0.215,0.086,enamel),0.61,clay);
        let contrast=select(select(0.31,0.12,enamel),0.74,porcelain);
        tint*=1.+(seed-0.5)*0.068+(speckle.w-0.52)*contrast;
        grain_slope=speckle.xy*depth;
        rough=select(0.246,0.64,clay)+select(0.53,0.23,enamel)*(speckle.z-0.34)+0.072*lip;
        coat=select(0.31,0.035,clay);
        if enamel && close>0. {rough+=handling(grain,dx,dy,seed)*0.33*close;}
    }else if id==0u {
        // Phenolic grips polish where the thumb reaches the moulding.
        let grip=microstructure(3u,grain*9.+seed,dx*9.,dy*9.);
        tint*=1.+0.24*(grip.w-0.5);
        rough=0.39+0.31*(grip.z-0.5)-0.13*lip;
    }
    if any(grain_slope!=vec2f(0.)) {
        n=normalize(n+grain_gradient(face,grain_slope,dx,dy,px,py));
    }
    // Integrate the specular lobe over the variation of the geometric
    // normal. A tiny curved fitting cannot sustain a pin-sized highlight.
    let spread=min(0.23,0.38*normal_change);
    rough=clamp(max(rough+0.071*normal_change,0.183+spread),0.183,0.93);
    let base=pigment(clamp(tint,vec3f(0.),vec3f(1.)));
    var contact=1.;
    if deck {
        contact=textureSampleLevel(ground_light,linear_filter,p.xy*0.1+0.5,0.).x;
    }else if stock.y>0. {
        // The shadow on an upright vessel belongs at its foot. The
        // undersides of a turned lip see less sky than its vertical sides.
        let foot=saturate(stock.y-(local.z+0.5*s.size.z)*(1./0.024));
        contact=1.-(0.68-0.17*face.z)*foot*foot;
    }else{
        contact=furniture_shadow(p,face);
    }
    // A close join occludes both the window and some of the first bounce.
    // Preserve full transmission in the open and keep the shadow penumbra.
    contact*=0.64+0.36*contact;
    let bounce_light=surface_bounce(s,face,face,deck);
    let room=room_light(p,n,bounce_light);
    let daylight=room.rgb;
    let gi=(daylight+electric(p+face*0.07))*contact;
    var sun=1.;
    if dot(n,flight.sun.xyz)>0. || choices().y==5u {
        if deck {
            sun=floor_shadow(p,p.xy*0.1+0.5);
        }else{
            sun=surface_shadow(p,face);
        }
    }
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(p,base,n,rough,gi,sun,reduced_profile(s));
    }
    // The supporting plane masks the reflected window near the foot
    // of an object as well as part of the diffuse hemisphere.
    // At a concave join the capture is not representative of the visible
    // hemisphere. Use the occluded room bounce for broad dielectric lobes.
    // Narrow reflections on metal and polished stone keep their direction.
    let blocked=(1.-smoothstep(0.57,0.92,room.w))*smoothstep(0.22,0.39,rough);
    let visible=(1.-blocked*(1.-metal))*contact;
    let polished=metal>0. || id==17u || fired;
    var lit=shade_layer(p,n,-ray,base,rough,metal,coat,brush,gi,sun,visible,polished);
    if plant {
        lit+=base*daylight*(0.27+0.39*saturate(-dot(n,flight.sun.xyz)));
    }else if textile {
        let nap=schlick(dot(-ray,n));
        lit+=gi*mix(base,vec3f(1.),0.12)*(0.24*nap);
    }
    if id==2u || id==12u {
        let task_light=id==12u && p.z<2.;
        lit+=base*select(1.72*abs(flight.ambient.w),3.7,task_light);
    }
    return output_light(mist(lit,ray,distance,s.clip.xy));
}
