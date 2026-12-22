// Fixed in world space. The same geometry is reused by both light and
// reflection captures. Only the flight and Studio passes need leaf coverage.
struct Frond {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) normal:vec3f,
    @location(2) tint:vec3f,
    @location(3) uv:vec2f,
    @location(4) @interpolate(flat) layer:u32,
    @location(5) @interpolate(flat) coarse:u32,
}

@vertex
fn branch(i:Instance)->Frond{
    let m=transform(i);
    let p=m*vec4f(i.p,1.);
    let q=vec3f(dot(m[0],m[0]),dot(m[1],m[1]),dot(m[2],m[2]));
    let n=normalize(m*vec4f(i.normal/q,0.));
    let edit=flight.finish.w>=0. && flight.selected.x==18u;
    let tint=select(i.color.rgb,flight.finish.rgb,edit)*(abs(i.bevel.w)-2.);
    return Frond(flight.vp*vec4f(p,1.),p,n,linear_rgb(tint),i.bevel.xy,u32(i.bevel.z),u32(i.bevel.w<0.));
}

@fragment
fn foliage(s:Frond)->@location(0) vec4f{
    let p=s.point;
    let delta=p-flight.eye_showcase.xyz;
    let ray=normalize(delta);
    let d=length(delta);
    let dx=dpdx(s.uv);
    let dy=dpdy(s.uv);
    var n=normalize(s.normal);
    var base=s.tint;
    var coverage=1.;
    if s.layer!=0u {
        // Premultiplied slope and exposure integrate to the mean of the
        // leaves inside this footprint. Alpha-to-coverage preserves depth
        // and subpixel openings without sorting overlapping branches.
        let sample=textureSampleGrad(grain_maps,linear_filter,s.uv,s.layer,dx,dy);
        let detail=sample.rgb/max(sample.a,0.008);
        let slope=detail.xy*2.-1.;
        n=normalize(n+vec3f(slope,slope.y-slope.x)*0.82);
        base*=detail.z*1.72;
        coverage=saturate(sample.a*1.21);
    }
    let sun=visibility(p+n*0.058);
    let gi=bounce(p+n*0.12,n);
    let light=dot(n,flight.sun.xyz);
    let wrap=saturate(light*0.65+0.41);
    let transmission=saturate(dot(ray,flight.sun.xyz));
    let scatter=0.76*transmission*transmission*transmission*saturate(-light)+0.146;
    let lit=base*(gi+flight.key.rgb*(sun*(1.71*wrap+scatter)));
    if choices().y!=0u {
        return vec4f(inspect_surface(p,base,n,0.79,gi,sun,s.coarse!=0u).rgb,coverage);
    }
    return vec4f(mix(lit,airlight(ray),room_mist(ray,d)),coverage);
}
