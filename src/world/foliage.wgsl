// The woody core and attachment points stay at their baked positions.
// Only the soft ends move in the flight and Studio views.
struct Frond {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) normal:vec3f,
    @location(2) tint:vec4f,
    @location(3) uv:vec2f,
    @location(4) @interpolate(flat) layer:u32,
    @location(5) @interpolate(flat) coarse:u32,
    @location(6) ambient:vec4f,
    @location(7) air:vec4f,
}

@vertex
fn branch(i:Instance)->Frond{
    let m=transform(i);
    var p=m*vec4f(i.p,1.);
    let q=vec3f(dot(m[0],m[0]),dot(m[1],m[1]),dot(m[2],m[2]));
    let tag=u32(i.bevel.z);
    let span=f32(tag>>3u);
    var coverage=1.;
    if span>0. {
        // The CPU retains the detailed profile up to the nearest point of
        // the AABB. Finish this fade at the centre, before that handoff.
        let axis=vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y);
        let middle=max(min(q.x,q.y),min(max(q.x,q.y),q.z));
        let limit=middle*span*span*dot(axis,axis);
        let c=m[3]-flight.eye_showcase.xyz;
        coverage=1.-smoothstep(limit*0.419,limit*0.981,dot(c,c));
        if coverage==0. {
            return Frond(vec4f(0.,0.,-1.,1.),vec3f(0.),vec3f(0.),vec4f(0.),vec2f(0.),0u,0u,vec4f(0.),vec4f(0.));
        }
    }
    let layer=tag&7u;
    let anchored=p-flight.eye_showcase.xyz;
    let weight=i.bevel.y*(1.-smoothstep(196.,1936.,dot(anchored,anchored)));
    if weight>0. {
        let air=breeze(p.xy+p.z*vec2f(0.16,0.07));
        let span_m=min(1.,sqrt(min(q.x,q.y))*0.37);
        let flex=weight*span_m*select(0.29,0.17,layer==6u);
        p+=flex*vec3f(air-vec2f(0.,0.09),-0.29*air.x);
    }
    let n=normalize(m*vec4f(i.normal/q,0.));
    let edit=flight.finish.w>=0. && flight.selected.x==18u;
    let tint=select(i.color.rgb,flight.finish.rgb,edit)*(abs(i.bevel.w)-2.);
    // Irradiance and atmospheric scattering vary across a bough, far more
    // slowly than the individual leaves or the sunlit gaps between them.
    let delta=p-flight.eye_showcase.xyz;
    let ray=normalize(delta);
    let haze=room_mist(ray,length(delta));
    let sunward=saturate(dot(ray,flight.sun.xyz));
    let ambient=vec4f(bounce(p+n*0.12,n),0.76*sunward*sunward*sunward);
    let air=vec4f(airlight(ray)*haze,1.-haze);
    return Frond(flight.vp*vec4f(p,1.),p,n,vec4f(linear_rgb(tint),coverage),i.bevel.xy,layer,u32(i.bevel.w<0.),ambient,air);
}

@fragment
fn foliage(s:Frond)->@location(0) vec4f{
    let p=s.point;
    let dx=dpdx(s.uv);
    let dy=dpdy(s.uv);
    var n=normalize(s.normal);
    var base=s.tint.rgb;
    var coverage=1.;
    if s.layer!=0u {
        // Premultiplied slope and exposure integrate to the mean of the
        // leaves inside this footprint. Alpha-to-coverage preserves depth
        // and subpixel openings without sorting overlapping branches.
        let sample=textureSampleGrad(grain_maps,linear_filter,s.uv,s.layer,dx,dy);
        if sample.a<0.019 {return vec4f(0.);}
        let detail=sample.rgb/sample.a;
        let slope=detail.xy*2.-1.;
        n=normalize(n+vec3f(slope,slope.y-slope.x)*0.82);
        base*=detail.z*1.72;
        coverage=saturate(sample.a*1.21)*s.tint.a;
    }
    if s.layer==0u && s.uv.y>0. {
        // Split banana leaves along the veins. Coverage closes the narrow
        // slits as soon as the pixel is wider than a cut.
        let width=max(length(dx),length(dy));
        let side=abs(s.uv.x);
        let vein=s.uv.y*17.-side*1.77;
        let rib=1.-smoothstep(0.01,0.07+width,side);
        let line=abs(fract(vein)-0.5);
        let sharp=1.-smoothstep(0.011,0.055,width);
        let split=smoothstep(0.57,0.94,side+0.19*sin(floor(vein)*7.61));
        coverage=1.-(1.-smoothstep(0.01,0.11,line))*sharp*split;
        base*=0.86+0.27*side+0.38*rib+0.12*sharp*cos(vein*6.283);
        n=normalize(n+vec3f(0.,0.,0.116*sharp*sin(vein*6.283)));
    }
    let sun=visibility(p+n*0.058);
    let gi=s.ambient.rgb;
    let light=dot(n,flight.sun.xyz);
    let wrap=saturate(light*0.65+0.41);
    let scatter=s.ambient.w*saturate(-light)+0.146;
    let lit=base*(gi+flight.key.rgb*(sun*(1.71*wrap+scatter)));
    if choices().y!=0u {
        return vec4f(inspect_surface(p,base,n,0.79,gi,sun,s.coarse!=0u).rgb,coverage);
    }
    return vec4f(lit*s.air.w+s.air.rgb,coverage);
}
