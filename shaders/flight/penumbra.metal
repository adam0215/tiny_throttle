namespace scene {

// The 16×16 projected cell table stores one-based indices in a 3×3 atlas.
// A zero entry samples the global atlas alone.
inline float penumbra_filter(thread const Maps &maps, depth2d<float> depth, float2 uv, float z,
                             float softness, float scale, float min_width) {
    if (softness <= 0.) {
        return depth.sample_compare(filtering, uv, z, level(0));
    }
    auto dim = uint2(depth.get_width(), depth.get_height());
    auto blocker = depth.read(uint2(int2(uv * float2(dim))), 0);
    auto radius = clamp((z - blocker) * maps.flight.shadow_scale.z * 0.00465, min_width, 0.24) * softness;
    // Four bilinear taps on a rotated cross. Moving the old central
    // weight onto the arms shortens them by sqrt(2/3) at equal variance.
    auto w = maps.flight.shadow_scale.xy * (radius * scale);
    if (place_id(maps) == 1.) w = max(w, float2(0.843 * softness) / float2(dim));
    auto a = float2(0.743, 0.310) * w;
    auto b = float2(-0.310, 0.743) * w;
    return 0.25 * (depth.sample_compare(filtering, uv + a, z, level(0)) +
                   depth.sample_compare(filtering, uv - a, z, level(0)) +
                   depth.sample_compare(filtering, uv + b, z, level(0)) +
                   depth.sample_compare(filtering, uv - b, z, level(0)));
}

inline float penumbra_visibility(thread const Maps &maps, float2 uv, float z, float softness, float3 n) {
    // The global indoor atlas already resolves a 4 mm joint. The denser
    // crops still benefit small objects under a low shaft of sunlight.
    auto indoor = place_id(maps) == 4.;
    auto floor_radius = choose(0.044, 0.0025, indoor);
    auto detail_radius = choose(0.015, 0.001, indoor);
    // A vertical batten and its backing board can lie in the same
    // shadow texel. Keep the receiver clear of the projected tap radius
    // there, leaving foot contacts and the finer indoor atlas alone.
    auto vertical = 1. - abs(n.z);
    auto margin =
        choose(0.8 * saturate(softness) * vertical * vertical / maps.flight.shadow_scale.z, 0., indoor);
    auto coarse_z = z - choose(0.000055, 0.000023, indoor) - floor_radius * margin;
    auto fine_z = z - choose(0.000018, 0.000009, indoor) - detail_radius * margin;
    auto cell = min(uint2(uv * 16.), uint2(15u));
    auto index = cell.x + 16u * cell.y;
    auto address = maps.shadow_cells[index >> 2u][index & 3u];
    if (address == 0u) {
        return penumbra_filter(maps, maps.atlas, uv, coarse_z, softness, 1., floor_radius);
    }
    auto slot = address - 1u;
    auto lane = float2(uint2(slot % 3u, slot / 3u));
    auto local = fract(uv * 16.) - 0.5;
    auto coord = (lane + 0.5 + local * 0.88) / 3.;
    auto detail = penumbra_filter(maps, maps.detail_shadow, coord, fine_z, min(softness, 2.), 16. * 0.88 / 3.,
                                  detail_radius);
    auto edge = max(abs(local.x), abs(local.y));
    if (edge <= 0.465) {
        return detail;
    }
    auto coarse = penumbra_filter(maps, maps.atlas, uv, coarse_z, softness, 1., floor_radius);
    return mix(detail, coarse, smoothstep(0.465, 0.5, edge));
}

} // namespace scene
