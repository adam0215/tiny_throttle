namespace scene {

inline Horizon ridge(thread const Maps &maps, float3 p, float3 rgb, float2 canopy) {
    auto shade = 1.;
    if (!regional_scene(maps)) {
        auto sun = maps.flight.sun.xyz;
        auto shadow =
            weather(float3(p.xy * 0.001 + sun.xy * ((2.55 - p.z * 0.001) / max(0.05, sun.z)), 2.55));
        shade = 1. - shadow * 0.29;
    }
    return Horizon{maps.flight.vp * float4(p, 1.), p, rgb * shade, canopy};
}

inline float4 peaks(thread const Maps &maps, Horizon i) {
    auto dx = dfdx(i.canopy);
    auto dy = dfdy(i.canopy);
    if (i.canopy.x > 1.) {
        auto uv = float2(fract(i.canopy.x), i.canopy.y);
        auto mask = maps.grain_maps.sample(linear_filter, uv, uint(i.canopy.x), gradient2d(dx, dy));
        if (mask.a < 0.015) {
            return float4(0.);
        }
        auto tree = i;
        tree.radiance *= 1.81 * mask.b / mask.a;
        return float4(horizon_light(maps, tree).rgb, saturate(mask.a * 1.14));
    }
    return horizon_light(maps, i);
}

inline float4 capture_peaks(thread const Maps &maps, Horizon i) {
    return horizon_light(maps, i);
}

inline float4 horizon_light(thread const Maps &maps, Horizon i) {
    auto v = i.point - maps.flight.eye_showcase.xyz;
    auto ray = normalize(v);
    if (regional_scene(maps)) {
        // Match the near-field extinction at the mesh join. Beyond it,
        // haze grows linearly in optical depth to preserve successive ridges.
        auto d = length(v);
        auto local = room_mist(maps, ray, min(462., d));
        auto distant = exp(-0.00158 * max(0., d - 462.) * maps.flight.air.x);
        auto fog = 1. - (1. - local) * distant;
        auto grain = noise(i.point.xy * 0.113 + i.point.zz * float2(0.142, 0.038));
        auto shade = 1. + (grain - 0.5) * 0.43 * (1. - smoothstep(680., 1450., d));
        return output_light(mix(i.radiance * shade, airlight(maps, ray), fog));
    }
    auto fog = 1. - exp(-length(v) * (0.00115 * maps.flight.air.x + maps.flight.shadow_scale.w));
    auto rock = i.point.xy * 0.27 + i.point.z * float2(0.1, 0.035);
    auto strata = noise(rock) + 0.47 * noise(rock * 3.43);
    auto frost = smoothstep(80., 160., i.point.z + 24. * strata);
    auto slope = i.radiance * (0.78 + 0.31 * strata) + maps.flight.ambient.rgb * frost * 0.17 * strata;
    return output_light(mix(slope, airlight(maps, ray), fog));
}

inline float3 soil_tint(float3 tint, float silt) {
    return tint * mix(float3(1.), float3(0.80, 0.77, 0.68), silt);
}

inline float3 ground_normal(thread const Maps &maps, GroundVertex i) {
    if (place_id(maps) != 2.) {
        return i.normal_silt.xyz;
    }
    auto xy = i.normal_silt.xy;
    return float3(xy, sqrt(saturate(1. - dot(xy, xy))));
}

// Match soil_bits in engine/world/soil.blood. Unpack before the rasterizer mixes vertices.
inline float2 soil_weights(float packed) {
    auto bits = uint(round(abs(packed) * 32767.));
    return float2(float(bits & 255u) / 255., sign(packed) * float(bits >> 8u) / 127.);
}

inline Field relief(thread const Maps &maps, GroundVertex i) {
    auto weights = soil_weights(i.normal_silt.w);
    auto swath = i.normal_silt.z;
    auto tracks = choose(float2(0.), float2(swath * 64., 1.), place_id(maps) == 2. && swath > -0.999);
    auto p = i.position;
    auto tops = float2(0.);
    if (place_id(maps) == 2. && weights.y < 0.) {
        // Fill in under the tips as their spacing falls below the pixel
        // footprint. Leave bare soil and wheel hollows between nearby stems.
        auto axis = float3(maps.flight.vp[0].y, maps.flight.vp[1].y, maps.flight.vp[2].y);
        auto delta = p - maps.flight.eye_showcase.xyz;
        auto d2 = dot(delta, delta) / max(dot(axis, axis), 0.012);
        auto amount = -weights.y * smoothstep(37., 211., d2);
        auto tuft = 0.971 + 0.224 * sin(dot(p.xy, float2(0.722, 0.983)) + sin(p.y * 1.871 - p.x * 1.172));
        auto band = sin(dot(p.xy, float2(0.486, -0.294)) + 0.82 * tuft);
        auto wind = breeze(maps, p.xy);
        auto gust = dot(wind, maps.flight.sun.xy);
        p.z += amount *
               (0.257 + 0.098 * tuft + 0.073 * band + 0.047 * gust + 0.218 * smoothstep(667., 5078., d2));
        tops = float2(amount, amount * (0.138 * band + gust * 0.905));
    }
    return Field{maps.flight.vp * float4(p, 1.),
                 p,
                 float4(ground_normal(maps, i), weights.x),
                 i.tint,
                 max(0., weights.y),
                 float4(tracks, tops)};
}

inline float4 hill_shadow(thread const Maps &maps, GroundVertex i) {
    return maps.flight.light * float4(i.position, 1.);
}

// A projection contributes at most its cosine to the fourth power. Skip
// low-weight axes, with a continuous fade so a bank cannot pop on a roll.
// Filter the broad scan by projected area. Fine ice scratches and
// mineral grains have a separate footprint in outcrop.
inline Sampled stone(thread const Maps &maps, float3 p, float3 n, float3 px, float3 py,
                     float2 field, float span, thread float3 *gradient) {
    auto w = max(n * n * n * n - 0.004, float3(0.));
    auto total = w.z;
    auto a = Sampled{float3(1.), 1., float2(0.), 0.86, 0.};
    if (w.z > 0.) {
        a = planed_scan(maps, 4u, p.xy, px.xy, py.xy);
        *gradient = float3(a.slope.x, -a.slope.y, 0.);
    }
    if (w.x > 0.) {
        total += w.x;
        auto b = planed_scan(maps, 4u, p.yz, px.yz, py.yz);
        a = mix_scan(a, b, w.x / total);
        *gradient = mix(*gradient, float3(0., b.slope.x, -b.slope.y), w.x / total);
    }
    if (w.y > 0.) {
        total += w.y;
        auto c = planed_scan(maps, 4u, p.xz, px.xz, py.xz);
        a = mix_scan(a, c, w.y / total);
        *gradient = mix(*gradient, float3(c.slope.x, 0., -c.slope.y), w.y / total);
    }
    return outcrop(maps, a, p, n, field, px, py, span, gradient);
}

// Along the road the imprint is periodic, across it each lug runs
// diagonally off the wheel centre. Height, shading and collected water
// use the same cut. Filter out the cleats before they become subpixel.
inline float3 tread(float2 p, float4 track, float weight, float span, float soil) {
    auto cross_track = track.b - 0.5;
    auto edge = abs(cross_track);
    auto load = weight * (1. - smoothstep(0.139, 0.211, edge));
    auto forward = choose(float2(0., 1.), float2(1., 0.), track.a > 0.5);
    auto pitch = 0.212;
    auto gap = smoothstep(-0.027, 0.027, cross_track);
    auto phase = dot(p, forward) + 0.724 * edge + 0.052 * gap + 0.038 * (soil - 0.5);
    auto q = phase - pitch * round(phase / pitch);
    auto aa = 0.006 + 0.63 * span;
    auto width = 0.024 + 0.011 * soil;
    auto lug = 1. - smoothstep(width - aa, width + aa, abs(q));
    auto rim = 4. * lug * (1. - lug);
    auto slope = -sign(q) * rim * (0.0051 / aa) * (forward + 0.724 * sign(cross_track) * forward.yx);
    return float3(slope, lug - 0.23 * rim) * load;
}

// Evaluate the same wheel profile as world.wheel_imprint. At very
// low altitude a screen derivative of the eight-bit height would see a
// series of small steps, even in a uniformly sloping bank.
inline float2 bed_gradient(thread const Maps &maps, float2 p, float4 track, float span) {
    auto edge = track.b - 0.5;
    auto road = smoothstep(0.15, 0.33, abs(track.a - 0.5));
    auto wide = 1. - smoothstep(0.039, 0.21, span);
    if (wide <= 0.) {
        return float2(0.);
    }
    if (road > 0.) {
        auto tread = saturate((abs(edge) - 0.072) / 0.206);
        auto rim = abs(edge) - 0.348;
        auto bank = saturate(abs(rim) / 0.191);
        auto grade = 1.398 * tread * (1. - tread) - sign(rim) * 0.597 * bank * (1. - bank);
        auto axis = choose(float2(1., 0.), float2(0., 1.), track.a > 0.5);
        return -axis * (sign(edge) * grade * road * wide);
    }
    // Outside the lanes, only roots and field margins have any relief.
    auto rise = smoothstep(0.008, 0.053, abs(track.g - 0.5)) * wide;
    if (rise <= 0.) {
        return float2(0.);
    }
    auto q = p * FARM_MAP.xy + FARM_MAP.zw;
    auto uv = traffic_uv(maps, q);
    auto h = maps.ground_light.gather(linear_filter, uv, int2(0), component::y);
    auto g = float2(h.y + h.z - h.w - h.x, h.x + h.y - h.z - h.w);
    return g * FARM_MAP.xy *
           (float(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()).x) * 0.1075 * rise);
}

