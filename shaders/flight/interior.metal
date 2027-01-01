namespace scene {

// Planed and oiled wood. There is one flat, uninterrupted flight surface
// below the furniture. Solve the parquet directly in metres on its top.
inline float2 parquet_axis(float2 v) {
    return float2(v.x + v.y, v.x - v.y) * 0.70710678;
}

inline float4 parquet(thread const Maps &maps, float2 p, float2 dx, float2 dy) {
    // At 45° a 420 × 70 mm stave covers six adjacent grid squares.
    // The following six in the same diagonal run the other way.
    auto width = 0.07;
    auto q = parquet_axis(p) / width;
    auto cell = floor(q);
    auto sum = cell.x + cell.y;
    auto run = sum - 12. * floor(sum / 12.);
    auto across = run >= 6.;
    auto start = cell - choose(float2(run, 0.), float2(0., run - 6.), across);
    auto local = q - start;
    auto st = choose(local, local.yx, across) * width;
    auto x = parquet_axis(dx);
    auto y = parquet_axis(dy);
    auto u = choose(x, x.yx, across);
    auto v = choose(y, y.yx, across);
    auto aa = max(float2(0.00005), abs(u) + abs(v));
    auto offset = hash(start);
    auto pitch = float2(1. / 1.04, 1. / 0.58);
    auto uv = st * pitch + float2(offset, fract(offset * 7.9));
    auto oak = sample_scan(maps, 12u, uv.yx, (u * pitch).yx, (v * pitch).yx);
    // Filter the shallow round-over and hairline joint separately so seams
    // narrower than a pixel retain the weight of the visible wood.
    auto size = float2(0.42, width);
    auto edge = min(st, size - st);
    auto joint = saturate((0.00043 - edge) / aa + 0.5) * min(float2(1.), 0.00086 / aa);
    auto lip = saturate((0.0016 - edge) / aa + 0.5) * min(float2(1.), 0.0032 / aa);
    auto groove = max(joint.x, joint.y);
    auto slope = oak.slope.yx * float2(-0.33, 0.33) + 0.16 * lip * sign(st - 0.5 * size);
    auto world = parquet_axis(choose(slope, slope.yx, across));
    auto grain = (offset - 0.5) * 0.186 + (oak.tint.g - 1.) * 0.91 + choose(-0.025, 0.025, across);
    auto contrast = 1. - smoothstep(0.019, 0.080, max(aa.x, aa.y));
    return float4(world, 0.372 + (oak.rough - 0.53) * 0.72 + groove * 0.18, grain * contrast - groove * 0.45);
}

// The dry ground-light binding stores one channel per support plane.
// Only the supporting surface receives that shade, never the objects on it.
inline float furniture_shadow(thread const Maps &maps, float3 p, float3 n) {
    if (n.z < 0.92) {
        return 1.;
    }
    auto gap = abs(float4(p.z) - float4(0., 0.75, 0.925, 0.18));
    auto weight = 1. - smoothstep(float4(0.001), float4(0.005), gap);
    if (all(weight == float4(0.))) {
        return 1.;
    }
    auto contact = maps.ground_light.sample(linear_filter, p.xy / 10. + 0.5, level(0.));
    return 1. - dot(1. - contact, weight);
}

// Projected solid angle of an opening. A disk with the same clear area
// limits the estimate close to the window. Sizes follow engine/world/kitchen_room.blood.
inline float aperture(float3 d, float3 n, float depth, float radius2) {
    auto d2 = dot(d, d);
    return radius2 * max(depth, 0.) * max(dot(d, n), 0.) / max(0.001, d2 * (d2 + radius2));
}

// Down-facing task lights under the two runs of wall cabinets and the
// extractor. Keep their short throw local to the counter and splashback.
inline float down_light(float3 d, float3 n) {
    auto range2 = dot(d, d) + 0.042;
    return max(d.z, 0.) * max(dot(d, n), 0.) / (range2 * range2);
}

// Match the ceramic shades in engine/world/kitchen_furniture.blood. The table lamp is larger
// than the pair over the island. The shade confines each pool of light.
inline float pendant_light(float3 p, float3 n) {
    if (p.z <= 0. || p.z > 1.883) {
        return 0.;
    }
    auto pair = down_light(float3(2.262, 0.08, 1.883) - p, n) + down_light(float3(0.938, 0.08, 1.883) - p, n);
    auto table = down_light(float3(-2.51, 0.08, 1.796) - p, n);
    return (0.19 * pair + 0.29 * table) * smoothstep(0., 0.74, p.z);
}

inline float3 counter_lamps(float3 p, float3 n) {
    if (p.y < 2.55 || p.z > 1.62 || p.x < 0.90 || p.x > 4.35 || p.z < 0.90) {
        return float3(0.);
    }
    auto rim = smoothstep(2.55, 2.7, p.y) * smoothstep(0.90, 0.925, p.z);
    auto strips = down_light(float3(clamp(p.x, 0.94, 1.55), 3.004, 1.446) - p, n) +
                  down_light(float3(clamp(p.x, 2.89, 4.15), 3.004, 1.446) - p, n);
    auto spots =
        down_light(float3(1.882, 2.848, 1.612) - p, n) + down_light(float3(2.558, 2.848, 1.612) - p, n);
    return float3(1., 0.795, 0.605) * (rim * (0.082 * strips + 0.156 * spots));
}

// RGB stores irradiance, W is the fraction of unblocked room light.
inline float4 room_light(thread const Maps &maps, float3 p, float3 n, float3 bounce_light) {
    auto gap = float3(4.8, 3.25, 1.525) - abs(p - float3(0., 0., 1.525));
    if (any(gap < float3(-0.2))) {
        return float4(bounce_light, 1.);
    }
    auto front = p.y + 3.33;
    auto windows = aperture(float3(-2.87, -3.33, 1.645) - p, n, front, 1.11) +
                   aperture(float3(-0.20, -3.33, 1.54) - p, n, front, 1.04) +
                   aperture(float3(2.65, -3.33, 1.645) - p, n, front, 1.27) +
                   aperture(float3(4.88, -0.02, 1.80) - p, n, 4.88 - p.x, 0.93);
    // Perpendicular surfaces cut off a short arc of the hemisphere. Leave
    // the wall's own plane out of the distance term, including on the floor.
    auto edge = (1. - n * n) / (1. + max(gap, float3(0.)) * 8.);
    auto cavity = (1. - 0.615 * edge.x) * (1. - 0.615 * edge.y) * (1. - 0.615 * edge.z);
    // Blue daylight enters through the glass. Keep the low oak bounce
    // and pendant pools warm without tinting the entire room amber.
    auto warm = float3(0.051, 0.041, 0.032) * (1. - 0.43 * n.z);
    auto sky = float3(0.894, 1.036, 1.235) * windows;
    auto bounced = float3(0.51, 0.48, 0.44) * bounce_light;
    auto bulbs = float3(1., 0.62, 0.27) * pendant_light(p, n);
    return float4((maps.flight.ambient.rgb * (warm + sky) + bounced) * cavity + counter_lamps(p, n) + bulbs,
                  cavity);
}

// The pilot's eyes are adapted to the interior. Carry the brighter
// garden through both the window and its reflection in polished stone.
inline float3 garden_exposure(thread const Maps &maps, float3 p) {
    auto outside = smoothstep(0.15, 0.48, max(p.x - 4.8, -p.y - 3.25));
    return 1. + float3(4.5, 3.8, 2.5) * (outside * maps.flight.ambient.r);
}

// Project both walls of windows onto glossy finishes. Match the actual
// mullions and soften the reflected edge with the angular specular width.
inline float casement(float3 p, float3 r, float rough) {
    auto end = (4.90 - p.x) / max(r.x, 0.001);
    auto side = (3.33 + p.y) / max(-r.y, 0.001);
    auto t = min(end, side);
    if (t < 0. || t > 21.) {
        return 0.;
    }
    auto q = p + t * r;
    auto width = max(0.008, t * rough * rough * 0.49);
    auto edge = float2(1.095, 0.699) - abs(q.yz - float2(-0.02, 1.8));
    auto bars = min(abs(abs(q.y + 0.02) - 0.365), abs(q.z - 2.073));
    if (side < end) {
        auto u = min(abs(q.x + 2.87), min(abs(q.x + 0.20), abs(q.x - 2.65)));
        edge = float2(0.887 - u, 0.854 - abs(q.z - 1.645));
        bars = min(abs(u - 0.293), abs(q.z - 1.89));
    }
    auto clear = smoothstep(-width, width, min(edge.x, edge.y));
    return clear * (1. - saturate((0.035 + width - bars) / (2. * width)) * min(1., 0.065 / width));
}

// A planed face has a unit orthogonal grain frame in metres. Convert
// the two slope components to a height difference across the pixel first.
// Project this difference directly, avoiding a second tangent basis.
// Keep the full frame for curved growth rings and oblique marble veins.
inline float3 grain_gradient(float3 n, float2 slope, float2 dx, float2 dy, float3 px, float3 py) {
    auto a = cross(py, n);
    auto b = cross(n, px);
    auto det = dot(px, a);
    auto cut = slope * float2(1., -1.);
    return (a * dot(dx, cut) + b * dot(dy, cut)) * (sign(det) / max(1.e-14, abs(det)));
}

inline float4 interior(thread const Maps &maps, Surface s, float3 face, uint id, bool deck) {
    auto p = s.point;
    auto delta = p - maps.flight.eye_showcase.xyz;
    auto distance = length(delta);
    auto ray = delta / max(distance, 1e-8);
    auto px = dfdx(p);
    auto py = dfdy(p);
    auto spec = maps.flight.palette[id].xy;
    auto metalness = choose(0., spec.y, (METALS & (1u << id)) != 0u);
    auto rough = spec.x;
    auto tint = s.color.rgb;
    auto n = face;
    auto coat = 0.;
    auto moisture = float2(0.);
    auto brush = 0.;
    auto stock = unpack4x8unorm(s.stock);
    auto seed = stock.x;
    auto role = s.stock >> 24u;
    auto cavity = saturate(4. * (s.color.w - round(s.color.w)));
    auto local = s.local * s.size;
    // Differentiate the interpolants before introducing the dimensions
    // of this piece. The helper lane may be outside the part at a bevel.
    auto tangent = dfdx(s.local) * s.size;
    auto bitangent = dfdy(s.local) * s.size;
    auto plane = stock_plane(tangent, bitangent);
    auto surface = painted_surface(local, plane);
    auto span = painted_surface(s.size, plane);
    auto across = span.y > span.x;
    auto grain = choose(surface, surface.yx, across);
    // Differentiate the continuous stock before selecting a face. An
    // adjacent fragment can choose another projection on a rounded rim.
    auto u = painted_surface(tangent, plane);
    auto v = painted_surface(bitangent, plane);
    auto dx = choose(u, u.yx, across);
    auto dy = choose(v, v.yx, across);
    auto grain_slope = float2(0.);
    auto size = pixel_span(px, py);
    auto close = 1. - smoothstep(0.0025, 0.012, size);
    // The reduced profile already uses derivatives. Differentiate the
    // smooth vertex normal, avoiding higher derivatives on the fillet.
    auto normal_change = length(fwidth(s.normal));
    auto rim = 0.5 * s.size - abs(local);
    auto edge = edge_distance(rim);
    auto lip = 1. - smoothstep(0.0007, 0.006 + size, edge + 0.43 * size);
    auto textile = (id == 6u && role == LINEN) || (id == 7u && (role == LINEN || role == PLAIN));
    auto plant = (id == 0u || id == 6u) && role == PLANT_POT && tint.g > max(tint.r, tint.b);
    auto fired = id == 4u || id == 19u || (role == POTTERY && id == 6u);

    if (deck || (id == 13u && face.z > 0.999 && s.size.x >= 9. && abs(p.z) < 0.001)) {
        auto oak = parquet(maps, p.xy, px.xy, py.xy);
        tint *= 1. + oak.w * float3(0.96, 1.09, 1.22);
        // The varnish closes most pores. A damp floor wets along
        // stave edges and picks up the window while fittings stay dry.
        auto joint = saturate(0.36 - 0.81 * oak.w + 0.45 * (oak.z - 0.37));
        auto finish = mix(maps.flight.palette[4].zw, maps.flight.palette[13].zw, 0.21 + 0.41 * joint);
        moisture = water_load(finish, saturate(weather_wetness(maps)), joint);
        n = normalize(face + float3(oak.xy * (1. - 0.56 * moisture.y), 0.));
        rough = oak.z;
        coat = 0.065;
    } else if (id == 13u || id == 22u) {
        // Follow a log through all six cut faces of a rail. Veneer adds
        // longitudinal pores to the sides. End grain is the radial field.
        // Wide oak panels are glued from quarter-sawn staves. Keep the
        // seed and pith of each stave on the vertical cut as well.
        auto piece = local;
        auto phase = seed;
        auto oil = id == 13u;
        if (oil && s.size.y > 0.24 && s.size.x > s.size.y && s.size.z < 0.064) {
            auto count = round(s.size.y / 0.144);
            auto strip = clamp(floor((local.y / s.size.y + 0.5) * count), 0., count - 1.);
            piece.y -= s.size.y * ((strip + 0.5) / count - 0.5);
            phase = fract(seed + strip * 0.618034);
        }
        auto st = log_frame(piece, s.size, phase);
        // Follow one log through both offsets, even at a stave joint.
        auto ds = log_frame(piece + tangent, s.size, phase) - st;
        auto dt = log_frame(piece + bitangent, s.size, phase) - st;
        auto end = 1. - smoothstep(0.015, 0.28, (abs(ds.x) + abs(dt.x)) / max(size, 1e-7));
        auto shift = fract(phase * float2(3.811, 7.321));
        auto pitch = float2(1. / 0.52, 1. / 1.59);
        auto deflection = 0.019 * abs(st.y - phase) + grain.x * 0.062 * (phase - 0.5);
        auto oak = planed_scan(maps, 12u, grain.yx * pitch + shift + float2(deflection, 0.), dx.yx * pitch,
                               dy.yx * pitch);
        auto grain_scale = choose(0.119, 0.68, oil);
        auto wood = 1. - 0.89 * end;
        auto slope = oak.slope.yx * (-grain_scale * 0.55 * wood);
        tint *= 1. + (oak.tint - 1.) * grain_scale * wood;
        tint *= 1. + (phase - 0.5) * choose(0.032, 0.131, oil) - 0.085 * end * grain_scale;
        rough = choose(0.432, 0.359, oil) + 0.51 * (oak.rough - 0.53) * wood;
        if (close > 0.) {
            auto fibre = microstructure(maps, RINGS, st, ds, dt);
            auto weight = grain_scale * close;
            tint *= 1. + weight * (fibre.w - 0.5) * (0.98 + 1.01 * end);
            rough += weight * (fibre.z - 0.56) * 0.41;
            auto radial = relief_frame(face, ds, dt, px, py);
            n = from_slope(face, radial, fibre.xy * weight * 0.43);
        }
        auto resolved = micro_weight(size) * grain_scale * wood;
        if (resolved > 0.) {
            auto fibre = pores(maps, grain + shift, dx, dy);
            tint *= 1. + (fibre.w - 0.5) * resolved * 0.83;
            slope += fibre.xy * resolved * 0.27;
            rough += 0.41 * (fibre.z - 0.53) * resolved;
        }
        auto rub = lip * (0.39 + 0.61 * seed);
        tint = mix(tint, float3(0.77, 0.59, 0.395), rub * choose(0.32, 0.11, oil));
        grain_slope = slope;
        rough -= 0.075 * rub;
        coat = choose(0.08, 0.047, oil);
    } else if (id == 17u) {
        // A common oblique section keeps veins continuous through the
        // basin cut-out, the front arris and the upstand.
        auto axis = float2(-0.478, 0.851);
        auto uv = p.xy + p.z * axis;
        auto x = px.xy + px.z * axis;
        auto y = py.xy + py.z * axis;
        auto stone = planed_scan(maps, 13u, uv, x, y);
        auto mineral = solid_field(maps, p * 3.13);
        auto vein = microstructure(maps, MARBLE, uv * 1.17 + 0.057 * mineral, 1.17 * x, 1.17 * y);
        auto seam = saturate(0.47 - 0.42 * mineral.x + 0.64 * (1. - stone.tint.g));
        tint *= stone.tint * (1. + (vein.w - 0.52) * (0.35 + seam) + 0.085 * (mineral.y - 0.5));
        n = from_slope(face, relief_frame(face, x, y, px, py), vein.xy * 0.068);
        rough = 0.244 + 0.36 * (stone.rough - 0.46) + 0.28 * (vein.z - 0.32);
        auto fleck = micro_weight(size);
        if (fleck > 0.) {
            auto calcite = crystals(maps, uv, x, y);
            tint *= 1. + (calcite.w - 0.5) * (0.103 + 0.22 * seam) * fleck;
            rough += 0.23 * (calcite.z - 0.67) * fleck;
        }
        auto rim_wear = lip * (0.32 + 0.68 * mineral.x);
        tint *= 1. - 0.094 * rim_wear;
        rough += 0.097 * rim_wear;
        coat = 0.102;
    } else if (textile) {
        auto weave = planed_scan(maps, 14u, grain, dx, dy);
        tint *= 1. + 0.82 * (weave.tint - 1.);
        auto slope = weave.slope * 0.47;
        auto fibre = 1. - smoothstep(0.00039, 0.0023, size);
        if (fibre > 0.) {
            auto yarn = microstructure(maps, WEAVE, grain * 36. + seed, dx * 36., dy * 36.);
            tint *= 1. + (yarn.w - 0.5) * 0.72 * fibre;
            slope += yarn.xy * (0.68 * fibre);
        }
        grain_slope = slope;
        rough = 0.82 + 0.22 * (weave.rough - 0.5);
    } else if (id == 7u && role == BOOKBINDING) {
        auto hide = microstructure(maps, HIDE, grain * 9. + seed, dx * 9., dy * 9.);
        auto burnish = lip * (0.73 + 0.54 * hide.w);
        tint *= 1. + (hide.w - 0.5) * 0.84 + burnish * 0.18;
        rough = hide.z - 0.23 * burnish;
        grain_slope = hide.xy * 0.45;
    } else if ((id == 7u || id == 6u) && role == PAPER) {
        // The narrow edge shows layers only while the fibres are resolved.
        auto pitch = float2(2.3, 25.);
        auto pages = microstructure(maps, 1u, grain * pitch + seed, dx * pitch, dy * pitch);
        tint *= 1. + (pages.w - 0.5) * 0.48 - 0.097 * lip;
        rough = 0.78 + 0.14 * (pages.z - 0.5);
    } else if (plant) {
        auto veins = microstructure(maps, STRAW, grain * 13. + seed, dx * 13., dy * 13.);
        tint *= 1. + (veins.w - 0.5) * 0.29;
        grain_slope = veins.xy * 0.18;
        rough = 0.36 + 0.24 * (veins.z - 0.77);
        coat = 0.06;
    } else if (id == 6u && !fired) {
        auto fleck = microstructure(maps, 2u, grain * 2.7 + seed, dx * 2.7, dy * 2.7);
        auto scale = choose(1., 0.42, role == PLANT_POT);
        tint *= 1. + 0.17 * (fleck.w - 0.5) * scale;
        grain_slope = fleck.xy * (0.19 * scale);
        rough = 0.77 + 0.32 * (fleck.z - 0.57);
    } else if (metalness > 0.) {
        auto cut = microstructure(maps, 1u, grain * 8. + seed, dx * 8., dy * 8.);
        auto brass = tint.r - tint.b > 0.16;
        auto contact = choose(lip, 0.75 + 0.25 * lip, role == HANDLED_METAL) * (1. - cavity);
        auto scale = choose(0.31, 0.24, brass);
        rough = scale + 0.46 * (cut.z - 0.5) - 0.076 * contact;
        if (close > 0. && role == HANDLED_METAL) {
            rough += handling(maps, grain, dx, dy, seed) * 0.39 * close;
        }
        auto patina = (1. - contact) * smoothstep(0.32, 0.78, cut.z + 0.15 * (seed - 0.5) + 0.38 * cavity);
        tint *= 1. + (cut.w - 0.5) * 0.42 - choose(float3(0.04), float3(0.17, 0.12, 0.04), brass) * patina;
        grain_slope = cut.xy * 0.25;
        brush = choose(0.68, 0.36, brass);
    } else if (fired) {
        auto porcelain = role == POTTERY;
        auto pitch = choose(6.37, 11.75, porcelain);
        auto speckle = microstructure(maps, GLAZE, grain * pitch + seed, dx * pitch, dy * pitch);
        auto clay = id == 6u;
        // The much thinner enamel on appliances has a smooth, closed
        // finish. Oil from hands breaks up its reflection instead.
        auto enamel = role == HANDLED_METAL;
        auto depth = choose(choose(0.215, 0.086, enamel), 0.61, clay);
        auto contrast = choose(choose(0.31, 0.12, enamel), 0.74, porcelain);
        tint *= 1. + (seed - 0.5) * 0.068 + (speckle.w - 0.52) * contrast;
        grain_slope = speckle.xy * depth;
        rough = choose(0.246, 0.64, clay) + choose(0.53, 0.23, enamel) * (speckle.z - 0.34) + 0.072 * lip;
        coat = choose(0.31, 0.035, clay);
        if (enamel && close > 0.) {
            rough += handling(maps, grain, dx, dy, seed) * 0.33 * close;
        }
    } else if (id == 0u) {
        // Phenolic grips polish where the thumb reaches the moulding.
        auto grip = microstructure(maps, 3u, grain * 9. + seed, dx * 9., dy * 9.);
        tint *= 1. + 0.24 * (grip.w - 0.5);
        rough = 0.39 + 0.31 * (grip.z - 0.5) - 0.13 * lip;
    }
    if (any(grain_slope != float2(0.))) {
        n = normalize(n + grain_gradient(face, grain_slope, dx, dy, px, py));
    }
    // Integrate the specular lobe over the variation of the geometric
    // normal. A tiny curved fitting cannot sustain a pin-sized highlight.
    auto spread = min(0.23, 0.38 * normal_change);
    rough = clamp(max(rough + 0.071 * normal_change, 0.183 + spread), 0.183, 0.93);
    auto base = pigment(clamp(tint, float3(0.), float3(1.)));
    if (moisture.x > 0.) base = wetted_albedo(base, moisture.x);
    auto finish = surface_roughness(rough, moisture.y);
    auto contact = 1.;
    if (deck) {
        contact = maps.ground_light.sample(linear_filter, p.xy * 0.1 + 0.5, level(0.)).x;
    } else if (stock.y > 0.) {
        // The shadow on an upright vessel belongs at its foot. The
        // undersides of a turned lip see less sky than its vertical sides.
        auto foot = saturate(stock.y - (local.z + 0.5 * s.size.z) * (1. / 0.024));
        contact = 1. - (0.68 - 0.17 * face.z) * foot * foot;
    } else {
        contact = furniture_shadow(maps, p, face);
    }
    // A close join occludes both the window and some of the first bounce.
    // Preserve full transmission in the open and keep the shadow penumbra.
    contact *= 0.64 + 0.36 * contact;
    auto bounce_light = surface_bounce(maps, s, face, face, deck);
    auto room = room_light(maps, p, n, bounce_light);
    auto daylight = room.rgb;
    auto gi = (daylight + electric(maps, p + face * 0.07)) * contact;
    auto sun = 1.;
    if (dot(n, maps.flight.sun.xyz) > 0. || choices(maps).y == 5u) {
        if (deck) {
            sun = floor_shadow(maps, p, p.xy * 0.1 + 0.5);
        } else {
            sun = surface_shadow(maps, p, face);
        }
    }
    if (choices(maps).y != 0u && choices(maps).y != 7u) {
        return inspect_surface(maps, p, base, n, finish, gi, sun, reduced_profile(s));
    }
    // The supporting plane masks the reflected window near the foot
    // of an object as well as part of the diffuse hemisphere.
    // At a concave join the capture is not representative of the visible
    // hemisphere. Use the occluded room bounce for broad dielectric lobes.
    // Narrow reflections on metal and polished stone keep their direction.
    auto blocked = (1. - smoothstep(0.57, 0.92, room.w)) * smoothstep(0.22, 0.39, finish);
    auto visible = (1. - blocked * (1. - metalness)) * contact;
    auto polished = metalness > 0. || id == 17u || fired || (moisture.y > 0. && finish < 0.32);
    auto lit = shade_layer(maps, p, n, -ray, base, rough, metalness, coat, brush, gi, sun, visible, polished, moisture.y);
    if (plant) {
        lit += base * daylight * (0.27 + 0.39 * saturate(-dot(n, maps.flight.sun.xyz)));
    } else if (textile) {
        auto nap = schlick(dot(-ray, n));
        lit += gi * mix(base, float3(1.), 0.12) * (0.24 * nap);
    }
    if (id == 2u || id == 12u) {
        auto task_light = id == 12u && p.z < 2.;
        lit += base * choose(1.72 * abs(maps.flight.ambient.w), 3.7, task_light);
    }
    return output_light(mist(maps, lit, ray, distance, s.clip.xy));
}

} // namespace scene
