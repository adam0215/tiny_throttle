namespace scene {

inline float mean_level(thread const Maps &maps) {
    return maps.flight.water.x;
}

// The scenery profiler rotates all three modes on the same live scene.
inline float water_mode(thread const Maps &maps) {
    return choose(WATER_MODE, maps.flight.location.z, LIVE || PRESET.x != 0u);
}

inline Mirrored reflect_geometry(thread const Maps &maps, float3 p, float3 n, float3 tint, float h) {
    auto clip = maps.flight.vp * float4(p.xy, 2. * h - p.z, 1.);
    return Mirrored{float4(clip.xy * MIRROR_APERTURE, clip.zw), p, tint, n, p.z - h, 0.};
}

inline Mirrored reflect_model(thread const Maps &maps, Instance i, float h) {
    auto m = transform(maps, i);
    auto s = float3(length(m[0]), length(m[1]), length(m[2]));
    auto p = m * float4(i.p, 1.);
    auto n = normalize(m * float4(i.normal / (s * s), 0.));
    auto reflected = reflect_geometry(maps, p, n, i.color.rgb, h);
    reflected.emission =
        choose(0., 1.72 * lamp_output(maps, p), finish_tag(i) == 2. || finish_tag(i) == 16.);
    return reflected;
}

inline Mirrored mirror_model(thread const Maps &maps, Instance i) {
    return reflect_model(maps, i, mean_level(maps));
}

inline Mirrored mirror_quay(thread const Maps &maps, Instance i) {
    return reflect_model(maps, i, maps.flight.water.w);
}

// Use the full aircraft even in FPV. The swept rotor envelope is translucent
// in the primary view and must never seal the sky in this opaque pass.
inline Mirrored mirror_airframe(thread const Maps &maps, CraftVertex i, uint plane) {
    auto pose = airframe_pose(maps, i);
    auto h = choose(mean_level(maps), maps.flight.water.w, plane == 1u);
    auto image = reflect_geometry(maps, pose.point, pose.normal, pose.color.rgb, h);
    if (pose.clip.z < 0. || i.swatch.w == 7.) {
        image.clip = float4(0., 0., -1., 1.);
    }
    return image;
}

inline Mirrored relief_mirror(thread const Maps &maps, GroundVertex i) {
    auto tint = soil_tint(i.tint.rgb, soil_weights(i.normal_silt.w).x * 0.68);
    auto ground = reflect_geometry(maps, i.position, ground_normal(maps, i), tint, mean_level(maps));
    if (CLIP_CHANNEL && maps.flight.scatter.a > 0.) {
        // The rough reflection samples both sides of the waterline.
        // Leave a narrow apron of bank for these taps, always above
        // the reflected eye. Keep the actual water surface unchanged.
        auto clearance = max(0., maps.flight.eye_showcase.z - mean_level(maps));
        auto damp = 1. - smoothstep(0.06, 1.26, ground.above);
        ground.tint = mix(tint, float3(0.29, 0.32, 0.155), 0.44 * damp) * (0.91 - 0.18 * damp);
        ground.above += 0.015 + min(0.105, 0.32 * clearance);
    }
    return ground;
}

inline float4 reflection_radiance(thread const Maps &maps, Mirrored i) {
    if (i.above < 0.015) {
        discard_fragment();
    }
    return reflected_color(maps, i);
}

inline float4 dry_reflection(thread const Maps &maps, Mirrored i) {
    return reflected_color(maps, i);
}

inline float4 aircraft_light(thread const Maps &maps, Mirrored i) {
    if (i.above < 0.015) {
        discard_fragment();
    }
    auto n = normalize(i.normal);
    auto at = maps.flight.eye_showcase.xyz;
    auto eye = float3(at.xy, 2. * (i.point.z - i.above) - at.z);
    auto v = normalize(eye - i.point);
    auto r = reflect(-v, n);
    auto sun = visibility(maps, i.point + n * 0.008);
    auto key = maps.flight.key.rgb * (1.72 * sun * saturate(dot(n, maps.flight.sun.xyz)));
    // Keep a soft underside bounce and a narrow highlight along the
    // motor bells without a second material or environment lookup.
    auto sky = maps.flight.ambient.rgb * (0.49 + 0.24 * n.z);
    auto rim = float3(0.044 + 0.25 * schlick(dot(v, n)));
    auto accent = maps.flight.ambient.rgb * (0.52 + 0.37 * r.z) + maps.flight.key.rgb * sun * beads(maps, r);
    auto rgb = linear_rgb(i.tint) * (key + sky) + rim * accent;
    // The main pass already accounts for the path from the mirror to the eye.
    return aircraft_haze(maps, float4(rgb, 1.), -v, i.above / max(0.001, -v.z));
}

inline float4 reflected_color(thread const Maps &maps, Mirrored i) {
    auto n = normalize(i.normal);
    auto key = saturate(dot(n, maps.flight.sun.xyz));
    if (key > 0.) {
        key *= visibility(maps, i.point + n * 0.068);
    }
    auto basis = float4(1., n);
    auto sky = 0.78 * max(float3(0.04),
                          float3(dot(basis, maps.flight.skylight[0]), dot(basis, maps.flight.skylight[1]),
                                 dot(basis, maps.flight.skylight[2])));
    auto delta = i.point - maps.flight.eye_showcase.xyz;
    auto color =
        pigment(i.tint) * (maps.flight.ambient.rgb * sky + maps.flight.key.rgb * (1.72 * key) + i.emission);
    auto distance = length(delta);
    auto ray = delta / max(distance, 1e-8);
    return float4(mix(color, airlight(maps, ray), room_mist(maps, ray, distance)), 1.);
}

// Sky is a separate continuous field. Use it where the reflected scene runs
// off screen, including around the border of distorted reflection samples.
inline float3 planar_light(thread const Maps &maps, float3 p, float3 r, bool quay, float path) {
    auto h = choose(mean_level(maps), maps.flight.water.w, quay);
    if (choices(maps).z == 0u || water_mode(maps) < 2. || (!quay && maps.flight.location.w <= 0.)) {
        return fogged_sky(maps, maps.dome.sample(linear_filter, r, level(0.)).rgb, r, p.z);
    }
    // Project the perturbation in world space. A screen-space shift changes
    // its length on roll, and fading to sky inside the screen reveals a band.
    // Reflect the hit itself across the *mean* plane before projecting.
    // The waves displace the ray origin as well as turning its direction.
    auto origin = float3(p.xy, choose(2. * h - p.z, h, quay));
    auto direction = float3(r.xy, -r.z);
    auto travel = path;
    if (choices(maps).x == 0u) {
        // A close aircraft subtends a larger angle than distant masts.
        // Estimate the path near the body and ease back over a rotor span.
        auto body = maps.flight.body[3].xyz - p;
        auto d2 = dot(body, body);
        if (d2 < 22.09) {
            auto along = max(0., dot(body, r));
            auto offset = body - along * r;
            auto width = maps.flight.mirror.x + 0.102 * along;
            auto blend = 1. - smoothstep(0.81, 4., dot(offset, offset) / (width * width));
            travel = mix(path, sqrt(d2), blend);
        }
    }
    auto clip = maps.flight.vp * float4(origin + direction * travel, 1.);
    auto q = 0.5 + float2(0.5, -0.5) * MIRROR_APERTURE * clip.xy / max(0.001, clip.w);
    auto w = (1. - smoothstep(0.477, 0.5, max(abs(q.x - 0.5), abs(q.y - 0.5)))) *
             choose(maps.flight.location.w, 1., quay);
    if (w <= 0.) {
        return fogged_sky(maps, maps.dome.sample(linear_filter, r, level(0.)).rgb, r, p.z);
    }
    auto uv = float2(q.x, (q.y + float(quay)) * choose(1., 0.5, wet_deck(maps)));
    auto t = float4(0.);
    if (quay) {
        t = maps.plane_light.sample(linear_filter, uv, level(0.));
    } else {
        // A symmetric footprint in reflection texels survives banking without
        // following noisy screen-space derivatives across distorted masts.
        // Filter premultiplied colour and coverage together, then add sky.
        auto pixel = 1. / float2(uint2(maps.plane_light.get_width(), maps.plane_light.get_height()));
        auto u = pixel * float2(0.87, 0.416);
        auto v = pixel * float2(-0.416, 0.87);
        t = 0.25 * (maps.plane_light.sample(linear_filter, uv + u, level(0.)) +
                    maps.plane_light.sample(linear_filter, uv - u, level(0.)) +
                    maps.plane_light.sample(linear_filter, uv + v, level(0.)) +
                    maps.plane_light.sample(linear_filter, uv - v, level(0.)));
    }
    // An opaque reflected wall covers the sky completely. Avoid the cube
    // fetch there, including the large contiguous areas beneath jetties.
    if (t.a * w >= 1.) {
        return t.rgb;
    }
    auto sky = fogged_sky(maps, maps.dome.sample(linear_filter, r, level(0.)).rgb, r, p.z);
    return sky * (1. - t.a * w) + t.rgb * w;
}

inline float4 shore_sample(thread const Maps &maps, float2 p, float2 layer) {
    auto uv = clamp(p / maps.flight.water.y + 256., float2(0.), float2(512.));
    return maps.ground_light.sample(linear_filter,
                                    (uv + 0.5 + 513. * layer) / float2(uint2(maps.ground_light.get_width(),
                                                                             maps.ground_light.get_height())),
                                    level(0.));
}

inline float3 bed_at(thread const Maps &maps, float2 p) {
    auto data = shore_sample(maps, p, float2(0.));
    return float3(16. * (data.r + data.g / 255.) - 8., (data.ba - 0.5) * 4.);
}

inline float4 shore_gain(thread const Maps &maps, float2 p) {
    return shore_sample(maps, p, float2(1., 0.));
}

inline float4 channel_at(thread const Maps &maps, float2 p) {
    return shore_sample(maps, p, float2(0., 1.));
}

// The optical footprint and the breaking crest share a phase and slope.
// Accumulate both in band order. Filtering loses information, so never
// try to reconstruct the crest by dividing by a near-zero weight.
inline float2x4 wave_term(GravityWave wave, WaveSite site) {
    auto angle = wave.k * (dot(site.q, wave.direction) + site.shift) - wave.omega * (site.t + wave.delay);
    auto gradient = wave.k * (wave.direction + site.jacobian * wave.direction + site.grad[1]);
    auto span = float2(dot(site.dx, gradient), dot(site.dy, gradient));
    auto weight = 1. / (1. + 0.065 * dot(span, span));
    auto echo = choose(1., site.shape.z, wave.echo);
    auto height = site.shape.x * wave.amplitude * echo;
    auto gain = site.grad[0] * echo + choose(float2(0.), site.grad[2] * site.shape.x, wave.echo);
    auto slope = gradient * (cos(angle) * height) + gain * (wave.amplitude * sin(angle));
    auto variance = height * height * dot(gradient, gradient) * (1. - weight * weight) * 0.5;
    auto crest = float3(slope, sin(angle) * height);
    return float2x4(float4(crest * weight, variance), float4(crest, -wave.omega * height * cos(angle)));
}

// A pixel integrates a small patch of the surface. Attenuate each wave
// along its projected phase gradient and carry the lost slope variance
// into the sun lobe. Geometry and foam use a zero-area footprint.
inline float2x4 wave_packet(thread const Maps &maps, float2 p, float t, float4 shape, float2 dx, float2 dy,
                            float3x2 grad) {
    auto phase = float2(dot(p, WARP_X), dot(p, WARP_Y));
    auto q = p + WARP_SIZE * sin(phase);
    auto deriv = WARP_SIZE * cos(phase);
    auto jacobian = float2x2(WARP_X * deriv.x, WARP_Y * deriv.y);
    auto shift = 2. * shape.y - 1.;
    return wave_sum(maps, WaveSite{q, t, shape, shift, dx, dy, grad, jacobian});
}

inline float3 train(thread const Maps &maps, float2 p, float t, float4 shape) {
    return wave_packet(maps, p, t, shape, float2(0.), float2(0.), float3x2())[1].xyz;
}

// Bilinear complex amplitudes. Keep this gather identical to the fixed
// tick, including the phase derivatives on the two sides of a piling.
inline bool inside_basin(thread const Maps &maps, float2 q) {
    return place_id(maps) == 3. && all(q >= float2(0.)) && all(q < float2(BASIN_SIZE - 1));
}

inline float3x4 response_grid(thread const Maps &maps, float2 q) {
    auto base = int2(q) + int2(0, 2180);
    auto uv = fract(q);
    auto a = maps.ground_light.read(uint2(base), 0);
    auto b = maps.ground_light.read(uint2(base + int2(1, 0)), 0);
    auto c = maps.ground_light.read(uint2(base + int2(0, 1)), 0);
    auto d = maps.ground_light.read(uint2(base + int2(1, 1)), 0);
    auto mixed = d - c - b + a;
    auto value = a + uv.x * (b - a) + uv.y * (c - a + uv.x * mixed);
    auto scale = RETURN_STEP * 255. / BASIN_GRID;
    return float3x4((b - a + mixed * uv.y) * scale, (c - a + mixed * uv.x) * scale,
                    (value * 255. - 128.) * RETURN_STEP);
}

inline float4 return_phase(float t) {
    auto a = RETURN_RATE * t;
    return float4(cos(a), sin(a)).xzyw;
}

inline float3 returning(thread const Maps &maps, float2 p, float t) {
    auto uv = (p - BASIN_ORIGIN) / BASIN_GRID;
    if (!inside_basin(maps, uv)) {
        return float3(0.);
    }
    return return_phase(t) * response_grid(maps, uv);
}

// Differentiate the bilinear gain, phase and echo with the same four
// samples as flight.Water.sample. This runs on the water mesh. The distant
// normal field uses only the smoothly varying wave and its pixel footprint.
inline float4 elevation(thread const Maps &maps, float2 p, float t) {
    auto uv = p / maps.flight.water.y + 256.;
    auto at = clamp(uv, float2(0.), float2(512.));
    auto tile = min(int2(at), int2(511));
    auto f = at - float2(tile);
    auto origin = tile + int2(513, 0);
    auto a = maps.ground_light.read(uint2(origin), 0).xyz;
    auto b = maps.ground_light.read(uint2(origin + int2(1, 0)), 0).xyz;
    auto c = maps.ground_light.read(uint2(origin + int2(0, 1)), 0).xyz;
    auto d = maps.ground_light.read(uint2(origin + int2(1, 1)), 0).xyz;
    auto cross_term = d - c - b + a;
    auto value = a + f.x * (b - a) + f.y * (c - a + f.x * cross_term);
    auto delta = choose(float2(0.), float2(1. / maps.flight.water.y), uv == at);
    auto scale = float3(1., 2., 1.);
    auto gx = (b - a + f.y * cross_term) * scale * delta.x;
    auto gy = (c - a + f.x * cross_term) * scale * delta.y;
    auto h =
        wave_packet(maps, p, t, float4(value, 0.), float2(0.), float2(0.), transpose(float2x3(gx, gy)))[1];
    auto cell = (p - BASIN_ORIGIN) / BASIN_GRID;
    if (inside_basin(maps, cell)) {
        auto response = response_grid(maps, cell);
        auto phase = return_phase(t);
        auto speed = dot(response[2], phase.yxwz * RETURN_RATE.xxyy * float4(-1., 1., -1., 1.));
        h += float4(phase * response, speed);
    }
    return h;
}

inline float3 local_train(thread const Maps &maps, float2 p, float t) {
    return elevation(maps, p, t).xyz;
}

// Local height, slope and advected air. The pressure solver has a fixed
// world-space cell size and never depends on the viewer or pixel density.
inline float4 disturbance(thread const Maps &maps, float2 p) {
    if (maps.flight.wake.w == 0.) {
        return float4(0.);
    }
    auto q = (p - maps.flight.wake.xy) * maps.flight.wake.z;
    if (any(q < float2(0.)) || any(q > float2(95.))) {
        return float4(0.);
    }
    auto uv = (q + float2(0.5, 2052.5)) /
              float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
    auto f = maps.ground_light.sample(linear_filter, uv, level(0.));
    return float4((f.xyz * 255. - 128.) * (float3(0.5, 0.5, 0.0625) / 127.), f.w) * maps.flight.wake.w;
}

// Match flight.ShipWake. The two unused lanes after each mooring's
// slopes carry history in world metres, even on a replay seek.
struct ShipWave {
    float height;
    float2 slope;
    float air;
    float2 flow;
};

inline ShipWave ship_wave(thread const Maps &maps, float2 p) {
    auto result = ShipWave{};
    auto nearest = 1e6;
    auto ships = maps.flight.moorings[0];
    for (uint i = 0; i < 2; i++) {
        auto scale = maps.flight.moorings[13].tilt[2 + i];
        auto hull = i == 0 ? ships.pivot : ships.tilt;
        auto delta = p - hull.xy;
        auto load = length(hull.zw);
        if (scale <= 0. || load < 0.01 || dot(delta, delta) > 1600. * scale * scale) { continue; }
        auto forward = hull.zw / load;
        auto origin = hull.xy - forward * (4.43 * scale);
        auto along = dot(p - origin, -forward);
        auto across = p - origin + forward * along;
        auto best = dot(across, across) + max(along, 0.) * max(along, 0.);
        auto aft = -forward;
        auto age = 0.;
        auto distance = 0.;
        for (uint j = 0; j < 6; j++) {
            auto past = maps.flight.moorings[1 + j * 2 + i].tilt.zw;
            auto line = past - origin;
            auto len2 = dot(line, line);
            auto len = sqrt(len2);
            auto projection = dot(p - origin, line) / max(0.0001, len2);
            auto u = saturate(projection);
            auto offset = p - origin - u * line;
            auto error = dot(offset, offset);
            // Overlap the two tangent projections on the inside of a bend.
            auto width = 0.64 * scale * scale + 0.45 * min(best, error);
            auto blend = smoothstep(-width, width, best - error);
            along = mix(along, distance + projection * len, blend);
            across = mix(across, p - origin - projection * line, blend);
            aft = mix(aft, line / max(0.01, len), blend);
            age = mix(age, (float(j) + projection) / 6., blend);
            best = min(best, error);
            origin = past;
            distance += len;
        }
        auto metres = sqrt(best);
        auto q = float2(100. + 10. * along / scale, 12.5 * metres / scale);
        if (best >= nearest || q.x < 0. || q.x > 351. || q.y > 126.) { continue; }
        nearest = best;
        auto uv = (q + float2(256.5, 2053.5)) /
                  float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
        auto tap = maps.ground_light.sample(linear_filter, uv, level(0.));
        auto wave = tap.rgb * 255. - 128.;
        auto fade = min(load, 1.) * (1. - smoothstep(0.55, 1., age));
        auto outboard = across / max(0.001, length(across));
        result.height = wave.r * (0.001 * scale * fade);
        result.slope = (aft * wave.g + outboard * wave.b) * (fade / 160.);
        // The chord shortens inside a turn. Let the inner whitecap
        // disperse before it folds back towards the bow. Water still
        // rises under it, and the propeller plume keeps its full width.
        auto run = along + 4.43 * scale;
        auto stretch = dot(delta, delta) / max(0.01, run * run + best);
        auto flank = smoothstep(2. * scale, 3.84 * scale, metres);
        result.air = tap.a * fade * mix(1., smoothstep(0.54, 0.94, stretch), flank);
        result.flow = aft * (0.63 - 0.42 * saturate(age)) + 0.29 * outboard;
    }
    return result;
}

inline Swell ocean(thread const Maps &maps, uint id, float3 section) {
    auto cell = float2(float(id % 145u), float(id / 145u)) - 72.;
    auto axis = cell / 72.;
    auto r2 = axis * axis;
    auto offset = 0.105 * cell + axis * r2 * (39. + 1750. * r2 * r2 * r2);
    auto xy = maps.flight.eye_showcase.xy + offset;
    auto channel_grid = CLIP_CHANNEL && maps.flight.scatter.a > 0.;
    if (!channel_grid && place_id(maps) == 3.) {
        auto x = id % SEA_SIDE;
        auto y = id / SEA_SIDE;
        auto a = maps.flight.lattice[x / 2u];
        auto b = maps.flight.lattice[y / 2u];
        xy = float2(choose(a.x, a.z, (x & 1u) != 0u), choose(b.y, b.w, (y & 1u) != 0u));
        offset = xy - maps.flight.eye_showcase.xy;
    }
    if (channel_grid) {
        // The banks rise well above the highest wave before ±7 m. Snap
        // rows to the same 2 m intervals and diagonal as the ground.
        auto t = float(id / 85u) * (1. / 12.);
        auto u = float(id % 85u) * (1. / 6.) - 7.;
        auto centre = choose(mix(section.x, section.y, t), section.y, id >= 1020u);
        xy = float2(centre + u, section.z + 2. * t);
        offset = xy - maps.flight.eye_showcase.xy;
    }
    auto amp = 1. - smoothstep(choose(12., 15., channel_grid), 23., length(offset));
    auto wave = float3(0.);
    if (amp > 0.) {
        wave = local_train(maps, xy, maps.flight.location.y);
    }
    auto h = wave.z + disturbance(maps, xy).z;
    if (place_id(maps) == 3. && amp > 0.) { h += ship_wave(maps, xy).height; }
    auto p = float3(xy, mean_level(maps) + h * amp);
    // Resolve the three advected crests once per vertex inside the
    // dense part of the grid. The overlap covers a full ring of cells.
    auto energy = 0.;
    auto gain = float4(0.);
    auto flow = float4(0.);
    if (dot(offset, offset) < choose(484., 529., channel_grid)) {
        gain = shore_gain(maps, xy);
        flow = channel_at(maps, xy);
        // Small buoy cuts can lie between the coarse shoreline samples.
        auto uv = (xy - BASIN_ORIGIN) / BASIN_GRID;
        auto edge = gain.w < 0.18;
        if (!edge && inside_basin(maps, uv)) {
            auto at = uv + float2(0.5, 2180.5 + float(BASIN_SIZE.y));
            edge =
                maps.ground_light
                    .sample(linear_filter,
                            at / float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height())),
                            level(0.))
                    .z < 0.74;
        }
        if (edge) {
            auto t = maps.flight.location.y;
            energy = wash(maps, xy, t, gain, flow.xy * 2. - 1., wave);
        }
    }
    return Swell{maps.flight.vp * float4(p, 1.), p, wave.xy * amp, energy, gain, flow};
}

