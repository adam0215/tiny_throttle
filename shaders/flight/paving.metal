namespace scene {

inline float4 course_at(thread const Maps &maps, float2 uv, float lod) {
    auto q = maps.grain_maps.sample(detail_filter, uv / COURSE, SETTS, level(lod));
    return float4((q.x - 0.5) * RIM_M, q.y, q.zw * 2. - 1.);
}

inline float4 crystals(thread const Maps &maps, float2 uv, float2 x, float2 y) {
    auto rate = 1. / 0.084;
    return microstructure(maps, CRYSTALS, uv * rate, x * rate, y * rate);
}

// Sub-texel fracture. RG are signed distances, BA describe how much
// of the two channels has opened. Filter the coverage in projected metres
// rather than spreading a dark pixel over the width of the entire scan.
inline float2 fracture(thread const Maps &maps, float2 uv, float2 x, float2 y, float span, float chip) {
    auto f = maps.grain_maps.sample(detail_filter, uv, FRACTURE, level(detail_lod(x, y)));
    auto d = abs((f.xy - 0.5) * (16. / 256.) + chip * 0.00156);
    auto widths = f.zw * float2(0.00168, 0.00117);
    auto aa = 0.00012 + span * 0.82;
    auto seam = (1. - smoothstep(widths - aa, widths + aa, d)) * saturate(widths / aa);
    auto shoulder = (1. - smoothstep(widths, widths + aa + 0.004, d)) * f.zw;
    return float2(max(seam.x, seam.y), max(shoulder.x, shoulder.y));
}

inline Sampled cobbles(thread const Maps &maps, float2 uv, float2 x, float2 y, float span, float3 view,
                       float3 sun, float2 field, float margin, float rain,
                       thread float *occlusion) {
    // The seams need the same 4:1 footprint as the large relief maps.
    auto area = max(abs(x.x * y.y - x.y * y.x), (4. / 17.) * (dot(x, x) + dot(y, y)));
    auto texels = 256. / COURSE;
    auto lod = 0.5 * log2(max(1., area * texels * texels));
    auto tile = course_at(maps, uv, lod);
    auto close = 1. - smoothstep(0.002, 0.012, span);
    auto fine = micro_weight(span);
    auto grit = float4(0., 0., 0.74, 0.5);
    auto grain = float4(0., 0., 0.67, 0.5);
    if (close > 0.) {
        grit = microstructure(maps, GRAVEL, uv * 3.3, x * 3.3, y * 3.3);
        if (fine > 0.) {
            grain = crystals(maps, uv + 0.006 * tile.y, x, y);
        }
    }
    auto chip = 0.00235 * (grit.w - 0.5) * close + 0.00094 * (grain.w - 0.5) * fine;
    auto d = tile.x + chip;
    // A meniscus rounds the optical edge of a flooded joint. Leave
    // the depth of the sand bed and the crystal sampling rate alone.
    auto aa = min(0.008 + 0.009 * rain, 0.000108 + (0.56 + 0.32 * rain) * span);
    auto top = smoothstep(-aa, aa, d);
    auto eroded = 0.0059 + 0.0067 * field.y + 0.0031 * (tile.y - grit.w);
    auto wall = 0.;
    auto below = tile;
    auto sand = grain;
    auto contact = d;
    if (top < 1. && close > 0.) {
        // Follow the view ray down to the actual substrate. A second
        // positive distance means the ray intersects the stone's flank.
        auto shift = view.xy * (eroded * close / max(0.37, view.z));
        auto q = uv - shift;
        below = course_at(maps, q, lod);
        // The loose fill is crushed stone. Follow the individual chips
        // down to the bed so the aggregate does not slide over a joint.
        if (fine > 0.) {
            auto rate = 1. / 0.058;
            sand = microstructure(maps, GRAVEL, q * rate, x * rate, y * rate);
        }
        contact = below.x + (sand.w - 0.5) * 0.0017 * fine;
        wall = smoothstep(-aa, aa, contact) * (1. - top);
        if (sun.z > 0.) {
            // Trace back towards the light from the bottom of the gap.
            // Shorten the path on a visible wall above the sand.
            auto fraction = saturate(-d / max(0.0001, contact - d));
            auto hit = mix(1., fraction, wall);
            auto origin = uv - shift * hit;
            auto blocker = course_at(maps, origin + sun.xy * (eroded * close * hit / max(0.27, sun.z)), lod);
            *occlusion = 0.77 * close * (1. - top) * smoothstep(-0.002 - aa, aa, blocker.x);
        }
    }
    auto joint = 1. - top - wall;
    auto face = tile.y - 0.5;
    auto crystal = (grain.w - 0.5) * fine;
    auto fleck = (grit.w - 0.5) * close;
    auto polish = smoothstep(0.003, 0.025, d) * (1. - field.x * 0.52);
    // Warm feldspar, cool quartz and darker inclusions in the granite.
    // Avoid neutral black in the gap. It is filled with ochre sand and
    // isolated moss along the kerbstones, shaded by the adjacent blocks.
    auto quartz = float3(0.983, 0.972, 0.968) + face * float3(0.693, 0.617, 0.553);
    auto feldspar = fine * (0.67 - grain.z);
    auto mica = smoothstep(0.18, 0.41, -crystal + 0.41 * feldspar);
    auto granite = quartz * (1. + 0.241 * fleck + 0.598 * crystal - 0.134 * mica) +
                   float3(0.18, 0.048, -0.13) * (feldspar + 0.45 * fleck + 0.68 * (field.x - 0.5));
    if (fine > 0. && top > 0.) {
        auto crack = fracture(maps, uv, x, y, span, crystal);
        auto damage = smoothstep(0.23, 0.69, field.y - 0.49 * face);
        granite *= 1. - fine * damage * dot(crack, float2(0.47, 0.13));
    }
    // When the facets shrink below a pixel, keep mineral variation
    // inside each block. Sample plain rock to avoid a second set of joints.
    auto broad = smoothstep(0.00072, 0.0058, span) * (1. - smoothstep(0.067, 0.184, span));
    auto coarse = float2(0.);
    if (broad > 0.) {
        auto scale = 1.46;
        auto rock =
            maps.grain_maps.sample(detail_filter, uv * scale, GRAVEL, gradient2d(x * scale, y * scale));
        granite *= 1. + broad * (float3(0.854, 0.784, 0.734) * (rock.w - 0.493) + 0.029);
        coarse = (rock.xy * 2. - 1.) * (0.16 * broad);
    }
    auto side = float3(0.819, 0.812, 0.801) * (0.91 + 0.22 * below.y + 0.57 * fleck + 0.52 * crystal);
    auto shelter = 1. - smoothstep(0., 0.14 + field.x * 0.42, margin);
    auto moss = smoothstep(0.44, 0.75, field.y + 0.21 * (0.5 - face) + 0.49 * fleck) * shelter;
    auto fill = mix(float3(0.948, 0.854, 0.713), float3(0.47, 0.568, 0.302), moss);
    auto gravel = 0.42 * fleck + fine * (1.06 * (sand.w - 0.5) + 0.31 * (0.78 - sand.z));
    auto chips = fill * (1. + gravel) + float3(0.154, 0.192, 0.23) * smoothstep(0.08, 0.41, gravel);
    auto lip = (1. - smoothstep(-0.001, 0.010 + aa, d)) * top;
    auto rim = tile.zw * (0.49 * lip) + below.zw * (2.44 * wall);
    rim *= 1. - 0.94 * rain * smoothstep(0.0007, 0.009, span);
    auto broken = grit.xy * close * (0.136 + 0.42 * joint + 0.61 * wall);
    auto facet = mix(grain.xy, sand.xy, joint) * fine * (0.72 + 0.69 * joint);
    auto dark = joint * (0.076 + 0.254 * smoothstep(-0.009, 0., contact) + 0.084 * broad) + 0.225 * wall +
                0.125 * lip;
    auto tint = granite * top + side * wall + chips * joint;
    auto rough = 0.82 - 0.18 * polish + 0.086 * joint - 0.45 * feldspar;
    return Sampled{tint, 1. - dark, rim + broken + facet + coarse, rough, 0.3 + 0.39 * top + 0.12 * wall};
}

} // namespace scene
