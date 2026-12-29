namespace scene {

inline float2 profile(uint i, float span, float head, float roll) {
    auto s = SECTION[i];
    return float2((s.x + roll * s.z) * span, s.y * head);
}

// Include vertical momentum as the front steepens, before it reaches
// maximum elevation. The same load launches free drops in engine/world/whitecaps.blood.
inline float incident_load(float h, float rise, float approach, float incidence, bool post) {
    auto drive =
        max(0., h + 0.046 * rise + 0.038 * approach) + 0.128 * max(0., rise) + 0.044 * max(0., approach);
    return drive * (0.52 + 0.48 * incidence) * choose(1.95, 1.21, post);
}

inline float breaker_head(float pulse, float bias, bool post) {
    auto lift = choose(0.151, 0.073, post);
    return 0.17 * (1. - exp2(-9.24 * lift * pulse * bias));
}

inline Breaker runup(thread const Maps &maps, uint id, float4 a, float4 face_a, float4 b, float4 face_b) {
    auto second = (id & 1u) != 0u;
    auto edge = choose(a, b, second);
    auto point = edge.xy;
    auto out = edge.zw;
    auto face = choose(face_a, face_b, second);
    auto climb = face.xy;
    auto post = face.z > 0.;
    auto t = maps.flight.location.y;
    auto range = distance(maps.flight.eye_showcase.xyz, float3(point, mean_level(maps)));
    auto weight = (1. - smoothstep(5.5, BREAKER_REACH, range)) * face.w;
    auto incoming = BANDS[0].direction;
    auto facing = dot(-out, incoming);
    auto incidence = smoothstep(-0.88, 1., facing);
    auto gauge = point + out * choose(BANK_GAUGE, POST_GAUGE, post);
    // A pressure maximum travels from the upstream face around the
    // post. The reflected front then runs out across the incoming wave.
    auto i = id / 2u;
    auto u = SECTION[i];
    auto delay = choose(0., min(0.32, face.z * 1.35) * (1. - incidence), post);
    auto extent = choose(0.55, 0.33, post);
    auto lag = BREAK_DELAY + extent * max(0., u.x) * 1.24;
    auto wave = elevation(maps, gauge, t - delay - lag);
    auto wake = disturbance(maps, gauge);
    auto approach = dot(wave.xy + wake.xy, out);
    auto inflow = incident_load(wave.z, wave.w, approach, incidence, post);
    auto surge = max(0., wake.z * 1.18 + 0.033 * dot(wake.xy, out));
    auto force = inflow + surge;

    // Break the line into travelling tongues, with a shorter scale at
    // the lip. The tooth pattern is carried by the local orbital motion.
    auto sweep = dot(point, float2(7.5, 5.3)) - 3.72 * t + 2.13 * out.y + 28. * wave.z;
    auto skew = dot(point, float2(-33.1, 26.4)) + 4.1 * t + 1.6 * sin(sweep) + 0.91 * out.x;
    auto ragged = 0.68 * sin(sweep) + 0.43 * sin(skew) +
                  0.18 * sin(dot(point, float2(53.6, 50.5)) - 7.01 * t + skew * 0.4 + 1.5 * out.x);
    auto impact = smoothstep(0.002, 0.026, force);
    auto jet = smoothstep(0.25, 1.43, ragged) * impact;
    auto pulse = 1. - exp2(-force * 51.);
    auto head = weight * breaker_head(pulse, 0.96 + 0.31 * ragged * u.w + 0.32 * jet, post);
    auto drain = smoothstep(-0.04, 0.09, -wave.w);
    auto span = extent * (0.78 + 0.25 * drain + 0.056 * ragged);
    auto roll = smoothstep(0.006, 0.052, head) * (0.19 + 0.72 * drain + 0.42 * jet);
    auto section = profile(i, span, head, roll);
    auto tangent = profile(min(BREAKER_ROWS - 1u, i + 1u), span, head, roll) -
                   profile(max(1u, i) - 1u, span, head, roll);
    // Turn the fast part of the crest around the post. The foot of
    // the sheet stays fixed, even when the flow is almost tangential.
    auto along = incoming + facing * out;
    auto slide = along * choose(0., 2.1 * head * u.z, post);
    auto at = point + out * section.x + slide + climb * (wave.z + wake.z + section.y);
    auto base = local_train(maps, at, t);
    auto h = base.z + disturbance(maps, at).z;
    // Sink the unloaded profile completely below the grid. A second
    // reflective skin at slack water would leave a bright ring.
    auto raised = weight * smoothstep(0., 0.012, head);
    auto z = h + section.y - mix(0.018, 0., raised) - 0.011 * smoothstep(0.56, 1., u.x);
    auto p = float3(at, mean_level(maps) + z);
    auto slope = normalize(float2(-tangent.y, tangent.x + dot(climb, out) * tangent.y));
    auto normal = float3(out * slope.x, slope.y);
    auto edge_weight = raised * u.w;
    auto air = saturate(0.46 * pulse + 0.30 * jet + 0.37 * impact + 0.145 * ragged);
    auto lip = float4(raised * (normal - float3(0., 0., 1.)), edge_weight * air);
    auto gain = shore_gain(maps, at);
    auto flow = channel_at(maps, at);
    auto energy = saturate(9.3 * length(base.xy) + 0.97 * abs(wave.w) + 0.27 * length(flow.xy * 2. - 1.));
    auto stretch = out * (section.y * 0.86);
    return Breaker{
        maps.flight.vp * float4(p, 1.), p, base.xy, energy, gain, flow, lip, stretch, float2(u.w, impact)};
}

inline Sheets white_water(thread const Maps &maps, Breaker i) {
    auto dx = dfdx(i.point);
    auto dy = dfdy(i.point);
    auto raw = cross(dy, dx);
    auto normal = i.lip.xyz + float3(0., 0., 1.);
    auto side = raw * rsqrt(max(1.e-24, dot(raw, raw)));
    auto height = length(i.stretch);
    auto shape = normalize(mix(normal, side, 0.31 * smoothstep(0.001, 0.023, height)));
    auto gain = smoothstep(0.005, 0.052, height) * i.edge.y;
    auto skin = gain * smoothstep(0.59, 1., i.edge.x);
    // A dense sheet at the root thins into holes and beads at the lip.
    // Filter the void fraction back to its mean below pixel resolution.
    auto t = maps.flight.location.y;
    auto q = i.point - float3(0.21 * i.stretch, t * 0.16);
    auto coarse = solid_field(maps, q * float3(48., 48., 35.));
    auto fine = solid_field(maps, q * float3(118., 118., 84.));
    auto pores = 0.43 * coarse.x + 0.19 * coarse.y + 0.25 * fine.x + 0.13 * fine.y;
    auto aa = 1. - smoothstep(0.0018, 0.0105, pixel_span(dx, dy));
    auto holes = smoothstep(0.27, 0.61, pores);
    auto air = i.lip.w * (1. + gain * aa * (0.39 * holes + 0.17 * fine.y - 0.37));
    auto lip = float4(shape - float3(0., 0., 1.), air);
    auto color = water_light(maps, i.point, i.slope, i.energy, dx.xy, dy.xy, i.clip.xy, i.gain, i.flow, lip,
                             i.stretch);
    auto coverage = saturate(1. - skin * mix(0.24, 1.3 * (1. - holes), aa));
    auto taps = uint(round(float(SHEET_SAMPLES) * coverage));
    return Sheets{output_light(color), (1u << taps) - 1u};
}

} // namespace scene