inline float4 short_waves(thread const Maps &maps, float2 p, float2 dx, float2 dy) {
    auto t = maps.flight.location.y;
    auto a = maps.grain_maps.sample(detail_filter, p * 0.116 + float2(0.012, -0.030) * t, 8,
                                    gradient2d(dx * 0.116, dy * 0.116));
    auto r = float2x2(0.135, 0.204, -0.204, 0.135);
    auto b = maps.grain_maps.sample(detail_filter, r * p + float2(-0.032, -0.027) * t, 8,
                                    gradient2d(r * dx, r * dy));
    // Pull the second slope back through the same rotation as its UVs.
    auto slope = (a.xy - 0.5) + (b.xy - 0.5) * r * (0.63 / length(r[0]));
    return float4(slope, a.z + b.z - 1., a.w + b.w);
}

inline float2 drift_at(thread const Maps &maps, float2 current) {
    // Wind transports capillary detail across the swell. Use this same
    // offset for reflected light on hulls and refraction on the seabed.
    auto t = maps.flight.location.y;
    return current * (1.9 * sin(t * 0.41)) + maps.flight.wind.xy * (0.012 * t);
}

// A crest focuses transmitted light, a trough focuses reflected light.
// Filter the same curvature field as the surface through the projected
// footprint and lose contrast as the capillary waves become unresolved.
inline float light_web(thread const Maps &maps, float2 p, float2 dx, float2 dy, float focus) {
    auto wave = short_waves(maps, p, 1.42 * dx, 1.42 * dy);
    auto offset = abs(wave.z - focus);
    return (1. - smoothstep(0., 0.12, offset)) * (1. - saturate(wave.w * 1.8));
}

