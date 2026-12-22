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
    return output_light(mix(i.radiance,airlight(ray),fog));
}
