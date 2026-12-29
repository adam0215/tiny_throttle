namespace scene {

inline float2x4 wave_sum(thread const Maps &maps, WaveSite site) {
    float2x4 total = {};
    for (auto i = 0u; i < 6u; i++) {
        total += wave_term(BANDS[i], site);
    }
    if (place_id(maps) == 1. || place_id(maps) == 3.) {
        for (auto i = 6u; i < 9u; i++) {
            total += wave_term(BANDS[i], site);
        }
    }
    return total;
}

inline float3 height_sum(thread const Maps &maps, TideSite site) {
    float3 total = {};
    for (auto i = 0u; i < 6u; i++) {
        total += height_term(BANDS[i], site, LAGS[i]);
    }
    if (place_id(maps) == 1. || place_id(maps) == 3.) {
        for (auto i = 6u; i < 9u; i++) {
            total += height_term(BANDS[i], site, LAGS[i]);
        }
    }
    return total;
}

} // namespace scene