// A height interval on each footprint distinguishes solid hulls from
// overhanging decks. Both block light, but only the former displace water.
inline float water_path(thread const Maps &maps, float3 p) {
    auto span = shore_sample(maps, p.xy, float2(1.)).zw * 16.;
    auto z = p.z - mean_level(maps);
    auto bottom = max(span.x, -bed_at(maps, p.xy).x);
    return smoothstep(-0.02, 0.12, z - bottom) * smoothstep(0., 0.19, span.y - z);
}

// Evaluate the reflected solar path backwards. Reject a dry, shaded or
// occluded source before evaluating the animated caustic. The height term
// in the Jacobian keeps the projected mesh stable on vertical receivers.
inline float3 reflected_web(thread const Maps &maps, float3 p, float3 n, float3 dx, float3 dy, float d) {
    auto z = p.z - mean_level(maps);
    if (water_mode(maps) < 1. || z < 0. || z > 3.9 || d > 55. || n.z > 0.72) {
        return float3(0.);
    }
    auto sun = maps.flight.sun.xyz;
    auto incoming = float3(sun.xy, -sun.z);
    auto incidence = dot(incoming, n);
    if (incidence <= 0. || sun.z < 0.065) {
        return float3(0.);
    }
    auto gradient = sun.xy / sun.z;
    auto q = p.xy + gradient * z;
    auto field = shore_gain(maps, q);
    if (field.x < 0.012 || bed_at(maps, q).x <= 0.) {
        return float3(0.);
    }
    auto lift = float3(q, mean_level(maps) + 0.062);
    auto channel = channel_at(maps, q);
    auto visible = visibility(maps, lift) * (1. - channel.z);
    if (visible <= 0.) {
        return float3(0.);
    }
    auto end = p + n * 0.07;
    visible *= water_path(maps, mix(lift, end, 0.28)) * water_path(maps, mix(lift, end, 0.62)) *
               water_path(maps, mix(lift, end, 0.86));
    if (visible <= 0.) {
        return float3(0.);
    }
    auto wave = train(maps, q, maps.flight.location.y, field) + returning(maps, q, maps.flight.location.y) +
                disturbance(maps, q).xyz;
    auto bend = wave.xy * (2.5 + z) - gradient * wave.z;
    auto drift = drift_at(maps, channel.xy * 2. - 1.);
    auto focus = light_web(maps, q + bend - drift, dx.xy + gradient * dx.z, dy.xy + gradient * dy.z,
                           -0.24 / (0.6 + z));
    auto fade = (1. - smoothstep(1.45, 3.9, z)) * (1. - smoothstep(34., 55., d));
    auto flux = incidence * visible * fade * (0.024 + focus * sqrt(field.x) * 1.61) / (1. + z * 0.62);
    return maps.flight.key.rgb * float3(0.63, 0.89, 1.) * flux;
}

