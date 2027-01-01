namespace scene {

// Matches engine/lighting/volume.blood. Coordinates are metres in all maps.
inline float3 field_span(thread const Maps &maps) {
    if (place_id(maps) == 5.) return float3(-104., -96., 208.);
    if (place_id(maps) == 4.) {
        return float3(-12., -12., 24.);
    }
    auto coast = choose(float3(-208., -208., 416.), float3(-400., -400., 800.), place_id(maps) == 2.);
    return choose(coast, float3(-80., -96., 192.), !regional_scene(maps));
}

inline float field_height(thread const Maps &maps) {
    if (place_id(maps) == 5.) return 20.;
    if (place_id(maps) == 4.) {
        return 8.;
    }
    return choose(choose(80., 96., place_id(maps) == 2.), 48., !regional_scene(maps));
}

inline uint3 brick_count(thread const Maps &maps) {
    auto edge = uint(field_span(maps).z) / 4u;
    return uint3(edge, edge, uint(field_height(maps)) / 4u);
}

inline float3 hemisphere_light(thread const Maps &maps, float3 n) {
    auto basis = float4(1., n);
    return max(float3(0.025), float3(dot(maps.flight.skylight[0], basis), dot(maps.flight.skylight[1], basis),
                                     dot(maps.flight.skylight[2], basis)));
}

inline float3 transport_light(thread const Maps &maps, float4 gi, float4 b, float3 n, float weight) {
    auto hemisphere = hemisphere_light(maps, n);
    // Occluded corners lose more skylight than bounced light. Preserve
    // the colour of the nearby wall instead of darkening both equally.
    auto sky = (0.18 + 0.82 * gi.a) * (0.82 + 0.23 * dot(n, b.rgb * 2. - 1.));
    auto open = b.a * (0.56 + 0.44 * b.a);
    auto fill = hemisphere * (sky * open) + gi.rgb * (1.73 * b.a);
    return maps.flight.ambient.rgb * mix(hemisphere, fill, weight * maps.flight.air.y);
}

inline float3 bounce(thread const Maps &maps, float3 p, float3 n) {
    return diffuse_volume(maps, p, n, false);
}

inline float3 diffuse_volume(thread const Maps &maps, float3 p, float3 n, bool canopy) {
    auto coord = float3(field_uv(maps, p.xy), sqrt(max(0., p.z) / field_height(maps)));
    auto weight = field_weight(coord.xy) * (1. - smoothstep(0.90, 1., coord.z));
    if (weight == 0. || maps.flight.air.y == 0.) {
        return maps.flight.ambient.rgb * hemisphere_light(maps, n);
    }
    auto gi = maps.irradiance.sample(linear_filter, coord, level(0.));
    auto b = maps.bent.sample(linear_filter, coord, level(0.));
    if (canopy) {
        // The two sides of a translucent spray share diffuse light. Fine
        // contact occlusion against a solid wall would blacken floating
        // tips and requires a dependent brick lookup for every leaf.
        // Keep the full bent hemisphere, transferring some sky to the back.
        auto sky = gi.a + (1. - gi.a) * (0.145 - 0.108 * n.z);
        return transport_light(maps, float4(gi.rgb, sky), float4(b.rgb, 0.64 + 0.36 * b.a), n, weight);
    }
    auto dims = brick_count(maps);
    auto cell = float3(coord.xy * float2(dims.xy), max(p.z, 0.) * 0.25);
    auto at = uint3(clamp(cell, float3(0.), float3(dims) - 1.));
    auto brick = maps.addresses[2u + maps.addresses[0] + at.x + dims.x * (at.y + dims.y * at.z)];
    auto local = float4(0.);
    if (brick != 0u) {
        auto base = (uint3(brick) >> uint3(0, 8, 16)) & uint3(255, 255, 4095);
        auto uvw = float3(base) + fract(cell) * float(brick >> 28u) + 0.5;
        local = maps.fine_light.sample(
            linear_filter,
            uvw / float3(uint3(maps.fine_light.get_width(), maps.fine_light.get_height(),
                               maps.fine_light.get_depth())),
            level(0.));
    }
    auto occlusion = (0.42 + 0.58 * b.a) * (1. - local.a);
    return transport_light(maps, float4(gi.rgb + local.rgb * 0.5, gi.a), float4(b.rgb, occlusion), n, weight);
}

inline uint receiver_id(Surface s) {
    return s.id & 0x00ffffffu;
}

inline uint chart_descriptor(thread const Maps &maps, Surface s, uint face) {
    // Collision proxies have their own instance order and no charts.
    if (choices(maps).y == 7u) {
        return 0u;
    }
    return maps.addresses[2u + receiver_id(s) * 6u + face];
}

// Direction and intensity share the same row in adjacent charts.
inline float3 chart_coordinates(thread const Maps &maps, uint desc, float2 local) {
    auto pixel = float2(uint2(desc, desc >> 11u) & uint2(2047u));
    auto span = float2(uint2(desc >> 22u, desc >> 27u) & uint2(31u));
    auto texel = pixel + 0.5 + saturate(local + 0.5) * span;
    auto step = 1. / float2(uint2(maps.charts.get_width(), maps.charts.get_height()));
    return float3(texel * step, (span.x + 1.) * step.x);
}

inline float2 face_uv(float3 local, uint axis) {
    return choose(choose(local.xy, local.xz, axis == 1u), local.yz, axis == 0u);
}

inline float3 chart_light(thread const Maps &maps, float3 st, float3 n) {
    auto gi = maps.charts.sample(linear_filter, st.xy, level(0.));
    auto dir = maps.charts.sample(linear_filter, st.xy + float2(st.z, 0.), level(0.));
    return transport_light(maps, gi, dir, n, 1.);
}

inline float3 static_bounce(thread const Maps &maps, Surface s, float3 face_n, float3 n) {
    return surface_bounce(maps, s, face_n, n, false);
}

inline float3 surface_bounce(thread const Maps &maps, Surface s, float3 face_n, float3 n, bool deck) {
    // The pixel centre can be outside a triangle at an MSAA edge.
    // Clamp to the chart *after* interpolating the local coordinates.
    if (!deck && regional_scene(maps) && quad_chart(s)) {
        return chart_light(maps, chart_coordinates(maps, s.id, s.ambient.xy), n);
    }
    if (regional_scene(maps) && (s.id & 0x80000000u) != 0u) {
        return s.ambient;
    }
    if (deck) {
        return chart_light(maps, s.ambient, n);
    }
    // The distant proxy retains the same chart and local coordinates.
    auto local = s.local;
    auto a = abs(local);
    auto axis = choose(choose(2u, 1u, a.y > a.z), 0u, a.x > max(a.y, a.z));
    auto desc = chart_descriptor(maps, s, axis * 2u + uint(local[axis] > 0.));
    if (desc == 0u) {
        // Small fittings and curved parts interpolate the probe field.
        // Blueprint's relief normal participates in its per-pixel lookup.
        if (regional_scene(maps)) {
            return s.ambient;
        }
        return bounce(maps, s.point + face_n * 0.12, n);
    }
    return chart_light(maps, chart_coordinates(maps, desc, face_uv(local, axis)), n);
}

// Task lighting stays on in the plate shop through the afternoon shift.
inline float working_lights(float3 p) {
    auto off = abs(p - float3(8., 20., 17.)) - float3(45., 17., 10.);
    return 1. - smoothstep(0., 3.4, max(off.x, max(off.y, off.z)));
}

inline float lamp_output(thread const Maps &maps, float3 p) {
    auto power = abs(maps.flight.ambient.w);
    return place_id(maps) == 1. ? max(power, 1.9 * working_lights(p)) : power;
}

inline float3 electric(thread const Maps &maps, float3 p) {
    auto power = maps.flight.ambient.w;
    if (place_id(maps) == 1. && power >= 0.) power = max(power, 0.37 * working_lights(p));
    if (power <= 0.) {
        return float3(0.);
    }
    auto point = p - float3(field_span(maps).xy, 0.);
    auto dims = brick_count(maps);
    if (any(point < float3(0.)) || any(point >= 4. * float3(dims))) {
        return float3(0.);
    }
    auto c = uint3(point * 0.25);
    auto base = maps.addresses[2u + maps.addresses[1] + c.x + dims.x * (c.y + dims.y * c.z)];
    if (base == 0u) {
        return float3(0.);
    }
    auto tile = (uint3(base) >> uint3(0, 8, 16)) & uint3(255, 255, 65535);
    auto uvw = float3(tile) + (point - float3(c) * 4.) + 0.5;
    auto amplitude = maps.fine_light
                         .sample(linear_filter,
                                 uvw / float3(uint3(maps.fine_light.get_width(), maps.fine_light.get_height(),
                                                    maps.fine_light.get_depth())),
                                 level(0.))
                         .rgb;
    // The kitchen pendants and task lights already illuminate their own
    // surfaces in room_light. Only add the diffuse spill from this field,
    // both in the room and in the local reflection captures.
    auto spill = choose(choose(1., 0.29, place_id(maps) == 5.), 0.068, place_id(maps) == 4.);
    return amplitude * amplitude * (2. * power * spill);
}

// Both tubes share a broad reflector. The closest point on their 2.36 m
// centreline gives the direction, the housing cuts off light above it.
inline float strip_irradiance(float3 delta, float3 n, float reach) {
    delta.x -= clamp(delta.x, -1.18, 1.18);
    auto d2 = dot(delta, delta);
    auto inv = rsqrt(d2 + 0.3);
    auto beam = 0.21 + 0.79 * saturate(delta.z * inv);
    auto cosine = saturate(dot(n, delta) * inv);
    auto fade = 1. - smoothstep(reach * 0.38, reach, d2);
    return beam * cosine * fade * smoothstep(-0.4, 0.45, delta.z) / (d2 + 3.);
}

inline float caged_light(float3 delta, float3 n) {
    auto d = delta - float3(0., 0., clamp(delta.z, -0.41, 0.41));
    auto r2 = dot(d, d);
    auto incidence = saturate(dot(n, d) * rsqrt(r2 + 0.3));
    return (0.32 + 0.68 * incidence) * (1. - smoothstep(13., 49., r2)) / (r2 + 2.25);
}

// The ceiling circuit gives the eye a line out of each chamber. Keep the
// narrow overhead keys separate from this broad return off damp concrete.
inline float3 machine_light(float3 p, float3 n) {
    auto opal = float3(0.58, 0.86, 0.97);
    auto warm = float3(1., 0.49, 0.165);
    auto x = abs(p.x);
    auto light = float3(0.);
    // Caged tubes on the outside of the rising return. Keep the low
    // side of the bend readable between pools of light.
    if (p.x > 64. && p.y > -45.) {
        auto cold = caged_light(float3(72., -37.98, 8.5) - p, n)
                 + caged_light(float3(78.7, -36.85, 10.5) - p, n)
                 + caged_light(float3(85.98, -11., 5.) - p, n)
                 + caged_light(float3(85.98, -5., 3.5) - p, n);
        auto amber = caged_light(float3(84.61, -32.15, 12.5) - p, n)
                  + caged_light(float3(87.48, -23., 12.5) - p, n)
                  + caged_light(float3(86.42, -16.52, 9.) - p, n);
        light += (opal * cold + warm * amber) * (4.6 * (1. - smoothstep(-1.5, 1., p.y)));
    }
    if (p.y > -28. && x > 40. && x < 64.) {
        auto d = float3(52. * sign(p.x), -8.5, 6.4) - p;
        auto pair = strip_irradiance(d, n, 106.) + strip_irradiance(d - float3(0., 9., 0.), n, 106.);
        light += choose(warm, opal, p.x > 0.) * (26. * pair);
    }
    // The spur tubes fade to zero within sqrt(164) metres of their ends.
    if (p.x > -26. && p.x < 0. && p.y > -38. && p.y < -5.) {
        auto d = float3(-14.5, -18., 7.85) - p;
        auto pair = strip_irradiance(d, n, 164.) + strip_irradiance(d - float3(0., 8., 0.), n, 164.);
        light += opal * (33. * pair);
    }
    if (p.y < -22. && p.y > -50. && x < 42.) {
        auto station = floor((p.x - 4.) / 8.) * 8. + 4.;
        for (auto i = 0; i < 2; i++) {
            auto a = station + 8. * float(i);
            if (abs(a) <= 28.) {
                light += opal * (47. * strip_irradiance(float3(a, -36., 10.6) - p, n, 247.));
            }
        }
    }
    if (p.y < -46.) {
        auto station = floor(p.x / 10.) * 10.;
        for (auto i = 0; i < 2; i++) {
            auto a = station + 10. * float(i);
            if (abs(a) <= 60.) {
                light += warm * (23. * strip_irradiance(float3(a, -60., 4.9) - p, n, 83.));
            }
        }
        light += warm * (18. * strip_irradiance(float3(64. * sign(p.x), -54., 4.9) - p, n, 70.));
    }
    if (x > 28. && p.y < -17. && p.y > -55.) {
        // A little light from above and a warm bounce back up under the
        // decks. Fade into the tunnel circuit on both sides of the portals.
        auto center = float2(x - 52., p.y + 36.);
        auto edges = abs(center) - float2(16., 11.);
        auto hall = 1. - smoothstep(0., 7., max(edges.x, edges.y));
        auto sky = 0.56 + 0.44 * n.z;
        light += mix(float3(0.085, 0.061, 0.049), float3(0.14, 0.24, 0.30), sky) * hall;
        if (p.x < 0.) {
            auto d = float3(-52., -31.6, 4.16) - p;
            light += warm * (21. * (strip_irradiance(d, n, 61.)
                + strip_irradiance(d - float3(0., 8.8, 0.), n, 61.)));
        } else {
            auto a = float3(47.85, -28.9, 3.71) - p;
            auto b = float3(51.21, -42.6, 8.01) - p;
            auto c = float3(51.75, -36., 13.02) - p;
            light += opal * (18. * (strip_irradiance(a, n, 56.)
                + strip_irradiance(a + float3(7.39, 0., 0.), n, 56.)));
            light += warm * (30. * (strip_irradiance(b, n, 120.)
                + strip_irradiance(b + float3(5.45, 0., 0.), n, 120.)));
            light += opal * (29. * (strip_irradiance(c, n, 180.)
                + strip_irradiance(c + float3(6., 0., 0.), n, 180.)));
        }
    }
    return light;
}

// Keep the spacing and circuit colours in sync with bergrummet_power.
// Only the two neighbouring fittings in each row can reach a fragment.
inline float3 tunnel_light(thread const Maps &maps, float3 p, float3 n) {
    auto cool = float3(0.69, 0.935, 0.97);
    auto warm = float3(1., 0.455, 0.124);
    auto light = float3(0.);
    auto x = abs(p.x);
    auto station = floor((p.x - 4.) / 8.) * 8. + 4.;
    if (x > 12. && abs(p.y) < 7.) {
        for (int i = 0; i < 2; ++i) {
            auto a = station + 8. * float(i);
            auto d = float3(a, 0., 6.24) - p;
            if (abs(a) >= 20. && abs(a) <= 92.)
                light += choose(cool, warm, abs(a) == 28.) * (27. * strip_irradiance(d, n, 106.));
        }
    }
    if (x < 23. && p.y < 15. && p.y > -21.) {
        auto bay = floor((p.x - 5.) / 10.) * 10. + 5.;
        for (int i = 0; i < 2; ++i) {
            auto a = bay + 10. * float(i);
            if (abs(a) <= 15.) {
                auto d = float3(a, -5., 10.4) - p;
                auto pair = strip_irradiance(d, n, 244.)
                            + strip_irradiance(d + float3(0., 10., 0.), n, 244.);
                // Keep the arcade under the deck and the service bridge in
                // shade. Project both footprints along the fluorescent banks.
                auto time = saturate((4.04 - p.z) / max(0.01, 10.4 - p.z));
                auto deck = abs(mix(p.xy, float2(a, -5.), time) - float2(7.5, -9.5)) - float2(11.5, 3.5);
                auto shade = 1. - smoothstep(-0.2, 0.48, max(deck.x, deck.y));
                auto lift = saturate((8.05 - p.z) / max(0.01, 10.4 - p.z));
                auto beam = abs(mix(p.x, a, lift) - 8.);
                auto bridge = 1. - smoothstep(0.83, 1.54, beam);
                auto cover = 1. - max(0.93 * shade * (1. - smoothstep(3.92, 4.1, p.z)),
                                      0.87 * bridge * (1. - smoothstep(7.78, 8.12, p.z)));
                light += cool * (41. * pair * cover * (1. - smoothstep(20., 23., x)));
            }
        }
    }
    if (p.y > 18.) {
        for (int i = 0; i < 2; ++i) {
            auto a = station + 8. * float(i);
            auto d = float3(a, 24., 3.92) - p;
            if (abs(a) <= 68. && a != -12. && a != -4.)
                light += choose(cool, warm, abs(a) == 52.) * (13. * strip_irradiance(d, n, 64.));
        }
    }
    auto crosscut = clamp(round(p.x / 72.), -1., 1.) * 72.;
    if (abs(p.x - crosscut) < 5. && p.y > 0. && p.y < 24.) {
        auto d = float3(crosscut, 16., 3.77) - p;
        auto pair = strip_irradiance(d, n, 64.);
        if (crosscut != 0.) pair += strip_irradiance(d - float3(0., 8., 0.), n, 64.);
        light += cool * (13. * pair * (1. - smoothstep(3., 5., abs(p.x - crosscut))));
    }
    // Only the two portals and the return reach the main tunnel.
    if (p.y < -5. || (p.y < 1. && x > 40.)) light += machine_light(p, n);
    return 0.82 * light + work_lighting(maps, p + 0.021 * n, n, false);
}

} // namespace scene
