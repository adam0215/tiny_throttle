namespace scene {

inline float key_extent(thread const Maps &maps) {
    return max(60., 196. * maps.flight.prop.y / 63.5);
}

inline float3 key_space(thread const Maps &maps, float3 p) {
    auto light = normalize(KEY);
    auto right = normalize(cross(float3(0., 0., 1.), light));
    auto up = cross(light, right);
    // Fit the static self-shadow to the aircraft, including the guard lips.
    auto extent = key_extent(maps);
    return float3(dot(p, right) / extent, dot(p, up) / extent, 0.5 - dot(p, light) / (2. * extent));
}

inline bool propeller(float kind) {
    return kind == 3. || kind == -2.;
}

inline float4 cast_key(thread const Maps &maps, CraftVertex i, uint index) {

    if (i.swatch.w == -2. || i.swatch.w == 5. || i.swatch.w == 7. || i.swatch.w == 3.) {
        return float4(0., 0., -1., 1.);
    }

    return float4(key_space(maps, i.position), 1.);
}

inline float key_visibility(thread const Maps &maps, float3 p) {
    auto k = key_space(maps, p);
    auto uv = k.xy * float2(0.5, -0.5) + 0.5;
    auto total = 0.;
    for (auto i = 0u; i < 9u; i++) {
        auto f = float(i);
        auto angle = f * 2.4;
        auto delta = float2(cos(angle), sin(angle)) * sqrt(f) * 0.00155;
        total += maps.key_shadow.sample_compare(filtering, uv + delta, k.z - 0.0025, level(0));
    }
    return total / 9.;
}

inline Surface airframe_pose(thread const Maps &maps, CraftVertex i) {
    auto p = i.position;
    auto n = i.normal;
    auto local = i.position;
    auto shaft = abs(i.rotor.z);
    if (shaft > 0.) {
        auto id = min(uint(shaft) - 1u, 3u);
        auto angle = maps.flight.phase[id] * sign(i.rotor.z);
        if (propeller(i.swatch.w) || i.swatch.w == 7.) {
            auto blurred = maps.flight.rpm[id] >= 2400.;
            if (blurred != (i.swatch.w == 7.)) {
                return Surface{float4(0., 0., -1., 1.), p, n, i.swatch, p, n, 0u, float3(0.), 0u};
            }
            auto delta = p.xy - i.rotor.xy;
            local = float3(delta / maps.flight.prop.y, maps.flight.rpm[id]);
            p = float3(i.rotor.xy + delta * maps.flight.prop.x, p.z);
        }
        if (i.swatch.w == 9.) {
            local = p - float3(i.rotor.xy, 0.);
        }
        auto a = float2(cos(angle), sin(angle));
        auto spin = float2x2(a, float2(-a.y, a.x));
        p = float3(spin * (p.xy - i.rotor.xy) + i.rotor.xy, p.z);
        n = float3(spin * n.xy, n.z);
    }
    auto world = maps.flight.body * float4(0.001 * p, 1.);
    auto normal = (maps.flight.body * float4(n, 0.)).xyz;
    // The airframe has no baked ambient chart. Use its varying for the
    // local normal, since the instance dimensions are flat per triangle.
    return Surface{maps.flight.vp * world, world.xyz, normal, i.swatch, local, float3(0.), 0u, i.normal, 0u};
}

inline Surface craft(thread const Maps &maps, CraftVertex i) {
    return airframe_pose(maps, i);
}

// Strip lights reflected by a rough surface. The two axes control the
// extent and softness of the highlight independently.
inline float strip(float3 r, float3 light, float blur) {
    auto v = normalize(cross(light, float3(0., 0., 1.)));
    auto u = cross(light, v);
    auto extent = abs(float2(dot(r, u), dot(r, v))) - float2(0.09, 0.61);
    auto delta = max(extent, float2(0.));
    return exp(-dot(delta, delta) / blur) * smoothstep(0.45, 0.82, dot(light, r));
}

// Anti-aliased strokes for the engraved motor ratings and pad printed cell.
inline float stamp(float2 p, uint value, float aa) {
    auto d = abs(p);
    if (value == 0u) {
        auto q = d - float2(0.13, 0.39);
        return line(length(max(q, float2(0.))) + min(max(q.x, q.y), 0.) - 0.18, 0.077, aa);
    }
    auto bits = array<uint, 10>{63u, 6u, 91u, 79u, 102u, 109u, 125u, 7u, 127u, 111u}[value];
    auto h = choose(choose(6u, 0u, p.y > 0.283), 3u, p.y < -0.283);
    auto v = choose(choose(4u, 5u, p.y > 0.), choose(2u, 1u, p.y > 0.), p.x > 0.);
    auto x = abs(d.x - 0.31);
    auto y = abs(d.y - choose(0., 0.57, d.y > 0.283));
    auto horizontal = length(float2(max(0., d.x - 0.28), y));
    auto vertical = length(float2(x, max(0., abs(d.y - 0.285) - 0.25)));
    auto ink =
        min(choose(1., horizontal, (bits & (1u << h)) != 0u), choose(1., vertical, (bits & (1u << v)) != 0u));
    return line(ink, 0.077, aa);
}

inline AircraftCoating aircraft_coating(thread const Maps &maps, Surface s, bool bench) {
    auto kind = round(s.color.w);
    auto v = normalize(maps.flight.eye_showcase.xyz - s.point);
    auto n = normalize(s.normal);
    auto face = abs(s.ambient);
    auto p =
        choose(choose(s.local.xz, s.local.yz, face.x > face.y), s.local.xy, face.z >= max(face.x, face.y));
    auto swatch = choices(maps).x == 0u && maps.flight.finish.w >= 0. && (kind == 1. || kind == -1.);
    auto uv = float2(p.x + p.y, p.y - p.x) * 0.43 * choose(1., maps.flight.material.z, swatch);
    auto fade = 1. - smoothstep(0.33, 1.35, length(fwidth(uv)));
    auto variance = min(0.13, 0.07 * length(fwidth(n)));
    auto print_aa = clamp(0.49 * length(fwidth(p)), 0.019, 0.24);
    auto base = s.color.rgb;
    if (swatch) {
        base = maps.flight.finish.rgb;
    }
    auto metalness = kind == 2. || kind == 9. || (swatch && maps.flight.material.x > 0.5);
    if (kind == 9.) {
        // Anodized motor bell with lathed relief and a laser-etched index.
        auto a = atan2(s.local.y, s.local.x);
        if (maps.flight.prop.y < 20.) {
            // Repeat the two rows of laser engraving around the bell.
            auto under = s.local.z < -6.63;
            auto size = choose(1.21, 0.89, under);
            auto row = choose(702u, 30000u, under);
            auto x = (fract(3. * a / 6.283185 + 0.5) - 0.5) * 9.35 / size;
            auto column = x + choose(2., 2.5, under);
            auto y = (s.local.z + choose(5.63, 7.39, under)) / size;
            if (column >= 0. && column < choose(4., 5., under) && abs(y) < 0.82) {
                auto div = array<uint, 5>{10000u, 1000u, 100u, 10u, 1u}[uint(column) + choose(1u, 0u, under)];
                auto uv_rating = float2(fract(column) - 0.5, y);
                base += float3(0.59) * stamp(uv_rating, row / div % 10u, print_aa / size) * fade;
            }
        } else {
            auto ring = abs(s.local.z + 10.2);
            auto tick = fract(16. * a / 3.141593 + 0.07 * s.local.z);
            auto mark = smoothstep(0.5, 0.6, tick) * (1. - smoothstep(0.8, 1., ring));
            base *= 0.96 + 0.04 * sin(25. * s.local.z) * fade;
            base += float3(0.5, 0.51, 0.54) * mark * fade;
        }
    }
    if (kind == -3.) {
        // Two opposing labels keep the rating exposed between the cage rails
        // and the heat seals, including the underside of the pouch.
        auto side = face.y > face.z;
        auto xy = choose(float2(-s.local.x, s.local.y),
                         float2(-s.local.x * sign(s.ambient.y), s.local.z + 12.34), side);
        auto offset = abs(xy.x) - 15.;
        auto height = choose(2.84, 1.43, side);
        if (abs(offset) < 3. * height && abs(xy.y) < height) {
            auto d = float2(offset * sign(xy.x) + 0.13 * xy.y, xy.y) / height;
            if (abs(d.x) < 1.5) {
                auto column = uint(floor(d.x + 1.5));
                auto div = array<uint, 3>{100u, 10u, 1u}[column];
                auto ink = stamp(float2(fract(d.x + 1.5) - 0.5, d.y), uint(maps.flight.prop.w) / div % 10u,
                                 print_aa / height);
                base = mix(base, float3(0.956, 0.93, 0.852), ink * fade);
            } else if (abs(d.x + 2.01) < 0.15 || abs(d.x + 2.54) < 0.25) {
                base = float3(0.96, 0.28, 0.066);
            }
        }
    }
    if (kind == 8. && face.z > 0.8) {
        // Pad print on the pack. The cells and capacity come from Freestyle.
        auto xy = float2(s.local.y, -s.local.x - 25.);
        auto label = abs(xy.x) < 14. && abs(xy.y) < 13.;
        if (label) {
            base = float3(0.065, 0.074, 0.085);
            auto d = xy - float2(0., 1.);
            auto number = uint(maps.flight.prop.w);
            auto index = uint(clamp(floor(2. + d.x / 6.), 0., 3.));
            auto value = (number / array<uint, 4>{1000u, 100u, 10u, 1u}[index]) % 10u;
            auto unit = float2((d.x - 6. * (float(index) - 1.5)) / 5.3, d.y / 5.5);
            if (abs(unit.y) < 0.85 && abs(unit.x) < 0.5) {
                base += float3(0.86) * digit(unit, value);
            }
            if (xy.y > 7. && xy.y < 10. && abs(xy.x) < 11.) {
                base = float3(0.77, 0.06, 0.1);
            }
            if (xy.y < -6. && xy.y > -9. && abs(xy.x) < 11.) {
                base += float3(0.49) * step(0.12, fract((xy.x + 11.) * maps.flight.prop.z / 22.));
            }
        }
    }
    auto clear = kind == 5.;
    auto optic = kind == 6.;
    auto prop = propeller(kind);
    auto smoke = kind == -1.;
    auto blur = choose(0.12, 0.011, metalness);
    if (smoke) {
        blur = 0.041;
    }
    if (!bench && (kind == 1. || kind == 4.)) {
        // 2-over-2 twill. Fade to the average before subpixel strands alias.
        auto w = choose(uv, p * 1.7, kind == 4.);
        auto crosswise = fract(dot(floor(w), float2(0.25))) < 0.5;
        auto fiber = choose(w.x, w.y, crosswise);
        auto tow = sin(6.283185 * fiber);
        auto shine = choose(0.83, 1.13, crosswise) + 0.12 * tow + 0.07 * sin(31.41593 * fiber);
        base *= mix(1., shine, fade) * choose(1., 1. + maps.flight.material.w * 0.19 * tow * fade, swatch);
        if (kind == 1.) {
            auto axis = choose(maps.flight.body[0].xyz, maps.flight.body[1].xyz, crosswise);
            n = normalize(n + axis * (0.058 * tow * fade * choose(1., maps.flight.material.y, swatch)));
            blur = 0.052;
        } else {
            blur = 0.26;
        }
    }
    auto poly = kind == -2. || kind == -4.;
    if (clear || optic || prop || poly) {
        blur = 0.004;
    }
    auto soft = choose(blur, maps.flight.finish.w * maps.flight.finish.w, swatch) + variance;
    auto plastic =
        choose(1., choose(0.44, 0.58, kind == -4.) + 0.42 * pow(1. - saturate(dot(v, n)), 2.), poly);
    auto opacity = plastic * choose(1., 1. - 0.68 * smoothstep(600., 2400., s.local.z), prop);
    return AircraftCoating{n, v, base, kind, soft, metalness, opacity, swatch};
}

inline float4 shell(thread const Maps &maps, Surface s) {
    return in_flight(maps, s, false);
}

inline float4 finish(thread const Maps &maps, Surface s) {
    return in_flight(maps, s, true);
}

// A replay camera can sit across the quay. Integrate the same layer as
// the scenery without sampling the main view's volume in a mirror pass.
inline float4 aircraft_haze(thread const Maps &maps, float4 color, float3 ray, float d) {
    auto weight = choose(smoothstep(5., 9., d), 1., maps.flight.shadow_scale.w > 0.);
    if (maps.flight.immersion.x > 0. || weight == 0.) return color;
    auto amount = weight * room_mist(maps, ray, d);
    return float4(mix(color.rgb, airlight(maps, ray), amount), color.a);
}

inline float4 aircraft_in_mist(thread const Maps &maps, float2 pixel, float4 color, float3 ray, float d) {
    if (place_id(maps) == 5.) {
        auto air = air_at(maps, pixel * maps.flight.atmosphere.xy, d);
        return float4(color.rgb * air.w + air.rgb, color.a);
    }
    return aircraft_haze(maps, color, ray, d);
}

inline float4 in_flight(thread const Maps &maps, Surface s, bool blended) {
    auto delta = s.point - maps.flight.eye_showcase.xyz;
    auto d = length(delta);
    if (blended && round(s.color.w) == 7.) {
        // Time-averaged coverage of three chords around each annulus.
        auto rotor = float4(display(maps, s.color.rgb * 0.86).rgb, rotor_coverage(maps, length(s.local.xy)));
        return aircraft_in_mist(maps, s.clip.xy, rotor, delta / max(1e-8, d), d);
    }
    auto m = aircraft_coating(maps, s, false);
    auto n = m.n;
    auto v = m.v;
    auto base = m.base;
    auto kind = m.kind;
    auto soft = m.soft;
    auto metalness = m.metalness;
    auto opacity = m.opacity;
    auto swatch = m.swatch;
    auto clear = kind == 5.;
    auto optic = kind == 6.;
    auto prop = propeller(kind);
    auto smoke = kind == -1.;
    auto poly = kind == -2. || kind == -4.;
    auto rough = clamp(sqrt(soft), 0.12, 0.92);
    auto metallic = choose(float(metalness), maps.flight.material.x, swatch);
    auto coat = choose(0., 0.74, kind == 1. || clear || prop || optic || smoke || poly);
    auto sun = place_id(maps) == 5. ? 0. : static_shadow(maps, s.point, n, softness(maps));
    auto indirect = bounce(maps, s.point, n) + electric(maps, s.point);
    if (place_id(maps) == 5.) indirect += tunnel_light(maps, s.point, n);
    auto rgb = shade(maps, s.point, n, v, linear_rgb(base), rough, metallic, coat,
                     choose(0., 0.65, kind == 9.), indirect, sun);
    if (maps.flight.immersion.x > 0.) {
        auto incident = exp(-float3(1.38, 0.72, 0.56) * max(0., mean_level(maps) - s.point.z));
        rgb = water_path_light(maps, rgb * incident, -v, d);
    }
    if (blended && clear) {
        auto film = fresnel(dot(v, n), float3(0.12)).x;
        auto glass = float4(rgb + maps.flight.ambient.rgb * float3(0.02, 0.06, 0.13),
                            min(0.85, film + 0.33 * length(rgb)));
        return aircraft_in_mist(maps, s.clip.xy, glass, -v, d);
    }
    return aircraft_in_mist(maps, s.clip.xy, float4(rgb, choose(1., opacity, blended)), -v, d);
}

inline float4 showcase(thread const Maps &maps, Surface s) {
    if (round(s.color.w) == 7.) {
        // Time-averaged coverage of three chords around each annulus.
        return float4(display(maps, s.color.rgb * 0.86).rgb, rotor_coverage(maps, length(s.local.xy)));
    }
    auto m = aircraft_coating(maps, s, false);
    auto n = m.n;
    auto v = m.v;
    auto base = m.base;
    auto kind = m.kind;
    auto soft = m.soft;
    auto metalness = m.metalness;
    auto opacity = m.opacity;
    auto clear = kind == 5.;
    auto optic = kind == 6.;
    auto prop = propeller(kind);
    auto smoke = kind == -1.;
    auto poly = kind == -2. || kind == -4.;
    auto r = reflect(-v, n);
    auto key = normalize(KEY);
    auto edge = normalize(float3(-0.74, 0.38, 0.49));
    auto warm = float3(1., 0.87, 0.73);
    auto cool = float3(0.64, 0.79, 1.);
    auto light = strip(r, key, soft) * warm + strip(r, edge, soft) * cool * 1.35 +
                 strip(r, normalize(float3(0.19, 0.97, 0.18)), soft) * float3(0.85, 0.93, 1.) * 0.68;
    auto grazing = pow(1. - saturate(dot(n, v)), 4.);
    auto lit = 1.;
    if (!prop && !clear) {
        auto local =
            transpose(float3x3(maps.flight.body[0].xyz, maps.flight.body[1].xyz, maps.flight.body[2].xyz)) *
            (s.point - maps.flight.body[3].xyz) * 1000.;
        lit = key_visibility(maps, local);
    }
    auto direct = saturate(dot(n, key)) * lit;
    auto diffuse =
        float3(0.31, 0.34, 0.41) + n.z * 0.16 + 0.71 * direct * warm + 0.61 * saturate(dot(n, edge)) * cool;
    auto env = float3(0.18, 0.23, 0.3) + 0.27 * smoothstep(-0.1, 0.6, r.z);
    auto side = strip(r, normalize(float3(0.99, -0.18, 0.04)), soft * 0.72);
    auto spec = (light + side * float3(0.79, 0.85, 0.97) * 0.72) / (1. + 8. * soft);
    auto rgb = base * diffuse + (0.18 + 0.53 * grazing) * spec + grazing * env * 0.53;
    if (metalness) {
        auto horizon = exp(-12. * abs(r.z + 0.15));
        rgb = base * (env + spec * 1.55 + 0.31 * diffuse + 0.22 * horizon) + grazing * (0.25 + spec) * 0.48;
    }
    if (prop || poly) {
        if (poly) {
            rgb = base * (0.25 + 0.53 * diffuse) + spec * 0.87 + grazing * float3(0.55, 0.69, 0.78);
        } else {
            rgb = base * (0.24 + 0.81 * diffuse) + spec * 0.43 + grazing * float3(0.68, 0.25, 0.26);
        }
    }
    if (smoke) {
        rgb += 0.08 * env + 0.09 * saturate(dot(-n, key)) * warm;
    }
    if (optic) {
        rgb = base + float3(0.1, 0.3, 0.6) * grazing + spec * 0.12;
    }
    if (clear) {
        auto coating = mix(float3(0.21, 0.65, 0.94), float3(0.62, 0.21, 0.85), saturate(0.55 + r.z));
        auto reflection = spec * 0.46 + env * 0.31 + coating * (0.13 + 0.51 * grazing);
        return float4(display(maps, reflection).rgb,
                      clamp(0.11 + 0.62 * grazing + 0.33 * length(spec), 0., 0.74));
    }
    rgb *= 0.66 + 0.34 * lit;
    return float4(display(maps, rgb).rgb, opacity);
}

inline float4 cast_sun(thread const Maps &maps, CraftVertex i) {
    if (i.swatch.w == 5. || i.swatch.w == 7.) {
        return float4(0., 0., -1., 1.);
    }
    auto p = i.position;
    if (abs(i.rotor.z) > 0.) {
        auto index = uint(abs(i.rotor.z)) - 1u;
        if (propeller(i.swatch.w)) {
            if (maps.flight.rpm[index] >= 2400.) {
                return float4(0., 0., -1., 1.);
            }
            p = float3(i.rotor.xy + (p.xy - i.rotor.xy) * maps.flight.prop.x, p.z);
        }
        auto angle = maps.flight.phase[index] * sign(i.rotor.z);
        auto axis = float2(cos(angle), sin(angle));
        p = float3(float2x2(axis, float2(-axis.y, axis.x)) * (p.xy - i.rotor.xy) + i.rotor.xy, p.z);
    }
    return float4(sun_space(maps, (maps.flight.body * float4(p * 0.001, 0.)).xyz), 1.);
}

} // namespace scene
