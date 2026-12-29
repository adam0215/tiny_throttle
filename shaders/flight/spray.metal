namespace scene {

// xyz + age, surface normal + ejection speed, carrier velocity + gravity.
// Resolve the sub-grid leading lip only during ejection. The live field
// carries the outgoing front and receives the returning drops.
inline float3 contact_wave(thread const Maps &maps, float2 p, float footprint) {
    auto source = maps.flight.splash[0];
    auto speed = maps.flight.splash[1].w;
    if (speed <= 0.) {
        return float3(0.);
    }
    auto age = source.w;
    auto delta = p - source.xy - maps.flight.splash[2].xy * (age / (1. + age * 3.));
    auto radius = length(delta);
    auto size = maps.flight.splash[3].w;
    auto front = 0.11 * size + age * (0.62 + speed * 0.32);
    auto d = radius - front;
    auto scale = saturate(speed * 0.51) * (1. - smoothstep(0.057, 0.235, age));
    auto fade = (1. - smoothstep(0.015, 0.088, footprint)) * scale;
    auto phase = d / (0.042 * size + 0.03 * age);
    auto crest = fade / (1. + phase * phase * 0.16);
    return float3(delta / max(0.04, radius) * (sin(phase) * crest * 0.29), crest);
}

// A coherent rim in the first tenth of a second, before the ballistic
// droplets separate. Adjacent segments evaluate the same two endpoints.
inline Bead crown(thread const Maps &maps, float2 st, uint index) {
    auto source = maps.flight.splash[0];
    auto lift = maps.flight.splash[1];
    auto carrier = maps.flight.splash[2];
    auto t = source.w;
    if (t >= 0.24) {
        return Bead{float4(0., 0., -1., 1.), float2(0.), float4(0.), 1u};
    }
    auto shape = maps.flight.splash[3];
    auto a = (float(index % CROWN_SECTIONS) + st.x) * (6.2831853 / float(CROWN_SECTIONS));
    auto v = (float(index / CROWN_SECTIONS) + st.y) / float(CROWN_ROWS);
    auto phase = a + dot(source.xy, float2(0.13, 0.27));
    auto bell = -0.084 * cos(4. * a + 0.31) + 0.045 * sin(3. * phase);
    auto tongue =
        bell + 0.051 * sin(7. * phase) + 0.071 * sin(13. * phase + 1.6) + 0.047 * sin(21. * phase - 0.7);
    auto lip = 0.043 * sin(33. * phase + 0.74 * sin(7. * phase));
    auto axis = shape.xyz;
    auto side = cross(lift.xyz, axis);
    auto dir = axis * cos(a) + side * sin(a);
    // The thin sheet flares at the moving lip. Its root continues to
    // spread over the cavity while the high fingers start to fall.
    auto h = t * ((0.70 + tongue + lip) * lift.w - 0.5 * carrier.w * t);
    auto span = t * lift.w;
    auto radius = (0.101 + 0.14 * bell) * shape.w +
                  span * (0.41 + 0.19 * v + 0.13 * v * v * v + 0.41 * tongue + 0.34 * lip * v);
    auto height = mix(-0.027, h, v) + span * v * (1. - v) * (0.18 - lip);
    auto p = source.xyz + carrier.xyz * t + dir * radius + lift.xyz * height;
    auto eye = normalize(maps.flight.eye_showcase.xyz - p);
    auto tangent = cross(lift.xyz, dir);
    auto tilt = mix(0.13, 0.74, v * v) + 0.29 * tongue;
    auto panel = normalize(dir - lift.xyz * tilt + tangent * (0.16 * sin(17. * phase) + 2. * lip));
    auto rim = pow(1. - abs(dot(eye, panel)), 3.);
    auto r = reflect(-eye, panel);
    auto sun = visibility(maps, p);
    auto glitter = pow(saturate(dot(r, maps.flight.sun.xyz)), 38.);
    auto sky = maps.dome.sample(linear_filter, r, level(1.15)).rgb;
    auto color = sky * (0.33 + 0.29 * rim) + maps.flight.ambient.rgb * float3(0.14, 0.23, 0.28) +
                 maps.flight.key.rgb * (0.11 + 0.21 * rim + 0.83 * glitter) * sun;
    auto tear = 0.14 + 0.045 * sin(8. * phase) + 0.025 * sin(29. * phase);
    auto alpha = smoothstep(0., 0.016, t) * smoothstep(0., 0.033 * shape.w, h) *
                 (1. - smoothstep(tear * 0.59, tear + 0.026, t));
    return Bead{maps.flight.vp * float4(p, 1.), float2(phase, v), float4(color, alpha), 1u};
}

// The returning column starts on the measured upward crossing. Its tip
// and detached beads are ballistic, the neck stays attached to the pool.
inline Bead recoil(thread const Maps &maps, float2 st, uint index) {
    auto base = maps.flight.rebound[0];
    auto launch = maps.flight.rebound[1];
    auto t = base.w;
    auto g = maps.flight.splash[2].w;
    auto gravity = float3(0., 0., g);
    auto height = t * (launch.z - 0.5 * g * t);
    auto fill = smoothstep(0., 0.012, height);
    if (index >= 144u) {
        auto v = maps.ground_light.read(uint2(int2(256 + int(index - 144u), 2052)), 0);
        auto a = 6.2831853 * v.x;
        auto dir = float3(cos(a), sin(a), 0.);
        auto at = max(0., t - v.w * 0.042);
        auto velocity = launch.xyz * (0.85 + 0.43 * v.z) + dir * ((0.05 + v.y * 0.23) * launch.z);
        auto p = base.xyz + at * (velocity - gravity * (0.5 * at));
        auto axis = normalize(velocity - gravity * at + 0.0001);
        auto side = normalize(cross(maps.flight.eye_showcase.xyz - p, axis) + 0.0001);
        auto radius = launch.w * (0.035 + 0.11 * v.y * v.y);
        auto q = p + radius * (axis * st.y * 1.74 + side * st.x);
        auto hue = maps.flight.ambient.rgb * float3(0.18, 0.27, 0.34) +
                   maps.flight.key.rgb * (0.22 + 0.46 * v.z) * visibility(maps, p);
        auto alpha = fill * smoothstep(0., 0.018, at) * (1. - smoothstep(1.25, 2., t * g / launch.z));
        return Bead{maps.flight.vp * float4(q, 1.), st, float4(hue, alpha), 0u};
    }
    auto uv = 0.5 * (st + 1.);
    auto a = (float(index % 16u) + uv.x) * (6.2831853 / 16.);
    auto v = (float(index / 16u) + uv.y) / 9.;
    auto rim = float2(cos(a), sin(a));
    auto fluting = 0.16 * sin(5. * a + v * 5.) + 0.09 * sin(7. * a - v * 11.);
    auto waist = 1. - v;
    auto pulse = 1. + 0.21 * sin(15. * v - 26. * t + fluting * 2.);
    auto r = launch.w * pulse * (1. + fluting) * (1.51 * waist * waist + 0.34 * sqrt(waist));
    auto twist = float2(0.10, -0.057) * launch.w * sin(v * 8. - t * 12.) * v;
    auto centre = base.xyz + float3(launch.xy * (t * v) + twist, mix(-0.027, height, v));
    auto p = centre + float3(rim * r, 0.);
    auto n = normalize(float3(rim, waist * (0.61 + fluting) + 0.22));
    auto ray = normalize(p - maps.flight.eye_showcase.xyz);
    auto sky = maps.dome.sample(linear_filter, reflect(ray, n), level(1.2)).rgb;
    auto light = maps.flight.key.rgb * visibility(maps, p);
    auto hue = sky * 0.21 + maps.flight.ambient.rgb * float3(0.12, 0.21, 0.24) + light * (0.08 + 0.17 * v);
    return Bead{maps.flight.vp * float4(p, 1.), float2(a, v), float4(hue, fill), 2u};
}

inline float3 local_train(thread const Maps &maps, float2 p, float t);

// Sixty-four breaking patches per hull, two fragments of foam and two
// droplets per patch. A new patch gets a fresh launch at the same station.
// Only the view-facing cross-section depends on the camera.
inline Bead ship_spray(thread const Maps &maps, float2 st, uint index, uint ship) {
    auto ships = maps.flight.moorings[0];
    auto hull = ship == 0u ? ships.pivot : ships.tilt;
    auto scale = maps.flight.moorings[13].tilt[2u + ship];
    auto load = length(hull.zw);
    auto forward = hull.zw / load;
    auto stern = hull.xy - forward * (4.43 * scale);
    auto past = maps.flight.moorings[1u + ship].tilt.zw;
    auto patch_id = index / 4u;
    auto behind = (patch_id & 2u) != 0u;
    auto aft = behind ? normalize(past - stern) : -forward;
    auto side = float2(aft.y, -aft.x) * ((patch_id & 1u) != 0u ? 1. : -1.);

    auto now = maps.flight.location.y;
    auto seed = maps.ground_light.read(uint2(512u + patch_id, 2052u), 0);
    auto period = 0.36 + 0.12 * seed.x;
    auto cycle = now / period + seed.w + 0.47 * float(ship);
    auto pulse = fract(seed.yzx + floor(cycle) * float3(0.618034, 0.414214, 0.754878));
    auto bead = fract(maps.ground_light.read(uint2(256u + index, 2052u), 0) + pulse.yzzx);
    auto foam = (index & 3u) < 2u;
    auto t = fract(cycle) * period - 0.023 * bead.w;
    auto speed = (0.66 + 0.48 * pulse.y + 0.39 * bead.y) * load * sqrt(scale) * (foam ? 0.79 : 1.);
    auto lift = t * (speed - 4.905 * t);
    auto empty = Bead{float4(0., 0., -1., 1.), float2(0.), float4(0.), 0u};
    if (t < 0. || lift < -0.035) { return empty; }

    // Sample the raised shoulder or the seam rolling off the screw.
    // These are the two ridge lines in ship_profile.blood, in hull metres.
    auto station = (float(patch_id / 4u) + pulse.x) / 16.;
    auto a = (behind ? 0.52 + 1.39 * station : -8.09 + 2.94 * station) + 0.12 * (bead.x - 0.5);
    auto bow = 1.94 * (1. - exp2(-0.89 * (a + 9.02)));
    auto ridge = 0.39 + 0.218 * sqrt(max(0., a + 0.31)) + 0.092 * a;
    auto y = (behind ? ridge : bow) + 0.13 * (pulse.z - 0.5) + 0.06 * (bead.z - 0.5);
    auto uv = (float2(356.5, 2053.5) + float2(10. * a, 12.5 * y)) /
              float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
    auto cap = maps.ground_light.sample(linear_filter, uv, level(0.));

    // Reconstruct the release point before the hull moved on. A drop
    // inherits some bow speed, or travels astern with the propeller jet.
    auto origin = stern + aft * (a * scale + 1.75 * load * t) + side * (y * scale);
    auto jet = (behind ? 0.28 : -0.42) + 0.46 * bead.x;
    auto spread = (behind ? 0.08 : 0.49) + 0.48 * bead.z;
    auto velocity = (aft * jet + side * spread) * load;
    auto xy = origin + velocity * t;
    auto range = distance(maps.flight.eye_showcase.xyz, float3(xy, mean_level(maps)));
    if (range >= 17.) { return empty; }
    auto wave = local_train(maps, origin, now - t).z + (cap.r * 255. - 128.) * (0.001 * scale * load);
    auto p = float3(xy, mean_level(maps) + wave + lift);
    auto eye = normalize(maps.flight.eye_showcase.xyz - p);
    auto axis = float3(velocity, speed - 9.81 * t);
    auto across = normalize(cross(eye, axis) + 0.00001);
    auto along = cross(across, eye);
    auto radius = (foam ? 0.013 + 0.017 * bead.x : 0.003 + 0.006 * bead.y) * scale;
    auto q = p + radius * (across * st.x + along * (st.y * (foam ? 1.08 : 1.48)));
    auto fade = smoothstep(0., 0.021, t) * smoothstep(-0.035, 0.007, lift) * (1. - smoothstep(10., 17., range));
    auto alpha = fade * smoothstep(0.5, 0.94, load) * min(1., 1.4 * cap.a) * (0.72 + 0.27 * bead.w);
    auto milk = maps.flight.ambient.rgb * float3(0.23, 0.28, 0.32) + maps.flight.key.rgb * (0.54 * visibility(maps, p));
    return Bead{maps.flight.vp * float4(q, 1.), st, float4(milk, alpha), foam ? 3u : 0u};
}

// A short ribbon stretches along the ballistic tangent, narrowing as each
// jet separates into drops. Each jet keeps its own azimuth and launch time.
inline Bead eject(thread const Maps &maps, uint corner_id, uint index) {
    auto source = maps.flight.splash[0];
    auto lift = maps.flight.splash[1];
    auto ambient = maps.flight.splash[2];
    auto st = array<float2, 6>{float2(-1., -1.), float2(1., -1.), float2(1., 1.),
                               float2(-1., -1.), float2(1., 1.),  float2(-1., 1.)}[corner_id % 6u];
    if (corner_id >= 6u) {
        return ship_spray(maps, st, index, corner_id / 6u - 1u);
    }
    if (index >= SPRAY_COUNT) {
        return recoil(maps, st, index - SPRAY_COUNT);
    }
    auto sheet = CROWN_SECTIONS * CROWN_ROWS;
    if (index < sheet) {
        return crown(maps, 0.5 * st + 0.5, index);
    }
    auto launch = maps.ground_light.read(uint2(int2(256 + int(index - sheet), 2052)), 0);
    auto seed = launch.y;
    auto angle = 6.2831853 * launch.x;
    auto x = maps.flight.splash[3].xyz;
    auto y = cross(lift.xyz, x);
    auto dir = cos(angle) * x + sin(angle) * y;
    auto at = source.w - 0.058 * launch.w;
    auto t = max(0., at);
    auto up = 0.4 + seed * 0.6;
    auto speed = lift.w * (0.61 + 0.69 * launch.z);
    auto velocity = ambient.xyz + speed * (lift.xyz * up + dir * sqrt(max(0., 1. - up * up)));
    auto gravity = float3(0., 0., ambient.w);
    auto along = normalize(velocity - gravity * t + 0.0001);
    auto point = source.xyz + dir * (0.086 * maps.flight.splash[3].w) + (velocity - gravity * (0.5 * t)) * t;
    auto ray = normalize(maps.flight.eye_showcase.xyz - point);
    auto across = normalize(cross(ray, along) + 0.00001);
    auto scatter = fract(launch.z * 5.31 + launch.x * 2.7);
    auto size =
        (0.00084 + 0.0048 * scatter * scatter) * saturate(lift.w * 0.8) * sqrt(maps.flight.splash[3].w);
    auto length = size * (1.24 + 3.1 * (1. - smoothstep(0., 0.17, t)));
    auto p = point + across * (st.x * size) + along * (st.y * length);
    auto alpha = smoothstep(0., 0.015, at) * (1. - smoothstep(0.44, 0.93, t));
    auto hue = maps.flight.ambient.rgb * float3(0.17, 0.255, 0.31) +
               maps.flight.key.rgb * (0.16 + 0.68 * seed) * visibility(maps, point);
    return Bead{maps.flight.vp * float4(p, 1.), st, float4(hue, alpha), 0u};
}

inline float4 spray(thread const Maps &maps, Bead i) {
    if (i.sheet == 3u) {
        auto a = i.st + float2(0.13, 0.09);
        auto b = i.st - float2(0.36, 0.25);
        auto d = min(1.48 * dot(a, a), 2.93 * dot(b, b));
        return float4(i.ink.rgb * (1. - 0.16 * d), i.ink.a * (1. - smoothstep(0.58, 1., d)));
    }
    if (i.sheet == 2u) {
        auto foam = 0.69 + 0.25 * sin(i.st.x * 11. + i.st.y * 16.) + 0.14 * sin(i.st.x * 17. - i.st.y * 22.);
        return float4(i.ink.rgb * (0.63 + 0.57 * foam), i.ink.a * (0.41 + 0.31 * foam));
    }
    if (i.sheet == 1u) {
        auto v = i.st.y;
        auto angle = i.st.x;
        auto age = maps.flight.splash[0].w;
        auto seam = sin(23. * angle + v * 1.6) + 0.61 * sin(39. * angle - v * 3.);
        auto fibre = sin(angle * 77. + 2. * seam - v * 2.7 + age * 7.);
        auto thin = smoothstep(0.022, 0.126, age);
        auto hole = smoothstep(0.99, 1.64, seam + 0.54 * fibre + thin) * smoothstep(0.07, 0.64, v);
        auto rim = smoothstep(0.83, 0.985, v);
        auto bead = 1. + 0.26 * fibre + 0.16 * seam;
        auto color = i.ink.rgb * (0.65 + 0.44 * rim + 0.16 * fibre) + float3(0.27, 0.33, 0.36) * rim * bead;
        auto alpha = (0.45 + 0.34 * rim + 0.13 * fibre) * (1. - 0.16 * thin);
        return float4(color, i.ink.a * alpha * (1. - hole));
    }
    auto coverage = 1. - smoothstep(0.32, 1., dot(i.st, i.st));
    auto glint = 1. - smoothstep(0., 0.33, length(i.st - float2(-0.2, 0.4)));
    return float4(i.ink.rgb * (1. + glint), coverage * i.ink.a * 0.8);
}

} // namespace scene
