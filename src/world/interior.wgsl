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
    let slope=oak.slope.yx*0.33+0.16*lip*sign(st-0.5*size);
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
    if p.z>1.883 {return 0.;}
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
    return vec3f(1.,0.74,0.48)*(rim*(0.082*strips+0.156*spots));
}

fn room_light(p:vec3f,n:vec3f,bounce_light:vec3f)->vec3f {
    let gap=vec3f(4.8,3.25,1.525)-abs(p-vec3f(0.,0.,1.525));
    if any(gap < vec3f(-0.2)) {return bounce_light;}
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
    return (flight.ambient.rgb*(warm+sky)+bounced)*cavity+counter_lamps(p,n)+bulbs;
}

// The pilot's eyes are adapted to the interior. Carry the brighter
// garden through both the window and its reflection in polished stone.
fn garden_exposure(p:vec3f)->vec3f {
    let outside=smoothstep(0.15,0.48,max(p.x-4.8,-p.y-3.25));
    return 1.+vec3f(4.5,3.8,2.5)*(outside*flight.ambient.r);
}

// Resolve the bright three-part casement above the sink at the actual
// reflection point. A blurred cube probe loses its mullions on marble.
fn casement(p:vec3f,r:vec3f,rough:f32)->f32 {
    if r.x<=0.06 {return 0.;}
    let t=(4.90-p.x)/r.x;
    let q=p.yz+t*r.yz-vec2f(-0.02,1.8);
    let width=max(0.022,t*rough*rough*0.68);
    let edge=vec2f(1.095,0.699)-abs(q);
    let bars=min(abs(abs(q.x)-0.365),abs(q.y-0.273));
    let clear=smoothstep(-width,width,min(edge.x,edge.y));
    return clear*(1.-saturate((0.035+width-bars)/(2.*width))*min(1.,0.065/width));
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
    let local=(s.local-vec3f(0.,0.,select(0.,2.,s.local.z>1.)))*s.size;
    let plane=cross(dpdx(local),dpdy(local));
    let surface=painted_surface(local,plane);
    let span=painted_surface(s.size,plane);
    let grain=select(surface,surface.yx,span.y>span.x);
    let dx=dpdx(grain);
    let dy=dpdy(grain);
    let normal_change=length(fwidth(face));

    if deck || (id==13u && face.z>0.999 && s.size.x>=9. && abs(p.z)<0.001) {
        let oak=parquet(p.xy,px.xy,py.xy);
        tint*=1.+oak.w*vec3f(0.84,0.98,1.15);
        n=normalize(face+vec3f(oak.xy,0.));
        rough=oak.z;
        coat=0.055;
    }else if id==13u || id==22u {
        // Milled wood follows the longest side of each rail or stile.
        let shift=fract(f32(receiver_id(s))*vec2f(0.38197,0.73205));
        let pitch=vec2f(1./0.72,1./1.47);
        let oak=sample_scan(12u,grain.yx*pitch+shift,dx.yx*pitch,dy.yx*pitch);
        let oil=id==13u;
        let grain_scale=select(0.13,0.83,oil);
        let slope=oak.slope.yx*grain_scale*0.52;
        n=from_slope(face,relief_frame(face,dx,dy,px,py),slope);
        tint*=1.+(oak.tint-1.)*grain_scale;
        rough=select(0.417,0.366,oil)+0.55*(oak.rough-0.53);
        coat=select(0.085,0.055,oil);
    }else if id==17u {
        // Keep the veining continuous across the four pieces surrounding
        // the undermount basin, even at grazing angles along a cut edge.
        let u=painted_surface(px,face);
        let v=painted_surface(py,face);
        let stone=sample_scan(13u,painted_surface(p,face),u,v);
        tint*=stone.tint;
        // Polishing takes the peaks out of the relief. The fine slope
        // and rougher veins still break up reflections at grazing angles.
        n=from_slope(face,relief_frame(face,u,v,px,py),stone.slope*0.058);
        rough=0.237+0.255*(stone.rough-0.46);
        coat=0.067;
    }else if id==7u {
        let weave=sample_scan(14u,grain,dx,dy);
        tint*=1.+0.7*(weave.tint-1.);
        n=from_slope(face,relief_frame(face,dx,dy,px,py),weave.slope*0.44);
        rough=0.76+0.21*(weave.rough-0.5);
    }else if id==6u {
        let fleck=textureSampleGrad(grain_maps,detail_filter,grain*3.,2,dx*3.,dy*3.);
        tint*=1.+0.029*(fleck.w-0.5);
        n=from_slope(face,relief_frame(face,dx,dy,px,py),(fleck.xy-0.5)*0.029);
        rough=0.78;
    }else if metal>0. {
        let stock=textureSampleGrad(grain_maps,detail_filter,grain*6.,1,dx*6.,dy*6.);
        rough=0.285+0.24*(stock.z-0.5);
    }else if id==4u || id==19u {
        rough=0.31;
        coat=0.21;
    }
    rough=clamp(rough+0.075*normal_change,0.19,0.93);
    let base=pigment(clamp(tint,vec3f(0.),vec3f(1.)));
    var contact=1.;
    if deck {
        contact=textureSampleLevel(ground_light,linear_filter,p.xy*0.1+0.5,0.).x;
    }else{
        contact=furniture_shadow(p,face);
    }
    // A close join occludes both the window and some of the first bounce.
    // Preserve full transmission in the open and keep the shadow penumbra.
    contact*=0.64+0.36*contact;
    let bounce_light=surface_bounce(s,face,face,deck);
    let daylight=room_light(p,face,bounce_light);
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
        return inspect_surface(p,base,n,rough,gi,sun,s.local.z>1.);
    }
    // The feet and objects occluding the support also block grazing
    // reflections. Use the existing contact map for the specular lobe.
    let polished=(METALS & (1u<<id))!=0u || id==17u || id==19u;
    var lit=shade_layer(p,n,-ray,base,rough,metal,coat,0.,gi,sun,contact,polished);
    if id==2u || id==12u {
        let task_light=id==12u && p.z<2.;
        lit+=base*select(1.72*abs(flight.ambient.w),3.7,task_light);
    }
    return output_light(mist(lit,ray,distance,s.clip.xy));
}
