namespace scene {

// Dust belongs to a volume in the world. The same sunlight map that lights
// surfaces cuts the shafts at trusses, mullions and moving viewpoints.
inline float2 ray_interval(thread const Maps &maps, float3 ray) {
    auto origin = maps.flight.eye_showcase.xyz - maps.flight.dust.xyz;
    auto inv = choose(float3(-1.), float3(1.), ray >= float3(0.)) / max(abs(ray), float3(0.00001));
    auto a = -origin * inv;
    auto r = maps.flight.volume.xyz * abs(inv);
    auto lo = a - r;
    auto hi = a + r;
    return float2(max(0., max(lo.x, max(lo.y, lo.z))), min(64., min(hi.x, min(hi.y, hi.z))));
}

// Keep the four sunlit distances independent. Cutting the ray at an
// occluder must also cut scattering from the bright doorway behind it.
inline float4 sun_path(thread const Maps &maps, float3 ray, float2 interval, float offset) {
    if (interval.x >= interval.y) {
        return float4(0.);
    }
    auto dt = (interval.y - interval.x) / 48.;
    auto axis = (maps.flight.light * float4(ray * dt, 0.)).xyz;
    auto eye = maps.flight.eye_showcase.xyz;
    auto first = eye + ray * (interval.x + dt * offset);
    auto pos = (maps.flight.light * float4(first, 1.)).xyz;
    auto result = float4(0.);
    for (auto k = 0u; k < 4u; k++) {
        auto lit = 0.;
        for (auto j = 0u; j < 12u; j++) {
            auto uv = pos.xy * float2(0.5, -0.5) + 0.5;
            lit += maps.atlas.sample_compare(filtering, uv, pos.z - 0.00001, level(0));
            pos += axis;
        }
        auto density = 1.;
        if (place_id(maps) == 1.) {
            auto center = first + ray * (dt * (5.5 + 12. * float(k)));
            density = 0.76 + 0.17 * sin(dot(center, float3(0.43, -0.12, 0.62)))
                           + 0.10 * sin(dot(center, float3(-0.818, 0.42, 0.34)));
        }
        result[k] = lit * dt * density;
    }
    return result;
}

// Integrate only as far as each surface. Store the running sum, so a
// camera can slip behind a beam without a screen-space halo following it.
// Midpoints stay locked to the ray as the drone banks and when replay stops.
inline void air_column(thread const Maps &maps, uint2 pixel, uint layers, float3 ray) {
    auto extinction = 0.012 + maps.flight.shadow_scale.w;
    auto scatter = 0.0085 + 0.31 * maps.flight.shadow_scale.w;
    auto haze = airlight(maps, ray);
    auto paths = float3(0.);
    auto start = 0.;
    for (auto i = 0u; i < layers; i++) {
        auto d = (exp2(float(i) / maps.flight.atmosphere.w) - 1.) / maps.flight.atmosphere.z;
        auto end = min(90., d);
        auto span = end - start;
        if (span > 0.) {
            auto count = min(8u, uint(ceil(span * 0.93)));
            auto step = span / float(count);
            for (auto j = 0u; j < count; j++) {
                auto t = start + step * (float(j) + 0.5);
                auto p = maps.flight.eye_showcase.xyz + t * ray;
                auto lit = work_lighting(maps, p, ray, true);
                auto fade = 1. - smoothstep(59., 90., t);
                paths += lit * (step * scatter * fade * exp(-extinction * t));
            }
        }
        auto through = exp(-extinction * d);
        auto air = float4(haze * (1. - through) + paths, through);
        maps.integral.write(air, uint3(pixel, i));
        start = end;
    }
}

inline float3 shaft_ray(thread const Maps &maps, float2 pixel, float2 size) {
    auto ndc = (pixel + 0.5) / size * float2(2., -2.) + float2(-1., 1.);
    return normalize((maps.flight.rays * float4(ndc, 0.5, 1.)).xyz);
}

// Stagger the samples to avoid lining up with the roof trusses.
// A one-pixel border lets each 8x8 group filter all four path lengths
// before integrating, without softening the silhouette of the receiver.
inline float4 yard_paths(thread const Maps &maps, uint2 id, uint2 local, float2 size,
                         threadgroup float4 *sunlit) {
    auto origin = float2(id - local) - 1.;
    for (uint i = local.x + 8u * local.y; i < 100u; i += 64u) {
        auto pixel = origin + float2(i % 10u, i / 10u);
        auto ray = shaft_ray(maps, pixel, size);
        auto jitter = fract(dot(pixel, float2(0.75487766, 0.5698403))) - 0.5;
        sunlit[i] = sun_path(maps, ray, ray_interval(maps, ray), 0.5 + 0.58 * jitter);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    auto c = 11u + local.x + 10u * local.y;
    auto sides = sunlit[c-1u] + sunlit[c+1u] + sunlit[c-10u] + sunlit[c+10u];
    auto corners = sunlit[c-11u] + sunlit[c-9u] + sunlit[c+9u] + sunlit[c+11u];
    return (4. * sunlit[c] + 2. * sides + corners) / 16.;
}

inline void shaft_field(thread const Maps &maps, uint3 id, uint2 local, threadgroup float4 *sunlit) {
    auto size = uint3(maps.integral.get_width(), maps.integral.get_height(), maps.integral.get_depth());
    auto ray = shaft_ray(maps, float2(id.xy), float2(size.xy));
    if (place_id(maps) == 5.) {
        if (all(id.xy < size.xy)) air_column(maps, id.xy, size.z, ray);
        return;
    }
    auto yard = place_id(maps) == 1.;
    auto span = ray_interval(maps, ray);
    auto thickness = maps.flight.dust.w * maps.flight.air.x * maps.flight.volume.w;
    auto paths = float4(0.);
    if (thickness > 0.) {
        if (yard) paths = yard_paths(maps, id.xy, local, float2(size.xy), sunlit);
        else paths = sun_path(maps, ray, span, 0.5);
    }
    if (any(id.xy >= size.xy)) return;
    auto haze = airlight(maps, ray);
    auto forward = saturate(dot(ray, maps.flight.sun.xyz));
    auto phase = choose(0.46 + 1.52 * forward * forward * forward, 0.58 + 1.12 * forward * forward,
                        place_id(maps) == 4.);
    auto key = maps.flight.key.rgb * choose(phase, 0.76 * phase, yard);
    auto ambient = maps.flight.ambient.rgb * choose(float3(0.18, 0.24, 0.31), float3(0.072, 0.096, 0.113), yard);
    auto end = max(0., span.y - span.x);
    auto inv = 4. / max(end, 0.001);
    for (auto k = 0u; k < size.z; k++) {
        auto d = (exp2(float(k) / maps.flight.atmosphere.w) - 1.) / maps.flight.atmosphere.z;
        auto fog = room_mist(maps, ray, d);
        auto through = clamp(d - span.x, 0., end);
        auto weight = saturate(float4(through * inv) - float4(0., 1., 2., 3.));
        auto path = dot(paths, weight);
        auto attenuation = exp(-0.25 * thickness * through);
        auto light = key * (1. - exp(-thickness * path)) + ambient * (1. - attenuation);
        auto air = float4(haze * (fog * attenuation) + light, (1. - fog) * attenuation);
        maps.integral.write(air, uint3(id.xy, k));
    }
}

inline float4 air_at(thread const Maps &maps, float2 uv, float d) {
    auto slice = log2(1. + d * maps.flight.atmosphere.z) * maps.flight.atmosphere.w;
    auto layer =
        (0.5 + slice) /
        float(
            uint3(maps.air_volume.get_width(), maps.air_volume.get_height(), maps.air_volume.get_depth()).z);
    return maps.air_volume.sample(linear_filter, float3(uv, layer), level(0.));
}

} // namespace scene
