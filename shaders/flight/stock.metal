namespace scene {

// Generated in engine/surfaces/relief.blood. XY are signed OpenGL slopes. Subtract
// resolved slope energy from the filtered second moment to widen the lobe
// only where the individual facets disappear into one pixel.
inline float detail_lod(float2 x, float2 y) {
    // Cap the eccentricity of the facet footprint. Keep broad scans
    // anisotropic, but integrate fine scratches and grit with one mip
    // lookup. Both area and trace are invariant under a camera roll.
    auto area = max(abs(x.x * y.y - x.y * y.x), 0.4 * (dot(x, x) + dot(y, y)));
    return 0.5 * log2(max(1., 65536. * area));
}

inline float4 microstructure(thread const Maps &maps, uint layer, float2 st, float2 x, float2 y) {
    auto a = maps.grain_maps.sample(detail_filter, st, layer, level(detail_lod(x, y)));
    auto slope = a.xy * 2. - 1.;
    return float4(slope, a.z - 0.18 * dot(slope, slope), a.w);
}

// Micro-relief is filtered out once its footprint reaches a few
// millimetres. Use the same threshold for the indoor and outdoor cuts.
inline float micro_weight(float span) {
    return 1. - smoothstep(0.00052, 0.0027, span);
}

inline float4 pores(thread const Maps &maps, float2 uv, float2 x, float2 y) {
    auto rate = float2(1. / 0.172, 1. / 0.054);
    return microstructure(maps, VESSELS, uv * rate, x * rate, y * rate);
}

// Tricubic weight on a trilinear lattice. The next Z slice is in the
// second channel at the same XY. A single bilinear fetch yields two
// independent, continuous fields, also through cut faces and negative Z.
inline float2 solid_field(thread const Maps &maps, float3 p) {
    auto i = floor(p);
    auto t = smoothstep(float3(0.), float3(1.), p - i);
    auto uv = (i.xy + i.z * float2(37., 17.) + t.xy + 0.5) / 256.;
    auto v = maps.grain_maps.sample(detail_filter, uv, 14, level(0.));
    return mix(v.rb, v.ga, t.z);
}

// Gradient of a recess in metres, in the same UV frame as from_slope.
// This differentiates the cut actually visible in the pigment, without
// a neighbouring noise or height lookup. Cap the slope at a broken edge.
inline float2 cut_slope(float depth, float2 x, float2 y) {
    auto det = x.x * y.y - x.y * y.x;
    auto d = y.yx * dfdx(depth) - x.yx * dfdy(depth);
    return clamp(d * (sign(det) / max(1.e-14, abs(det))), float2(-0.74), float2(0.74));
}

// Growth direction belongs to the piece. Even the sawn end is sampled in
// this frame. V follows distance to a tapering, off-centre pith in metres.
inline float2 log_frame(float3 local, float3 size, float seed) {
    auto q = choose(choose(local, local.yzx, size.y > size.x), local.zxy, size.z > max(size.x, size.y));
    auto core = float2(0.11 * seed - 0.055, 0.048 + 0.069 * seed);
    auto radial = length(q.yz + core + q.x * float2(0.015 * seed - 0.009, -0.004));
    return float2(q.x * 0.89, radial * 6.37) + seed;
}

// Traffic occupies the final square below the wake and foam rows.
inline float2 traffic_uv(thread const Maps &maps, float2 q) {
    auto size = float2(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()));
    return float2(q.x + 0.5, 1. + (q.y - 0.5) * (size.x / size.y));
}

inline float4 traffic(thread const Maps &maps, float2 p, float4 neutral) {
    auto projection = choose(YARD_MAP, FARM_MAP, place_id(maps) == 2.);
    auto q = p * projection.xy + projection.zw;
    auto fade = 1. - smoothstep(0.46, 0.498, max(abs(q.x), abs(q.y)));
    if (fade == 0.) {
        return neutral;
    }
    auto uv = traffic_uv(maps, q);
    return mix(neutral, maps.ground_light.sample(linear_filter, uv, level(0.)), fade);
}

inline float cleared(thread const Maps &maps, float3 p, float4 t) {
    auto q = (p - t.xyz) * maps.flight.wind.z * float3(1., 1., 4.);
    return t.w * (1. - smoothstep(0.009, 0.203, dot(q, q)));
}

// The early exit is uniform. At altitude there is no material history to
// evaluate. Rewinding, landing and re-arming use the same clock as drift.
inline float downwash(thread const Maps &maps, float3 p) {
    auto a = maps.flight.traces[0];
    auto b = maps.flight.traces[1];
    auto c = maps.flight.traces[2];
    if (choices(maps).x != 0u || a.w + b.w + c.w == 0.) {
        return 0.;
    }
    return max(cleared(maps, p, a), max(cleared(maps, p, b), cleared(maps, p, c)));
}

