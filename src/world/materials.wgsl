// Display swatches enter the linear pass here. Illumination and bloom never
// see transfer-encoded RGB, including when a surface is captured by a probe.
fn linear_rgb(c:vec3f)->vec3f {
    return select(pow((max(c,vec3f(0.))+0.055)/1.055,vec3f(2.4)),c/12.92,c<=vec3f(0.04045));
}

// Chebyshev fit of the nonlinear sRGB segment for normalized swatches.
// Maximum absolute linear error is below 0.000010 over [0.04045, 1].
fn pigment(c:vec3f)->vec3f {
    let high=0.00093115+c*(0.03263253+c*(0.51585769+c*(0.70087075+c*(-0.40627095+c*(0.2031366-0.04716058*c)))));
    return select(high,c/12.92,c<=vec3f(0.04045));
}

fn srgb(c:vec3f)->vec3f {
    return select(1.055*pow(max(c,vec3f(0.)),vec3f(1./2.4))-0.055,12.92*c,c<=vec3f(0.0031308));
}

fn schlick(c:f32)->f32 {
    let t=1.-saturate(c);
    let t2=t*t;
    return t2*t2*t;
}

fn fresnel(c:f32,f0:vec3f)->vec3f {
    return f0+(1.-f0)*schlick(c);
}

// GGX distribution times pi. Stretch the tangent axes reciprocally so the
// total projected area is unchanged when a brushed finish is selected.
fn ggx_denominator(n:vec3f,h:vec3f,nh:f32,a:f32,brush:f32)->f32 {
    var d=1.+nh*nh*(a*a-1.);
    if brush>0. {
        let axis=select(vec3f(0.,0.,1.),vec3f(0.,1.,0.),abs(n.z)>0.95);
        let t=normalize(cross(axis,n));
        let aspect=1.-0.68*brush;
        let slope=vec3f(dot(h,t)*aspect,dot(h,cross(n,t))/aspect,nh*a);
        d=dot(slope,slope);
    }
    return max(d*d,1e-8);
}

// Combine GGX and Smith before taking the reciprocal. Keep their two
// grazing-angle limits separate, including for the clear coat.
fn specular(n:vec3f,h:vec3f,nh:f32,nv:f32,nl:f32,a:f32,brush:f32)->f32 {
    let smith=max(2.*nl*nv*(1.-a)+a*(nl+nv),0.0001);
    return (0.5*a*a)/(smith*ggx_denominator(n,h,nh,a,brush));
}

fn shade(p:vec3f,n:vec3f,v:vec3f,base:vec3f,rough:f32,metal:f32,coat:f32,brush:f32,indirect:vec3f,sun:f32)->vec3f{
    return shade_layer(p,n,v,base,rough,metal,coat,brush,indirect,sun,1.,false);
}

fn shade_layer(p:vec3f,n:vec3f,v:vec3f,base:vec3f,rough:f32,metal:f32,coat:f32,brush:f32,
               indirect:vec3f,sun:f32,access:f32,reflect_frame:bool)->vec3f{
    let l=flight.sun.xyz;
    let nl=saturate(dot(n,l));
    let nv=max(dot(n,v),0.025);
    let f0=mix(vec3f(0.04),base,metal);
    let a=max(rough*rough,0.018);
    let direct=flight.key.rgb*(sun*nl*1.72);
    // An unresolved distribution of facet directions never reaches the
    // perfect mirror limit at grazing incidence. This also keeps rough
    // surfaces from losing all diffuse response around their silhouettes.
    let rim=schlick(nv);
    let f=f0+(1.-f0)*(rim*(1.-rough));

    // A broad nonmetal lobe converges towards the cosine convolution
    // already stored for this surface. Transition continuously to it before
    // retiring the local probe walks. Preserve glossy and conductive lobes.
    var env=vec3f(0.);
    if choices().z!=0u {
        let broad=smoothstep(0.399,0.601,rough)*(1.-saturate(metal*8.));
        let local=1.-broad;
        // The rough reflection sees a wider patch of sky than diffuse light
        // inside a narrow recess. Bound the correction by the same contact.
        let sky=flight.ambient.rgb*(0.23*access*(0.71+0.29*n.z));
        env=max(indirect*0.72,sky);
        // Bound the weight of the local environment in every channel,
        // including the coat. Fade its last contribution into the diffuse
        // estimate before skipping the box intersections and cube samples.
        let gain=max(max(f.x,f.y),f.z)*(1.-0.62*rough);
        let cutoff=0.011;
        let probe=local*smoothstep(cutoff,2.25*cutoff,local*access*(gain+coat*(0.04+0.96*rim)));
        if probe>0. {
            // The fallback already contains cavity shading. Only attenuate
            // radiance from probes that cannot resolve a local contact.
            let r=reflect(-v,n);
            var reflected=radiance(p,r,rough);
            if place_id()==4. && reflect_frame && (coat>0. || metal>0.) {
                // The distant window belongs behind the reflected aircraft.
                // Resolve it before the nearby hit and apply Fresnel once.
                let glazing=mix(vec3f(2.07,2.01,1.86),vec3f(1.35,1.29,1.18),metal);
                reflected+=flight.ambient.rgb*glazing*casement(p,r,rough);
            }
            if reflect_frame && rough<0.35 {
                reflected=airframe_reflection(p,r,rough,reflected);
            }
            env=mix(env,reflected*access,probe);
        }
    }
    let diffuse=LightRgb((1.-metal)*base)*LightRgb(1.-f);
    let reflected=LightRgb(env)*LightRgb(f*(1.-0.62*rough));
    let under=vec3f(diffuse*(LightRgb(indirect)+LightRgb(direct))+reflected);
    // The sky can still reflect under an awning. Only the key light
    // needs the solar half-vector, masking term and coat highlight.
    let top=max(0.035,0.4*a);
    let sky_weight=coat*(0.04+0.96*rim*(1.-top));
    if sun*nl<=0. {return mix(under,env,sky_weight);}
    let h=normalize(v+l);
    let nh=saturate(dot(n,h));
    let grazing=schlick(dot(v,h));
    let spec=specular(n,h,nh,nv,nl,a,brush)*(f0+(1.-f0)*grazing);
    let lit=under+direct*spec;
    if coat<=0. {return lit;}
    let key_weight=coat*(0.04+0.96*grazing);
    let layer=specular(n,h,nh,nv,nl,top,0.);
    return mix(lit,env,sky_weight)+direct*(layer*key_weight);
}

fn beads(v:vec3f)->f32 {
    let c=saturate(dot(v,flight.sun.xyz));
    let c2=c*c;
    let c4=c2*c2;
    let c8=c4*c4;
    let c16=c8*c8;
    return c16*c16;
}
