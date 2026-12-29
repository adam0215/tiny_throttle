namespace scene {

// The same cone, depth map and angular falloff drive rock, metal and dust.
// Directions are specified by two real points so changes to a fixture can
// be checked against its lens and target in the model.
struct WorkLight {
    float3 lens;
    float3 aim;
    float spread; // tangent of the outer half angle
    float3 power;
};

constant WorkLight WORK_LIGHTS[16] = {
    // Turbine hall
    {float3(-60., -29., 16.9), float3(-52., -36., 3.8), 0.29, float3(320., 672., 740.)},
    {float3(-43., -41.5, 16.9), float3(-52., -36., 4.), 0.235, float3(860., 402., 122.)},
    // Headframe
    {float3(43., -31., 17.4), float3(53., -35.3, 4.), 0.315, float3(294., 576., 876.)},
    {float3(63., -46., 17.4), float3(54., -42., 7.8), 0.255, float3(810., 428., 134.)},
    // Command gallery
    {float3(-15., 5., 10.4), float3(-5.8, -1.7, 0.5), 0.26, float3(146., 385., 490.)},
    {float3(15., -5., 10.4), float3(5., 1.3, 4.), 0.235, float3(578., 316., 132.)},
    // Portals 04 and 05
    {float3(-52., -17.5, 6.4), float3(-51.2, -8.5, 0.75), 0.275, float3(248., 103., 30.)},
    {float3(52., -17.5, 6.4), float3(51., -8.5, 0.75), 0.275, float3(82., 186., 287.)},
    // Main bore and falling leg of the elevated return
    {float3(-76., 0., 6.24), float3(-68., -1., 0.3), 0.24, float3(100., 224., 266.)},
    {float3(87.48, -23., 12.5), float3(83.8, -13.7, 6.35), 0.255, float3(221., 112., 34.)},
    // Blast doors
    {float3(-28., 0., 6.24), float3(-21., 1., 0.26), 0.3, float3(262., 98., 26.)},
    {float3(28., 0., 6.24), float3(21., -1., 0.26), 0.3, float3(262., 98., 26.)},
    // High race
    {float3(-20., -36., 10.6), float3(-10., -37., 2.4), 0.235, float3(187., 382., 440.)},
    {float3(20., -36., 10.6), float3(12., -34., 1.8), 0.255, float3(136., 300., 370.)},
    // Service gallery
    {float3(-52., 24., 3.92), float3(-47., 23.5, 0.5), 0.295, float3(136., 59., 13.)},
    {float3(52., 24., 3.92), float3(47., 24.5, 0.5), 0.295, float3(136., 59., 13.)},
};

inline WorkLight work_light(uint slot) {
    return WORK_LIGHTS[slot];
}

// Positive clip w runs down the beam. A 42 cm near plane clears the lamp
// and its guard. The soft edge stops short of the neighbouring atlas tile.
inline float4 beam_clip(WorkLight lamp, float3 p) {
    auto dir = normalize(lamp.aim - lamp.lens);
    auto side = normalize(float3(dir.y, -dir.x, 0.));
    auto up = cross(side, dir);
    auto d = p - lamp.lens;
    auto z = dot(d, dir);
    auto xy = float2(dot(d, side), dot(d, up)) / lamp.spread;
    return float4(xy, (z - 0.42) * 1.01, z);
}

inline float3 beam_light(thread const Maps &maps, uint slot, float3 p, float3 facing, bool dust) {
    auto lamp = work_light(slot);
    auto clip = beam_clip(lamp, p);
    if (clip.w < 0.43 || clip.w > 29.) { return float3(0.); }
    auto q = clip.xyz / clip.w;
    auto radius = dot(q.xy, q.xy);
    if (radius >= 0.95) { return float3(0.); }

    auto tile = float2(float(slot % 4u), float(slot / 4u));
    auto uv = (tile + 0.5 + q.xy * float2(0.5, -0.5)) * 0.25;
    auto open = maps.atlas.sample_compare(filtering, uv, q.z - 0.000035, level(0));
    auto spot = (1. - smoothstep(0.14, 0.95, radius)) * (1. - smoothstep(21., 29., clip.w));
    auto d = lamp.lens - p;
    auto d2 = dot(d, d);
    auto cosine = dot(facing, d) * rsqrt(d2);
    // Air has a broad forward-scattering lobe. A solid surface receives
    // Lambert lighting instead, including its material's perturbed normal.
    auto forward = saturate(cosine);
    auto phase = 0.54 + 1.72 * forward * forward * forward;
    auto response = choose(forward, phase, dust);
    return lamp.power * (open * spot * response / (d2 + 13.));
}

// Opposed beams only overlap in the three large chambers. The crosscuts
// and supply tunnels each have one local circuit. The hard region edges
// are beyond the cones or behind the continuous rock shell.
inline float3 work_lighting(thread const Maps &maps, float3 p, float3 facing, bool dust) {
    auto x = abs(p.x);
    auto east = choose(0u, 1u, p.x > 0.);
    if (p.x > 74. && p.y < 0.) { return beam_light(maps, 9u, p, facing, dust); }
    if (p.y < -20.) {
        if (p.y < -52.) { return float3(0.); }
        if (x > 32.) {
            auto slot = 2u * east;
            return beam_light(maps, slot, p, facing, dust) + beam_light(maps, slot + 1u, p, facing, dust);
        }
        return beam_light(maps, 12u + east, p, facing, dust);
    }
    if (p.y > 17.) { return beam_light(maps, 14u + east, p, facing, dust); }
    if (x < 19.) {
        return beam_light(maps, 4u, p, facing, dust) + beam_light(maps, 5u, p, facing, dust);
    }
    if (p.x > 60.) { return float3(0.); }
    if (p.x < -60.) { return beam_light(maps, 8u, p, facing, dust); }
    if (x > 37.) { return beam_light(maps, 6u + east, p, facing, dust); }
    return beam_light(maps, 10u + east, p, facing, dust);
}

} // namespace scene