inline float4 soil(thread const Maps &maps, Field i) {
    auto p = i.point;
    auto px = dfdx(p);
    auto py = dfdy(p);
    auto span = pixel_span(px, py);
    auto face = normalize(i.normal_silt.xyz);
    auto delta = p - maps.flight.eye_showcase.xyz;
    auto dist = length(delta);
    auto ray = normalize(delta);
    auto coast = choose(!CLIP_CHANNEL, maps.flight.water.y > 0. && maps.flight.scatter.a == 0., LIVE);
    auto farm = place_id(maps) == 2.;
    auto weathering = 0.5;
    if (farm) {
        // Clumps of sedge and washed earth survive at grazing angles
        // long after the individual blades have merged. Retire this
        // octave as well once the footprint spans a whole clump.
        auto coverage = 1. - smoothstep(0.036, 0.169, span);
        if (coverage > 0.) {
            auto cell = weather_noise(maps, p.xy * 8.15 + p.z * 3.65);
            weathering += (cell - 0.5) * coverage;
        }
    } else {
        weathering = weather_noise(maps, p.xy * 0.047 + p.z * 0.05);
    }
    auto field = solid_field(maps, p * 0.67);
    auto detail = field.x;
    auto variation = 0.56 * weathering + 0.44 * detail;
    auto tracks = float4(0., 0.5, 0.5, 0.5);
    if (farm) {
        tracks = traffic(maps, p.xy, tracks);
    }
    auto crossing = smoothstep(0.09, 0.34, abs(tracks.a - 0.5)) * smoothstep(0.499, 0.586, tracks.g);
    auto rut = max(smoothstep(0.518, 0.785, tracks.g),
                   crossing * (1. - smoothstep(0.158, 0.283, abs(tracks.b - 0.5))));
    auto bank = 1. - smoothstep(0.32, 0.495, tracks.g);
    auto beach = place_id(maps) == 3.;
    auto canopy = max(choose(0., i.cover, farm), tracks.r * (1. - 0.68 * bank));
    auto litter = smoothstep(0.308, 0.835, canopy + 0.29 * (field.y - 0.5));
    // The eroded cut rises above the wet film. Keep the line broken
    // by slumps in the bank, even where vertex grass cover is uniform.
    auto lift = p.z - mean_level(maps) + 0.57 * (field.y - 0.5);
    auto stream = choose(0., 1. - smoothstep(1.05, 2.57, lift), farm);
    auto cut = stream * smoothstep(0.016, 0.18, 1. - face.z + 0.079 * (field.x - 0.5));
    auto exposed = max(max(rut, litter), max(bank, cut));
    auto boundary = i.tint.a + 0.58 * (field.x - 0.5) + 0.25 * (field.y - 0.5) +
                    choose(0., 0.24 * (weathering - 0.5), farm);
    // The subsequent cubic blend has less than one percent influence
    // in the tails. Stop sampling displaced layers under dense cover.
    auto lawn = saturate(saturate(boundary * 1.67 - 0.28) * (1. - exposed) * 1.096 - 0.048);
    auto rot = float2x2(0.61, 0.27, -0.27, 0.61);
    auto uv = rot * p.xy;
    auto scan = Sampled{float3(1.), 1., float2(0.), 0.86, 0.};
    auto gradient = float3(0.);
    // Dissolve the baked boundary in world space. Keep the end points
    // exact so pure stands and pure sand can skip the underlying scans.
    auto sand = smoothstep(0.04, 0.96, i.cover + 1.4 * i.cover * (1. - i.cover) * (detail - 0.5));
    auto cover = choose(litter, sand, beach);
    if (lawn < 1.) {
        if (cover < 1.) {
            if (coast) {
                scan = stone(maps, p, face, px, py, field, span, &gradient);
            } else {
                scan = sample_scan(maps, 8u, p.xy, px.xy, py.xy);
                gradient = float3(scan.slope.x, -scan.slope.y, 0.);
            }
        }
        if (cover > 0.) {
            auto top = Sampled{float3(1.), 1., float2(0.), 0.85, 0.5};
            if (!beach) {
                top = sample_scan(maps, 11u, p.xy, px.xy, py.xy);
            }
            // Let the film and diffuse tint persist beyond the last visible
            // needles or crests. Derivatives are taken before branching.
            auto close = 1. - smoothstep(0.007, 0.032, span);
            if (close > 0.) {
                auto rate = choose(1.64, 1.13, beach);
                auto layer = choose(18, 17, beach);
                auto drift = float2(0.13, -0.091) * detail + float2(-0.19, 0.35) * weathering;
                auto grit = ground_detail(maps.grain_maps.sample(detail_filter, p.xy * rate + drift, layer,
                                                                 gradient2d(px.xy * rate, py.xy * rate)));
                auto dye = choose(float3(0.91, 0.54, 0.19), float3(0.81, 0.78, 0.73), beach);
                top.tint *= 1. + dye * (grit.w * close);
                top.slope += grit.xy * close;
                top.rough = mix(top.rough, grit.z, close * 0.79);
                top.height += grit.w * close * 0.41;
            }
            auto amount = saturate(cover + 1.36 * cover * (1. - cover) * (top.height - scan.height));
            scan = mix_scan(scan, top, amount);
            gradient = mix(gradient, float3(top.slope.x, -top.slope.y, 0.), amount);
        }
    }
    if (lawn > 0.) {
        auto turf = sample_scan(maps, 5u, uv, rot * px.xy * 0.79, rot * py.xy * 0.79);
        auto blend = smoothstep(0., 1., lawn + 1.48 * lawn * (1. - lawn) * (turf.height - scan.height));
        scan = mix_scan(scan, turf, blend);
        auto blades = transpose(rot) * float2(turf.slope.x, -turf.slope.y);
        gradient = mix(gradient, float3(blades * 1.5, 0.), blend);
    }
    auto relief = 1. - scan.height;
    auto film = float2(0.);
    if (maps.flight.water.y > 0.) {
        film = film_at(maps, p, 0.76, field.x + 0.2 * (relief - 0.5));
    }
    auto silt = i.normal_silt.w * saturate(0.18 + 0.42 * variation + 0.60 * relief);
    // Saturation follows the river and the drainage field. Pooled water
    // needs a compacted hollow, a level bed and a low spot in the scan.
    auto close = 1. - smoothstep(0.006, 0.041, span);
    auto cleat = 0.;
    if (farm && crossing * close > 0.) {
        auto stamp = tread(p.xy, tracks, crossing * close, span, scan.height);
        gradient += float3(stamp.xy, 0.);
        cleat = stamp.z;
    }
    // Saturation reaches hollows in the wheel tracks first. A receding
    // river still leaves its own wet mark even when the soil is dry.
    auto weather = weather_wetness(maps);
    auto hollow = tracks.g + 0.33 * field.y + 0.16 * relief + 0.12 * silt + 0.091 * cleat;
    // Once the soil has taken up rain, leave small pools in the lug
    // prints before the shoulders of the rut go under water.
    auto rise = min(0.19 * weather, (0.041 + 0.048 * cleat) * weather);
    auto pool = smoothstep(0.991, 1.21, hollow + rise)
              * rut * smoothstep(0.93, 0.995, face.z) * saturate(1. + weather);
    auto shoreline = max(film.x * 0.71 + film.y * 0.29, pool);
    auto rain = float2(0.);
    if (weather > 0.) {
        // Loose earth takes up water readily. Compaction closes pores
        // and leaves a glossier surface in the wheel tracks and stamps.
        auto ground = mix(maps.flight.palette[17].zw, maps.flight.palette[21].zw, cover);
        if (farm) {
            auto compact = saturate(0.64 * rut + 0.31 * silt + 0.39 * cleat);
            ground = mix(float2(1., 0.29), float2(0.82, 0.85), compact);
        }
        auto response = mix(ground, maps.flight.palette[23].zw, lawn);
        auto shade = 1. - 0.52 * saturate(canopy) * (1. - rut);
        auto supply = saturate(0.32 + 0.73 * face.z) * shade;
        auto pockets = saturate(0.52 * relief + 0.35 * field.y + 0.17 * detail + 0.22 * cleat);
        rain = water_load(response, weather * supply, pockets);
    }
    // Partition a filtered pixel between standing water, rain and
    // exposed ground. A bank can pass through all three continuously.
    auto veneer = rain.y * (1. - shoreline);
    auto wet = shoreline + veneer;
    // Persistent growth follows the shore, not a change of weather.
    auto moss = shoreline * smoothstep(0.32, 0.74, weathering + 0.18 * field.x) * (1. - cover);
    auto tint = mix(i.tint.rgb, float3(0.29, 0.32, 0.155), moss * 0.74);
    if (farm) {
        auto clay = mix(float3(0.319, 0.229, 0.167), float3(0.558, 0.435, 0.331), field.x);
        auto ochre = mix(clay, clay * float3(1.09, 1.31, 1.15), rut) * (1. - 0.272 * cleat);
        auto leaves = mix(float3(0.321, 0.236, 0.181), float3(0.504, 0.395, 0.244), field.y);
        // Straw tips above cooler moss. Greys from the gravel persist
        // where a shallow cut gives way to a silted, waterlogged bank.
        auto green = smoothstep(-0.027, 0.041, tint.g - tint.r);
        tint *= mix(float3(1.), float3(0.92, 0.92, 1.19), green * lawn);
        tint = mix(tint, leaves, litter);
        tint = mix(tint, ochre, max(stream * (1. - lawn) * 0.93, max(bank * 0.84, rut * 0.86)));
        auto bed = fract(p.z * 2.7 + field.y * 0.53 + 0.67 * scan.height);
        auto strata = smoothstep(0.03, 0.23, bed) * (1. - smoothstep(0.73, 1., bed)) - 0.68;
        tint *= 1. + strata * cut * 0.47 * (1. - smoothstep(0.025, 0.157, span));
        gradient += float3(bed_gradient(maps, p.xy, tracks, span), 0.);
    }
    // A second, oblique projection breaks up periodic silhouettes without
    // introducing a stochastic choice into fast flight.
    auto axis = float2(-0.027, 0.043);
    auto broad = maps.decal_map.sample(detail_filter, p.xy * 0.048 + p.z * axis, choose(22, 8, coast),
                                       gradient2d(px.xy * 0.048 + px.z * axis, py.xy * 0.048 + py.z * axis));
    auto grain = 0.74 + 0.32 * variation + 0.29 * (broad.g - 0.32);
    // Pressed soil loses the red cast and broken highlights of the
    // exposed gravel. Keep individual leaves along both margins.
    if (farm) {
        auto clay = (1. - lawn) * (1. - litter);
        auto grey = dot(scan.tint, float3(0.29, 0.57, 0.14));
        scan.tint = mix(scan.tint, float3(grey), 0.58 * clay);
        gradient *= 1. - 0.21 * clay;
    }
    auto color = soil_tint(tint, silt) * mix(float3(1.), scan.tint, 0.93 - 0.47 * rut) * grain;
    auto ears = 0.;
    auto row_light = 1.;
    if (farm) {
        // Resolve parallel drill rows inside the broad baked swaths. Widen
        // the paired tracks over a pixel and fade both across plot edges.
        auto u = i.tracks.x / max(0.001, i.tracks.y);
        auto footprint = fwidth(u);
        auto amount = smoothstep(0.42, 0.993, i.tracks.y) * (1. - smoothstep(0.044, 0.139, footprint));
        auto swath = u + 0.006 * (detail - 0.5) + 0.012 * (weathering - 0.5);
        auto wheel = abs(abs(fract(u + 0.5) - 0.5) * 15.86 - 0.91 + 0.107 * (detail - 0.5));
        auto compressed = 1. - smoothstep(0.135, 0.605 + 4.8 * footprint, wheel);
        auto ridge = abs(fract(swath * 17.) - 0.5) - 0.25;
        auto depth = clamp(0.54 + detail * 0.61 + 0.49 * (broad.g - 0.32), 0.42, 1.24);
        auto rows = ridge * depth * (1. - smoothstep(0.008, 0.033, footprint));
        row_light = 1. + amount * (rows * 0.29 - compressed * (0.255 + 0.168 * detail));
        ears = i.tracks.z;
        color *= 1. + amount * (rows * 0.326 - compressed * 0.207);
    }
    // Gravel is a loose surface. Bedrock already carries its own relief.
    auto grit = close * (1. - lawn) * (1. - cover);
    if (grit > 0. && (!coast || cover > 0.)) {
        auto clast = microstructure(maps, GRAVEL, p.xy * 1.35, px.xy * 1.35, py.xy * 1.35);
        auto gravel = grit * (1. - max(0.78 * silt, 0.49 * rut));
        gradient += float3(clast.x, -clast.y, 0.) * (0.68 * gravel);
        color *= 1. + (clast.w - 0.49) * gravel;
        scan.rough += gravel * (clast.z - 0.74) * 0.38;
    }
    auto scatter = max(litter, tracks.r * 0.73);
    // Fine grains persist between the roots and in gaps in the turf.
    auto fleck = micro_weight(span) * (1. - pool);
    auto flecks = 0.;
    if (fleck > 0.) {
        auto chips = crystals(maps, p.xy, px.xy, py.xy);
        flecks = fleck * (chips.w - 0.5);
        auto soil = 0.91 - 0.61 * silt + 0.11 * litter;
        auto weight = fleck * mix(soil, 0.39, lawn);
        gradient += float3(chips.x, -chips.y, 0.) * weight;
        color *= 1. + (chips.w - 0.5) * weight;
        scan.rough += weight * (chips.z - 0.67) * 0.43;
    }
    if (farm && scatter * close > 0.) {
        // Fallen leaves use the same curled profiles as the living crown.
        // RGB is premultiplied, so fine stems survive partial coverage.
        auto uv = p.xy * 1.37 + 0.15 * field;
        auto cover =
            maps.grain_maps.sample(detail_filter, uv, 0, level(detail_lod(px.xy * 1.37, py.xy * 1.37)));
        // Clear only the individual fallen leaves. Keep the soil and water beneath them intact.
        auto lift = scatter * close * (1. - downwash(maps, p));
        auto ochre = mix(float3(0.523, 0.559, 0.273), float3(0.923, 0.493, 0.186), field.x);
        // Restore the torn edges at close range. The lower mips retain
        // their exact integrated coverage during flight.
        auto alpha = mix(cover.a, smoothstep(0.31, 0.67, cover.a + 0.24 * flecks), fleck);
        auto scale = lift * alpha / max(0.006, cover.a);
        auto leaf = ochre * cover.z + float3(0.023, 0.027, 0.011) * cover.a;
        color = color * (1. - alpha * lift) + leaf * scale * (1. + 0.61 * flecks);
        gradient *= 1. - 0.86 * alpha * lift;
        gradient += float3(cover.xy * 2. - cover.a, 0.) * (0.73 * scale);
        scan.ao = mix(scan.ao, 0.91, alpha * lift);
    }
    if (farm) {
        // Root pressure and the crown shade the junction with the soil.
        auto root = bank * tracks.r;
        color *= 1. - 0.167 * root;
        gradient *= 1. - 0.46 * root;
    }
    auto tangent = gradient - face * dot(gradient, face);
    // A thin sheet bridges the grains in a compacted tread. The two
    // coverages are disjoint, so the slope never changes sign.
    auto relief_scale = 1. - 0.94 * (pool + veneer);
    auto n = normalize(face + tangent * (1.28 - 0.47 * wet) * relief_scale);
    auto sun = 0.;
    auto nl = saturate(dot(n, maps.flight.sun.xyz));
    if (nl > 0. || choices(maps).y == 5u) {
        sun = direct_shadow(maps, p, face);
    }
    auto gi = (bounce(maps, p + face * 0.24, n) + electric(maps, p + face * 0.16)) * (0.22 + 0.78 * scan.ao) *
              foot_light(maps, p, face);
    auto damp = max(film.y, max(0.53 * rut, 0.38 * silt) * saturate(1. + weather));
    auto dry = pigment(clamp(color, float3(0.), float3(1.)));
    auto base = dry * (1. - damp * 0.36 - 0.21 * pool);
    if (rain.x > 0.) base = min(base, wetted_albedo(dry, rain.x));
    auto rough = mix(mix(scan.rough, 0.91, silt), 0.17, wet);
    if (choices(maps).y != 0u) {
        return inspect_surface(maps, p, base, n, rough, gi, sun, dist > 76.);
    }
    auto light = maps.flight.key.rgb * (sun * 1.72 * nl);
    auto lit = base * (gi + light + reflected_web(maps, p, face, px, py, dist));
    if (farm && ears > 0.) {
        // Preserve the directional sheen and transmission of standing oats
        // beyond the last clump. Gusts cross both levels at the same speed.
        auto relief =
            maps.grain_maps
                .sample(detail_filter, (p.xy * 3.13 + p.z * float2(0.36, -0.41) + i.tracks.w + 0.5) / 256.,
                        14, gradient2d(px.xy * 0.01223, py.xy * 0.01223))
                .r;
        auto flicker =
            1. + i.tracks.w + 0.305 * (variation - 0.5) + 0.47 * (scan.height - 0.5) + 0.498 * (relief - 0.5);
        auto seed = float3(0.296, 0.207, 0.051) * (flicker * row_light);
        auto forward = saturate(dot(ray, maps.flight.sun.xyz));
        auto back = float3(0.65, 0.52, 0.251) * (forward * forward);
        auto height = saturate(0.57 * maps.flight.sun.z + 0.23 + 0.23 * dot(face, maps.flight.sun.xyz));
        auto shine = maps.flight.ambient.rgb * float3(0.363, 0.434, 0.478) +
                     maps.flight.key.rgb * sun * (1.68 * height + back);
        lit = mix(lit, seed * shine, 0.905 * ears);
    }
    // Resolve the sun on the mineral grains and waxy needles without
    // tracing local probes. Cap the wet lobe for subpixel slopes.
    if (cover > 0. && sun > 0.) {
        auto h = normalize(maps.flight.sun.xyz - ray);
        auto nv = max(0.025, dot(n, -ray));
        auto nl = saturate(dot(n, maps.flight.sun.xyz));
        auto lobe = specular(n, h, saturate(dot(n, h)), nv, nl, max(0.15, rough * rough), 0.);
        auto f = 0.034 + 0.966 * schlick(dot(-ray, h));
        lit += light * (lobe * f * cover * (1. - lawn) * (1. - veneer));
    }
    if (wet > 0.) {
        // A damp river bank sees the opposite bank under the sky. Mud and
        // grass break up the water film. Mask back-facing microfacets so
        // they cannot turn into a continuous white rim at grazing angles.
        auto r = reflect(ray, n);
        auto horizon = smoothstep(-0.02, 0.42, r.z);
        auto sky = fogged_sky(maps, maps.dome.sample(linear_filter, r, level(1. + 2. * rough)).rgb, r, p.z);
        auto gloss = saturate(dot(r, maps.flight.sun.xyz));
        auto disk = max(0., 1. - (1. - gloss) / (0.007 + rough * rough));
        auto reflected = mix(gi * 0.24, sky, horizon) * (1. - 0.52 * pool) +
                         maps.flight.key.rgb * (disk * disk * sun * 1.8);
        auto nv = saturate(-dot(n, ray));
        auto sheet = film.x * (1. - lawn) * choose(0., 1., coast);
        lit *= 1. - 0.21 * sheet;
        auto visibility = (1. - 0.68 * lawn) * smoothstep(0., 0.17, nv);
        auto sheen = (shoreline + 0.85 * sheet) * visibility;
        lit = mix(lit, reflected, saturate(sheen * (0.74 + 0.26 * pool) * fresnel(nv, float3(0.037))));
        if (veneer > 0.) {
            // The same air/water interface as the rigid stone beside it.
            auto h = normalize(maps.flight.sun.xyz - ray);
            auto alpha = max(0.061, rough * rough);
            auto lobe = specular(n, h, saturate(dot(n, h)), max(0.025, nv), nl, alpha, 0.);
            auto glint = WATER_F0 + (1. - WATER_F0) * schlick(-dot(ray, h));
            auto reflectance = WATER_F0 + (1. - WATER_F0) * schlick(nv) * (1. - rough);
            lit = mix(lit, mix(gi * 0.24, sky, horizon), veneer * visibility * reflectance);
            lit += light * (lobe * glint * veneer);
        }
    }
    return output_light(mist(maps, lit, ray, dist, i.clip.xy));
}

} // namespace scene
