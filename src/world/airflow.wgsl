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

// The line already sags in the mesh. Length down the fabric, measured
// from that curve, pins every fold and seam without a second skin.
fn linen(p:vec3f,along:vec3f,across:vec3f,st:vec2f)->mat2x3f{
    let fall=max(0.,st.y);
    let gust=dot(breeze(p.xy),across.xy);
    let t=flight.location.y;
    let phase=vec2f(2.84,5.75)*st.x-vec2f(2.21,4.78)*fall+vec2f(2.23,-3.76)*t;
    let amp=vec2f(0.013,0.005)*(0.43+2.7*abs(gust));
    let jet=rotor_jet(p);
    let rotor=dot(across.xy,jet.xy)*jet.z*(1.-smoothstep(0.19,0.85,length(jet.xy)));
    let lean=clamp(0.35*gust+dot(amp,sin(phase))+0.173*rotor,-0.092,0.092);
    let swing=lean*fall;
    let shift=across*swing+vec3f(0.,0.,0.5*swing*lean);
    // Transport the normal using the slopes of the two travelling folds.
    let c=amp*fall*cos(phase);
    let rise=dot(c,vec2f(2.21,4.78))-lean;
    let gradient=along*dot(c,vec2f(2.84,5.75))+vec3f(0.,0.,rise);
    return mat2x3f(shift,gradient);
}
