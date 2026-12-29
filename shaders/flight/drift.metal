namespace scene {

// Cloudlets and grains face the lens. A leaf has a fixed world orientation,
// a fold along the midrib and three sections from the stem to its curled tip.
inline Loft drift(thread const Maps &maps, Debris i, uint v) {
    auto center = i.center.xyz;
    if (i.motion.w == 4. && i.motion.y > 0.) {
        auto m = maps.flight.moorings[uint(i.motion.y)];
        center = float_point(m, float_rotation(m), center);
    }
    auto size = i.center.w;
    auto family = i.motion.w;
    auto phase = i.motion.x;
    auto sun = visibility(maps, center + float3(0., 0., 0.016));
    auto eye = normalize(maps.flight.eye_showcase.xyz - center);
    auto st = array<float2, 6>{
        float2(0.), float2(1., 0.), float2(1.), float2(0.), float2(1.), float2(0., 1.)}[v % 6u];
    auto direct = maps.flight.key.rgb * sun;
    auto sky = maps.flight.ambient.rgb * float3(0.37, 0.42, 0.48);
    auto uv = st * 2. - 1.;
    auto p = center;
    auto ink = i.tint.rgb;
    if (family == 4.) {
        // The same travelling gust drives the trees, the water and the
        // masthead telltales. A close overhead pass presses the tip down.
        auto jet = rotor_jet(maps, center);
        auto wash = jet.z * (1. - smoothstep(0.13, 0.64, length(jet.xy)));
        auto gust = breeze(maps, center.xy);
        auto wind = gust * choose(0.19, 1., length(maps.flight.wind.xy) > 0.) + jet.xy * wash;
        auto lift = smoothstep(0., 0.21, length(wind));
        auto heading = normalize(wind + float2(0.0007, 0.));
        auto along = normalize(float3(heading * (0.21 + lift), lift - 0.99 - wash * 1.6));
        auto side = float3(-heading.y, heading.x, 0.);
        auto up = cross(along, side);
        auto t = (st.x + float(v / 6u)) / 6.;
        auto angle = t * 9.3 - (5. + 10. * lift) * i.motion.z + phase;
        auto ripple = sin(angle) * (0.026 + lift * 0.058);
        uv.x = t;
        p += size * (along * t + side * ripple * t + up * (uv.y * 0.155 * (1. - t) + 0.029 * t * cos(angle)));
        auto normal = normalize(side - along * cos(angle) * 0.63);
        auto cloth = mix(linear_rgb(ink), float3(0.92, 0.87, 0.72), choose(0., 1., t < 0.17));
        ink = cloth * (sky + direct * (0.75 + 0.78 * abs(dot(normal, maps.flight.sun.xyz))));
    } else if (family == 3.) {
        auto section = v / 6u;
        uv.x = st.x + float(section % 2u) - 1.;
        uv.y = (st.y + float(section / 2u)) * (2. / 3.) - 1.;
        auto yaw = float3(cos(phase), sin(phase), 0.);
        auto bank = sin(phase * 1.73) * i.motion.y * 1.21;
        auto pitch = cos(phase * 0.68) * i.motion.y * 0.83;
        auto axis = float3(yaw.xy * cos(pitch), sin(pitch));
        auto side = cross(float3(0., 0., 1.), yaw);
        auto width = side * cos(bank) + cross(axis, side) * sin(bank);
        auto normal = cross(axis, width);
        auto curl = abs(uv.x) * 0.131 + uv.y * uv.y * 0.097;
        p += size * (axis * uv.y + width * uv.x * 0.49 + normal * curl);
        auto n = normalize(normal - width * sign(uv.x) * 0.237 - axis * uv.y * 0.17);
        auto back = dot(n, eye) * dot(n, maps.flight.sun.xyz) < 0.;
        auto lit = abs(dot(n, maps.flight.sun.xyz));
        auto leaf = linear_rgb(ink);
        ink = leaf * (sky + direct * (0.29 + lit * 0.98));
        if (back) {
            ink += leaf * direct * float3(0.42, 0.31, 0.07) * lit;
        }
    } else {
        auto across = normalize(float3(maps.flight.vp[0].x, maps.flight.vp[1].x, maps.flight.vp[2].x));
        auto up = normalize(float3(maps.flight.vp[0].y, maps.flight.vp[1].y, maps.flight.vp[2].y));
        auto toward = saturate(-dot(eye, maps.flight.sun.xyz));
        auto scatter = toward * toward * toward;
        auto tilt = i.motion.y;
        auto aspect =
            choose(choose(float2(1.), float2(1.7, 0.82), family == 2.), float2(1.26, 0.66), family == 0.);
        if (family == 5.) {
            auto squash = i.motion.z * (0.047 + 0.125 * abs(phase));
            aspect = float2(1. + squash, 1. - squash);
        }
        auto dir = float2(cos(tilt), sin(tilt));
        // Crop the almost transparent outer fifth of the dust in the
        // vertex stage. A close plume now covers 36% fewer fragments.
        if (family == 0.) {
            uv *= 0.80;
        }
        auto offset = float2x2(dir, float2(-dir.y, dir.x)) * (uv * aspect);
        p += size * (across * offset.x + up * offset.y);
        auto diffuse = choose(0.52, 0.19, family == 1.);
        auto light = choose(1.25, 1.56, family == 2.);
        ink *= sky * diffuse + direct * (light + scatter * 2.);
    }
    return Loft{maps.flight.vp * float4(p, 1.), uv, float4(ink, i.tint.w), i.motion};
}

inline float4 airborne(thread const Maps &maps, Loft i) {
    auto uv = i.st;
    auto family = i.motion.w;
    auto age = i.motion.z;
    auto phase = i.motion.x;
    auto footprint = max(0.003, fwidth(uv.x) + fwidth(uv.y));
    auto r2 = dot(uv, uv);
    auto color = i.ink.rgb;
    auto alpha = i.ink.a;
    if (family == 0.) {
        // Advect two scales inside each growing puff. The soft radial edge
        // blends overlapping lobes without a separate overdraw pass.
        auto local = uv * 2.7 + phase * 13.;
        auto roll = weather_noise(maps, local + float2(age * 0.9, -age));
        auto grain = weather_noise(maps, local * 2.64 + roll * 1.17 - age * 0.83);
        auto edge = 1. - smoothstep(0., 0.88, r2 + (roll - 0.5) * 0.26);
        alpha *= edge * edge * (roll * 0.74 + grain * 0.96 + 0.16);
    } else if (family == 5.) {
        auto detail = 1. - smoothstep(0.17, 0.64, footprint);
        // Air in water. A dark inner band separates the transmitted
        // centre from a narrow, bright lower arc of reflected sky.
        auto s = uv + float2(uv.y * uv.y, uv.x * uv.x) * float2(0.072, 0.12) * phase;
        auto rr = dot(s, s);
        auto rim = smoothstep(0.43, 0.615, rr);
        auto glint = 1. - smoothstep(0.022, 0.22, length(s - float2(-0.26 + 0.1 * phase, 0.62)));
        auto arc = smoothstep(0.25, 0.81, -s.y + 0.14 * phase * s.x);
        auto sphere = 0.024 + (0.055 + 1.16 * arc) * rim + 2.6 * glint;
        auto rounded = 1. - smoothstep(0.68, 0.96, rr);
        auto soft = mix(0.46, sphere, detail);
        color *= mix(0.62, soft, age);
        alpha *= rounded * mix(0.44, 0.16 + 0.67 * smoothstep(0.15, 0.53, rr) + glint, age);
    } else if (family == 3.) {
        auto side = abs(uv.x);
        auto tip = uv.y + 0.11;
        auto vein = uv.y - 0.64 * side + 0.17 * side * side;
        auto detail = 1. - smoothstep(0.043, 0.198, footprint);
        auto edge = sqrt(saturate(1. - uv.y * uv.y)) * (0.85 - 0.083 * tip - 0.216 * abs(tip));
        auto teeth = 0.021 * sin(vein * 61.) * detail;
        auto stem = 1. - smoothstep(0.014, 0.033 + footprint, side);
        auto line = abs(fract(vein * 3.73) - 0.5);
        auto veins = (1. - smoothstep(0.008, 0.071 + footprint, line)) * detail;
        auto margin = smoothstep(-footprint, footprint, edge + teeth - side);
        alpha *= max(stem, margin * smoothstep(-0.94, -0.79, uv.y));
        auto speckle = weather_noise(maps, uv * 16. + phase * 3.) - 0.5;
        color *= 0.89 + stem * 0.47 + veins * 0.21 + 0.079 * uv.x + detail * 0.26 * speckle;
    } else if (family == 2.) {
        // A drop in air reflects the sky on its upper rim. Keep the
        // integrated highlight when a bead shrinks below two pixels.
        auto detail = 1. - smoothstep(0.23, 0.82, footprint);
        auto tilt = i.motion.y;
        auto up = float2(sin(tilt), cos(tilt));
        auto y = dot(uv, up);
        auto rim = smoothstep(0.23, 0.88, r2) * smoothstep(-0.49, 0.63, y);
        auto glint = 1. - smoothstep(0.01, 0.19, dot(uv - 0.39 * up, uv - 0.39 * up));
        color *= mix(1.46, 0.31 + 1.23 * rim + 3.46 * glint, detail);
        alpha *= 1. - smoothstep(0.29, 1., r2);
    } else if (family < 3.) {
        alpha *= 1. - smoothstep(0.11, 1., r2);
        color *= 1. + 0.73 * (1. - smoothstep(0., 0.17, r2));
    }
    return float4(color, alpha);
}

} // namespace scene
