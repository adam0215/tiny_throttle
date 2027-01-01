// Dust belongs to a volume in the world. The same sunlight map that lights
// surfaces cuts the shafts at trusses, mullions and moving viewpoints.
fn ray_interval(ray:vec3f)->vec2f{
    let origin=flight.eye_showcase.xyz-flight.dust.xyz;
    let inv=select(vec3f(-1.),vec3f(1.),ray>=vec3f(0.))/max(abs(ray),vec3f(0.00001));
    let a=-origin*inv;
    let r=flight.volume.xyz*abs(inv);
    let lo=a-r;
    let hi=a+r;
    return vec2f(max(0.,max(lo.x,max(lo.y,lo.z))),min(64.,min(hi.x,min(hi.y,hi.z))));
}

@group(0) @binding(15) var air_volume:texture_3d<f32>;
@group(0) @binding(28) var integral:texture_storage_3d<rgba16float,write>;

// Keep the four sunlit distances independent. Cutting the ray at an
// occluder must also cut scattering from the bright doorway behind it.
fn sun_path(ray:vec3f,interval:vec2f,offset:f32)->vec4f{
    if interval.x>=interval.y {return vec4f(0.);}
    let dt=(interval.y-interval.x)/48.;
    let axis=(flight.light*vec4f(ray*dt,0.)).xyz;
    let eye=flight.eye_showcase.xyz;
    let first=eye+ray*(interval.x+dt*offset);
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
        if place_id()==1. {
            let center=first+ray*(dt*(5.5+12.*f32(k)));
            density=0.76+0.17*sin(dot(center,vec3f(0.43,-0.12,0.62)))
                        +0.10*sin(dot(center,vec3f(-0.818,0.42,0.34)));
        }
        result[k]=lit*dt*density;
    }
    return result;
}

fn view_ray(pixel:vec2f,size:vec2f)->vec3f{
    let ndc=(pixel+0.5)/size*vec2f(2.,-2.)+vec2f(-1.,1.);
    return normalize((flight.rays*vec4f(ndc,0.5,1.)).xyz);
}

// The regular roof trusses can line up with several integration steps.
// Vary their phase across rays and filter the four distances, leaving
// geometry sharp. The extra row on each edge joins adjacent workgroups.
var<workgroup> sunlit:array<vec4f,100>;

fn yard_paths(id:vec2u,local:vec2u,size:vec2f)->vec4f{
    let origin=vec2f(id-local)-1.;
    for(var i=local.x+8u*local.y;i<100u;i+=64u){
        let pixel=origin+vec2f(vec2u(i%10u,i/10u));
        let ray=view_ray(pixel,size);
        let jitter=fract(dot(pixel,vec2f(0.75487766,0.5698403)))-0.5;
        sunlit[i]=sun_path(ray,ray_interval(ray),0.5+0.58*jitter);
    }
    workgroupBarrier();
    let c=11u+local.x+10u*local.y;
    let sides=sunlit[c-1u]+sunlit[c+1u]+sunlit[c-10u]+sunlit[c+10u];
    let corners=sunlit[c-11u]+sunlit[c-9u]+sunlit[c+9u]+sunlit[c+11u];
    return (4.*sunlit[c]+2.*sides+corners)/16.;
}

// Air is smooth across the screen. Integrate once per view ray and store
// premultiplied in-scattering and transmittance in a logarithmic depth grid.
// Every surface samples at its own depth, even along a thin antenna.
@compute @workgroup_size(8,8,1)
fn shaft_field(@builtin(global_invocation_id) id:vec3u,@builtin(local_invocation_id) local:vec3u){
    let size=textureDimensions(integral);
    let ray=view_ray(vec2f(id.xy),vec2f(size.xy));
    let span=ray_interval(ray);
    let thickness=flight.dust.w*flight.air.x*flight.volume.w;
    var paths=vec4f(0.);
    if thickness>0. {
        if place_id()==1. {
            paths=yard_paths(id.xy,local.xy,vec2f(size.xy));
        }else{
            paths=sun_path(ray,span,0.5);
        }
    }
    if any(id.xy>=size.xy) {return;}
    let haze=airlight(ray);
    let forward=saturate(dot(ray,flight.sun.xyz));
    let phase=select(0.46+1.52*forward*forward*forward,0.58+1.12*forward*forward,place_id()==4.);
    // Keep the plate shop readable against the open doors. The density
    // field above is fixed in the world and repeats exactly on rewind.
    let yard=place_id()==1.;
    let key=flight.key.rgb*select(phase,0.76*phase,yard);
    let ambient=flight.ambient.rgb*select(vec3f(0.18,0.24,0.31),vec3f(0.072,0.096,0.113),yard);
    let end=max(0.,span.y-span.x);
    let inv=4./max(end,0.001);
    for(var k=0u;k<size.z;k++){
        let d=(exp2(f32(k)/flight.atmosphere.w)-1.)/flight.atmosphere.z;
        let fog=room_mist(ray,d);
        let through=clamp(d-span.x,0.,end);
        let weight=saturate(vec4f(through*inv)-vec4f(0.,1.,2.,3.));
        let path=dot(paths,weight);
        let attenuation=exp(-0.25*thickness*through);
        let light=key*(1.-exp(-thickness*path))+ambient*(1.-attenuation);
        let air=vec4f(haze*(fog*attenuation)+light,(1.-fog)*attenuation);
        textureStore(integral,vec3u(id.xy,k),air);
    }
}

fn air_at(uv:vec2f,d:f32)->vec4f{
    let slice=log2(1.+d*flight.atmosphere.z)*flight.atmosphere.w;
    let layer=(0.5+slice)/f32(textureDimensions(air_volume).z);
    return textureSampleLevel(air_volume,linear_filter,vec3f(uv,layer),0.);
}
