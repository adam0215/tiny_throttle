struct Alpine {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) radiance:vec3f,
}

@vertex
fn ridge(@location(0) p:vec3f,@location(1) rgb:vec3f)->Alpine{
    let sun=flight.sun.xyz;
    let shadow=weather(vec3f(p.xy*0.001+sun.xy*((2.55-p.z*0.001)/max(0.05,sun.z)),2.55));
    return Alpine(flight.vp*vec4f(p,1.),p,rgb*(1.-shadow*0.29));
}

@fragment
fn peaks(i: Alpine)->@location(0) vec4f {
    let v=i.point-flight.eye_showcase.xyz;
    let ray=normalize(v);
    let fog=1.-exp(-length(v)*0.00115*flight.air.x);
    let rock=i.point.xy*0.27+i.point.z*vec2f(0.1,0.035);
    let strata=noise(rock)+0.47*noise(rock*3.43);
    let frost=smoothstep(80.,160.,i.point.z+24.*strata);
    let slope=i.radiance*(0.78+0.31*strata)+frost*0.17*strata;
    return output_light(mix(slope,airlight(ray),fog));
}
