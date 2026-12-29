// The survey uses the flight samplers and filters. Store every component
// in a separate R32Float pixel to expose small signed slope errors.
namespace scene {

inline float gauge(thread const Maps &maps, float2 pixel) {
    auto cell = uint2(pixel) / uint2(8u, 1u);
    auto ij = cell % uint2(128u);
    auto i = uint(pixel.x);
    auto component = i % 8u;

    // The final traffic sample must find a stripe exactly one texel high.
    if (cell.y == 329u) {
        if (place_id(maps) == 3.) {
            auto station = maps.flight.probes[i / 256u];
            auto offset = float2(uint2(i % 16u, (i / 16u) % 16u)) - 7.5;
            return ship_wave(maps, station.xy + offset * station.w).height;
        }
        auto q = float2(pixel.x, 513.5) / 1026. - 0.5;
        return maps.ground_light.sample(linear_filter, traffic_uv(maps, q), level(0.)).x;
    }
    if (cell.y > 320u) {
        if (maps.flight.wake.w == 0.) return 0.;
        auto lane = cell.y - 321u;
        auto q = float2(uint2(i % 32u, i / 32u)) + (lane >= 4u ? 0.5 : 0.);
        return foam_travel(maps, q, float((lane >> 1u) & 1u))[lane % 2u];
    }
    if (cell.y == 320u) {
        auto q = 3. * float2(uint2(i % 32u, i / 32u)) + 1.;
        return transient_mark(maps, maps.flight.wake.xy + q * 0.0625);
    }
    if (cell.y >= 192u) {
        auto q = float2(cell) - float2(16., 208.) + (component >= 4u ? 0.5 : 0.);
        return disturbance(maps, maps.flight.wake.xy + q * 0.0625)[component % 4u];
    }

    auto pitch = maps.flight.water.y;
    auto xy = (float2(ij * 4u) - float2(255.6875, 254.3125)) * pitch;
    if (cell.y >= 128u) xy = float2(ij) * float2(1.25, 0.75) - float2(79.9375, 38.0625);
    auto t = float((ij.x * 3u + ij.y * 7u) % 23u) * 0.28125;
    if (component < 3u) return local_train(maps, xy, t)[component];

    // The second pass concentrates on the harbour between grid points.
    if (cell.y >= 128u && component >= 6u) {
        auto w = elevation(maps, xy, t);
        if (component == 6u) return w.w;
        auto post = ij.x % 2u == 0u;
        auto pressure = incident_load(w.z, w.w, w.x, 0.63, post);
        return breaker_head(1. - exp2(-51. * pressure), 1., post);
    }
    auto node = (float2(ij * 4u) - 256.) * pitch;
    auto field = shore_gain(maps, node);
    auto marks = water_marks(maps, node, t, field);
    if (component < 6u) return marks[component - 3u];
    if (component == 6u) {
        auto footprint = float2(ij) * 0.007;
        auto waves = wave_packet(maps, node, t, field, footprint, footprint.yx, float3x2());
        return length(waves[1].xyz - train(maps, node, t, field));
    }

    // Exercise both early exits of wet_front against the full expression.
    auto z = float((ij.y * 19u + ij.x * 7u) % 101u) * 0.012 - 0.5;
    auto wick = ij.x % 2u == 0u ? 0.94 : 0.16;
    auto grain = float(ij.y) * 0.01 - 0.19;
    auto contact = 0.018 + 0.061 * field.x + 0.03 * grain;
    auto capillary = 0.05 + wick * (0.211 + 0.154 * field.x) + 0.117 * grain;
    auto wet = climbed_marks(maps, marks);
    auto high = max(max(wet.x + disturbance(maps, node).z, transient_mark(maps, node)),
                    max(wet.y - 0.011, wet.z - 0.027));
    auto full = 1. - float2(smoothstep(contact, contact + 0.044, z - high),
                            smoothstep(0.018, capillary, z - high * 0.49));
    return length(full - wet_front(maps, node, z, t, field, wick, grain));
}

} // namespace scene

fragment float tt_gauge(scene::Mip item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                        texture2d<float> ground_light [[texture(7)]]) {
    scene::Maps inputs{uniforms};
    inputs.ground_light = ground_light;
    return scene::gauge(inputs, item.clip.xy);
}
