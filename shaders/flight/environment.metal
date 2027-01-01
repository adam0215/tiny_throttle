namespace scene {

// Low-frequency radiance captures are deliberately free of the viewing camera
// and aircraft. All six faces share the same world-space light projection.
inline float3 capture_diffuse(thread const Maps &maps, float3 p, float3 n, float3 swatch) {
    auto indoor = place_id(maps) == 4.;
    auto sunlight =
        visibility(maps, p + n * choose(0.024, 0.003, indoor)) * saturate(dot(n, maps.flight.sun.xyz));
    auto coord = float3(field_uv(maps, p.xy), sqrt(max(0., p.z) / field_height(maps)));
    auto gi = maps.irradiance.sample(linear_filter, coord, level(0.));
    auto b = maps.bent.sample(linear_filter, coord, level(0.));
    auto weight = field_weight(coord.xy) * (1. - smoothstep(0.9, 1., coord.z));
    // Narrow brass fittings reflect the same window-lit walls as the pilot.
    auto bounce_light = transport_light(maps, gi, b, n, weight);
    if (indoor) {
        bounce_light = room_light(maps, p, n, bounce_light).rgb;
    }
    auto indirect = bounce_light + electric(maps, p + choose(0.16, 0.07, indoor) * n);
    if (place_id(maps) == 5.) indirect += tunnel_light(maps, p, n);
    auto radiance_rgb = swatch * (indirect + maps.flight.key.rgb * (sunlight * 1.72));
    if (indoor) {
        radiance_rgb *= garden_exposure(maps, p);
    }
    return radiance_rgb;
}

inline float4 capture_surface(thread const Maps &maps, Surface s) {
    auto base = linear_rgb(s.color.rgb);
    auto tag = round(s.color.w);
    if (place_id(maps) == 4. && tag == 16. && s.point.z < 2.) {
        return float4(base * 3.7, 1.);
    }
    auto diffuse = capture_diffuse(maps, s.point, normalize(s.normal), base);
    return float4(
        choose(diffuse, mix(diffuse, base * 2.7, min(lamp_output(maps, s.point), 1.)), tag == 2. || tag == 16.), 1.);
}

inline float4 capture_ground(thread const Maps &maps, Field s) {
    auto tint = soil_tint(s.tint.rgb, s.normal_silt.w * 0.68);
    auto terrain = capture_diffuse(maps, s.point, normalize(s.normal_silt.xyz), linear_rgb(tint));
    return float4(
        mix(maps.flight.ambient.rgb * float3(0.032, 0.121, 0.166), terrain, smoothstep(-0.2, 0., s.point.z)),
        1.);
}

inline float4 capture_background(thread const Maps &maps, Background s) {
    auto ray = normalize(s.ray);
    auto env = maps.dome.sample(linear_filter, ray, level(0.)).rgb;
    if (place_id(maps) == 4.) {
        env *= 1. + maps.flight.ambient.r * 2.7;
    }
    auto sea = choose(float3(0.026, 0.11, 0.28), float3(0.032, 0.121, 0.166), regional_scene(maps));
    return float4(mix(maps.flight.ambient.rgb * sea, env, smoothstep(-0.15, 0., ray.z)), 1.);
}

inline Mip reduce(uint i, uint layer) {
    auto ndc = float2(float(i & 1u), float(i >> 1u)) * 4. - 1.;
    return Mip{float4(ndc, 0., 1.), ndc, layer};
}

inline float3 direction(uint face, float2 st) {
    switch (face) {
    case 0u: {
        return float3(1., st.y, -st.x);
    }
    case 1u: {
        return float3(-1., st.y, st.x);
    }
    case 2u: {
        return float3(st.x, 1., -st.y);
    }
    case 3u: {
        return float3(st.x, -1., st.y);
    }
    case 4u: {
        return float3(st, 1.);
    }
    default: {
        return float3(-st.x, st.y, -1.);
    }
    }
}

// The previous level is sampled as cubes for seamless edges. Write the
// next level as independent layers in the same order as the camera faces.
inline void prefilter(thread const Maps &maps, uint3 p) {
    auto size = uint2(maps.rough_env.get_width(), maps.rough_env.get_height());
    if (any(p.xy >= size)) {
        return;
    }
    auto uv = (float2(p.xy) + 0.5) / float2(size) * float2(2., -2.) + float2(-1., 1.);
    auto f = p.z % 6u;
    auto layer = p.z / 6u;
    auto d = 1.6 / float(uint2(maps.local_env.get_width(), maps.local_env.get_height()).x);
    auto sum = float3(0.);
    for (auto k = 0u; k < 9u; k++) {
        auto delta = float2(float(k % 3u) - 1., float(k / 3u) - 1.) * d;
        auto w = choose(1., 2., k % 3u == 1u) * choose(1., 2., k / 3u == 1u);
        sum += w * maps.local_env.sample(linear_filter, direction(f, uv + delta), layer, level(0.)).rgb;
    }
    maps.rough_env.write(float4(sum / 16., 1.), uint2(int2(p.xy)), uint(int(p.z)));
}

inline float4 local_probe(thread const Maps &maps, float3 p, float3 r, float3 inv_ray, uint id, float lod) {
    auto scope = maps.regions->probes[id];
    auto delta = p - scope.eye.xyz;
    auto box = scope.half_size.xyz;
    auto metric = abs(delta) / box;
    auto weight = 1. - smoothstep(0.72, 1., max(max(metric.x, metric.y), metric.z));
    if (weight <= 0.) {
        return float4(0.);
    }
    auto t = (box - sign(r) * delta) * inv_ray;
    auto corrected = delta + r * max(min(min(t.x, t.y), t.z), 0.05);
    return float4(maps.local_env.sample(linear_filter, corrected, id, level(lod)).rgb, 1.) * weight;
}

inline float3 radiance(thread const Maps &maps, float3 p, float3 r, float rough) {
    if (choices(maps).z == 0u) {
        return float3(0.);
    }
    auto lod = clamp(rough * 5.7, 0., 6.);
    auto sum = float4(0.);
    if (choices(maps).z == 2u) {
        auto uvw = float3(field_uv(maps, p.xy), p.z * (0.5 / field_height(maps)));
        auto cell = uint3(clamp(uvw * 1024., float3(0.), float3(1023.)));
        auto x = maps.regions->masks[cell.x >> 2u][cell.x & 3u];
        auto y = maps.regions->masks[256u + (cell.y >> 2u)][cell.y & 3u];
        auto z = maps.regions->masks[512u + (cell.z >> 2u)][cell.z & 3u];
        auto mask = x & y & z;
        auto inv_ray = 1. / max(abs(r), float3(1e-5));
        for (auto i = 0u; i < 12u; i++) {
            if (mask == 0u) {
                break;
            }
            sum += local_probe(maps, p, r, inv_ray, ctz(mask), lod);
            mask = mask & (mask - 1u);
        }
        if (sum.w >= 1.) {
            return sum.rgb / sum.w;
        }
    }
    return sum.rgb + (1. - sum.w) * maps.local_env.sample(linear_filter, r, 0, level(lod)).rgb;
}

// Only rays inside the angular extent of the nearby aircraft visit its
// volume. The broadest lobes already integrate it down to the probe colour.
inline float3 airframe_reflection(thread const Maps &maps, float3 p, float3 r, float rough,
                                  float3 background) {
    if (choices(maps).x != 0u || maps.flight.mirror.w == 0. || rough >= 0.36) {
        return background;
    }
    auto delta = maps.flight.body[3].xyz - p;
    auto radius = maps.flight.mirror.x;
    auto along = dot(delta, r);
    auto miss = delta - r * along;
    auto cone = rough * rough * along / radius;
    if (along < 0. || along > radius * 72. || dot(miss, miss) > radius * radius || cone > 1.3) {
        return background;
    }

    // Measure t from closest approach, in cell units. This keeps the ray
    // stable even for a tiny guarded quad at the edge of a large window.
    auto basis = float3x3(maps.flight.body[0].xyz, maps.flight.body[1].xyz, maps.flight.body[2].xyz);
    auto size =
        float3(uint3(maps.airframes.get_width(), maps.airframes.get_height(), maps.airframes.get_depth()));
    auto box = float3(size.xy, size.x * 0.5);
    auto origin = box * float3(0.5, 0.5, 0.375) - (miss * basis) * maps.flight.mirror.y;
    auto dir = r * basis;
    auto inv = 1. / choose(dir, float3(1e-6), abs(dir) < float3(1e-6));
    auto lo = -origin * inv;
    auto hi = (box - origin) * inv;
    auto a = min(lo, hi);
    auto b = max(lo, hi);
    auto t = max(max(a.x, a.y), max(a.z, -along * maps.flight.mirror.y)) + 0.001;
    auto end = min(b.x, min(b.y, b.z));
    auto ink = float4(0.);
    auto offset = float3(0., 0., maps.flight.mirror.z);
    auto texel = 1. / size;
    // One trilinear lookup integrates all eight neighbours. Keep the taps
    // inside this aircraft's slab, including across grazing silhouettes.
    for (auto i = 0u; i < 62u; i++) {
        if (t >= end) {
            break;
        }
        auto at = clamp(origin + dir * t, float3(0.5), box - 0.5);
        auto tap = maps.airframes.sample(linear_filter, (at + offset) * texel, level(0.));
        auto opacity = saturate(0.93 - 1.85 * tap.a);
        ink += float4(tap.rgb * tap.rgb, 1.) * ((1. - ink.w) * opacity);
        if (ink.w > 0.969) {
            break;
        }
        // Convert the distance above the occupancy range to a conservative
        // Euclidean skip. Subtract the boundary uncertainty on all axes.
        t += max(0.875, (255. * tap.a - 136.) * 0.144337);
    }
    if (ink.w < 0.005) {
        return background;
    }
    auto light = maps.flight.ambient.rgb * 0.68 +
                 maps.flight.key.rgb * (0.62 * visibility(maps, maps.flight.body[3].xyz));
    auto weight = (1. - smoothstep(0.08, 1.3, cone)) * (1. - smoothstep(48., 72., along / radius));
    return background +
           (ink.rgb * light - background * ink.a) * (weight * (1. - smoothstep(0.27, 0.36, rough)));
}

} // namespace scene