// One phase per wave. Recover both previous elevations by rotating
// sin/cos through the fixed time offsets emitted with the spectrum.
inline float3 height_term(GravityWave wave, TideSite site, float4 lag) {
    auto phase = wave.k * (dot(site.q, wave.direction) + site.shift) - wave.omega * (site.time + wave.delay);
    auto height = wave.amplitude * choose(1., site.echo, wave.echo);
    auto s = sin(phase);
    return float3(s, s * lag.xy + cos(phase) * lag.zw) * height;
}

inline float3 water_marks(thread const Maps &maps, float2 p, float t, float4 f) {
    auto phase = float2(dot(p, WARP_X), dot(p, WARP_Y));
    auto q = p + WARP_SIZE * sin(phase);
    auto times = float3(t, t - 0.42, t - 1.11);
    auto marks = height_sum(maps, TideSite{q, 2. * f.y - 1., f.z, t}) * f.x;
    auto cell = (p - BASIN_ORIGIN) / BASIN_GRID;
    if (inside_basin(maps, cell)) {
        // Marks only need the height. Let the sampler interpolate the
        // coefficients. The flight normal still uses the four-tap gather.
        auto uv = (cell + float2(0.5, 2180.5)) /
                  float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
        auto v = (maps.ground_light.sample(linear_filter, uv, level(0.)) * 255. - 128.) * RETURN_STEP;
        marks += float3(dot(v, return_phase(times.x)), dot(v, return_phase(times.y)),
                        dot(v, return_phase(times.z)));
    }
    return marks;
}

inline float transient_mark(thread const Maps &maps, float2 p) {
    if (maps.flight.wake.w == 0.) {
        return -0.25;
    }
    auto q = ((p - maps.flight.wake.xy) * maps.flight.wake.z - 1.) / 3.;
    if (any(q < float2(0.)) || any(q > float2(31.))) {
        return -0.25;
    }
    auto uv = (q + float2(96.5, 2052.5)) /
              float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
    return maps.ground_light.sample(linear_filter, uv, level(0.)).x * (0.5 * maps.flight.wake.w) - 0.25;
}

// Reconstruct the recent wet front from the same deterministic train as
// the flight kernel. Capillary uptake and evaporation differ by substrate.
inline float3 climbed_marks(thread const Maps &maps, float3 marks) {
    if (place_id(maps) != 1. && place_id(maps) != 3.) {
        return marks;
    }
    // Incident pressure drives a thin film above the waterline. Leave
    // progressively less gloss at the two older, draining high-water marks.
    auto head = 1. - exp2(-max(marks, float3(0.)) * 95.);
    return marks + head * float3(0.069, 0.055, 0.026);
}

inline float2 wet_front(thread const Maps &maps, float2 p, float z, float t, float4 f, float wick,
                        float grain) {
    auto contact = 0.018 + 0.061 * f.x + 0.03 * grain;
    auto capillary = 0.05 + wick * (0.211 + 0.154 * f.x) + 0.117 * grain;
    // The echo, like the gain, is UNORM. The present mark bounds the
    // maximum from below, and neither delayed mark can exceed a crest.
    // Outside this interval both smoothsteps have already saturated.
    auto inside = maps.flight.wake.w > 0. && all(abs(p - maps.flight.wake.xy - float2(3.)) <= float2(3.));
    auto bound = MAX_RISE * f.x + 0.00001 + choose(0., RETURN_LIMIT, place_id(maps) == 3.) +
                 choose(0., 0.25 * maps.flight.wake.w, inside);
    auto upper = bound + choose(0., 0.069, place_id(maps) == 1. || place_id(maps) == 3.);
    if (z > max(contact + 0.044 + upper, capillary + 0.49 * upper)) {
        return float2(0.);
    }
    if (z < min(contact - bound, 0.018 - 0.49 * bound)) {
        return float2(1.);
    }
    auto marks = climbed_marks(maps, water_marks(maps, p, t, f));
    auto high = max(max(marks.x + disturbance(maps, p).z, transient_mark(maps, p)),
                    max(marks.y - 0.011, marks.z - 0.027));
    auto film = 1. - smoothstep(contact, contact + 0.044, z - high);
    auto damp = 1. - smoothstep(0.018, capillary, z - high * 0.49);
    return float2(film, damp);
}

