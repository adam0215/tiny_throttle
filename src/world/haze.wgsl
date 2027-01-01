// Dust belongs to a volume in the world. The same sunlight map that lights
// surfaces cuts the shafts at trusses, mullions and moving viewpoints.
fn ray_interval(ray:vec3f)->vec2f{
    let origin=flight.eye_showcase.xyz-flight.dust.xyz;
    let inv=sign(ray)/max(abs(ray),vec3f(0.00001));
    let a=-origin*inv;
    let r=flight.volume.xyz*abs(inv);
    let lo=a-r;
    let hi=a+r;
    return vec2f(max(0.,max(lo.x,max(lo.y,lo.z))),min(64.,min(hi.x,min(hi.y,hi.z))));
}

@fragment
fn shaft_field(i:Mip)->@location(0) vec4f{
    let ray=normalize((flight.rays*vec4f(i.uv,0.5,1.)).xyz);
    let interval=ray_interval(ray);
    if interval.x>=interval.y {return vec4f(0.);}
    let dt=(interval.y-interval.x)/48.;
    let axis=(flight.light*vec4f(ray*dt,0.)).xyz;
    let eye=flight.eye_showcase.xyz;
    // Decorrelate the fixed integration steps from evenly spaced roof
    // trusses. Keep the sequence stationary, including on rewind.
    let yard=place_id()==1.;
    let jitter=fract(dot(i.clip.xy,vec2f(0.75487766,0.5698403)))-0.5;
    let first=eye+ray*(interval.x+dt*select(0.5,0.5+0.58*jitter,yard));
    var pos=(flight.light*vec4f(first,1.)).xyz;
    var result=vec4f(0.);
    for(var k=0u;k<4u;k++){
        var lit=0.;
        for(var j=0u;j<12u;j++){
            let uv=pos.xy*vec2f(0.5,-0.5)+0.5;
            lit+=textureSampleCompareLevel(atlas,filtering,uv,pos.z-0.00001);
            pos+=axis;
        }
        var density=1.;
        if yard {
            let center=first+ray*(dt*(5.5+12.*f32(k)));
            density=0.76+0.17*sin(dot(center,vec3f(0.43,-0.12,0.62)))
                        +0.10*sin(dot(center,vec3f(-0.818,0.42,0.34)));
        }
        result[k]=lit*dt*density;
    }
    return result;
}

// Integrate a 3x3 tent over all four intervals before reconstruction.
// Four bilinear taps on the small field keep the screen-space lattice
// out of the dust without smoothing the actual steelwork or the sky.
@fragment
fn shaft_filter(i:Mip)->@location(0) vec4f {
    let uv=bloom_uv(i);
    let a=vec2f(0.5)/vec2f(textureDimensions(hdr_image));
    let b=vec2f(a.x,-a.y);
    return 0.25*(textureSampleLevel(hdr_image,linear_filter,uv+a,0.)+
                 textureSampleLevel(hdr_image,linear_filter,uv-a,0.)+
                 textureSampleLevel(hdr_image,linear_filter,uv+b,0.)+
                 textureSampleLevel(hdr_image,linear_filter,uv-b,0.));
}

fn shafts(ray:vec3f,d:f32,base:vec3f)->vec3f{
    let span=ray_interval(ray);
    let through=min(span.y,d)-span.x;
    if through<=0. {return base;}
    let clip=flight.vp*vec4f(ray,0.);
    let uv=clip.xy/clip.w*vec2f(0.5,-0.5)+0.5;
    let sunlit=textureSampleLevel(runway_tiles,linear_filter,uv,0.);
    let weight=saturate(vec4f(4.*through/max(span.y-span.x,0.001))-vec4f(0.,1.,2.,3.));
    let path=dot(sunlit,weight);
    let forward=saturate(dot(ray,flight.sun.xyz));
    var phase=0.46+1.52*forward*forward*forward;
    if place_id()==1. {phase=0.352+1.14*forward*forward*forward;}
    if place_id()==4. {
        // Side scatter reads across the dining area. Forward scatter grows
        // as the pilot turns back towards the garden doors.
        phase=0.78+0.88*forward*forward;
    }
    let thickness=flight.dust.w*flight.air.x*flight.volume.w;
    let attenuation=exp(-0.25*thickness*through);
    let fill=select(vec3f(0.18,0.24,0.31),vec3f(0.072,0.096,0.113),place_id()==1.);
    return base*attenuation+flight.key.rgb*(phase*(1.-exp(-thickness*path)))+flight.ambient.rgb*fill*(1.-attenuation);
}
