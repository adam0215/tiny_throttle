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

// The capillary length of water is about 2.7 mm. The Bond number
// (radius / capillary length)^2 sets how much the upper contact line
// can trail. Project gravity into the actual grain or panel frame.
inline float3 bead_cap(float2 panel, float2 up, float seed, float load, float footprint) {
    constexpr float pitch = 98.;
    auto at = panel * pitch + seed * 23.;
    auto cell = floor(at);
    auto rnd = fract(cell.xyx * float3(0.1031, 0.103, 0.0973));
    rnd += dot(rnd, rnd.yzx + 33.33);
    auto rand = fract((rnd.xxy + rnd.yzz) * rnd.zyx);

    // Keep the contact point fixed as the drop grows. Even the largest
    // resolvable cap fits inside the cell after stretching.
    auto size = 0.036 + 0.205 * rand.z * rand.z;
    auto margin = size * (1. + 0.83 * abs(up));
    auto center = mix(margin, 1. - margin, rand.xy);
    auto radius = size * sqrt(saturate(1.95 * load));
    auto ratio = radius / (0.0027 * pitch);
    auto bond = ratio * ratio;
    auto q = (fract(at) - center) / max(radius, 0.001);
    auto above = max(0., dot(q, up));
    auto sag = bond / (1. + bond);
    q -= up * (sag * above);
    auto aa = max(0.008, 0.65 * footprint * pitch);
    auto edge = (1. - smoothstep(radius - aa, radius + aa, radius * length(q))) * smoothstep(aa, 2.3 * aa, radius);
    auto slope = q * rsqrt(max(0.36, 1.69 - dot(q, q)));
    slope -= up * (sag * max(0., dot(up, slope)));
    return float3(slope * float2(1., -1.) * edge, edge);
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

// A pair of steep joints and a shallower sheet run through the whole
// rock mass. Retain the area of a fissure as it shrinks below one pixel.
inline float2 rock_joint(float section, float spacing, float width, float footprint) {
    auto x = section - spacing * round(section / spacing);
    auto band = width + 0.61 * footprint;
    auto groove = 1. - smoothstep(0., band, abs(x));
    auto lip = -sign(x) * 4. * groove * (1. - groove);
    return float2(groove, lip) * (width / band);
}

// Project the scan and the striations in world space so that the same
// vein crosses a sloping crown, a broken face and the blocks at its foot.
inline Sampled outcrop(thread const Maps &maps, Sampled a, float3 p, float3 n, float2 field,
                       float3 px, float3 py, float span, thread float3 *gradient) {
    auto yard = place_id(maps) == 1.;
    auto granite = place_id(maps) == 3.;
    auto sea = yard || granite;
    auto grit = 1. - smoothstep(0.013, 0.049, span);
    auto worn = smoothstep(0.09, 0.86, n.z) * choose(0., 1., sea);
    auto mineral = float2(0.5);
    auto grain = float2(0.68, 0.51);
    *gradient *= 0.56 - 0.27 * worn;
    if (grit > 0.) {
        mineral = solid_field(maps, p * 4.79);
        // Flat surfaces keep the ice direction. Side cuts expose grains
        // in section. A single projection would stretch into long lines.
        auto w = max(n * n * n * n - 0.004, float3(0.));
        w /= w.x + w.y + w.z;
        grain = float2(0.);
        auto relief = float3(0.);
        if (w.z > 0.) {
            auto ice = float2x2(-0.80, 0.60, -0.60, -0.80);
            auto top = microstructure(maps, STRIAE, ice * p.xy, ice * px.xy, ice * py.xy);
            grain += w.z * top.zw;
            relief += float3(float2(top.x, -top.y) * ice, 0.) * w.z;
        }
        if (w.x > 0.) {
            auto side = microstructure(maps, STRIAE, p.yz, px.yz, py.yz);
            grain += w.x * side.zw;
            relief += float3(0., side.x, -side.y) * w.x;
        }
        if (w.y > 0.) {
            auto face = microstructure(maps, STRIAE, p.xz, px.xz, py.xz);
            grain += w.y * face.zw;
            relief += float3(face.x, 0., -face.y) * w.y;
        }
        *gradient += relief * grit * (0.33 + 0.58 * worn);
    }
    auto dust = (grain.y - 0.51) * grit;
    auto chip = (a.height - 0.5) * 0.039 + (mineral.x - 0.5) * 0.073 * grit;
    auto rough = mix(a.rough, grain.x, 0.41 + 0.29 * worn);
    auto tint = mix(float3(1.), a.tint, 0.53 - 0.24 * worn);
    tint *= 1. + 0.88 * dust + 0.14 * (mineral.y - 0.5) * grit;

    // Gneiss has inclined bands of mica and quartz. Fewer pale dikes cut
    // across the warmer, coarser granite. Keep both out of the mine joints.
    if (sea) {
        auto strike = choose(float2(0.8660254, -0.5), float2(0.96, -0.28), yard);
        auto steep = float3(strike, 0.17);
        auto sheet = float3(-0.091, 0.142, 0.977);
        auto crosscut = float3(-strike.y, strike.x, -0.109);
        auto warp = (field - 0.5) * 0.27 + (solid_field(maps, p * 0.17) - 0.5) * 1.65;
        auto cut = rock_joint(dot(p, steep) + warp.x + chip, 3.47, 0.029, span);
        auto cleft = rock_joint(dot(p, crosscut) - warp.y - chip, 5.83, 0.054, span);
        auto bed = rock_joint(dot(p, sheet) + warp.y + chip, 1.93, 0.023, span);
        cut *= smoothstep(0.37, 0.79, field.y + 0.13 * n.z);
        cleft *= smoothstep(0.42, 0.77, field.x - 0.09 * n.z);
        bed *= smoothstep(0.22, 0.68, field.y - 0.32 * n.z);
        auto shadow = saturate(cut.x + cleft.x + bed.x);
        *gradient += 0.72 * (steep * cut.y + crosscut * cleft.y + sheet * bed.y);

        auto fold = dot(p, float3(0.265, -0.485, 0.829)) + 0.56 * warp.x + 0.27 * warp.y + chip;
        auto vein = rock_joint(fold, choose(4.93, 1.87, yard), 0.047, span);
        auto spar = vein.x * smoothstep(0.12, 0.56, field.y + 0.19 * a.height);
        tint += float3(0.335, 0.34, 0.32) * spar;
        if (yard) {
            // Dark mica lenses taper within a pale quartz and feldspar layer.
            // Filter each thickness in metres as the camera moves away.
            auto lens = smoothstep(0.33, 0.87, field.x - 0.24 * warp.y + 0.091 * mineral.y);
            auto lamina = fold + 0.213 * warp.y + 0.195 * field.y + 1.14 * chip;
            auto core = rock_joint(lamina, 0.791, 0.032 + 0.129 * lens, span);
            auto rim = rock_joint(lamina - 0.163 * lens - 0.047, 0.791, 0.028 + 0.113 * lens, span);
            auto mica = rock_joint(lamina + 0.147 * field.x - 0.053 * warp.x, 0.129, 0.017, span);
            auto dark = core.x * (0.099 + 0.168 * lens) + mica.x * (0.202 * lens);
            tint *= 1. - float3(1.05, 0.967, 0.854) * dark;
            tint += float3(0.263, 0.218, 0.162) * (rim.x * (0.37 + 0.63 * lens));
            rough += 0.18 * dark - 0.047 * rim.x;
        }
        tint *= 1. - 0.49 * shadow;
        a.ao *= 1. - 0.43 * shadow;
        rough += 0.177 * shadow - 0.13 * spar;

        // A black maritime lichen belt above the wave film. Dry crowns
        // weather pale grey, with isolated ochre patches on rough stone.
        auto z = p.z - mean_level(maps) + 0.29 * (field.x - 0.5) + 2.7 * chip;
        auto black = 1. - smoothstep(0.14 - span, 0.35 + span, z);
        auto crust = smoothstep(0.41, 0.91, z) * smoothstep(0.46, 0.82,
            field.y * 0.55 + mineral.y * 0.34 + n.z * 0.27 + dust * 0.61);
        auto ochre = smoothstep(0.76, 0.97, mineral.x - 0.41 * dust + 0.16 * warp.y) * crust;
        tint *= mix(float3(1.), float3(0.86, 0.96, 1.045), crust);
        tint *= mix(float3(1.), float3(1.11, 0.94, 0.56), ochre);
        tint *= mix(float3(1.), float3(0.53, 0.57, 0.58), black);
        rough += 0.14 * crust + 0.06 * black;
    }
    a.tint = tint;
    a.rough = clamp(rough, 0.29, 0.94);
    a.slope = float2(0.);
    return a;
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