inline float2 film_at(thread const Maps &maps, float3 p, float wick, float grain) {
    auto z = p.z - mean_level(maps);
    if (water_mode(maps) < 1. || abs(z) > 0.88) {
        return float2(0.);
    }
    auto f = shore_gain(maps, p.xy);
    if (bed_at(maps, p.xy).x < -0.92) {
        return float2(0.);
    }
    return wet_front(maps, p.xy, z, maps.flight.location.y, f, wick, grain);
}

// Solve z(t) + depth(xy(t)) = 0 against the static height field. Bound
// every correction and fall back at vertical banks and opaque obstacles.
inline float3 trace_bed(thread const Maps &maps, float3 p, float3 ray, float3 bed) {
    auto z = p.z - mean_level(maps);
    auto guess = max(0., bed.x + z) / max(0.35, -ray.z);
    auto t = guess;
    auto field = bed_at(maps, p.xy + ray.xy * t);
    for (auto step = 0; step < 2; step++) {
        auto residual = z + ray.z * t + field.x;
        auto derivative = ray.z + dot(ray.xy, field.yz);
        if (derivative > -0.17 || abs(residual) < 0.012) {
            break;
        }
        t = clamp(t - clamp(residual / derivative, -1.2, 1.2), 0., 6.);
        field = bed_at(maps, p.xy + ray.xy * t);
    }
    auto error = abs(z + ray.z * t + field.x);
    auto hit = p.xy + ray.xy * t;
    auto blocked = channel_at(maps, mix(hit, p.xy, 0.5)).z;
    auto trust = (1. - smoothstep(0.035, 0.21, error)) * (1. - smoothstep(0.15, 0.66, blocked));
    return float3(mix(p.xy, hit, trust), mix(guess, t, trust));
}

// Air collects where water piles up against a wall or opposing crests
// steepen. The old elevation follows the local current. Its load survives
// the following trough, including on an arbitrary seek in Studio.
inline float wash(thread const Maps &maps, float2 p, float t, float4 field, float2 drift, float3 f) {
    auto a = p - drift * 0.36;
    auto b = p - drift * 0.93;
    auto last = train(maps, a, t - 0.36, field) + returning(maps, a, t - 0.36);
    auto old = train(maps, b, t - 0.93, field) + returning(maps, b, t - 0.93);
    auto rise = max(0., f.z - last.z) + 0.48 * max(0., last.z - old.z);
    auto compression = length(f.xy) + 0.52 * length(last.xy);
    return saturate(6.7 * compression + 12. * rise + 0.27 * length(drift));
}

inline float4 bubble_patch(thread const Maps &maps, float2 p, float detail) {
    auto scale = 1. / float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
    auto uv = fract(p) * 127. + float2(128.5, 2052.5);
    auto cell = maps.ground_light.sample(linear_filter, uv * scale, level(0.));
    auto flecks = 0.29 * cell.y + 0.46 * cell.z + 0.36 * cell.w;
    auto pores = 0.;
    auto rim = 0.;
    if (detail > 0.) {
        // Rotate the much smaller caps across the raft. Both populations
        // travel in the same material coordinates as the large windows.
        auto q = float2(dot(p, float2(3.017, 1.473)), dot(p, float2(-1.473, 3.017)));
        auto cap = fract(q) * 127. + float2(608.5, 2052.5);
        auto bead = maps.ground_light.sample(linear_filter, cap * scale, level(0.));
        pores = detail * (0.56 * bead.x + 0.38 * bead.z - 0.21);
        rim = detail * (0.48 * bead.y + 0.79 * bead.w - 0.18);
    }
    return float4(cell.x, flecks, pores, rim);
}

// A filtered pair of high and low bytes gives a submillimetre material
// displacement without an extra texture or a filterable half-float format.
inline float2 foam_travel(thread const Maps &maps, float2 q, float second) {
    auto texel = clamp(q, float2(0.), float2(31.)) + float2(96.5, 2084.5 + 32. * second);
    auto uv = texel / float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
    auto bytes = maps.ground_light.sample(linear_filter, uv, level(0.));
    return (bytes.xy * 256. + bytes.zw) * (255. / 65536.) - 0.5;
}

// Far from the quad, reconstruct the drift at two ages. In the local grid
// sample the two integrated flow maps. Each is reset at a zero of its
// weight, so a change of direction carries the pores around with the foam.
inline float froth(thread const Maps &maps, float2 p, float2 flow, float t, float amount, float foot, float h,
                   float tracer) {
    auto detail = 1. - smoothstep(0.006, 0.055, foot);
    auto average = 0.62 * smoothstep(0.09, 0.86, amount);
    if (detail <= 0. || amount < 0.015) {
        return average;
    }
    auto age = fract(t * 0.44 + float2(0., 0.5)) - 0.5;
    auto at = p + float2(h, -h) * 0.017;
    auto drift = flow * 2.27;
    auto caps = 1. - smoothstep(0.0015, 0.009, foot);
    auto a = bubble_patch(maps, (at - age.x * drift) * 1.76, caps);
    auto b = bubble_patch(maps, (at - age.y * drift) * 1.76 + float2(0.39, 0.87), caps);
    auto holes = mix(a, b, abs(age.x) * 2.);
    if (tracer > 0.002) {
        auto q = ((p - maps.flight.wake.xy) * maps.flight.wake.z - 1.) / 3.;
        auto x = bubble_patch(maps, (p - foam_travel(maps, q, 0.)) * 1.76, caps);
        auto y = bubble_patch(maps, (p - foam_travel(maps, q, 1.)) * 1.76 + float2(0.39, 0.87), caps);
        auto phase = fract(floor(t * 60. + 0.0001) / 36.);
        auto first = 0.5 - 0.5 * cos(6.2831853 * phase);
        holes = mix(holes, mix(y, x, first), smoothstep(0.002, 0.042, tracer));
    }
    auto fill = amount + 0.36 * holes.x + 0.43 * holes.y + 0.24 * h + 0.33 * holes.w - 0.14 * holes.z;
    // Thin margins break into bright caps. In thick patches leave dark
    // aerated windows and shade the interiors below the glinting rims.
    auto gap = 1. - smoothstep(0.015, 0.39, holes.x + 0.31 * holes.y + 0.16 * h);
    auto scatter = 0.42 + 0.45 * holes.y + 0.13 * holes.x + 0.56 * holes.w - 0.39 * holes.z;
    auto white = smoothstep(0.71, 1.045, fill) * scatter * (1. - 0.76 * gap);
    auto margins = 0.34 * smoothstep(0.05, 0.46, holes.w) * smoothstep(0.56, 0.94, fill);
    return mix(average, max(white, margins) * smoothstep(0.02, 0.44, amount), detail);
}

