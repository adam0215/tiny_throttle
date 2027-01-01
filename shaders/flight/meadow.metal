namespace scene {

// Staggered sword leaves curl out from a common rhizome. The flower
// spike grows on the stiffest stem, sharing its wind phase all the way
// from the waterline to the tip of the velvety brown cylinder.
inline Sward reed(thread const Maps &maps, Planting i, uint v) {
    auto root = float3(i.bed.xy, i.height.x);
    auto gap = root - maps.flight.eye_showcase.xyz;
    auto lens = float3(maps.flight.vp[0].y, maps.flight.vp[1].y, maps.flight.vp[2].y);
    auto d2 = dot(gap, gap) / max(0.012, dot(lens, lens) * choose(1., 9., maps.flight.selected.y != 0u));
    auto fade = 1. - smoothstep(20. * 20., 38. * 38., d2);
    auto jet = rotor_jet(maps, root);
    auto wash = jet.z * (1. - smoothstep(0.13, 0.82, length(jet.xy))) * jet.xy;
    auto wind = breeze(maps, root.xy) * 0.66 + wash;
    auto axis = i.height.yzw;
    auto h = length(axis);
    auto leaf = v >> 3u;
    auto seed = unpack4x8unorm((i.bits.x + leaf * 0x85ebca77u) * 0x7feb352du);
    auto yaw = seed.w * 0.43 + float(leaf) * 2.39996 + float(i.bits.x & 255u) * 0.02454;
    auto radial = float2(cos(yaw), sin(yaw));
    auto p = root;
    auto dye = i.tint.rgb;
    auto uv = float2(0.);
    if (leaf < 11u) {
        auto t = float((v >> 1u) & 3u) / 3.;
        auto edge = float(v & 1u) * 2. - 1.;
        auto age = float(leaf) * 0.1;
        auto spread = (0.057 + age * 0.369) * (0.65 + 0.56 * seed.y);
        auto sweep = t * (0.39 + 0.61 * t);
        auto width = (0.011 + 0.014 * seed.x) * (1. - 0.93 * t * t * t);
        auto side = float2(-radial.y, radial.x) + radial * ((seed.z - 0.5) * t * 2.7);
        auto bend = radial * spread * (0.147 + sweep) + wind * t * t;
        auto droop = t * t * t * (0.45 * age + 0.12 * seed.z);
        p += axis * (t * (1.12 - 0.26 * seed.y) - droop) + float3(bend * h + edge * width * side, -0.047);
        dye *= mix(float3(0.73, 0.76, 0.84), float3(1.19, 1.15, 0.97), t) * (0.79 + 0.34 * seed.x);
        uv = float2(edge, t);
    } else {
        if ((i.bits.y >> 16u) == 0u) {
            return Sward{float4(0., 0., -1., 1.), p, uv, float4(0.), RUSH};
        }
        auto ring = (v - 88u) / 5u;
        auto side = float((v - 88u) % 5u) * 1.256637;
        auto z = array<float, 6>{-0.02, h + 0.137, h + 0.156, h + 0.315, h + 0.337, h + 0.382}[ring];
        auto r = array<float, 6>{0.009, 0.006, 0.023, 0.019, 0.004, 0.001}[ring];
        auto t = z / (h + 0.382);
        p += axis * (z / h) + float3(r * float2(cos(side), sin(side)) + wind * t * t * 0.32 * h, 0.);
        dye = mix(dye, float3(0.371, 0.194, 0.084), smoothstep(h + 0.136, h + 0.156, z));
        uv = float2(side, t);
    }
    return Sward{maps.flight.vp * float4(p, 1.), p, uv, float4(dye * dye, fade), RUSH};
}

// Identical diagonal to flight.Field.sample and terrain_patch in engine/world/land.blood.
inline float3 planted(Planting i, float2 uv) {
    auto h = i.height;
    auto rise = choose(float2(h.w - h.z, h.z - h.x), float2(h.y - h.x, h.w - h.y), uv.x >= uv.y);
    return float3(i.bed.xy + uv * i.bed.z, h.x + dot(uv, rise));
}

// Fixed in metres, so the two neighbours on a field margin converge on the
// same height and species mix. Preserve a narrow worn groove down the centre.
inline float crop(Planting i, float2 uv) {
    auto g = float4((uint4(i.bits.y) >> uint4(16u, 20u, 24u, 28u)) & uint4(15u)) * (1. / 15.);
    auto edge = mix(mix(g.x, g.y, uv.x), mix(g.z, g.w, uv.x), uv.y);
    auto d = abs(2. * uv - 1.);
    return mix(edge, i.tint.a, 1. - max(d.x, d.y));
}

// wheel_phase() stores a turn at the cell centre and its change per metre.
// The same 1.82 m axle and 38 cm tyre also cut the distant grain surface.
inline float unpressed(Planting i, float2 offset) {
    auto b = i.bits.x;
    auto slope = (float2(uint2(b >> 8u, b >> 14u) & uint2(63u)) - 32.) * (1. / 448.);
    auto u = float(b & 255u) * (1. / 255.) + dot(slope, (offset - 0.5) * i.bed.z);
    auto wheel = abs(abs(fract(u + 0.5) - 0.5) * 15.86 - 0.91);
    return smoothstep(0.19, 0.66, wheel);
}

// A 64-vertex stalk is only submitted in the nearest grain patches. Use
// the same flexed centre line for the stem, the flag leaves and the husks.
inline float3 culm(float t, float3 sway) {
    auto a = min(2., floor(t * 3.));
    auto arc = mix(a * a, (a + 1.) * (a + 1.), t * 3. - a) / 9.;
    return float3(sway.xy * mix(t, arc, 0.64), sway.z * t);
}

inline Sward stalk(thread const Maps &maps, uint v, float3 root, float3 sway, float2 side, float4 age,
                   float fade) {
    auto edge = float(v & 1u) * 2. - 1.;
    auto tangent = float2(-side.y, side.x);
    auto u = side;
    auto span = 0.;
    auto h = 0.;
    auto tip = float3(0.);
    auto pigment = float3(0.18, 0.128, 0.034);
    if (v < 8u) {
        h = float(v >> 1u) / 3.;
        span = 0.0032 - h * 0.0021;
        u = side + tangent * (h - 0.5);
        pigment *= 0.33 + 1.39 * h;
    } else if (v < 16u) {
        // Opposed leaves turn from a narrow sheath into an arched blade.
        auto upper = v >= 12u;
        h = choose(1. / 3., 2. / 3., upper);
        auto length = choose(0.22, 0.149, upper) * (0.58 + 0.38 * age.w);
        auto across = tangent * choose(-1., 1., upper);
        auto k = v & 3u;
        if (k != 0u) {
            auto end = k == 3u;
            tip = length * float3(across * choose(0.37, 1., end), choose(0.68, 0.54, end));
            span = choose(0.011, 0., end);
        }
        pigment = mix(float3(0.087, 0.097, 0.015), float3(0.263, 0.196, 0.04), age.z);
    } else {
        auto spike = (v - 16u) / 6u;
        auto k = (v - 16u) % 6u;
        auto turn = fract(age.x * 0.714 + float(spike) * 0.382);
        auto angle = 6.283185 * turn;
        auto out = float2(cos(angle), sin(angle));
        u = float2(-out.y, out.x) + 0.41 * out;
        auto tier = float(spike) / 7.;
        h = 0.728 + 0.263 * tier;
        auto arm = (0.039 - 0.024 * tier) * (0.67 + turn * 0.67);
        auto neck = float3(out * (arm * 0.83), arm * 0.86);
        auto end = neck + float3(out * (0.012 + 0.009 * turn), -0.026);
        if (k == 1u || k == 2u) {
            tip = neck;
            span = 0.00155;
        } else if (k > 2u) {
            tip = mix(neck, end, choose(0.45, 1., k == 5u));
            span = choose(0.0056, 0., k == 5u);
        }
        pigment = float3(0.452, 0.324, 0.096) * (0.70 + 0.36 * turn + 0.088 * edge);
    }
    auto p = root + culm(h, sway) + tip + float3(u * span * edge, 0.);
    auto value = pigment * (0.816 + 0.27 * age.w);
    return Sward{maps.flight.vp * float4(p, 1.), p, float2(edge, h), float4(value, fade), HUSK};
}

inline Sward meadow(thread const Maps &maps, Planting i, uint v) {
    if (v >= REED_BASE) {
        return reed(maps, i, v - REED_BASE);
    }
    auto empty = Sward{float4(0., 0., -1., 1.), float3(0.), float2(0.), float4(0.), 0u};
    auto authored = i.bed.z < 0.;
    auto pebble = v < PEBBLE_VERTICES;
    // If neither the centre nor any corner supports a shoot, skip
    // interpolation, wind and rotor work for the whole bed.
    if (!pebble && i.tint.a < 0.082 && (i.bits.y >> 16u) == 0u) {
        return empty;
    }
    auto individual = v >= STALK_BASE;
    auto stalk_vertex = max(v, STALK_BASE) - STALK_BASE;
    auto group = choose(choose((max(v, PEBBLE_VERTICES) - PEBBLE_VERTICES) >> 2u, 8u, pebble), 32u + (stalk_vertex >> 6u), individual);
    auto fine = group >= 8u;
    auto slot = (group * 13u + (i.bits.x >> 24u)) & 15u;
    if ((i.bits.y & (1u << slot)) == 0u) {
        return empty;
    }
    auto h = i.bits.x ^ (slot * 0x85ebca77u) ^ ((group >> 4u) * 0x9e3779b9u);
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    auto r = unpack4x8unorm(h ^ (h >> 16u));
    auto age = unpack4x8unorm(h * 0x45d9f3bu);
    auto offset = (float2(uint2(slot & 3u, slot >> 2u)) + 0.047 + r.xy * 0.906) * 0.25;
    auto stage = choose(0u, (i.bits.x >> 20u) & 15u, !authored && place_id(maps) == 2.);
    auto forest = stage == 8u;
    auto crop_bed = stage > 0u && !forest;
    if (individual && !crop_bed) {
        return empty;
    }
    auto standing = choose(1., unpressed(i, offset), crop_bed);
    auto cover = crop(i, offset) * (0.31 + 0.69 * standing);
    if (!authored && !pebble && (cover <= 0.082 || r.w > smoothstep(0.082, 0.769, cover))) {
        return empty;
    }
    if (pebble && r.x > 0.827 - 0.61 * cover) {
        return empty;
    }
    auto root = choose(planted(i, offset), float3(i.bed.xy, i.height.x), authored);
    if ((i.bits.x & 0x80000000u) != 0u && root.z < mean_level(maps) + 0.055) {
        return empty;
    }
    auto here = root - maps.flight.eye_showcase.xyz;
    auto y = float3(maps.flight.vp[0].y, maps.flight.vp[1].y, maps.flight.vp[2].y);
    auto projected = dot(here, here) / max(dot(y, y) * choose(1., 9., maps.flight.selected.y != 0u), 0.012);
    auto reach_m = choose(39., 79., crop_bed);
    auto limit = choose(reach_m, choose(15.6, 12.7, group >= 16u), fine);
    auto extent = choose(limit, 4.52, individual) * (0.778 + 0.222 * r.z);
    auto fade = 1. - smoothstep(extent * extent * 0.373, extent * extent, projected);
    if (fade == 0.) {
        return empty;
    }

    if (pebble) {
        // Two irregular hexagons and an offset cap. Seat each vertex on the
        // actual triangle beneath it, including across a cell diagonal.
        auto side = v % 6u;
        auto angle = 6.283185 * age.y + 1.047198 * float(side);
        auto radial = float2(cos(angle), sin(angle));
        auto crown = (age.zw - 0.5) * 0.31;
        auto base = radial * (0.86 + 0.13 * cos(angle * 3. + age.z));
        auto ring = choose(base, 0.73 * base + 0.66 * crown, v >= 6u);
        auto uv = choose(ring, crown, v == 12u);
        auto width = (0.023 + 0.054 * r.y) * fade;
        auto footprint = uv * float2(width, width * (0.56 + 0.49 * r.z));
        auto p = planted(i, offset + footprint / i.bed.z);
        auto height = width * (0.43 + 0.45 * r.w);
        p.z += choose(-0.009, height * choose(0.71, 1., v == 12u), v >= 6u);
        auto rock = mix(float3(0.085, 0.073, 0.066), float3(0.317, 0.292, 0.246), age.x);
        return Sward{maps.flight.vp * float4(p, 1.), p, uv, float4(rock, 1.), 0u};
    }

    auto uv = float2(float(((v + 1u) >> 1u) & 1u), float((v >> 1u) & 1u));
    auto grain = choose(float(stage) * (1. / 7.) * standing, 0., forest);
    auto oats = grain > 0. && age.w < 0.39 + 0.586 * grain;
    if (individual && (!oats || grain < 0.26)) {
        return empty;
    }
    auto panicle = !forest && age.x < cover * mix(0.15, 0.55, smoothstep(0.02, 0.146, i.tint.r - i.tint.g));
    auto herb = age.x > 0.817 + 0.047 * cover;
    auto fern = forest && r.z < 0.366;
    // Flowering patches follow the moist field edges, away from stubble
    // and the heavily shaded forest interior. Reuse an existing tuft.
    auto tuft =
        0.971 + 0.224 * sin(dot(root.xy, float2(0.722, 0.983)) + sin(root.y * 1.871 - root.x * 1.172));
    auto stand = sin(dot(root.xy, float2(0.486, -0.294)) + 0.82 * tuft);
    auto flower = place_id(maps) == 2. && stage == 0u && !authored && cover > 0.40 && stand > 0.29 &&
                  age.z + 0.144 * stand > 0.975;
    auto layer = choose(7u, 12u, panicle);
    if (herb) {
        layer = 13u;
    }
    if (oats) {
        layer = 20u;
    }
    if (fern) {
        layer = 21u;
    }
    if (flower) {
        layer = 22u;
    }
    auto direction = age.y * 6.283185;
    auto side = float2(cos(direction), sin(direction));
    auto density = cover * (0.62 + 0.38 * cover);
    auto pitch = clamp(i.bed.z * 0.5, 0.631, 1.);
    auto spread = choose(pitch * (0.321 + 0.389 * cover + 0.214 * r.z + 0.123 * grain), -i.bed.z, authored);
    auto stature = choose(choose(1., 1.387, panicle), 0.652, herb);
    auto blades = min(0.693, (0.078 + 0.373 * density) * (0.57 + age.z * 0.719) * stature * tuft);
    auto oat_height = (0.504 + 0.168 * age.z + 0.178 * tuft + 0.136 * stand) * grain;
    auto height = max(blades, oat_height);
    auto coast = place_id(maps) == 1. || place_id(maps) == 3.;
    if (coast && !authored) { height *= 0.68 + 0.19 * cover; }
    if (fern) {
        height = 0.411 + 0.264 * age.w;
    }
    if (flower) {
        height = 0.414 + 0.317 * age.w;
    }
    auto lean = choose(1., 0.43, flower || oats);
    auto growth = choose(float3(side.yx * float2(-1., 1.) * (r.w - 0.5) * (height * lean), height),
                         i.height.yzw, authored);
    auto air = breeze(maps, root.xy);
    auto wind = air * growth.z * (1. + 0.46 * grain);
    auto sway = growth + float3(wind, 0.);
    auto jet = rotor_jet(maps, root);
    if (jet.z > 0.) {
        auto r = length(jet.xy);
        auto load = jet.z * (1. - smoothstep(0.13, 0.71, r));
        // Bend the blade around its root without stretching it.
        auto bend = float3(jet.xy / max(0.14, r), -0.37);
        auto flex = sway + growth.z * load * bend;
        sway = flex * sqrt(dot(sway, sway) / max(1.e-8, dot(flex, flex)));
    }
    if (individual) {
        return stalk(maps, stalk_vertex & 63u, root, sway * (1.025 + age.x * 0.107), side, age, fade);
    }
    auto flare = mix(0.748, 1.181, uv.y);
    auto tilt = (uv.x - 0.5) * (r.x - 0.5) * height * uv.y * (0.977 - 0.59 * grain);
    // Seat both ends of each clump on the heightfield. A horizontal lower
    // edge can float well above a bank even when the centre is grounded.
    // Thin the population, not the height of every plant. Retain the
    // silhouette and the parallax of seed heads until the final sample.
    auto widen = choose(0.18, 0., fine) * smoothstep(42., 221., projected);
    auto width = choose(fade, (0.84 + 0.16 * fade) * (1. + widen), crop_bed);
    auto reach = side * spread * (uv.x - 0.5) * width;
    auto seat = root;
    if (!authored) {
        seat.z = planted(i, offset + reach * (0.748 / i.bed.z)).z;
    }
    auto scale = choose(fade, 1., crop_bed);
    auto p = seat + float3(reach * flare, tilt * scale) + sway * (scale * uv.y) - float3(0., 0., 0.023);
    auto wheat = float3(0.756, 0.642, 0.329);
    auto green = i.tint.rgb * choose(float3(1.), float3(0.719, 0.912, 0.758), herb);
    // Ripe seed heads form patches with the underlying turf. Shade the
    // blade bases towards the soil instead of cutting green cards into it.
    auto ripe = saturate(0.39 + 0.81 * (tuft - 0.8) + 0.39 * (age.w - 0.5));
    auto sheath = mix(green * float3(0.994, 0.875, 0.824), green, uv.y);
    auto tint =
        mix(sheath, wheat, choose(age.w * 0.055 + ripe * uv.y * 0.22, 0.14 + ripe * 0.8 * uv.y, panicle));
    if (coast) {
        // Salt wind dries the tips first. Keep basal leaves green in deep soil.
        auto dry = smoothstep(0.17, 0.91, 0.41 + 0.33 * stand + 0.39 * (1. - cover) + i.tint.r - i.tint.g);
        tint = mix(tint, float3(0.824, 0.712, 0.458), dry * uv.y * (0.43 + 0.52 * age.w));
    }
    // Broad bands of bent stems catch the sun together. Smaller variations
    // stay attached to each tuft even through a bank or a rewind.
    auto amber = mix(float3(0.548, 0.504, 0.227), float3(0.776, 0.621, 0.312), 0.5 + 0.43 * stand);
    auto ears = mix(float3(0.311, 0.259, 0.128), amber, uv.y);
    auto plant = choose(mix(tint, ears, grain), float3(0.347, 0.487, 0.164), fern);
    auto foliage = choose(plant, float3(0.445, 0.531, 0.223), flower);
    auto sheen = 1. + uv.y * dot(air, maps.flight.sun.xy) * (0.492 + 0.667 * grain);
    auto light = mix(0.26 + 0.823 * uv.y, 0.119 + 0.75 * uv.y, grain) *
                 (1. + 0.038 * grain * smoothstep(43., 156., projected));
    auto wax = mix(float3(0.78, 0.95, 1.18), float3(1.08, 0.96, 0.88), age.z);
    auto colour = foliage * foliage * light * (0.697 + 0.364 * age.z) * sheen * mix(wax, float3(1.), grain);
    auto leaf = float2(choose(uv.x, 1. - uv.x, r.x > 0.5), uv.y);
    return Sward{maps.flight.vp * float4(p, 1.), p, leaf, float4(colour, choose(1., fade, crop_bed)), layer};
}

inline float4 grass(thread const Maps &maps, Sward s) {
    auto dx = dfdx(s.uv);
    auto dy = dfdy(s.uv);
    auto flat = cross(dfdy(s.world), dfdx(s.world));
    auto n = float3(0., 0., 1.);
    auto alpha = 1.;
    auto tint = s.colour.rgb;
    auto rock_rough = 0.73;
    if (s.layer == HUSK || s.layer == RUSH) {
        auto up = flat * choose(-1., 1., flat.z >= 0.);
        n = normalize(up + float3(0., 0., length(up) * 0.54));
    } else if (s.layer == 0u) {
        auto face = normalize(flat * choose(-1., 1., flat.z >= 0.));
        auto rim = dot(s.uv, s.uv);
        // Rolled shingle is rounded above the soil and darker at its
        // embedded foot. Blend the facets into the rounded crown.
        n = normalize(float3(s.uv, 0.82 - rim * 0.59) + face * 0.38);
        tint *= 1. - 0.57 * smoothstep(0.052, 1.08, rim);
        auto size = pixel_span(dfdx(s.world), dfdy(s.world));
        auto close = 1. - smoothstep(0.0025, 0.012, size);
        if (close > 0.) {
            auto mineral = crystals(maps, s.world.xy, dfdx(s.world.xy), dfdy(s.world.xy));
            rock_rough = mix(rock_rough, mineral.z, close);
            tint *= 1. + close * (mineral.w - 0.5) * 1.48;
            n = normalize(n + float3(mineral.x, -mineral.y, 0.) * (0.62 * close));
        }
    } else {
        // Cover the diagonal of the projected pixel. A stalk frequently
        // spans a single sample while the drone banks over a field.
        auto cut = maps.grain_maps.sample(linear_filter, s.uv, s.layer, gradient2d(dx * 1.414, dy * 1.414));
        if (cut.a < 0.019) {
            return float4(0.);
        }
        auto leaf = cut.rgb / cut.a;
        // Hide the straight bottom and cropped sides of each tuft. The
        // coverage resolve blends the roots into the scanned turf.
        auto margin = min(s.uv.x, 1. - s.uv.x);
        auto root = smoothstep(0., 0.24, s.uv.y);
        alpha = saturate(cut.a * 1.49) * smoothstep(0., 0.12, margin) * (0.14 + 0.86 * root);
        if (s.layer == 20u) {
            // Inside a stand, the real culms pass on either side of the
            // lens. Thin only the supporting clump at arm's length so its
            // enlarged texels cannot hide an entire row on a low pass.
            auto gap = s.world - maps.flight.eye_showcase.xyz;
            alpha *= smoothstep(0.033, 0.327, dot(gap, gap));
        }
        n = normalize(float3(leaf.xy * 2. - 1., 0.817));
        tint *= leaf.z * 1.664;
        if (s.layer == 22u) {
            auto petals = smoothstep(0.62, 0.826, leaf.z);
            tint = mix(tint, float3(0.694, 0.663, 0.482) * leaf.z, petals);
        }
    }
    auto sky = maps.flight.ambient.rgb * float3(0.363, 0.434, 0.478) + electric(maps, s.world);
    auto sun = visibility(maps, s.world + float3(0., 0., 0.046));
    auto light = saturate(dot(n, maps.flight.sun.xyz) * 0.798 + 0.175);
    // Backlit grass transmits more light near the thin blade tips.
    auto delta = s.world - maps.flight.eye_showcase.xyz;
    auto span = length(delta);
    auto ray = delta / max(span, 1e-8);
    auto forward = saturate(dot(ray, maps.flight.sun.xyz));
    auto scatter = choose(forward * forward * s.uv.y, 0., s.layer == 0u);
    auto wet_blade = s.layer == 0u ? float2(0.) : plant_water(maps, n, 23u);
    if (wet_blade.x > 0.) tint = wetted_albedo(tint, wet_blade.x);
    auto lit = tint * (sky + maps.flight.key.rgb * sun * (1.84 * light + float3(0.86, 0.69, 0.33) * scatter));
    if (s.layer == 0u) {
        // The glint on wet shingle shares the same GGX term as the rock.
        auto rain = saturate(weather_wetness(maps)) * saturate(0.33 + 0.61 * n.z);
        auto wet = max(1. - smoothstep(0.027, 0.27, s.world.z - mean_level(maps)), rain);
        auto rough = mix(clamp(rock_rough, 0.49, 0.91), 0.25, wet);
        auto l = maps.flight.sun.xyz;
        auto h = normalize(l - ray);
        auto nl = saturate(dot(n, l));
        auto gloss = specular(n, h, saturate(dot(n, h)), max(0.025, -dot(n, ray)), nl, rough * rough, 0.);
        auto f = fresnel(-dot(ray, h), float3(mix(0.04, WATER_F0, rain)));
        lit = lit * (1. - wet * 0.32) + maps.flight.key.rgb * (sun * nl * 1.72 * gloss) * f;
    } else if (wet_blade.y > 0.) {
        lit = leaf_sheen(maps, lit, n, -ray, sun, wet_blade.y);
    }
    // Let the same light shafts cross grass, trunks and the ground.
    auto air = air_at(maps, s.clip.xy * maps.flight.atmosphere.xy, span);
    return float4(lit * air.a + air.rgb, alpha * s.colour.a);
}

} // namespace scene
