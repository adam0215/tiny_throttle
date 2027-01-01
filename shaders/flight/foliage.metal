namespace scene {

// Sample the light volume once per branch vertex. Leaves, needles and the
// wood beneath them now sit in the same shafts through a backlit grove.
inline float4 canopy_air(thread const Maps &maps, float3 ray, float d) {
    if (regional_scene(maps)) {
        auto clip = maps.flight.vp * float4(ray, 0.);
        auto uv = clip.xy / max(0.0001, clip.w) * float2(0.5, -0.5) + 0.5;
        return air_at(maps, uv, d);
    }
    auto fog = room_mist(maps, ray, d);
    return float4(airlight(maps, ray) * fog, 1. - fog);
}

// Keep in step with world.Spread.ranges. A leaf covering 22.5 px at the
// first handoff spans 14.06 px at the second. 720 / 14.0625 = 51.2.
inline float2 shoot_ranges(thread const Maps &maps, float3 q) {
    auto mid = max(min(q.x, q.y), min(max(q.x, q.y), q.z));
    auto axis = float3(maps.flight.vp[0].y, maps.flight.vp[1].y, maps.flight.vp[2].y);
    auto leaf = clamp(mid * (0.058 * 0.058), 0.026 * 0.026, 0.072 * 0.072);
    auto blades = leaf * (51.2 * 51.2);
    auto sprays = clamp(mid * 16., blades * (1.23 * 1.23), 16.5 * 16.5);
    return float2(blades, sprays) * dot(axis, axis) * choose(1., 9., maps.flight.selected.y != 0u);
}

inline Frond clipped_frond() {
    return Frond{float4(0., 0., -1., 1.),
                 float3(0.),
                 float3(0.),
                 float4(0.),
                 float2(0.),
                 0u,
                 0u,
                 float4(0.),
                 float4(0.)};
}

// Use the same irradiance, tint and transmission for a compacted shoot
// and its parent. A handoff must not brighten a tree along a flight line.
// One palette shift per instance, shared across every LOD of its foliage.
inline float3 cultivar(Instance i) {
    auto seed = unpack4x8unorm(i.stock).x;
    return i.color.rgb * mix(float3(0.939, 1.015, 1.073), float3(1.054, 0.972, 0.961), seed);
}

inline float3 new_growth(float tip) {
    return mix(float3(0.824, 0.891, 0.969), float3(1.095, 1.047, 0.928), tip);
}

inline float4 branch_irradiance(thread const Maps &maps, float3 p, float3 n, float3 ray, float tip) {
    auto sunward = saturate(dot(ray, maps.flight.sun.xyz));
    return float4(bounce(maps, p + n * 0.12, n), (0.52 + 0.64 * tip) * sunward * sunward * sunward);
}

// Only the distant level uses camera-facing quads. Quantise the building
// photograph in model space, but face the eye continuously through a roll.
inline Frond card(thread const Maps &maps, Instance i, float4x3 m) {
    auto size = float3(length(m[0]), length(m[1]), length(m[2]));
    auto delta = maps.flight.eye_showcase.xyz - m[3];
    auto view = normalize(delta);
    auto pole = dot(view.xy, view.xy) < 0.00001;
    auto right = normalize(choose(float3(-view.y, view.x, 0.), float3(1., 0., 0.), pole));
    auto up = cross(view, right);
    auto tile = uint(i.bevel.z);
    auto span = float2(length((right * m).xyz), length((up * m).xyz));
    auto normal = normalize(view + right * i.p.x + up * i.p.y);
    auto tint = linear_rgb(i.color.rgb);
    if (tile < 510u) {
        auto look = (view * m).xyz / size;
        auto elevated = look.z > 0.5;
        auto steps = choose(8u, 4u, elevated);
        auto turn = atan2(look.y, choose(look.x, 1., dot(look.xy, look.xy) < 0.00001)) / 6.2831853 + 1.;
        tile = uint(finish_tag(i)) + choose(0u, 8u, elevated) + uint(round(turn * float(steps))) % steps;
        span = float2(length(size));
        normal = normalize(view + float3(0., 0., 0.35));
        tint = float3(1.);
    }
    auto p = m[3] + right * (span.x * i.p.x) + up * (span.y * i.p.y);
    auto air = canopy_air(maps, -view, length(delta));
    auto ambient = float4(bounce(maps, m[3] + normal * 0.12, normal), 0.);
    return Frond{maps.flight.vp * float4(p, 1.),
                 p,
                 normal,
                 float4(tint, 1.),
                 i.bevel.xy,
                 16u + tile,
                 1u,
                 ambient,
                 air};
}

inline Frond branch(thread const Maps &maps, Instance i) {
    auto m = transform(maps, i);
    if (i.bevel.z >= 450.) {
        return card(maps, i, m);
    }
    auto p = m * float4(i.p, 1.);
    auto q = float3(dot(m[0], m[0]), dot(m[1], m[1]), dot(m[2], m[2]));
    auto tag = uint(i.bevel.z);
    auto span = float(tag >> 3u);
    // Clip only whole crowns. Pulling individual hidden vertices behind
    // the near plane stretches the triangle right across the screen.
    auto c = m[3] - maps.flight.eye_showcase.xyz;
    auto edge = shoot_ranges(maps, q).y;
    auto hidden = 0.585 * sqrt(edge) - 0.66 * sqrt(max(q.x, max(q.y, q.z)));
    if (hidden > 0. && dot(c, c) < hidden * hidden) {
        return clipped_frond();
    }
    auto coverage = 1.;
    if (span > 0.) {
        // The CPU retains the detailed profile up to the nearest point of
        // the AABB. Finish this fade at the centre, before that handoff.
        auto axis = float3(maps.flight.vp[0].y, maps.flight.vp[1].y, maps.flight.vp[2].y);
        auto middle = max(min(q.x, q.y), min(max(q.x, q.y), q.z));
        auto limit = middle * span * span * dot(axis, axis);
        coverage = 1. - smoothstep(limit * 0.419, limit * 0.981, dot(c, c));
        if (coverage == 0.) {
            return clipped_frond();
        }
    }
    auto layer = tag & 7u;
    auto anchored = p - maps.flight.eye_showcase.xyz;
    coverage *= smoothstep(0.343 * edge, 0.753 * edge, dot(anchored, anchored));
    auto weight = i.bevel.y * (1. - smoothstep(196., 1936., dot(anchored, anchored)));
    if (layer != 0u && weight > 0.) {
        auto air = breeze(maps, p.xy + p.z * float2(0.16, 0.07));
        auto span_m = min(1., sqrt(min(q.x, q.y)) * 0.37);
        auto flex = weight * span_m * choose(0.29, 0.17, layer == 6u);
        p += flex * float3(air - float2(0., 0.09), -0.29 * air.x);
        auto jet = rotor_jet(maps, p);
        if (jet.z > 0.) {
            auto load = jet.z * (1. - smoothstep(0.13, 0.71, length(jet.xy)));
            p += flex * load * float3(jet.xy * 1.7, -0.73);
        }
    }
    auto n = normalize(m * float4(i.normal / q, 0.));
    auto edit = maps.flight.finish.w >= 0. && maps.flight.selected.x == 18u;
    // A shoot shares its colour with the crown, with fresher growth at
    // its exposed ends. Measure in the unbent profile so this stays put
    // when the tips bend through sun and shade.
    auto tip = saturate(i.p.z + 0.5) * choose(0.4, 0.64 + 0.36 * i.bevel.y, layer != 0u);
    auto tint = choose(cultivar(i) * new_growth(tip), maps.flight.finish.rgb, edit) * (abs(i.bevel.w) - 2.);
    // Irradiance and atmospheric scattering vary across a bough, far more
    // slowly than the individual leaves or the sunlit gaps between them.
    auto delta = p - maps.flight.eye_showcase.xyz;
    auto ray = normalize(delta);
    auto ambient = branch_irradiance(maps, p, n, ray, tip);
    auto air = canopy_air(maps, ray, length(delta));
    return Frond{
        maps.flight.vp * float4(p, 1.), p,       n,  float4(pigment(tint), coverage), i.bevel.xy, layer,
        uint(i.bevel.w < 0.),           ambient, air};
}

inline float4 shade_branch(thread const Maps &maps, Frond s, float3 n, float3 base, float coverage) {
    auto p = s.point;
    auto sun = visibility(maps, p + n * 0.058);
    // Thin leaves also receive the sky on their reverse side. A small
    // diffuse floor keeps branches readable inside a backlit crown.
    auto gi = s.ambient.rgb + maps.flight.ambient.rgb * float3(0.047, 0.072, 0.092);
    auto light = dot(n, maps.flight.sun.xyz);
    auto wrap = saturate(light * 0.65 + 0.41);
    auto scatter = float3(1.41, 1.16, 0.57) * s.ambient.w * saturate(0.29 - light) + 0.104;
    // Distant photo cards have no individual leaf normals.
    auto blades = s.layer < 16u || s.layer == 23u;
    auto dew = blades ? plant_water(maps, n, 18u) : float2(0.);
    if (dew.x > 0.) base = wetted_albedo(base, dew.x);
    auto lit = base * (gi + maps.flight.key.rgb * (sun * (1.71 * wrap + scatter)));
    if (dew.y > 0.) {
        auto view = normalize(maps.flight.eye_showcase.xyz - p);
        lit = leaf_sheen(maps, lit, n, view, sun, dew.y);
    }
    if (choices(maps).y != 0u) {
        auto rough = surface_roughness(0.79, dew.y);
        return float4(inspect_surface(maps, p, base, n, rough, gi, sun, s.coarse != 0u).rgb, coverage);
    }
    return float4(lit * s.air.w + s.air.rgb, coverage);
}

inline float4 foliage(thread const Maps &maps, Frond s) {
    auto dx = dfdx(s.uv);
    auto dy = dfdy(s.uv);
    if (s.tint.a < 0.005) {
        return float4(0.);
    }
    auto n = normalize(s.normal);
    auto base = s.tint.rgb;
    auto coverage = s.tint.a;
    if (s.layer >= 16u) {
        auto footprint = max(abs(dx.x * dy.y - dx.y * dy.x), 0.4 * (dot(dx, dx) + dot(dy, dy)));
        auto scale =
            choose(32., 64., uint2(maps.decal_map.get_width(), maps.decal_map.get_height()).x == 1024u);
        auto level = clamp(0.5 * log2(max(1., footprint * scale * scale)), 0., 2.);
        auto texel = distance_map(maps, s.layer - 16u, s.uv, level);
        if (texel.a < 0.035) {
            return float4(0.);
        }
        auto rgb = saturate(texel.rgb / texel.a);
        base *= choose(linear_rgb(rgb), rgb, s.layer >= 526u);
        coverage = texel.a;
    } else if (s.layer != 0u) {
        // Premultiplied slope and exposure integrate to the mean of the
        // leaves inside this footprint. Alpha-to-coverage preserves depth
        // and subpixel openings without sorting overlapping branches.
        auto tap = maps.grain_maps.sample(linear_filter, s.uv, s.layer, gradient2d(dx, dy));
        if (tap.a < 0.019) {
            return float4(0.);
        }
        auto detail = tap.rgb / tap.a;
        auto slope = detail.xy * 2. - 1.;
        n = normalize(n + float3(slope, slope.y - slope.x) * 0.82);
        base *= detail.z * 1.72;
        coverage = saturate(tap.a * 1.21) * s.tint.a;
    }
    return shade_branch(maps, s, n, base, coverage);
}

// Individual terminal twigs and folded leaves. Distance is evaluated at
// each petiole so the near edge of a large tree opens before the far edge.
inline Frond sprig(thread const Maps &maps, Instance i) {
    auto m = transform(maps, i);
    auto anchor = m * float4(i.p, 1.);
    auto delta = anchor - maps.flight.eye_showcase.xyz;
    auto q = float3(dot(m[0], m[0]), dot(m[1], m[1]), dot(m[2], m[2]));
    auto range2 = dot(delta, delta) / shoot_ranges(maps, q);
    auto distance2 = range2.x;
    auto code = uint(i.bevel.w);
    auto joint = fract(i.bevel.w) * 256.;
    auto phase = floor(joint) / 256.;
    auto kind = code & 15u;
    auto cluster = code >= 32u;
    auto needle = kind == 7u || kind == 8u;
    auto flower = kind == 9u;
    auto coverage = 1. - smoothstep(0.317 + phase * 0.318, 0.642 + phase * 0.314, distance2);
    if (cluster) {
        auto open = smoothstep(0.258 + phase * 0.214, 0.613 + phase * 0.211, range2.x);
        coverage = open * (1. - smoothstep(0.385 + phase * 0.169, 0.754 + phase * 0.219, range2.y));
    }
    // Endpoints differ along a twig. Only a whole leaf or a whole
    // integrated spray can safely collapse to a degenerate triangle.
    if (kind != 0u && coverage == 0.) {
        return clipped_frond();
    }

    // One in three blades survives in the shorter index range. Trade
    // projected area between siblings before dropping the extra indices.
    auto thin = smoothstep(0.091 + phase * 0.086, 0.252 + phase * 0.112, distance2);
    auto secondary = code >= 16u && !cluster;
    if (secondary && thin == 1.) {
        return clipped_frond();
    }
    auto expand = choose(1. + thin * choose(1.22, 0.48, flower), 1. - thin, secondary);
    auto scale = choose(1., sqrt(expand), kind != 0u && !cluster);
    auto offset = m * float4(i.normal * scale, 0.);
    // One travelling gust per crown. Bend weights are interpolated on
    // the parent segment in the mesh builder. Rotor wash and flutter act
    // only on the flexible blade beyond that shared, moving attachment.
    auto bend = fract(joint);
    auto air = breeze(maps, m[3].xy + m[3].z * float2(0.16, 0.07)) - float2(0., 0.09);
    auto flex = min(0.231, sqrt(min(q.x, q.y)) * 0.094) * bend;
    auto p = anchor + offset + flex * float3(air, -0.29 * air.x);
    auto local = unpack4x8unorm(uint(i.bevel.z)).xyz * 2. - 1.;
    auto n = normalize(m * float4(local / q, 0.));
    if (kind != 0u && !cluster) {
        auto jet = rotor_jet(maps, anchor);
        auto load = jet.z * (1. - smoothstep(0.13, 0.71, length(jet.xy)));
        auto twist =
            sin(dot(anchor, float3(1.283, 2.073, -1.11)) + phase * 6.28 + maps.flight.location.y * 4.31);
        auto flutter = n * (twist * (0.059 + length(air) * 0.229 + load * 0.39));
        p += length(offset) * (flutter + load * float3(jet.xy * 1.44, -0.612));
    }

    auto uv = i.bevel.xy;
    auto layer = 11u;
    if (cluster) {
        // Four twig sections in one atlas, including two ages of broadleaf.
        auto broad = choose(0u, 3u, phase > 0.5);
        auto tile = choose(choose(broad, 1u, kind == 5u), 2u, needle);
        auto shift = float2(float(tile & 1u), float(tile >> 1u));
        uv = (uv * float2(0.5, 1.) + float2(0.5, 0.) + shift) * 0.5;
        layer = 23u;
    } else if (flower) {
        layer = 0u;
    } else if (kind != 0u) {
        // The narrow leaf maps are stored in pairs with a margin for
        // filtration. The serrated edge sits inside the folded geometry.
        auto second = kind == 4u || needle;
        auto x = choose(0.25, 0.75, second);
        auto sign = choose(-1., 1., phase > 0.5);
        uv = float2(x, 5. / 256.) + uv * float2(sign * 49. / 256., 246. / 256.);
        layer = choose(24u, 25u, kind == 3u || needle);
    }

    auto shoot = saturate(0.48 + i.p.z);
    auto edit = maps.flight.finish.w >= 0. && maps.flight.selected.x == 18u;
    auto paint = choose(cultivar(i), maps.flight.finish.rgb, edit);
    auto bark = float3(0.441, 0.349, 0.246) * (0.831 + 0.387 * bend);
    auto age = mix(float3(0.946, 0.867, 0.731), float3(1.048, 1.107, 1.04), phase);
    auto exposure = 0.799 + 0.274 * bend;
    auto growth = choose(new_growth(shoot) * age * exposure, float3(0.897 + 0.168 * phase), flower);
    auto tint = choose(bark, paint * growth, kind != 0u);
    auto outward = anchor - m[3];
    float4 ambient = {};
    auto haze = float4(0., 0., 0., 1.);
    if (cluster) {
        // A whole shoot follows the crown's light field. Facing all
        // its blades toward the eye would flip the key light on a roll.
        n = normalize(n * 0.49 + normalize(outward + offset + float3(0., 0., 0.008)));
        auto eye = p - maps.flight.eye_showcase.xyz;
        auto ray = normalize(eye);
        ambient = branch_irradiance(maps, p, n, ray, shoot);
        haze = canopy_air(maps, ray, length(eye));
    } else {
        auto sky = normalize(n * 0.52 + float3(0., 0., 0.63) + outward * 0.38);
        auto open = saturate(0.35 + 0.541 * bend + 0.293 * shoot);
        ambient = float4(maps.flight.ambient.rgb *
                             (hemisphere_light(maps, sky) * open + float3(0.112, 0.137, 0.144)),
                         open);
    }
    return Frond{maps.flight.vp * float4(p, 1.),
                 p,
                 n,
                 float4(pigment(tint), coverage),
                 uv,
                 layer,
                 uint(thin > 0.5),
                 ambient,
                 haze};
}

inline float4 leaf(thread const Maps &maps, Frond s) {
    auto p = s.point;
    auto dx = dfdx(s.uv);
    auto dy = dfdy(s.uv);
    if (s.tint.a < 0.005) {
        return float4(0.);
    }
    auto tap = float4(0.5, 0.5, 0.65, 1.);
    if (s.layer != 0u) {
        tap = maps.grain_maps.sample(linear_filter, s.uv, s.layer, gradient2d(dx, dy));
    }
    auto wood = s.layer == 11u;
    auto coverage = s.tint.a * choose(saturate(tap.a * 1.184), 1., wood);
    if (coverage < 0.035) {
        return float4(0.);
    }
    auto detail = tap.rgb / choose(max(tap.a, 0.015), 1., wood);

    auto n = normalize(s.normal);
    auto slope = detail.xy * 2. - 1.;
    if (s.layer == 23u) {
        n = normalize(n + float3(slope, slope.y - slope.x) * 0.82);
        return shade_branch(maps, s, n, s.tint.rgb * (detail.z * 1.72), coverage);
    }
    auto view = normalize(maps.flight.eye_showcase.xyz - p);
    n = choose(-n, n, dot(n, view) > 0.);
    n = normalize(n + float3(slope, slope.y - slope.x) * 0.594);
    auto exposure = choose(1.52, 1.263, wood);
    auto base = s.tint.rgb * (detail.z * exposure);
    if (s.layer == 0u) {
        auto vein = 1. - smoothstep(0.008, 0.094, abs(s.uv.x));
        auto petal = base * (0.804 + s.uv.y * 0.277 + vein * 0.166);
        base = mix(float3(0.941, 0.553, 0.104), petal, smoothstep(0.026, 0.259, s.uv.y));
    }
    auto dew = plant_water(maps, n, choose(18u, 13u, wood));
    if (dew.x > 0.) base = wetted_albedo(base, dew.x);
    auto sun = visibility(maps, p + n * 0.037);
    auto light = dot(n, maps.flight.sun.xyz);
    auto direct = base * (1.72 * saturate(light * 0.71 + 0.286) * sun);
    if (!wood) {
        auto forward = saturate(-dot(view, maps.flight.sun.xyz));
        auto through = saturate(0.41 - light * 0.78) * (0.219 + 1.013 * forward * forward * forward);
        auto wrap = saturate(light * 0.697 + 0.383);
        auto wax = saturate(dot(n, normalize(view + maps.flight.sun.xyz)));
        auto gloss = 0.034 * pow(wax, 23.) * sun * (1. - dew.y);
        auto rim = 1. - saturate(dot(view, n));
        auto thin = s.ambient.w * (0.053 + 0.193 * rim * rim);
        // Diffuse transmission remains visible under the opaque shadow
        // caster. The warmer direct component follows the resolved sun.
        auto light = float3(1.638 * wrap + 0.104) + float3(1.284, 1.119, 0.543) * through;
        direct = base * (light * sun + float3(1.053, 1., 0.417) * thin) + gloss;
    }
    auto lit = base * s.ambient.rgb + maps.flight.key.rgb * direct;
    if (dew.y > 0.) lit = leaf_sheen(maps, lit, n, view, sun, dew.y);
    if (choices(maps).y != 0u) {
        auto rough = surface_roughness(0.71, dew.y);
        return float4(inspect_surface(maps, p, base, n, rough, s.ambient.rgb, sun, s.coarse != 0u).rgb, coverage);
    }
    return float4(lit * s.air.w + s.air.rgb, coverage);
}

} // namespace scene
