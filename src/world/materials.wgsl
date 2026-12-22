// Display swatches enter the linear pass here. Illumination and bloom never
// see transfer-encoded RGB, including when a surface is captured by a probe.
fn linear_rgb(c:vec3f)->vec3f {
    return select(pow((max(c,vec3f(0.))+0.055)/1.055,vec3f(2.4)),c/12.92,c<=vec3f(0.04045));
}

fn srgb(c:vec3f)->vec3f {
    return select(1.055*pow(max(c,vec3f(0.)),vec3f(1./2.4))-0.055,12.92*c,c<=vec3f(0.0031308));
}

fn fresnel(c:f32,f0:vec3f)->vec3f {
    let t=1.-saturate(c);
    return f0+(1.-f0)*t*t*t*t*t;
}

// GGX distribution times pi. Stretch the tangent axes reciprocally so the
// total projected area is unchanged when a brushed finish is selected.
fn distribution(n:vec3f,h:vec3f,nh:f32,a:f32,brush:f32)->f32 {
    var d=1.+nh*nh*(a*a-1.);
    if brush>0. {
        let axis=select(vec3f(0.,0.,1.),vec3f(0.,1.,0.),abs(n.z)>0.95);
        let t=normalize(cross(axis,n));
        let aspect=1.-0.68*brush;
        let slope=vec3f(dot(h,t)*aspect,dot(h,cross(n,t))/aspect,nh*a);
        d=dot(slope,slope);
    }
    return a*a/max(d*d,1e-8);
}

fn smith(nv:f32,nl:f32,a:f32)->f32 {
    let v=nv*(1.-a)+a;
    let l=nl*(1.-a)+a;
    return 0.5/max(nl*v+nv*l,0.0001);
}

fn shade(p:vec3f,n:vec3f,v:vec3f,base:vec3f,rough:f32,metal:f32,coat:f32,brush:f32,indirect:vec3f,sun:f32)->vec3f{
    let l=flight.sun.xyz;
    let h=normalize(v+l);
    let nl=saturate(dot(n,l));
    let nv=max(dot(n,v),0.025);
    let nh=saturate(dot(n,h));
    let vh=saturate(dot(v,h));
    let f0=mix(vec3f(0.04),base,metal);
    let a=max(rough*rough,0.018);
    let spec=smith(nv,nl,a)*distribution(n,h,nh,a,brush)*fresnel(vh,f0);
    let direct=flight.key.rgb*(sun*nl*1.72);
    // An unresolved distribution of facet directions never reaches the
    // perfect mirror limit at grazing incidence. This also keeps rough
    // surfaces from losing all diffuse response around their silhouettes.
    let f=f0+(fresnel(nv,f0)-f0)*(1.-rough);

    // A broad nonmetal lobe converges towards the cosine convolution
    // already stored for this surface. Transition continuously to it before
    // retiring the local probe walks. Preserve glossy and conductive lobes.
    var env=vec3f(0.);
    if choices().z!=0u {
        let diffuse_lobe=smoothstep(0.52,0.735,rough)*(1.-saturate(metal*8.));
        env=indirect*0.68;
        if diffuse_lobe<1. {
            env=mix(radiance(p,reflect(-v,n),rough),env,diffuse_lobe);
        }
    }
    let diffuse=LightRgb((1.-metal)*base)*LightRgb(1.-f);
    let reflected=LightRgb(env)*LightRgb(f*(1.-0.62*rough));
    let under=vec3f(diffuse*(LightRgb(indirect)+LightRgb(direct))+reflected)+direct*spec;
    if coat<=0. {return under;}
    // A dielectric film attenuates the base as it catches the key light.
    let top=max(0.035,0.4*a);
    let weight=coat*fresnel(vh,vec3f(0.04)).x;
    let layer=smith(nv,nl,top)*distribution(n,h,nh,top,0.);
    return mix(under,direct*layer+env,weight);
}

fn beads(v:vec3f)->f32 {
    let c=saturate(dot(v,flight.sun.xyz));
    let c8=c*c*c*c*c*c*c*c;
    return c8*c8*c8*c8;
}