// A short capillary-gravity train below each disc. At k=144 rad/m,
// sqrt(g*k + sigma*k^3/rho) is about 40.4 rad/s. The pressure solver
// handles wavelengths longer than the grid pitch. Fade at Nyquist.
inline float2 capillary_rings(thread const Maps &maps, float2 p, float t, float grain, float foot) {
    auto slope = float2(0.);
    for (auto i = 0u; i < 4u; i++) {
        auto jet = maps.flight.discs[i];
        auto d = p - jet.xy;
        auto r2 = dot(d, d) * jet.z * jet.z;
        if (jet.w > 0. && r2 < 12.25) {
            auto r = length(d);
            auto u = r * jet.z;
            auto phase = r * 144. - t * 40.4 + float(i) * 2.4 + 3.1 * grain;
            auto turn = sin(21. * d.x + 29. * d.y + float(i) * 2.1 - 9.2 * t);
            auto envelope = (1. - smoothstep(0.9, 3.5, u)) / (0.57 + u * u);
            slope += d * (jet.z * jet.w * envelope * sin(phase + 1.6 * turn));
        }
    }
    return slope * (0.133 * (1. - smoothstep(0.007, 0.022, foot)));
}

// The ray starts in water. Attenuate red over a shorter path than green
// and blue, with the same coefficients as the view from above.
// Three samples along the eye ray. Project each back through the
// refracted sun direction onto the same moving capillary pattern used
// above the waterline. The in-scattered light follows those shafts.
inline float shaft_light(thread const Maps &maps, float3 ray, float d, float3 sun) {
    auto fall = sun.xy / sun.z;
    auto eye = maps.flight.eye_showcase.xy + maps.flight.immersion.x * fall;
    auto t = maps.flight.location.y;
    auto shift = t * float2(0.012, -0.030);
    auto at = eye * 0.116 + shift;
    auto path = (ray.xy - ray.z * fall) * min(3., d) * 0.116;
    auto a = maps.grain_maps.sample(detail_filter, at + path * 0.17, 8, level(2.1)).z;
    auto b = maps.grain_maps.sample(detail_filter, at + path * 0.48, 8, level(2.8)).z;
    auto c = maps.grain_maps.sample(detail_filter, at + path * 0.82, 8, level(3.3)).z;
    return smoothstep(0.29, 0.70, 0.44 * a + 0.33 * b + 0.23 * c);
}

inline float3 water_path_light(thread const Maps &maps, float3 color, float3 ray, float d) {
    auto depth = maps.flight.immersion.x;
    auto trans = exp(-float3(1.38, 0.72, 0.56) * d);
    auto lateral = maps.flight.sun.xy * 0.7502;
    auto sunlight = float3(lateral, sqrt(1. - dot(lateral, lateral)));
    auto forward = saturate(dot(ray, sunlight));
    auto glow = 0.025 + 0.27 * forward + 0.91 * pow(forward, 13.);
    auto focus = shaft_light(maps, ray, d, sunlight);
    auto light = maps.flight.ambient.rgb * (0.68 + 0.57 * ray.z) +
                 maps.flight.key.rgb * (0.08 + glow * (0.28 + 1.77 * focus));
    auto haze = maps.flight.scatter.rgb * light * exp(-0.54 * depth);
    return mix(haze, color, trans);
}

// In the near clip interval the mesh may miss the lens entirely. Close
// that gap against the local tangent at the eye. Fully submerged terrain
// tiles also use this background when culled from the land pass.
inline float3 below_horizon(thread const Maps &maps, float3 ray) {
    auto eye = maps.flight.eye_showcase.xyz;
    auto up = normalize(float3(-maps.flight.immersion.zw, 1.));
    auto cosine = dot(ray, up);
    if (cosine > 0.66) {
        auto refraction = refract(ray, -up, 1.333);
        if (dot(refraction, refraction) > 0.) {
            auto sky = maps.dome.sample(linear_filter, refraction, level(0.35)).rgb;
            return water_path_light(maps, sky, ray, maps.flight.immersion.x / cosine);
        }
    }
    auto bottom = max(0.03, eye.z - mean_level(maps) + maps.flight.immersion.y);
    if (ray.z < -0.035 && bottom < -6. * ray.z) {
        auto d = bottom / (-ray.z);
        auto xz = (eye.xy + ray.xy * d) * 0.32;
        auto silt = maps.decal_map.sample(detail_filter, xz, 8, level(1. + d * 0.66)).rgb;
        auto light = maps.flight.ambient.rgb * 0.65 + maps.flight.key.rgb * 0.34;
        auto tint = silt * light * exp(-float3(1.12, 0.67, 0.52) * maps.flight.immersion.y);
        return water_path_light(maps, tint, ray, d);
    }
    return water_path_light(maps, float3(0.), ray, 18.);
}

// Snell's window. Beyond the critical angle the underside is a mirror.
// Compute both polarization terms at the water-to-air interface.
inline float3 underside(thread const Maps &maps, float3 p, float3 ray, float3 n, float d, float air) {
    auto eta = 1.333;
    auto c = saturate(dot(ray, n));
    auto cos2 = 1. - eta * eta * (1. - c * c);
    auto bounce = reflect(ray, n);
    auto deep = maps.flight.scatter.rgb * (maps.flight.ambient.rgb + 0.31 * maps.flight.key.rgb) *
                (0.55 + 0.37 * bounce.z);
    auto color = deep;
    if (cos2 > 0.) {
        auto out = sqrt(cos2);
        auto s = (eta * c - out) / (eta * c + out);
        auto t = (c - eta * out) / (c + eta * out);
        auto r = 0.5 * (s * s + t * t);
        auto dir = eta * ray + (out - eta * c) * n;
        auto sky = maps.dome.sample(linear_filter, dir, level(0.18)).rgb;
        auto edge = 1. - smoothstep(0.09, 0.45, dir.z);
        auto coast = mix(sky, radiance(maps, p, dir, 0.085), edge * 0.89);
        auto sun =
            maps.flight.key.rgb * (8. * (1. - smoothstep(0.0045, 0.009, length(dir - maps.flight.sun.xyz))));
        color = mix(coast + sun, deep, r);
    }
    auto white = maps.flight.ambient.rgb * 0.24 + maps.flight.key.rgb * 0.28;
    return water_path_light(maps, mix(color, white, saturate(air)), ray, d);
}

