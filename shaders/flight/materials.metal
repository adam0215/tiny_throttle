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

inline float3 shade(thread const Maps &maps, float3 p, float3 n, float3 v, float3 base, float rough,
                    float metalness, float coat, float brush, float3 indirect, float sun) {
    return shade_layer(maps, p, n, v, base, rough, metalness, coat, brush, indirect, sun, 1., false);
}

inline float3 shade_layer(thread const Maps &maps, float3 p, float3 n, float3 v, float3 base, float rough,
                          float metalness, float coat, float brush, float3 indirect, float sun, float access,
                          bool reflect_frame) {
    auto l = maps.flight.sun.xyz;
    auto nl = saturate(dot(n, l));
    auto nv = max(dot(n, v), 0.025);
    auto f0 = mix(float3(0.04), base, metalness);
    auto a = max(rough * rough, 0.018);
    auto direct = maps.flight.key.rgb * (sun * nl * 1.72);
    // An unresolved distribution of facet directions never reaches the
    // perfect mirror limit at grazing incidence. This also keeps rough
    // surfaces from losing all diffuse response around their silhouettes.
    auto rim = schlick(nv);
    auto f = f0 + (1. - f0) * (rim * (1. - rough));

    // A broad nonmetal lobe converges towards the cosine convolution
    // already stored for this surface. Transition continuously to it before
    // retiring the local probe walks. Preserve glossy and conductive lobes.
    auto env = float3(0.);
    if (choices(maps).z != 0u) {
        auto broad = smoothstep(0.399, 0.601, rough) * (1. - saturate(metalness * 8.));
        auto local = 1. - broad;
        // The rough reflection sees a wider patch of sky than diffuse light
        // inside a narrow recess. Bound the correction by the same contact.
        auto sky = maps.flight.ambient.rgb * (0.23 * access * (0.71 + 0.29 * n.z));
        env = max(indirect * 0.72, sky);
        // Bound the weight of the local environment in every channel,
        // including the coat. Fade its last contribution into the diffuse
        // estimate before skipping the box intersections and cube samples.
        auto gain = max(max(f.x, f.y), f.z) * (1. - 0.62 * rough);
        auto cutoff = 0.011;
        auto probe =
            local * smoothstep(cutoff, 2.25 * cutoff, local * access * (gain + coat * (0.04 + 0.96 * rim)));
        if (probe > 0.) {
            // The fallback already contains cavity shading. Only attenuate
            // radiance from probes that cannot resolve a local contact.
            auto r = reflect(-v, n);
            auto reflected = radiance(maps, p, r, rough);
            if (place_id(maps) == 4. && reflect_frame && (coat > 0. || metalness > 0.)) {
                // The distant window belongs behind the reflected aircraft.
                // Resolve it before the nearby hit and apply Fresnel once.
                auto glazing = mix(float3(2.07, 2.01, 1.86), float3(1.35, 1.29, 1.18), metalness);
                reflected += maps.flight.ambient.rgb * glazing * casement(p, r, rough);
            }
            if (reflect_frame && rough < 0.35) {
                reflected = airframe_reflection(maps, p, r, rough, reflected);
            }
            env = mix(env, reflected * access, probe);
        }
    }
    auto diffuse = half3((1. - metalness) * base) * half3(1. - f);
    auto reflected = half3(env) * half3(f * (1. - 0.62 * rough));
    auto under = float3(diffuse * (half3(indirect) + half3(direct)) + reflected);
    // The sky can still reflect under an awning. Only the key light
    // needs the solar half-vector, masking term and coat highlight.
    auto top = max(0.035, 0.4 * a);
    auto sky_weight = coat * (0.04 + 0.96 * rim * (1. - top));
    if (sun * nl <= 0.) {
        return mix(under, env, sky_weight);
    }
    auto h = normalize(v + l);
    auto nh = saturate(dot(n, h));
    auto grazing = schlick(dot(v, h));
    auto spec = specular(n, h, nh, nv, nl, a, brush) * (f0 + (1. - f0) * grazing);
    auto lit = under + direct * spec;
    if (coat <= 0.) {
        return lit;
    }
    auto key_weight = coat * (0.04 + 0.96 * grazing);
    auto layer = specular(n, h, nh, nv, nl, top, 0.);
    return mix(lit, env, sky_weight) + direct * (layer * key_weight);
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
