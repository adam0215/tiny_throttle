namespace scene {

// Baked from world-space strokes. One lookup combines signed normal XY,
// additive roughness and the albedo multiplier.
inline float4 floor_decal(thread const Maps &maps, float2 p, float2 dx, float2 dy) {
    auto uv = (p - float2(-50., -68.)) / 128.;
    auto border = max(abs(uv.x - 0.5), abs(uv.y - 0.5));
    if (border >= 0.5) {
        return float4(0., 0., 0., 1.);
    }
    auto raw = maps.decal_map.sample(linear_filter, uv, 0, gradient2d(dx / 128., dy / 128.));
    auto wear = (raw - float4(128. / 255.)) * (1. - smoothstep(0.49, 0.5, border));
    return float4(wear.xyz, 1. + wear.w);
}

} // namespace scene
