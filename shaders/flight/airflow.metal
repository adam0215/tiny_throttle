namespace scene {

// One travelling gust field for grass and the flexible tips of a canopy.
// The clock is the fixed flight timestamp, including pauses and Studio seeks.
inline float2 breeze(thread const Maps &maps, float2 p) {
    auto t = maps.flight.location.y;
    auto mean = maps.flight.wind.xy;
    auto speed = length(mean);
    if (speed > 0.) {
        // Match the broad travelling gusts in engine/flight/wind.blood. Keep
        // small tip movement separate from the local air at the aircraft.
        auto dir = mean / speed;
        auto side = float2(-dir.y, dir.x);
        auto at = p - mean * t;
        auto along = dot(at, dir);
        auto across = dot(at, side);
        auto slow = sin(0.073 * along + 0.041 * across - t * 0.39);
        auto eddy = sin(0.221 * along - 0.18 * across - t * 0.77);
        auto tip = sin(0.493 * across + 0.327 * along + t * 1.14);
        return min(0.33, 0.038 * speed) *
               (dir * (1. + 0.202 * slow + 0.083 * eddy) + side * (0.135 * eddy + 0.058 * tip));
    }
    auto gust = sin(dot(p, float2(0.533, 0.287)) + t * 1.843);
    auto flutter = sin(dot(p, float2(1.817, -1.973)) + t * 2.761);
    return float2(0.108 * gust, 0.041 * flutter + 0.09);
}

// Intersect the actual thrust axis with the receiver height. XY points out
// from that footprint. Pressure scales with RPM squared and normal incidence.
// The wind uniform carries inverse relative prop radius and mean disc
// pressure. Use the same footprint for a tiny rotor and a full-size prop.
inline float3 rotor_jet(thread const Maps &maps, float3 p) {
    auto delta = (p - maps.flight.body[3].xyz) * maps.flight.wind.z;
    if (choices(maps).x != 0u || maps.flight.wind.w == 0. || dot(delta, delta) > 6.25 || delta.z >= 0.) {
        return float3(0.);
    }
    auto axis = maps.flight.body[2].xyz;
    if (axis.z <= 0.06) {
        return float3(0.);
    }
    auto travel = -delta.z / axis.z;
    auto radial = delta.xy + axis.xy * travel;
    auto pressure = maps.flight.wind.w * axis.z * (1. - smoothstep(0.02, 1.04, travel));
    return float3(radial, pressure);
}

// The line already sags in the mesh. Length down the fabric, measured
// from that curve, pins every fold and seam without a second skin.
inline float2x3 linen(thread const Maps &maps, float3 p, float3 along, float3 across, float2 st) {
    auto fall = max(0., st.y);
    auto gust = dot(breeze(maps, p.xy), across.xy);
    auto t = maps.flight.location.y;
    auto phase = float2(2.84, 5.75) * st.x - float2(2.21, 4.78) * fall + float2(2.23, -3.76) * t;
    auto amp = float2(0.013, 0.005) * (0.43 + 2.7 * abs(gust));
    auto jet = rotor_jet(maps, p);
    auto rotor = dot(across.xy, jet.xy) * jet.z * (1. - smoothstep(0.19, 0.85, length(jet.xy)));
    auto lean = clamp(0.35 * gust + dot(amp, sin(phase)) + 0.173 * rotor, -0.092, 0.092);
    auto swing = lean * fall;
    auto shift = across * swing + float3(0., 0., 0.5 * swing * lean);
    // Transport the normal using the slopes of the two travelling folds.
    auto c = amp * fall * cos(phase);
    auto rise = dot(c, float2(2.21, 4.78)) - lean;
    auto gradient = along * dot(c, float2(2.84, 5.75)) + float3(0., 0., rise);
    return float2x3(shift, gradient);
}

} // namespace scene
