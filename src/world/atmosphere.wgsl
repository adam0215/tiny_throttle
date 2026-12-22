// Baked once into a linear HDR cubemap. All patterns use world directions
// or projected horizontal planes, so no longitude or cube-face seam appears.
fn atmo_clouds(ray: vec3f, clear: vec3f, toward: f32) -> vec3f {
    let wind = mat2x2f(0.82,0.572,-0.572,0.82);
    let uv = wind * ray.xy / (ray.z + 0.125);
    let veil = uv * vec2f(0.82,4.7);
    let stream = noise(veil + 0.48 * noise(uv * 2.8));
    let ice = smoothstep(0.54,0.89,0.68*stream + 0.32*noise(veil*2.7));
    let high = mix(clear, vec3f(0.80,0.85,0.97) + 0.34*flight.key.rgb*toward,
                   0.28*ice*smoothstep(0.03,0.4,ray.z));

    // Broad banks, ragged margins and warm, thin sun-facing edges.
    let p = uv * vec2f(1.62,2.38) + vec2f(5.22,1.73);
    let curl = noise(p*1.6);
    let q = p + vec2f(0.43,-0.25)*curl;
    let base = noise(q);
    let grain = noise(4.3*(wind*q));
    let bank = 0.53*base + 0.23*curl + 0.15*grain + 0.09*noise(q*10.8 + grain);
    let coverage = smoothstep(0.535,0.697,bank) * smoothstep(0.04,0.23,ray.z);
    let shade = noise(q + (wind*flight.sun.xy)*0.18);
    let edge = saturate(0.50 + 2.9*(base - shade) + 1.8*(0.62-bank));
    let silver = edge * (0.32 + 0.77*toward*toward);
    let cloud = vec3f(0.34,0.43,0.57) + flight.key.rgb*(0.27 + silver + 0.16*grain);
    return mix(high,cloud,0.93*coverage);
}

fn atmo_stone(p: vec2f) -> f32 {
    let shoulder = noise(p*5.7 + 7.3);
    let ridge = 1. - abs(2.*noise(p*10.4-0.31*shoulder) - 1.);
    return 0.043 + 0.105*shoulder + 0.055*ridge + 0.027*noise(p*32.) +
           0.011*noise(p*77.) + 0.004*noise(p*190.);
}

fn atmo_horizon(ray: vec3f, sky_color: vec3f, mist: vec3f) -> vec3f {
    let p = normalize(ray.xy);
    let tangent = vec2f(-p.y,p.x);
    let h = ray.z;
    let crest = atmo_stone(p);
    var result = sky_color;
    if h < crest + 0.003 {
        // A displaced ridge gradient and folded rock faces break up snow lines.
        let slope = (atmo_stone(p+tangent*0.004)-crest)*165.;
        let strata = p*62. + vec2f(29.,-23.)*h;
        let fold = noise(strata);
        let scree = noise(strata*2.4 + vec2f(1.,-1.)*h*93.);
        let facet = slope + 1.7*(fold-0.5) + 0.47*(scree-0.5);
        let normal = normalize(vec3f(-p-tangent*facet,1.2));
        let facing = saturate(dot(normal,flight.sun.xyz));
        let line_height = 0.123 + 0.031*fold + 0.017*scree + 0.012*abs(facet);
        let snow = smoothstep(line_height-0.005,line_height+0.006,h);
        let rock = vec3f(0.065,0.092,0.14)*(0.72+0.38*scree);
        let stone = mix(rock,vec3f(0.43,0.55,0.74),snow);
        let lit = stone + flight.key.rgb * facing * mix(0.18,0.88,snow);
        let distance_fog = 0.71 - smoothstep(0.055,0.19,h)*0.24;
        let peaks = mix(lit,mist,distance_fog);
        result = mix(result,peaks,1.-smoothstep(crest-0.002,crest+0.002,h));
    }

    if h < 0.14 {
        let hill = 0.021+0.067*noise(p*6.8+3.1)+0.029*noise(p*17.)+0.014*noise(p*55.);
        let valley = noise(p*32.+h*30.);
        let ridges = vec3f(0.060,0.111,0.164) * (0.74+0.5*valley);
        let air = 0.59 - 0.23*smoothstep(0.01,0.11,h);
        result = mix(result,mix(ridges,mist,air),1.-smoothstep(hill-0.002,hill+0.002,h));
    }
    if h < 0.084 {
        let canopy = 0.008+0.041*noise(p*5.2-9.)+0.018*noise(p*23.)+0.006*noise(p*86.);
        let crowns = 0.009*noise(p*240.);
        let treeline = canopy+crowns;
        let dark = vec3f(0.025,0.076,0.086)*(0.72+0.45*noise(p*140.+h*23.));
        let pines = mix(dark,mist,0.20+0.13*noise(p*16.));
        result = mix(result,pines,1.-smoothstep(treeline-0.0016,treeline+0.0016,h));
    }
    return mix(mist,result,smoothstep(0.,0.034,h));
}

@fragment
fn atmosphere(i: Background) -> @location(0) vec4f {
    let ray = normalize(i.ray);
    let mu = dot(ray,flight.sun.xyz);
    let toward = saturate(mu);
    let dawn = 1.-smoothstep(0.08,0.58,flight.sun.z);
    let gold = dawn*(0.13+0.87*toward*toward);
    let mist = mix(vec3f(0.53,0.68,0.84),vec3f(1.18,0.72,0.42),gold);
    if ray.z <= 0. { return vec4f(mist,1.); }

    let zenith = vec3f(0.087,0.266,0.568) * (1.-0.17*dawn);
    let scatter = exp(-3.2*ray.z);
    let clear = mix(zenith,mist,scatter) + vec3f(0.034,0.059,0.085)*(1.+mu*mu);
    let sky_color = atmo_clouds(ray,clear,toward);
    // Mie aureole only. The solar disc is drawn by the live sky shader.
    let halo = flight.key.rgb*(0.25*pow(toward,9.)+0.85*pow(toward,135.));
    let lit = sky_color + halo;
    if ray.z > 0.25 { return vec4f(lit,1.); }
    return vec4f(atmo_horizon(ray,lit,mist),1.);
}
