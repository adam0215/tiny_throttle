namespace scene {

inline float4 output_light(float3 hdr) {
    return float4(max(hdr, float3(0.)), 1.);
}

inline float2 field_uv(thread const Maps &maps, float2 p) {
    auto area = field_span(maps);
    return (p - area.xy) / area.z;
}

inline float field_weight(float2 uv) {
    auto d = abs(uv - 0.5);
    return 1. - smoothstep(0.445, 0.495, max(d.x, d.y));
}

inline float3 sun_space(thread const Maps &maps, float3 delta) {
    // The atlas already has the sun's right and up axes. Transform a
    // direction to omit translation, then undo the orthographic scale.
    auto span = 0.56 * clamp(maps.flight.prop.y / 63.5, 0.28, 1.);
    auto xy = (maps.flight.light * float4(delta, 0.)).xy / (span * maps.flight.shadow_scale.xy);
    return float3(xy, 0.5 - dot(delta, maps.flight.sun.xyz) / 300.);
}

inline float rotor_coverage(thread const Maps &maps, float radius) {
    if (maps.flight.prop.y < 20.) {
        // The small clear tri-blade has a broad mid-chord and a square tip.
        auto chord = 0.075 + 0.12 * sin(2.76 * radius);
        return min(0.42, 0.47 * chord / max(radius, 0.11)) * (1. - smoothstep(0.96, 1., radius));
    }
    return min(0.71, 0.099 / max(radius, 0.08)) * (1. - smoothstep(0.86, 1., radius));
}

// Project the receiver back onto the real rotor plane. Only the spinning
// envelopes need fractional transmission. Slow blades use the depth map.
inline float rotor_transmission(thread const Maps &maps, float3 delta) {
    auto normal = maps.flight.body[2].xyz;
    auto denom = dot(normal, maps.flight.sun.xyz);
    if (abs(denom) < 0.001) {
        return 1.;
    }
    auto t = -dot(delta, normal) / denom;
    if (t < 0.) {
        return 1.;
    }
    auto p = delta + t * maps.flight.sun.xyz;
    auto xy = float2(dot(p, maps.flight.body[0].xyz), dot(p, maps.flight.body[1].xyz));
    auto index = 2u * uint(xy.x < 0.) + uint(xy.y < 0.);
    if (maps.flight.rpm[index] < 2400.) {
        return 1.;
    }
    auto radius =
        length(abs(xy) - maps.flight.effects.zw) / (0.001 * maps.flight.prop.y * maps.flight.prop.x);
    return 1. - rotor_coverage(maps, radius);
}

inline float airframe_visibility(thread const Maps &maps, float3 p) {
    if (choices(maps).x != 0u || maps.flight.selected.z != 0u) {
        return 1.;
    }
    auto delta = p - maps.flight.body[3].xyz;
    // Reject the whole 12 m shadow column before projecting onto its
    // square. A 0.4 m radius encloses the 0.28 m half-width diagonal.
    auto axis = dot(delta, maps.flight.sun.xyz);
    if (axis > 0.001 || axis < -12.001 || dot(delta, delta) - axis * axis > 0.16) {
        return 1.;
    }
    auto s = sun_space(maps, delta);
    if (max(abs(s.x), abs(s.y)) >= 1. || s.z < 0.5 || s.z > 0.54) {
        return 1.;
    }
    auto uv = s.xy * float2(0.5, -0.5) + 0.5;
    auto blur = 0.001 + (s.z - 0.5) * 0.43;
    auto a = 0.;
    for (auto k = 0; k < 4; k++) {
        auto offset = (float2(float(k % 2), float(k / 2)) - 0.5) * blur;
        a += maps.silhouette.sample_compare(filtering, uv + offset, s.z - 0.000015, level(0));
    }
    return mix(0.25 * a * rotor_transmission(maps, delta), 1., smoothstep(0.501, 0.54, s.z));
}

inline float static_shadow(thread const Maps &maps, float3 p, float3 n, float softness) {
    // The entire kitchen spans sixteen metres in the sun atlas. Keep the
    // receiver within one texel of its casing or the rails appear to float.
    auto offset = choose(0.012, 0.003, place_id(maps) == 4.);
    auto uvz = (maps.flight.light * float4(p + n * offset, 1.)).xyz;
    auto edge = max(abs(uvz.x), abs(uvz.y));
    if (edge >= 1.) {
        return 1.;
    }
    auto uv = uvz.xy * float2(0.5, -0.5) + 0.5;
    auto visible = penumbra_visibility(maps, uv, uvz.z, softness, n);
    return mix(visible, 1., smoothstep(0.965, 1., edge));
}

// Only active shadow projections carry a negative Y scale. The
// aircraft's own shadow and the static light charts stay independent.
inline float actor_visibility(thread const Maps &maps, float3 p, float3 n) {
    auto first = maps.flight.moorings[30].pivot;
    if (first.w >= 0.) {
        return 1.;
    }
    auto clip = (maps.flight.light * float4(p + n * 0.005, 1.)).xyz;
    auto visible = 1.;
    float4 rects[3] = {first, maps.flight.moorings[30].tilt, maps.flight.moorings[31].pivot};
    for (uint i = 0u; i < 3u; ++i) {
        auto rect = rects[i];
        auto xy = (clip.xy - rect.xy) * rect.zw;
        auto edge = max(abs(xy.x), abs(xy.y));
        if (rect.w >= 0. || edge >= 0.994) {
            continue;
        }
        auto corner = float2(float(i & 1u), float(i >> 1u));
        auto uv = corner * 0.5 + 0.25 + 0.25 * xy;
        auto shadow = maps.actors.sample_compare(filtering, uv, clip.z - 0.000008, level(0));
        visible = min(visible, mix(shadow, 1., smoothstep(0.97, 0.994, edge)));
    }
    return visible;
}

inline float direct_shadow(thread const Maps &maps, float3 p, float3 n) {
    auto sun = static_shadow(maps, p, n, softness(maps));
    if (sun == 0.) {
        return 0.;
    }
    return sun * airframe_visibility(maps, p) * actor_visibility(maps, p, n);
}

inline float3 kitchen_point(float2 uv) {
    auto p = (uv - 0.5) * 10.;
    if (p.y > 3.32) {
        return float3(p.x, p.y - FURNITURE_Y, choose(0.75, 0.925, p.x > 0.));
    }
    if (p.y < -4.18) {
        return float3(p.x, p.y + RANGE_Y, 0.925);
    }
    if (p.y < -3.32) {
        return float3(p.y + SINK_X, p.x, 0.925);
    }
    return float3(p, 0.);
}

inline float2 quay_offset(thread const Maps &maps, float row) {
    return (row - 2.5) * float2(QUAY_STEP, -maps.flight.receiver.w / 6.);
}

// Resolve the PCF kernel once for the largest receiver. The moving silhouette
// stays independent and Studio can still scrub penumbra width live.
inline float resolve_floor(thread const Maps &maps, Mip i) {
    auto uv = i.uv * float2(0.5, -0.5) + 0.5;
    auto p = float3(maps.flight.receiver.xy + (uv - 0.5) * maps.flight.receiver.w, maps.flight.receiver.z);
    if (place_id(maps) == 3.) {
        p += float3(quay_offset(maps, floor(uv.y * 6.)), 0.);
    }
    if (place_id(maps) == 4.) {
        p = kitchen_point(uv);
    }
    return static_shadow(maps, p, float3(0., 0., 1.), 1.);
}

inline float floor_shadow(thread const Maps &maps, float3 p, float2 uv) {
    if (softness(maps) != 1. || any(abs(uv - 0.5) > float2(0.499))) {
        return direct_shadow(maps, p, float3(0., 0., 1.));
    }
    auto sun = maps.floor_sun.sample(linear_filter, uv, level(0.)).x;
    if (sun == 0.) {
        return 0.;
    }
    return sun * airframe_visibility(maps, p) * actor_visibility(maps, p, float3(0., 0., 1.));
}

inline float deck_shadow(thread const Maps &maps, float3 p) {
    auto xy = p.xy - maps.flight.receiver.xy;
    if (place_id(maps) == 3.) {
        xy -= quay_offset(maps, clamp(floor(xy.x / QUAY_STEP) + 3., 0., 5.));
    }
    return floor_shadow(maps, p, xy / maps.flight.receiver.w + 0.5);
}

// Only surfaces on the actual receiver plane can share its irradiance.
inline float surface_shadow(thread const Maps &maps, float3 p, float3 n) {
    if (place_id(maps) == 4. && n.z > 0.99999) {
        if (abs(p.z) < 0.0001 && abs(p.y) < 3.27) {
            return floor_shadow(maps, p, p.xy * 0.1 + 0.5);
        }
        auto high = abs(p.z - 0.925) < 0.0001;
        if (abs(p.y) < 0.68 && ((abs(p.z - 0.75) < 0.0001 && p.x < -1.) || (high && p.x > 0.1 && p.x < 3.))) {
            return floor_shadow(maps, p, float2(p.x, p.y + FURNITURE_Y) * 0.1 + 0.5);
        }
        if (high && p.y > 2.54 && p.y < 3.28) {
            return floor_shadow(maps, p, float2(p.x, p.y - RANGE_Y) * 0.1 + 0.5);
        }
        if (high && p.x > 4.10 && p.x < 4.83) {
            return floor_shadow(maps, p, float2(p.y, p.x - SINK_X) * 0.1 + 0.5);
        }
    } else if (place_id(maps) != 3. && choose(FLOOR_MAP, maps.flight.receiver.w > 0., LIVE) &&
               abs(p.z - maps.flight.receiver.z) < 0.004 && n.z > 0.99999) {
        return floor_shadow(maps, p, (p.xy - maps.flight.receiver.xy) / maps.flight.receiver.w + 0.5);
    }
    return direct_shadow(maps, p, n);
}

inline float4 inspect_surface(thread const Maps &maps, float3 p, float3 base, float3 n, float rough,
                              float3 gi, float sun, bool far) {
    switch (choices(maps).y) {
    case 1u: {
        return float4(base, 1.);
    }
    case 2u: {
        return float4(0.5 * n + 0.5, 1.);
    }
    case 3u: {
        return float4(float3(rough), 1.);
    }
    case 4u: {
        return float4(gi, 1.);
    }
    case 5u: {
        return float4(float3(sun), 1.);
    }
    case 6u: {
        auto uvw = float3(field_uv(maps, p.xy), sqrt(max(0., p.z) / field_height(maps)));
        auto cell = abs(fract(uvw * float3(uint3(maps.irradiance.get_width(), maps.irradiance.get_height(),
                                                 maps.irradiance.get_depth()))) -
                        0.5);
        auto density = maps.bent.sample(linear_filter, uvw, level(0.)).a;
        return float4(mix(float3(1., 0.22, 0.02), float3(0.04, 0.38, 0.7), density) *
                          (1. - 0.6 * step(0.46, max(cell.x, cell.y))),
                      1.);
    }
    default: {
        return float4(choose(float3(0.13, 0.75, 0.27), float3(0.29, 0.18, 0.95), far), 1.);
    }
    }
}

} // namespace scene