inline float3 water_light(thread const Maps &maps, float3 p, float2 slope, float energy, float2 dx, float2 dy,
                          float2 pixel, float4 gain, float4 flow_at, float4 lip, float2 stretch) {
    auto delta = p - maps.flight.eye_showcase.xyz;
    auto dist = length(delta);
    auto ray = normalize(delta);
    // The stream's 1/6 m grid oversamples both 2 m flow maps. Hand
    // them back to the pixel shader before the first coarse section.
    auto channel_grid = CLIP_CHANNEL && maps.flight.scatter.a > 0.;
    auto field = gain;
    auto flow = flow_at;
    if (dist > 7.) {
        auto w = smoothstep(7., 14., dist);
        field = mix(gain, shore_gain(maps, p.xy), w);
        flow = mix(flow_at, channel_at(maps, p.xy), w);
    }
    auto current = flow.xy * 2. - 1.;
    auto bed = bed_at(maps, p.xy);
    auto time = maps.flight.location.y;
    auto current_shift = drift_at(maps, current);
    // The short ripples and foam travel with the orbit of the long
    // waves. Carry the same displacement into the mip footprint.
    auto orbit = stretch + choose(float2(0.), 0.113 * slope, place_id(maps) == 1. || place_id(maps) == 3.);
    auto wet = p.xy - orbit;
    auto sx = dx - dfdx(orbit);
    auto sy = dy - dfdy(orbit);
    auto tap = short_waves(maps, wet - current_shift, 1.42 * sx, 1.42 * sy);
    auto footprint = pixel_span(float3(dx, 0.), float3(dy, 0.));
    // Only the stream keeps uniform spacing past 4 m. Keep the
    // variance calculation for grazing footprints in both grids.
    float2x4 waves = {};
    auto first = choose(8.5, 10., channel_grid);

    if (dist > first || footprint > 0.042) {
        waves = wave_packet(maps, p.xy, time, field, dx, dy, float3x2());
    }
    auto packet = waves[0];
    auto swell = mix(slope, packet.xy, smoothstep(first, first + 8., dist));
    auto calm = 0.23 + 0.77 * field.x;
    auto channel = shore_sample(maps, p.xy, float2(1.));
    auto bank = channel.xy * 2. - 1.;
    auto reach = field.w * 16.;
    auto response = 0.;
    auto uv = (p.xy - BASIN_ORIGIN) / BASIN_GRID;
    if (inside_basin(maps, uv) && dist < 48.) {
        auto coords = uv + float2(0.5, 2180.5 + float(BASIN_SIZE.y));
        auto local = maps.ground_light.sample(
            linear_filter,
            coords / float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height())), level(0.));
        auto w = (1. - smoothstep(34., 48., dist)) * (1. - smoothstep(0.66, 0.98, local.z));
        bank = mix(bank, local.xy * 2. - 1., w);
        response = w * local.w;
        reach = mix(reach, max(0., local.z * 4. - 0.078), w);
    }
    // An incident wave and a weaker dispersive wake at nearby wet edges.
    // Both are local slopes, below the bandwidth of the contact surface.
    auto edge = 1. - smoothstep(0.12, 2.4, reach);
    auto wash_phase = reach * 13.4 - time * 8.15 + tap.z * 1.72;
    auto runup = smoothstep(0.0, 0.71, energy + 9. * (p.z - mean_level(maps)));
    auto eddy = (bank + current * 0.3) * sin(wash_phase) * edge * (0.012 + 0.035 * runup) * calm;
    // The lee surface carries short ripples even between widely spaced swells.
    auto steep = saturate(0.46 + 10. * (p.z - mean_level(maps)));
    // Wind streaks modulate the short ripples, leaving the wake intact.
    auto streak = 0.5;
    if (place_id(maps) == 1.) {
        auto lanes = float2x2(0.855, -0.519, 0.519, 0.855) * (wet - current_shift);
        auto wind = weather_noise(maps, lanes * float2(0.37, 0.101) - float2(0.028, 0.064) * time);
        streak = smoothstep(0.37, 0.73, wind + 0.086 * tap.z);
    }
    auto bend = tap.xy * ((0.061 + 0.158 * streak) * calm + 0.035 * edge * runup) + swell * (0.86 + 0.43 * steep) + eddy;
    if (maps.flight.wind.w > 0. && footprint < 0.022 &&
        (maps.flight.discs[0].w + maps.flight.discs[1].w + maps.flight.discs[2].w + maps.flight.discs[3].w) >
            0.) {
        bend += capillary_rings(maps, p.xy, time, tap.z, footprint);
    }
    auto wash = ShipWave{};
    float breaking = 0.;
    float bright = 0.;
    if (place_id(maps) == 3. && footprint < 0.65) {
        wash = ship_wave(maps, p.xy);
        auto resolve = 1. - smoothstep(0.13, 0.65, footprint);
        bend += wash.slope * resolve;
        wash.air *= resolve;
        if (wash.air > 0.003) {
            // Entrained air persists below the surface. The white rafts
            // are thinner and collect on the forward lip of each roller.
            // The short ripples warp this lookup. Include their stretch in the
            // sample footprint so pore edges stay together as the eye moves.
            auto boil = short_waves(maps, wet * 1.91 + 0.055 * tap.xy, 3.65 * sx, 3.65 * sy);
            auto trail = wet + 0.18 * tap.xy + 0.076 * boil.xy;
            auto cell = bubble_patch(maps, trail * 0.131, 0.);
            auto foam = 0.84 * cell.y + 0.48 * cell.x + 0.56 * boil.z + 0.46 * tap.z;
            bright = saturate(0.36 + 8.3 * wash.height + 0.49 * tap.z + 0.33 * boil.z);
            bend += (0.41 * boil.xy + 0.28 * tap.xy) * wash.air;
            wash.air *= clamp(0.69 + 0.56 * foam, 0.28, 1.25);
            breaking = saturate(1.16 * wash.air) * saturate(0.69 * foam + 0.61 * bright - 0.18);
        }
    }
    auto transient = disturbance(maps, p.xy);
    auto impact = contact_wave(maps, p.xy, footprint);
    // Air and steep short fronts excite much smaller ripples. Use the
    // advected tracer, so their roughness outlives the pressure source.
    auto stirred = saturate(6. * length(transient.xy) + 0.87 * transient.w);
    auto ripple = (transient.xy + 0.36 * stirred * tap.xy) * (1. - smoothstep(0.04, 0.19, footprint));
    auto fold = smoothstep(0.001, 0.031, length(stretch));
    auto jet = float2(0.);
    if (fold > 0.) {
        auto rapids = short_waves(maps, 3.2 * wet - 1.6 * current_shift, 3.2 * sx, 3.2 * sy);
        jet = fold * (0.87 * rapids.xy + 0.34 * tap.xy);
    }
    auto n = normalize(float3(-bend - ripple - impact.xy * 0.56 - jet, 1.) + lip.xyz);
    if (maps.flight.immersion.x > 0.) {
        auto bubbles = transient.w * (1.72 + 0.71 * tap.z) + 0.4 * impact.z + wash.air;
        return underside(maps, p, ray, n, dist, bubbles);
    }
    auto r = reflect(ray, n);
    auto reflectance = fresnel(abs(dot(-ray, n)), float3(0.0204 + 0.031 * fold));
    // Estimate a short reflected path against the local tangent plane
    // of the waterline. A mast reflected across open water is far away.
    // The bottom of a piling reflected just in front of it barely moves.
    auto toward = -dot(r.xy, bank);
    auto near_face = smoothstep(0.08, 0.51, toward) * (1. - smoothstep(0.34, 1.6, reach));
    auto entry = max((reach + 0.018) / max(toward, 0.12), (0.019 + mean_level(maps) - p.z) / max(0.12, r.z));
    auto travel = mix(4.7, min(4.7, entry), choose(0., near_face, place_id(maps) == 3.));
    auto mirror = planar_light(maps, p, r, false, travel);
    auto incident = direct_shadow(maps, p, float3(0., 0., 1.));
    auto sea = maps.flight.scatter.rgb * (1. - 0.65 * flow.w);
    if (place_id(maps) == 1.) {
        auto pool = 1. - 0.43 * edge - 0.178 * flow.z;
        sea *= mix(float3(0.59, 0.796, 0.82), float3(1.48, 1.28, 1.012), streak) * pool;
    }
    auto body = sea;
    if (bed.x < 4.4) {
        auto refracted = refract(ray, n, 0.7502);
        auto hit = trace_bed(maps, p, refracted, bed);
        auto transmittance = exp(-float3(1.38, 0.72, 0.56) * hit.z);
        auto bottom =
            maps.decal_map.sample(detail_filter, hit.xy * 0.32, 8, gradient2d(dx * 0.32, dy * 0.32));
        // Trace the *sun* back through the mean surface at the bed hit.
        // The view ray can enter in sunlight and land in a pier's shadow.
        auto solar = refract(-maps.flight.sun.xyz, float3(0., 0., 1.), 0.7502);
        auto depth = max(0., -refracted.z * hit.z + mean_level(maps) - p.z);
        auto entrance = hit.xy + solar.xy * (depth / solar.z);
        auto path = channel_at(maps, entrance);
        auto open = smoothstep(0., 0.09, bed_at(maps, entrance).x) * (1. - path.z);
        auto gain = 0.47;
        // A shaded or blocked entrance contributes no focused sunlight.
        // Skip both filtered capillary layers under piers and hulls.
        if (open > 0.) {
            auto lit = open * visibility(maps, float3(entrance, mean_level(maps) + 0.03));
            if (lit > 0.) {
                auto drift = drift_at(maps, path.xy * 2. - 1.);
                auto light = light_web(maps, entrance + swell * depth - drift, dx, dy, 0.28 / (0.55 + depth));
                gain += lit * (0.35 + light * 1.85);
            }
        }
        auto rock = pigment(bottom.rgb) * float3(0.90, 1.17, 1.19) * gain;
        body = mix(sea, rock, transmittance);
    }
    if (fold > 0. && choices(maps).z != 0u && water_mode(maps) >= 2. && maps.flight.location.w > 0.) {
        // The underside of a curling sheet can see the pier through
        // a few centimetres of water. Its mirror already contains the
        // wet wall. Reproject a point just above the waterline into it.
        auto through = refract(ray, n, 0.7502);
        auto at = p.xy + through.xy * 0.047 - stretch * 0.25;
        auto clip =
            maps.flight.vp * float4(at, mean_level(maps) - 0.039 - abs(p.z - mean_level(maps)) * 0.36, 1.);
        auto q = 0.5 + float2(0.5, -0.5) * MIRROR_APERTURE * clip.xy / max(0.001, clip.w);
        auto uv = float2(q.x, q.y * choose(1., 0.5, wet_deck(maps)));
        auto wall = maps.plane_light.sample(linear_filter, uv, level(0.));
        auto open = 1. - smoothstep(0.465, 0.5, max(abs(q.x - 0.5), abs(q.y - 0.5)));
        auto clear = fold * open * (0.62 - 0.43 * lip.w) * maps.flight.location.w;
        body = body * (1. - wall.a * clear) + wall.rgb * float3(0.58, 0.79, 0.88) * clear;
    }
    auto median = normalize(maps.flight.sun.xyz - ray);
    // Variance of the linearised normal over one square pixel. This term
    // handles resolved wave curvature, packet.w the unresolved spectrum.
    auto nx = dfdx(n);
    auto ny = dfdy(n);
    auto variance = (dot(nx, nx) + dot(ny, ny)) / 12.;
    auto broadening = sqrt(max(0., packet.w) + variance) + 0.031 * calm * smoothstep(0.12, 1., footprint);
    auto rough = 0.025 + 0.077 * tap.a * calm + broadening + 0.058 * stirred;
    auto sun = rough * rough / ggx_denominator(n, median, saturate(dot(n, median)), rough, 0.);
    auto spark = maps.flight.key.rgb * min(6., sun * 0.025) * incident;
    auto lit = body * (maps.flight.ambient.rgb * float3(0.25, 0.39, 0.48) + electric(maps, p) +
                       maps.flight.key.rgb * incident * 0.77);
    // More light reaches the eye through the thin, backlit edge of
    // a crest than through the hollow between two successive ridges.
    auto back = saturate(dot(ray, maps.flight.sun.xyz) + 0.26);
    auto beam = saturate(-dot(n.xy, maps.flight.sun.xy) * 2.1) * steep * calm;
    auto glow = fold * (0.24 + 0.52 * lip.w) * (0.93 + 0.73 * tap.z);
    auto veil = (stirred * transient.w + glow + beam * (0.083 + 0.36 * back)) * float3(0.038, 0.135, 0.151) *
                (incident + 0.37);
    // A hollow shows through the bubbles in blue-green. The crest
    // above it transmits and scatters much more of the incident light.
    auto plume = maps.flight.ambient.rgb * float3(0.017, 0.112, 0.138) +
                 maps.flight.key.rgb * float3(0.047, 0.235, 0.265) * incident;
    auto aerated = mix(lit, plume * (0.43 + 0.98 * bright), saturate(0.84 * wash.air));
    // A grazing ray travels farther through entrained air. Only the
    // unbroken surface returns a sharp reflection and a solar glint.
    auto unbroken = exp2(-0.81 * wash.air / max(0.245, abs(dot(ray, n))));
    auto color = mix(aerated + veil, mirror, reflectance * unbroken) + spark * unbroken;
    auto front = 1. - smoothstep(0.015, 0.46 + 0.18 * tap.z, reach);
    auto load = mix(energy, saturate(9. * length(packet.xy) + 10. * packet.z), smoothstep(11., 17., dist));
    auto across = abs(dot(bank, swell));
    // A front rolling up a wall and a short breaker over a shoal leave
    // different traces. The old crests re-enter the receding edge as streaks.
    auto spray_load = choose(load, 0.84 * load, place_id(maps) == 3. || place_id(maps) == 1.);
    auto scour = saturate(spray_load * (0.78 + 0.4 * response) + 3.73 * across + 0.19 * tap.z +
                          0.15 * response * runup);
    auto surge = 0.075 + 0.42 * runup + 0.09 * tap.z;
    auto tongue = 1. - smoothstep(0.03, max(0.06, surge), reach);
    auto collision = (0.55 * front + 0.45 * tongue) * min(0.89, 0.108 + scour * 0.68) *
                     smoothstep(0.031, 0.28, scour + 0.07 * runup);
    auto choppy = place_id(maps) == 1. || place_id(maps) == 3.;
    auto threshold = choose(float3(0.064, 0.132, 0.035), float3(0.136, 0.265, 0.038), choppy);
    auto crest = smoothstep(threshold.x, threshold.y, length(swell) + threshold.z * steep) * steep;
    auto shoal =
        (1. - smoothstep(0.045, 0.53, bed.x)) * smoothstep(0.009, 0.052, length(swell) + 0.012 * runup);
    auto bubbles =
        max(max(collision, lip.w), 0.63 * crest + 0.64 * shoal) * (1. - smoothstep(22., 52., dist));
    auto drift = current + swell * 0.41 + bank * (front * (0.076 - 0.17 * runup));
    // Air fraction is an optical density. A longer grazing path scatters
    // more light. Keep the low-load perimeter porous as a patch thins.
    auto path = 1. / max(0.42, abs(dot(ray, n)));
    auto air = 1. - exp2(-transient.w * (2.39 + 0.86 * path));
    auto frothiness = mix(max(bubbles, max(impact.z * 0.57, air)), 0.13 + 0.68 * lip.w, fold);
    frothiness = max(frothiness, breaking);
    drift += wash.flow * saturate(1.36 * wash.air);
    auto film = froth(maps, wet, drift, time, frothiness, footprint, tap.z, transient.w * (1. - fold));
    auto foam = film * (1. - 0.14 * fold);
    foam = max(foam, impact.z * (0.22 + 0.47 * tap.z));
    auto milk = maps.flight.ambient.rgb * float3(0.23, 0.28, 0.32) * (1. - 0.5 * flow.w) +
                maps.flight.key.rgb * (0.54 * incident);
    auto facing = saturate(dot(n, maps.flight.sun.xyz));
    auto churn = clamp(0.37 + 0.56 * bright + 0.49 * facing, 0.41, 1.29);
    milk *= 1. + saturate(wash.air * 2.) * (churn - 1.);
    auto fringe = front * front * (1. - foam);
    auto slope_light = 1. - fold * 0.48 * (1. - saturate(dot(n, maps.flight.sun.xyz)));
    return mist(maps, mix(color * (1. - 0.19 * fringe), milk * slope_light, saturate(foam)), ray, dist,
                pixel);
}

inline float4 sea_surface(thread const Maps &maps, Swell i) {
    auto dx = dfdx(i.point.xy);
    auto dy = dfdy(i.point.xy);
    if (water_mode(maps) < 1.) {
        return output_light(maps.flight.scatter.rgb);
    }
    return output_light(water_light(maps, i.point, i.slope, i.energy, dx, dy, i.clip.xy, i.gain, i.flow,
                                    float4(0.), float2(0.)));
}

} // namespace scene
