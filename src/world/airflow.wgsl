// One travelling gust field for grass and the flexible tips of a canopy.
// The clock is the fixed flight timestamp, including pauses and Studio seeks.
fn breeze(p:vec2f)->vec2f{
    let t=flight.location.y;
    let gust=sin(dot(p,vec2f(0.533,0.287))+t*1.843);
    let flutter=sin(dot(p,vec2f(1.817,-1.973))+t*2.761);
    return vec2f(0.108*gust,0.041*flutter+0.09);
}

// Intersect the actual thrust axis with the receiver height. XY points out
// from that footprint. Pressure scales with RPM squared and normal incidence.
// The spray and grass may follow this wake without feeding it into contact.
fn rotor_jet(p:vec3f)->vec3f{
    let delta=p-flight.body[3].xyz;
    if choices().x!=0u || dot(delta,delta)>6.25 || delta.z>=0. {return vec3f(0.);}
    let axis=flight.body[2].xyz;
    if axis.z<=0.06 {return vec3f(0.);}
    let travel= -delta.z/axis.z;
    let radial=delta.xy+axis.xy*travel;
    let thrust=saturate(dot(flight.rpm,flight.rpm)*2.1e-10);
    let pressure=thrust*axis.z*(1.-smoothstep(0.02,1.04,travel));
    return vec3f(radial,pressure);
}