// A quartz seam and an adjacent darker cleavage belong to the rock mass.
// The field and section are shared by outcrops and individual boulders.
inline float3 outcrop(float3 p, float3 n, float2 field, float height, float dry, float span) {
    auto bed = dot(p, float3(0.241, -0.421, 0.884)) * 0.453 + 0.38 * field.x + 0.17 * field.y;
    auto section = abs(fract(bed) - 0.5);
    auto aa = min(0.23, 0.52 * span);
    auto spar = (1. - smoothstep(0.003, 0.041 + aa, section)) * 0.041 / (0.041 + aa);
    auto fault = abs(field.y - 0.42 + 0.11 * (field.x - 0.5));
    auto split = (1. - smoothstep(0.002, 0.017 + aa, fault)) * 0.017 / (0.017 + aa);
    auto growth = field.y + 0.32 * (1. - height) + 0.23 * n.z + 0.21 * (field.x - 0.5);
    auto lichen = smoothstep(0.94, 1.22, growth) * dry;
    auto mineral = float3(0.97, 0.99, 1.04) + float3(0.36, 0.32, 0.22) * spar - 0.39 * split;
    return mix(mineral, float3(1.13, 1.21, 0.69), lichen);
}

// A thin film on a touched surface broadens its specular lobe. Suppress
// whole impressions between contacts. The continuous wipe remains visible.
inline float handling(thread const Maps &maps, float2 uv, float2 x, float2 y, float seed) {
    auto pitch = 1. / 0.076;
    auto q = uv * pitch + seed;
    auto a = maps.grain_maps.sample(detail_filter, q, SEBUM, level(detail_lod(x * pitch, y * pitch)));
    auto touch = hash(floor(q));
    auto contacts = smoothstep(float3(0.38, 0.62, 0.81), float3(0.62, 0.79, 1.), float3(touch));
    return dot(a.xyz, contacts) + abs(a.w - 0.5) * 0.74;
}

// A physical distance to the nearest actual edge, excluding the current
// face. Works also on bevels where two distances are small but non-zero.
inline float edge_distance(float3 rim) {
    return max(0., min(max(rim.x, rim.y), min(max(rim.x, rim.z), max(rim.y, rim.z))));
}

inline Fastener nail(float st, float slot, float rate, float span, float seed, float stain) {
    // Each pair is centred on the same cross-bearer as boards in engine/surfaces/timber.blood.
    auto x = fract(st * 4. + 0.5) - 0.5;
    auto q = float2(0.48 * x + 0.003 * (stain - 0.55), abs(slot) - 9.3 / (32. * rate));
    auto dist = length(q);
    auto radius = 0.00335 + 0.00055 * seed;
    auto aa = 0.000082 + 0.58 * span;
    auto weight = 1. - smoothstep(0.0014, 0.005, span);
    auto head = 1. - smoothstep(radius - aa, radius + aa, dist);
    auto ring = 1. - smoothstep(0., 0.00141 + aa, abs(dist - radius));
    auto normal = q * float2(1., -sign(slot)) * (244. * ring);
    return Fastener{head * weight, ring * weight, normal * weight};
}

inline Fastener bolt(float2 st, float2 pitch, float span) {
    // Hexagonal crown and round washer above the stain in flashing().
    // The fold repeats twice. Z in the bake runs towards the upper edge.
    auto at = (st - float2(6., -9.) / 256.) * float2(2., 1.);
    auto p = (at - round(at)) * float2(0.5, 1.) / pitch;
    if (max(abs(p.x), abs(p.y)) > 0.023) {
        return Fastener{};
    }
    auto aa = 0.00014 + 0.54 * span;
    auto scale = 1. - smoothstep(0.002, 0.009, span);
    auto n = float2(0.8660254, 0.5);
    auto along = dot(abs(p), n);
    auto hex = max(along, abs(p.y));
    auto bevel = choose(float2(0., 1.), n, along > abs(p.y)) * sign(p);
    auto ring = length(p);
    auto rim = 1. - smoothstep(0.00031, 0.00136 + aa, abs(hex - 0.008));
    auto washer = 1. - smoothstep(0., 0.00181 + aa, abs(ring - 0.013));
    auto seat = 1. - smoothstep(0.0125 - aa, 0.013 + aa, ring);
    auto cap = 1. - smoothstep(0.0076 - aa, 0.008 + aa, hex);
    auto slope = 1.31 * rim * bevel + 69. * washer * p;
    return Fastener{(0.57 * seat + 0.43 * cap) * scale, (washer + rim * 0.68) * scale,
                    slope * float2(1., -1.) * scale};
}

} // namespace scene
