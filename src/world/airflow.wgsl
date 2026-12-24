// One travelling gust field for grass and the flexible tips of a canopy.
// The clock is the fixed flight timestamp, including pauses and Studio seeks.
fn breeze(p:vec2f)->vec2f{
    let t=flight.location.y;
    let mean=flight.wind.xy;
    let speed=length(mean);
    if speed>0. {
        // Match the broad travelling gusts in flight/src/wind.rs. Keep
        // small tip movement separate from the local air at the aircraft.
        let dir=mean/speed;
        let side=vec2f(-dir.y,dir.x);
        let at=p-mean*t;
        let along=dot(at,dir);
        let across=dot(at,side);
        let slow=sin(0.073*along+0.041*across-t*0.39);
        let eddy=sin(0.221*along-0.18*across-t*0.77);
        let tip=sin(0.493*across+0.327*along+t*1.14);
        return min(0.33,0.038*speed)*(dir*(1.+0.202*slow+0.083*eddy)+side*(0.135*eddy+0.058*tip));
    }
    let gust=sin(dot(p,vec2f(0.533,0.287))+t*1.843);
    let flutter=sin(dot(p,vec2f(1.817,-1.973))+t*2.761);
    return vec2f(0.108*gust,0.041*flutter+0.09);
}

// Intersect the actual thrust axis with the receiver height. XY points out
// from that footprint. Pressure scales with RPM squared and normal incidence.
// The wind uniform carries inverse relative prop radius and mean disc
// pressure. Use the same footprint for a tiny rotor and a full-size prop.
fn rotor_jet(p:vec3f)->vec3f{
    let delta=(p-flight.body[3].xyz)*flight.wind.z;
    if choices().x!=0u || flight.wind.w==0. || dot(delta,delta)>6.25 || delta.z>=0. {return vec3f(0.);}
    let axis=flight.body[2].xyz;
    if axis.z<=0.06 {return vec3f(0.);}
    let travel= -delta.z/axis.z;
    let radial=delta.xy+axis.xy*travel;
    let pressure=flight.wind.w*axis.z*(1.-smoothstep(0.02,1.04,travel));
    return vec3f(radial,pressure);
}
