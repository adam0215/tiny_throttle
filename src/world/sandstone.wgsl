// A common bedding plane cuts through the height field and the overhangs.
// Broad iron bands survive at distance. Laminae and wind ripples disappear
// as their period approaches a two-pixel footprint.
fn desert(p:vec3f,face:vec3f,tint:vec3f,diffuse:vec3f,rock:f32,grass:f32,silt:f32,px:vec3f,py:vec3f)->vec4f {
    let v=p-flight.eye_showcase.xyz;
    let d=length(v);
    let ray=normalize(v);
    let footprint=pixel_span(px,py);
    let st=p.xy+p.z*vec2f(0.39,-0.73);
    let stain=weather_noise(st*0.17);
    let grain=weather_noise(st*1.68);
    var cliff=vec3f(1.);
    var fine=0.;
    if rock>0. {
        let bed=dot(p,vec3f(0.062,-0.033,1.))+stain*0.76+grain*0.11;
        let fault=weather_noise(st*0.047);
        let slice=vec2f(dot(st,vec2f(0.072,0.041)),bed*0.44+fault*1.65);
        let band=weather_noise(slice);
        let iron=smoothstep(0.32,0.84,band+0.14*stain);
        fine=(weather_noise(slice*vec2f(4.5,17.))-0.5)*(1.-smoothstep(0.045,0.19,footprint));
        let seam=(1.-smoothstep(0.006,0.035,abs(band-0.54)))*smoothstep(0.25,0.8,stain);
        let oxide=mix(vec3f(0.83,0.74,0.88),vec3f(1.09,1.25,1.15),iron);
        cliff=oxide*(0.89+0.21*stain+0.15*fine)+vec3f(0.11,0.18,0.16)*seam;
    }
    let phase=dot(p.xy,vec2f(12.,23.))+stain*18.+2.*grain;
    let wave=(1.-smoothstep(0.026,0.125,footprint))*(1.-grass)*(1.-rock);
    let ripple=wave*sin(phase);
    let sunken=1.-smoothstep(0.,0.74,p.z-flight.water.x);
    let sand=vec3f(0.86+0.16*stain+0.086*grain-0.16*silt+0.024*ripple);
    // Project the cliffs along all three axes. A single projection
    // stretches a crack into a stripe across the underside of an arch.
    var scan=Sampled(vec3f(1.),1.,vec2f(0.),0.86,0.);
    var slope=vec3f(0.);
    if rock<1. {
        scan=sample_scan(12u,p.xy,px.xy,py.xy);
        slope=vec3f(scan.slope.x,-scan.slope.y,0.);
    }
    if rock>0. {
        var gradient=vec3f(0.);
        let wall=stone(13u,p,face,px,py,&gradient);
        scan=mix_scan(scan,wall,rock);
        slope=mix(slope,gradient,rock);
    }
    let aggregate=mix(vec3f(1.),scan.tint,0.48-0.09*rock);
    let dye=tint*mix(sand,cliff,rock)*aggregate;
    let base=linear_rgb(min(dye,vec3f(1.)))*(1.-0.37*sunken);
    let bump=slope*(0.36+rock*0.13);
    let n=normalize(face+bump-face*dot(bump,face)+vec3f(0.032*ripple,0.067*ripple,rock*fine*0.091));
    var sun=0.;
    if dot(n,flight.sun.xyz)>0. || choices().y==5u {sun=direct_shadow(p,face);}
    let gi=(diffuse+electric(p+face*0.16))*foot_light(p,face)*(0.47+0.53*scan.ao);
    let rough=mix(scan.rough,0.87,0.5)-0.38*sunken;
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(p,base,n,rough,gi,sun,d>76.);
    }
    let direct=flight.key.rgb*(sun*1.72*saturate(dot(n,flight.sun.xyz)));
    var lit=base*(gi+direct+reflected_web(p,face,px,py,d));
    if sunken>0. {
        let sky=textureSampleLevel(dome,linear_filter,reflect(ray,n),rough*3.).rgb;
        lit=mix(lit,sky,sunken*0.55*fresnel(-dot(n,ray),vec3f(0.037)));
    }
    return output_light(mist(lit,ray,d));
}
