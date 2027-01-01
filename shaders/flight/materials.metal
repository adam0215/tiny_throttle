namespace scene {

// Display swatches enter the linear pass here. Illumination and bloom never
// see transfer-encoded RGB, including when a surface is captured by a probe.
inline float3 linear_rgb(float3 c) {
    return choose(pow((max(c, float3(0.)) + 0.055) / 1.055, float3(2.4)), c / 12.92, c <= float3(0.04045));
}

// Chebyshev fit of the nonlinear sRGB segment for normalized swatches.
// Maximum absolute linear error is below 0.000010 over [0.04045, 1].
inline float3 pigment(float3 c) {
    auto high =
        0.00093115 +
        c * (0.03263253 +
             c * (0.51585769 + c * (0.70087075 + c * (-0.40627095 + c * (0.2031366 - 0.04716058 * c)))));
    return choose(high, c / 12.92, c <= float3(0.04045));
}

inline float3 srgb(float3 c) {
    return choose(1.055 * pow(max(c, float3(0.)), float3(1. / 2.4)) - 0.055, 12.92 * c,
                  c <= float3(0.0031308));
}

inline float schlick(float c) {
    auto t = 1. - saturate(c);
    auto t2 = t * t;
    return t2 * t2 * t;
}

inline float3 fresnel(float c, float3 f0) {
    return f0 + (1. - f0) * schlick(c);
}

// Air/water and water/mineral boundaries, n = 1, 1.333 and 1.5.
// The water layer remains dielectric even on a conductor.
constant float WATER_F0 = 0.02037;
constant float SUBMERGED_F0 = 0.00348;

// The escape cone passes sin²(theta_c) = 1/n² of a Lambertian flux.
// Sum successive returns to the pigment in linear RGB. A dark open
// pore loses more light than a bright one. A sealed finish has no uptake.
inline float3 wetted_albedo(float3 dry, float uptake) {
    constexpr float escape = 1. / (1.333 * 1.333);
    auto dye = half3(saturate(dry));
    auto trapped = dye * half(1. - escape);
    auto loss = trapped * (1.h - dye) / (1.h - trapped);
    return dry - float3(loss) * uptake;
}

// Dose includes the rain shadow and the projected collecting area.
// A capillary reservoir fills before free water can bridge the grains.
// Return pore saturation and water coverage as independent fractions.
inline float2 water_load(float2 response, float dose, float hollow) {
    auto load = saturate(dose * (0.72 + 0.62 * hollow));
    auto fill = load * (2. - load);
    auto threshold = 0.21 * response.x;
    auto film = smoothstep(threshold, 0.76 + threshold, load);
    return response * float2(fill, film);
}

// A thin sheet follows the relief. Pool normals are handled separately.
// The lower bound keeps unresolved droplets from becoming point lights.
inline float water_roughness(float rough, float film) {
    return min(rough, 0.14 + 0.26 * rough - 0.104 * film);
}

inline float surface_roughness(float rough, float film) {
    return mix(rough, water_roughness(rough, film), film);
}

// GGX distribution times pi. Stretch the tangent axes reciprocally so the
// total projected area is unchanged when a brushed finish is selected.
inline float ggx_denominator(float3 n, float3 h, float nh, float a, float brush) {
    auto d = 1. + nh * nh * (a * a - 1.);
    if (brush > 0.) {
        auto axis = choose(float3(0., 0., 1.), float3(0., 1., 0.), abs(n.z) > 0.95);
        auto t = normalize(cross(axis, n));
        auto aspect = 1. - 0.68 * brush;
        auto slope = float3(dot(h, t) * aspect, dot(h, cross(n, t)) / aspect, nh * a);
        d = dot(slope, slope);
    }
    return max(d * d, 1e-8);
}

// Combine GGX and Smith before taking the reciprocal. Keep their two
// grazing-angle limits separate, including for the clear coat.
inline float specular(float3 n, float3 h, float nh, float nv, float nl, float a, float brush) {
    auto smith = max(2. * nl * nv * (1. - a) + a * (nl + nv), 0.0001);
    return (0.5 * a * a) / (smith * ggx_denominator(n, h, nh, a, brush));
}

// A waxy blade carries scattered water on its upper face. Integrate
// the droplet normals with a broad GGX lobe instead of resolving points
// that would blink as a stalk moves between MSAA samples.
inline float2 plant_water(thread const Maps &maps, float3 n, uint id) {
    auto rain = saturate(weather_wetness(maps));
    if (rain == 0. || place_id(maps) < 1. || place_id(maps) > 3.) return float2(0.);
    auto capture = rain * saturate(0.31 + 0.72 * n.z);
    return maps.flight.palette[id].zw * float2(capture, capture * capture);
}

inline float3 leaf_sheen(thread const Maps &maps, float3 lit, float3 n, float3 v, float sun, float film) {
    auto l = maps.flight.sun.xyz;
    auto nv = saturate(dot(n, v));
    auto nl = saturate(dot(n, l));
    auto cover = film * smoothstep(0., 0.32, nv);
    auto h = normalize(l + v);
    auto gloss = specular(n, h, saturate(dot(n, h)), max(0.025, nv), nl, 0.21, 0.);
    auto sky = maps.flight.ambient.rgb * float3(0.36, 0.43, 0.48);
    auto rim = WATER_F0 + (1. - WATER_F0) * schlick(nv);
    auto glint = WATER_F0 + (1. - WATER_F0) * schlick(dot(v, h));
    auto reflected = maps.flight.key.rgb * (sun * nl * 1.72 * gloss * glint);
    return mix(lit, sky, cover * rim) + cover * reflected;
}

inline float3 shade(thread const Maps &maps, float3 p, float3 n, float3 v, float3 base, float rough,
                    float metalness, float coat, float brush, float3 indirect, float sun) {
    return shade_layer(maps, p, n, v, base, rough, metalness, coat, brush, indirect, sun, 1., false);
}

inline float3 shade_layer(thread const Maps &maps, float3 p, float3 n, float3 v, float3 base, float rough,
                          float metalness, float coat, float brush, float3 indirect, float sun, float access,
                          bool reflect_frame, float water) {
    auto l = maps.flight.sun.xyz;
    auto nl = saturate(dot(n, l));
    auto nv = max(dot(n, v), 0.025);
    // The dry fraction can still carry varnish or a polished finish.
    // Replace that interface only where water covers it.
    auto seal = coat * (1. - water);
    auto coverage = seal + water;
    auto front = 0.04 * seal + WATER_F0 * water;
    auto edge = coverage - front;
    // Keep bounded colours compact across the probe walk. Directions
    // and GGX denominators need full precision at grazing angles.
    auto dielectric = mix(0.04, SUBMERGED_F0, water);
    auto f0 = mix(half3(dielectric), half3(base), half(metalness));
    auto finish = surface_roughness(rough, water);
    auto a = max(rough * rough, 0.018);
    auto direct = maps.flight.key.rgb * (sun * nl * 1.72);
    // An unresolved distribution of facet directions never reaches the
    // perfect mirror limit at grazing incidence. This also keeps rough
    // surfaces from losing all diffuse response around their silhouettes.
    auto rim = schlick(nv);
    // Refraction limits grazing angles below water. Reserve the bright
    // silhouette for the outer interface, including on bare aluminium.
    auto f = f0 + (1.h - f0) * half(rim * (1. - rough) * (1. - water));

    // A broad nonmetal lobe converges towards the cosine convolution
    // already stored for this surface. Transition continuously to it before
    // retiring the local probe walks. Preserve glossy and conductive lobes.
    auto env = half3(0.h);
    if (choices(maps).z != 0u) {
        auto broad = smoothstep(0.399, 0.601, finish) * (1. - saturate(metalness * 8.));
        auto local = 1. - broad;
        // The rough reflection sees a wider patch of sky than diffuse light
        // inside a narrow recess. Bound the correction by the same contact.
        auto sky = maps.flight.ambient.rgb * (0.23 * access * (0.71 + 0.29 * n.z));
        env = half3(max(indirect * 0.72, sky));
        // Bound the weight of the local environment in every channel,
        // including the coat. Fade its last contribution into the diffuse
        // estimate before skipping the box intersections and cube samples.
        auto gain = float(max(max(f.x, f.y), f.z)) * (1. - 0.62 * rough);
        auto cutoff = 0.011;
        auto power = gain + front + edge * rim;
        auto probe = local * smoothstep(cutoff, 2.25 * cutoff, local * access * power);
        if (probe > 0.) {
            // The fallback already contains cavity shading. Only attenuate
            // radiance from probes that cannot resolve a local contact.
            auto r = reflect(-v, n);
            // Share the filtered probe between substrate and film.
            auto reflected = radiance(maps, p, r, finish);
            if (place_id(maps) == 4. && reflect_frame && (coat > 0. || metalness > 0.)) {
                // The distant window belongs behind the reflected aircraft.
                // Resolve it before the nearby hit and apply Fresnel once.
                auto glazing = mix(float3(2.07, 2.01, 1.86), float3(1.35, 1.29, 1.18), metalness);
                reflected += maps.flight.ambient.rgb * glazing * casement(p, r, finish);
            }
            if (reflect_frame && finish < 0.35) {
                reflected = airframe_reflection(maps, p, r, finish, reflected);
            }
            env = mix(env, half3(reflected * access), half(probe));
        }
    }
    auto diffuse = half3((1. - metalness) * base) * (1.h - f);
    auto reflected = env * (f * half(1. - 0.62 * rough));
    // The solar ray also crosses the water surface on its way in.
    auto transmitted = 1. - water * (WATER_F0 + (1. - WATER_F0) * schlick(nl));
    auto through = direct * transmitted;
    auto under = float3(diffuse * (half3(indirect) + half3(through)) + reflected);
    // The sky can still reflect under an awning. Only the key light
    // needs the solar half-vector, masking term and coat highlight.
    auto width = water_roughness(rough, water);
    auto top = max(0.027, width * width);
    if (coat > 0.) top = mix(top, max(0.035, 0.4 * a), seal / coverage);
    auto sky_weight = front + edge * rim * (1. - top);
    if (sun * nl <= 0.) {
        return mix(under, float3(env), sky_weight);
    }
    auto h = normalize(v + l);
    auto nh = saturate(dot(n, h));
    auto grazing = schlick(dot(v, h));
    auto key_f = f0 + (1.h - f0) * half(grazing * (1. - water));
    auto spec = specular(n, h, nh, nv, nl, a, brush) * float3(key_f);
    auto lit = under + through * spec;
    if (coverage <= 0.) {
        return lit;
    }
    auto key_weight = front + edge * grazing;
    auto layer = specular(n, h, nh, nv, nl, top, 0.);
    return mix(lit, float3(env), sky_weight) + direct * (layer * key_weight);
}

inline float beads(thread const Maps &maps, float3 v) {
    auto c = saturate(dot(v, maps.flight.sun.xyz));
    auto c2 = c * c;
    auto c4 = c2 * c2;
    auto c8 = c4 * c4;
    auto c16 = c8 * c8;
    return c16 * c16;
}

} // namespace scene
