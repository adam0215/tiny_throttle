namespace scene {

// The four nearby hashes live in a single repeating UNORM layer. Apply
// the cubic weights before bilinear sampling to preserve the original field.
inline float weather_noise(thread const Maps &maps, float2 p) {
    auto t = smoothstep(float2(0.), float2(1.), fract(p));
    return maps.grain_maps.sample(detail_filter, (floor(p) + t + 0.5) / 256., 14, level(0.)).x;
}

// Ground atlas in engine/surfaces/ground.blood. Remove the resolved slope energy
// after filtering. The remaining variance broadens the specular lobe.
inline float4 ground_detail(float4 t) {
    auto slope = t.xy * 2. - 1.;
    return float4(slope, sqrt(max(0.04, t.z - 0.42 * dot(slope, slope))), t.w - 0.5);
}

inline Sampled unpack_scan(float4 a, float4 b, float3 mean) {
    auto tint = clamp(a.rgb / mean, float3(0.16), float3(1.86));
    return Sampled{tint, a.a, b.xy * 2. - 1., b.z, b.w};
}

inline Sampled sample_scan(thread const Maps &maps, uint k, float2 st, float2 dx, float2 dy) {
    auto info = SCANS[k];
    auto uv = st * info.w;
    // The trace bounds the longest axis. Once the whole footprint
    // fits in a texel the anisotropic walk resolves to the same base tap.
    auto size = float(uint2(maps.decal_map.get_width(), maps.decal_map.get_height()).x) * info.w;
    if ((dot(dx, dx) + dot(dy, dy)) * size * size < 1.) {
        auto a = maps.decal_map.sample(detail_filter, uv, k * 2u, level(0.));
        auto b = maps.decal_map.sample(detail_filter, uv, k * 2u + 1u, level(0.));
        return unpack_scan(a, b, info.rgb);
    }
    auto a = maps.decal_map.sample(detail_filter, uv, k * 2u, gradient2d(dx * info.w, dy * info.w));
    auto b = maps.decal_map.sample(detail_filter, uv, k * 2u + 1u, gradient2d(dx * info.w, dy * info.w));
    return unpack_scan(a, b, info.rgb);
}

// Polished stock has little relief. Filter its colour and roughness
// together over the pixel area, avoiding independent anisotropic walks.
inline Sampled planed_scan(thread const Maps &maps, uint k, float2 st, float2 x, float2 y) {
    auto info = SCANS[k];
    auto det = x.x * y.y - x.y * y.x;
    auto lod = 0.5 * log2(max(1., relief_area(maps, x, y, det) * info.w * info.w));
    auto a = maps.decal_map.sample(detail_filter, st * info.w, k * 2u, level(lod));
    auto b = maps.decal_map.sample(detail_filter, st * info.w, k * 2u + 1u, level(lod));
    return unpack_scan(a, b, info.rgb);
}

inline Sampled mix_scan(Sampled a, Sampled b, float w) {
    return Sampled{mix(a.tint, b.tint, w), mix(a.ao, b.ao, w), mix(a.slope, b.slope, w),
                   mix(a.rough, b.rough, w), mix(a.height, b.height, w)};
}

inline ReliefFrame relief_frame(float3 n, float2 du, float2 dv, float3 p, float3 q) {
    auto a = cross(q, n);
    auto b = cross(n, p);
    auto det = dot(p, a);
    auto inv = sign(det) / max(abs(det), 1.e-14);
    return ReliefFrame{(a * du.x + b * dv.x) * inv, (a * du.y + b * dv.y) * inv};
}

inline float2 projected(ReliefFrame f, float3 dir) {
    return float2(dot(f.u, dir), dot(f.v, dir));
}

inline float3 from_slope(float3 n, ReliefFrame f, float2 slope) {
    auto inv = rsqrt(max(1.e-12, max(dot(f.u, f.u), dot(f.v, f.v))));
    return normalize(n + (f.u * slope.x - f.v * slope.y) * inv);
}

// Match the projected texel area up to a 4:1 footprint for relief maps.
// Beyond it, widen the filter smoothly. At axes (4,1), det=4 and trace=17.
// Both measures stay invariant when the camera rolls.
inline float relief_area(thread const Maps &maps, float2 dx, float2 dy, float det) {
    auto trace = dot(dx, dx) + dot(dy, dy);
    auto size = float(uint2(maps.decal_map.get_width(), maps.decal_map.get_height()).x);
    return size * size * max(abs(det), (4. / 17.) * trace);
}

inline float height_at(thread const Maps &maps, uint k, float2 st, float lod) {
    return maps.decal_map.sample(detail_filter, st * SCANS[k].w, k * 2u + 1u, level(lod)).w;
}

// Deep mortar, split stone and overlapping tiles need a second height
// intersection and a horizon test. Fine grain retains the displacement,
// slope, AO and angular fade without following the ray into a second grain.
inline bool deep_relief(uint k) {
    return k == 1u || k == 4u || k == 6u || k == 9u;
}

// Invert the UV Jacobian before reading height. The scans have at most
// 0.155 RMS displacement (scripts/pack-surfaces). A half-pixel full range
// therefore moves the typical sample by under 0.08 pixels. Fade the first
// step in continuously and refine only appreciable measured offsets.
inline float2 surface_uv(thread const Maps &maps, uint k, float2 st, float2 dx, float2 dy, float det,
                         float2 shift, float lod) {
    auto offset = float2(shift.x * dy.y - shift.y * dy.x, dx.x * shift.y - dx.y * shift.x);
    auto range2 = dot(offset, offset) / max(1e-18, det * det);
    if (range2 <= 0.25) {
        return st;
    }
    auto h = (height_at(maps, k, st, lod) - 0.5) * smoothstep(0.25, 1.44, range2);
    auto travel = range2 * h * h;
    if (!deep_relief(k) || travel < 0.16) {
        return st + shift * h;
    }
    auto h2 = height_at(maps, k, st + shift * h, lod) - 0.5;
    return st + shift * mix(h, h2, 0.61 * smoothstep(0.16, 0.81, travel));
}

// Bilinear signed clearance keeps the contact edge stable during a roll.
// Coordinates match apron_pixels in engine/lighting/apron.blood.
inline float4 apron_field(thread const Maps &maps, float2 p) {
    auto xy = (p + float2(136., 76.)) * 8.;
    auto edge = min(xy, float2(2048., 1024.) - xy);
    auto coverage = smoothstep(0.5, 12., min(edge.x, edge.y));
    auto dims = float2(maps.charts.get_width(), maps.charts.get_height());
    auto uv = (xy + float2(0., dims.y - 1024.)) / dims;
    return mix(float4(1., 0., 0., 0.), maps.charts.sample(linear_filter, uv, level(0.)), coverage);
}

// Premultiplying support elevation by visibility keeps filtered contact
// heights stable at the edge of a footprint and over blank texels.
inline float3 foot_light(thread const Maps &maps, float3 p, float3 n) {
    if (place_id(maps) == 5.) {
        if (n.z < 0.44 || abs(p.z) > 0.06) return float3(1.);
        auto floor = maps.ground_light.sample(linear_filter, field_uv(maps, p.xy), level(0.));
        return float3(floor.a);
    }
    // The dry indoor scene uses a separate mapping on its four work surfaces.
    if (place_id(maps) == 4.) {
        return float3(1.);
    }
    auto uv = p.xy * 4. / 1026. + 0.5;
    if (n.z < 0.44 || any(abs(uv - 0.5) > float2(0.499))) {
        return float3(1.);
    }
    auto a = maps.ground_light.sample(
        linear_filter,
        float2(uv.x,
               (1. + uv.y) *
                   (1026. / float(uint2(maps.ground_light.get_width(), maps.ground_light.get_height()).y))),
        level(0.));
    auto height = dot(a.xy, float2(256., 1.)) * (64. / 257.) / max(a.z, 0.001) - 4.;
    auto gap = height - p.z;
    auto core = a.z * (1.22 - 0.22 * a.z);
    auto shade = core * smoothstep(-0.16, -0.025, gap) * (1. - smoothstep(0., 0.63, gap));
    auto warm = a.w - 0.5 * a.z;
    return float3(1.) - shade * (float3(0.77) - float3(0.18, 0.035, -0.15) * warm);
}

// The major axis of a projected pixel stays constant during a pure roll.
// The longer of the two screen derivatives alone can shrink by 29 percent
// at 45 degrees and bring parallax or grit in and out of view.
inline float pixel_span(float3 dx, float3 dy) {
    auto xx = dot(dx, dx);
    auto yy = dot(dy, dy);
    auto spread = length(float2(xx - yy, 2. * dot(dx, dy)));
    return sqrt(0.5 * (xx + yy + spread));
}

// The main promenade has 38 bays between the end piles. Stagger the
// boards in whole joist pitches. Each board gets one of the 13 individual
// strips in the timber scan, independent end grain and a pair of fixings.
// Derivatives come from the continuous deck, never a jump between strips.
inline Sampled jetty_board(thread const Maps &maps, float2 p, float2 dx, float2 dy, float foot) {
    auto pitch = float2((172. - 0.44) / (38. * 8.), 3.91 / 22.);
    auto grid = (p + float2(85.78, 1.955)) / pitch;
    auto row = floor(grid.y);
    auto offset = hash(float2(row, 0.371));
    auto span = 5. + floor(5. * offset);
    auto start = grid.x + floor(fract(27.17 * offset) * span);
    auto board = start / span;
    auto seed = hash(float2(floor(board), row));
    auto flip = choose(1., -1., seed > 0.5);
    auto st = fract(float2(board, grid.y)) - 0.5;
    auto strip = floor(fract(seed * 9.39) * 13.);
    auto uv = float2(st.x * flip + fract(seed * 17.53), (strip + 0.78 * st.y) / 13.);
    auto size = pitch * float2(span, 1.);
    auto rate = float2(1., 0.78 / 13.) / size;
    auto area = relief_area(maps, dx * rate, dy * rate, (dx.x * dy.y - dx.y * dy.x) * rate.x * rate.y);
    auto lod = 0.5 * log2(max(1., area));
    auto a = maps.decal_map.sample(detail_filter, uv, 0, level(lod));
    auto b = maps.decal_map.sample(detail_filter, uv, 1, level(lod));
    auto wood = unpack_scan(a, b, SCANS[0].rgb);
    auto edge = (0.5 - abs(st)) * size;
    auto aa = max(float2(0.0004), sqrt(dx * dx + dy * dy));
    auto slot = float2(0.002, 0.0032);
    auto gap = saturate((slot - edge) / aa + 0.5) * min(float2(1.), 2. * slot / aa);
    auto shoulder = saturate((slot + 0.003 - edge) / aa + 0.5) * min(float2(1.), 0.011 / aa);
    auto seam = max(gap.x, gap.y);
    auto fade = 1. - smoothstep(0.022, 0.17, foot);
    auto nail = float2((fract(grid.x + 0.5) - 0.5) * pitch.x, edge.y - 0.032);
    auto screw = 1. - smoothstep(0.002, 0.006 + foot, length(nail));
    auto fastener = screw * min(1., 0.008 / max(0.001, foot)) * fade;
    auto silver = float3(1.05, 1.04, 1.02) + float3(-0.15, -0.05, 0.10) * (seed - 0.5);
    auto tone = mix(float3(1.), wood.tint * silver * (0.89 + 0.20 * seed), fade);
    auto tint = tone * (1. - 0.55 * seam - 0.46 * fastener);
    auto bevel = 0.25 * shoulder * sign(st) * float2(1., -1.);
    auto slope = wood.slope * float2(flip, 1.) * fade * 0.68 + bevel;
    return Sampled{tint, mix(1., wood.ao, fade) * (1. - 0.56 * seam), slope,
                   mix(0.69, wood.rough, fade) + 0.08 * seam - 0.18 * fastener, 0.5 - 0.31 * seam};
}

// In the southern works the old tube rows stop at the thresholds.
// Select the fittings seen in the reflected ray, not those above the eye.
// Work lights use the same occlusion as the floor below them.
inline float3 wet_lens(thread const Maps &maps, uint slot, float3 p, float3 r, float foot) {
    auto lamp = work_light(slot);
    auto d = lamp.lens - p;
    auto t = dot(d, r);
    auto radius = length(d - t * r);
    auto blur = min(0.75, foot + 0.005 * t);
    if (t < 0. || radius > 0.53 + blur) { return float3(0.); }
    auto disk = 1. - smoothstep(0.35 - blur, 0.53 + blur, radius);
    auto away = normalize(d);
    auto light = beam_light(maps, slot, p + float3(0., 0., 0.02), away, false);
    return light * (2.6 * disk / (1. + 2. * blur));
}

inline float3 works_glint(thread const Maps &maps, float3 p, float3 r, float foot) {
    auto x = abs(p.x);
    auto opal = float3(0.58, 0.86, 0.97);
    auto warm = float3(1., 0.49, 0.165);
    auto shaft = p.y < -21. && p.y > -51. && x > 32.;
    if (shaft) {
        auto slot = choose(0u, 2u, p.x > 0.);
        return wet_lens(maps, slot, p, r, foot) + wet_lens(maps, slot + 1u, p, r, foot);
    }

    auto bypass = p.y <= -51.;
    auto main = x > 32.;
    auto spur = !main && p.y > -32.;
    auto height = choose(choose(10.6, 7.85, spur), 6.4, main);
    auto path = choose(height, 4.9, bypass) / max(0.03, r.z);
    auto hit = p.xy + r.xy * path;
    auto lamp = float2(clamp(floor(hit.x / 8.) * 8. + 4., -28., 28.), -36.);
    if (bypass) {
        lamp = float2(clamp(round(hit.x / 10.) * 10., -60., 60.), -60.);
        if (hit.y > -57.) { lamp = float2(64. * sign(p.x), -54.); }
    } else if (main) {
        lamp = float2(sign(p.x) * 52., choose(-17.5, -8.5, hit.y > -13.));
    } else if (spur) {
        lamp = float2(-14.5, choose(-26., -18., hit.y > -22.));
    }
    auto tubes = main && !bypass;
    auto span = choose(float2(0.74, 0.226), float2(1.18, 0.13), tubes);
    auto distance = length(max(abs(hit - lamp) - span, float2(0.)));
    auto blur = clamp(0.005 * path + foot, 0.015, 0.42);
    auto lamp_color = choose(opal, warm, bypass || (main && p.x < 0.));
    return lamp_color * (2.8 * (1. - smoothstep(0., 0.072 + blur, distance)) / (1. + 5. * blur));
}

// The ceiling tubes are thinner than a texel in most reflection probes.
// Project the mirrored ray to the nearest pair in this room and filter its
// two 90 mm strips over the footprint. The probe supplies the room itself.
inline float3 tunnel_mirror(thread const Maps &maps, float3 p, float3 r, float rough, float foot) {
    if (p.y < -13. || (p.y < -4.5 && abs(p.x) > 20.)) {
        auto room = radiance(maps, p, r, rough) + works_glint(maps, p, r, foot);
        auto path = min(28., 9. / max(0.03, r.z));
        auto reflected = mix(room, airlight(maps, r), room_mist(maps, r, path));
        return airframe_reflection(maps, p, r, rough, reflected);
    }
    auto hall = abs(p.x) < 20. && p.y < 13.;
    auto side = p.y > 21.;
    auto crosscut = !hall && !side && p.y > 4.5;
    auto height = choose(choose(6.24, 3.92, side), choose(10.4, 3.77, crosscut), hall || crosscut);
    auto path = height / max(0.03, r.z);
    auto hit = p.xy + r.xy * path;
    float2 lamp;
    auto warm = false;
    if (hall) {
        lamp = float2(clamp(floor(hit.x / 10.) * 10. + 5., -15., 15.), choose(-5., 5., hit.y > 0.));
    } else if (crosscut) {
        auto x = round(p.x / 72.) * 72.;
        lamp = float2(x, choose(8., 16., hit.y > 12. || x == 0.));
    } else {
        auto x = floor(hit.x / 8.) * 8. + 4.;
        auto station = choose(sign(p.x) * clamp(sign(p.x) * x, 20., 92.), clamp(x, -68., 68.), side);
        lamp = float2(station, choose(0., 24., side));
        warm = abs(station) == choose(28., 52., side);
    }
    auto q = abs(hit - lamp);
    auto distance = length(float2(max(0., q.x - 1.18), q.y - 0.082));
    auto blur = clamp(0.004 * path + foot, 0.015, 0.43);
    auto strip = 1. - smoothstep(0.015, 0.076 + blur, distance);
    if (side && (lamp.x == -12. || lamp.x == -4.)) strip = 0.;
    auto light = choose(float3(0.69, 0.935, 0.97), float3(1., 0.455, 0.124), warm);
    auto glint = light * (2.45 * strip / (1. + 8. * blur)) * abs(maps.flight.ambient.w);
    auto room = radiance(maps, p, r, rough) + glint;
    auto reflected = mix(room, airlight(maps, r), room_mist(maps, r, min(path, 26.)));
    return airframe_reflection(maps, p, r, rough, reflected);
}

// Keep the type legible on either face of a plate. Stop sampling
// before neighbouring strips bleed together at the smaller mips.
inline float3 plate_print(thread const Maps &maps, Surface s, float tag, float3 rain, float span, float3 color) {
    auto uv = float2(0.5 + choose(s.local.x, -s.local.x, s.local.y > 0.), 0.5 - s.local.z);
    auto size = float2(256., 64.);
    auto origin = float2(0., (tag - 11.) * 64.);
    if (tag == 13.) {
        size.x = 84.;
        origin.x = 84. * (step(0., s.point.x) + step(26., s.point.x));
    }
    if (tag == 14.) size.x = 64.;
    auto density = size / s.size.xz;
    auto lod = log2(max(1., span * max(density.x, density.y)));
    auto st = (origin + 2. + uv * (size - 4.)) / 256.;
    auto ink = maps.grain_maps.sample(detail_filter, st, PLATES, level(min(2.5, lod)));
    auto dark = float3(0.081, 0.091, 0.078);
    auto lettering = choose(float3(0.896, 0.876, 0.774), dark, tag == 12. || tag == 14.);
    auto accent = choose(dark, float3(0.982, 0.668, 0.115), tag == 14.);
    auto strength = (1. - 0.29 * rain.z - 0.18 * rain.y) * (1. - smoothstep(3., 5.5, lod));
    auto panel = mix(color, accent, ink.y * strength);
    auto printed = mix(panel, lettering, max(ink.x, 0.84 * ink.z) * strength);
    return mix(printed, float3(0.395, 0.299, 0.225), ink.w) * (0.862 + 0.19 * rain.x);
}

inline float4 regional(thread const Maps &maps, Surface s, float3 face, uint id, bool edit, bool sample_mode,
                       uint exposure) {
    auto deck = exposure == DECK;
    // Only timber shares a finish with the bark chart. Keep garden
    // shading out of the other specialised interior pipelines.
    auto bough = !deck && id == 13u && s.local.z < -1.;
    if (place_id(maps) == 4. && !sample_mode && !edit && id != 11u && id != 18u && id != 25u && !bough) {
        return interior(maps, s, face, id, deck);
    }
    auto p = s.point;
    auto delta = p - maps.flight.eye_showcase.xyz;
    auto d = length(delta);
    auto ray = delta / max(d, 1e-8);
    auto px = dfdx(p);
    auto py = dfdy(p);
    auto footprint = pixel_span(px, py);
    // Let the rough indirect lobe take over once a pixel spans multiple
    // centimetres. Preserve polished metal, glass and planar water.
    auto distant = smoothstep(0.018, 0.065, footprint) * smoothstep(8., 26., d);
    auto local = s.local;
    auto extent = s.size;
    auto offset = local * extent;
    auto color = choose(s.color.rgb, maps.flight.finish.rgb, edit);
    auto roughness = choose(maps.flight.palette[id].x, maps.flight.finish.w, edit);
    auto wear = choose(0.54, maps.flight.material.w, edit);
    auto scale = choose(1., maps.flight.material.z, edit);
    auto strength = choose(1., maps.flight.material.y, edit);
    auto conductor = (METALS & (1u << id)) != 0u;
    auto metallic = choose(choose(0., maps.flight.palette[id].y, conductor), maps.flight.material.x, edit);
    auto stock = unpack4x8unorm(s.stock);
    auto seed = stock.x;
    auto rain = stock.y;
    auto moisture_delta = weather_wetness(maps);
    auto age = stock.z;
    auto role = s.stock >> 24u;
    auto cavity = saturate(4. * (s.color.w - round(s.color.w)));
    auto steel = id == 15u;
    auto sheet = id == 10u;
    auto machine = role == MACHINERY;
    auto canvas = (id == 4u || id == 8u) && role == LINEN;
    auto vinyl = id == 7u && role == VINYL;
    auto plated = id == 9u && !edit;
    auto container = role == BOX_STEEL;
    auto timber = id == 13u && !bough;
    auto leaf = id == 18u;
    auto bark = bough;
    auto painted = id == 22u;
    auto is_glass = id == 11u || id == 25u;
    auto mine = place_id(maps) == 5. && id == 17u && local.z < -1.;
    auto passage = place_id(maps) == 5. && id == 6u && face.z > 0.98 && abs(p.z) < 0.02;
    auto apron_access = 1.;
    auto puddles = passage || ((id == 16u || id == 6u) &&
                   (deck || (wet_deck(maps) && abs(p.z - maps.flight.water.w) < 0.17 && face.z > 0.85)));
    auto turf = id == 23u && role == TURF;
    auto organic = leaf || id == 17u || id == 23u;
    auto scan =
        array<uint, 26>{7, 7, 7, 2, 7, 2, 10, 3, 10, 7, 2, 10, 7, 0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 5, 9, 10}[id];
    // Use physical dimensions for repeated construction modules. World space
    // ties masonry courses, paving and rain stains together across panels.
    float2 field = {};
    if (passage) {
        field = float2(weather_noise(maps, (p.xy + 0.17 * p.yx) * float2(0.28, 0.36)),
                       weather_noise(maps, p.xy * float2(1.13, 1.53)));
    } else if (puddles) {
        // Keep the original quay drainage in world space. The second,
        // finer grade follows the rail beds, independently of the scans.
        field = float2(weather_noise(maps, p.xy * 0.127 + p.z * float2(-0.175, 0.211)),
                       weather_noise(maps, p.xy * float2(0.33, 0.72)));
    } else {
        field = solid_field(maps, p * choose(0.197, 0.67, id == 17u || bark));
    }
    auto patina = field.x;
    auto lane = id == 24u && face.z > 0.96 && abs(extent.y - 3.858) < 0.001;
    auto planar = painted_surface(p, face);
    if (id == 16u) {
        // Bend the cracks analytically. An 8-bit displacement would step
        // several millimetres and turn the UV derivatives into bright dots.
        planar += float2(0.21, -0.17) * sin(planar.yx * float2(0.539, 0.71) + planar * 0.183);
    }
    // The local position of a curved hull can be closer to its stem
    // than its side. Project boards on the actual tangent plane.
    auto tangent = dfdx(s.local) * extent;
    auto bitangent = dfdy(s.local) * extent;
    auto plane = stock_plane(tangent, bitangent);
    auto panel = painted_surface(offset, plane);
    auto span = painted_surface(extent, plane);
    // Thirteen boards in scan 0. The centre of board zero lies on V=0.
    // Keep a narrow member on one board, free of false grooves through
    // a handrail, window frame or pile. Decks use full physical widths.
    auto board_rate = 13. * SCANS[0].w;
    // Tie deck seams to fixed planks. A clinker edge or mooring rope
    // can tilt through this limit as a boat rolls on a wave.
    auto moored = place_id(maps) == 3. && !quad_chart(s) && ((s.id >> 24u) & 31u) != 0u;
    auto boardwalk = !moored && face.z > 0.85 && min(extent.x, extent.y) > 0.42;
    auto siding = painted && abs(face.z) < 0.6 && extent.z > 0.38;
    if (timber || painted) {
        auto vertical = choose(span.y > span.x, abs(face.z) < 0.6, painted);
        auto board = choose(choose(panel, panel.yx, vertical), offset.xy, deck);
        auto width = choose(span.y, span.x, vertical);
        auto member = board.y * min(1., 0.87 / max(0.01, width * board_rate));
        auto v = choose(member, board.y, boardwalk || siding);
        planar = float2(board.x + 3.12 * seed, v + floor(12.99 * seed) / board_rate);
    }
    if (id == 19u) {
        planar = choose(panel, panel.yx, span.x < span.y);
    }
    // Let courses bow gently through the joins between street sections.
    if (id == 24u) {
        // Long, shallow deflections carry the bond across the bends. The
        // changes in pitch are small enough to preserve a dressed kerb.
        planar += float2(0.133, 0.097) * sin(planar.yx * float2(0.33, 0.48) + planar * 0.135);
        planar += float2(0.05, -0.045) * sin(dot(planar, float2(0.713, -0.384)) - 1.39);
        // Long blocks are laid across the road in staggered rows.
        if (lane) {
            planar = planar.yx * float2(0.73, 1.07);
        }
    }
    if (steel || sheet) {
        // The tall side of the folded shell carries rain downwards. Lock
        // its UV to the object so corrugations don't switch projection.
        if (container || role == ROOF_SHEET) {
            planar = choose(offset.xz, offset.yz, abs(local.x) > 0.478);
            if (role == ROOF_SHEET || abs(plane.z) > max(abs(plane.x), abs(plane.y))) {
                planar = offset.xy;
            }
        }
        planar += float2(seed, seed * 2.7);
    }
    if (mine) {
        planar = local.xy * float2(1.79, 2.73);
    } else if (leaf || id == 17u) {
        planar += float2(p.z, p.x) * 0.32;
    }
    if (id == 23u && !turf) {
        planar = choose(panel, panel.yx, span.x < span.y);
    }
    // Chart 13 stores metres from the baler's axis. Wrap the stems in
    // ten whole repeats. The end grain follows the rolled windrow,
    // one revolution every twelve centimetres, from either side.
    auto cloth = place_id(maps) == 2. && id == 20u && s.local.z < -1.;
    auto bale = place_id(maps) == 2. && id == 23u && s.local.z < -1.;
    auto winding = 0.;
    auto cut = 0.;
    auto chaff = float2(0.);
    auto gap = 0.;
    auto core = 0.;
    auto uv = choose(planar, s.local.xy, bark || cloth) * scale;
    if (bale) {
        auto r = length(s.local.xy);
        auto turns = atan2(s.local.y, s.local.x + 1e-6) * 0.15915494;
        auto axial = s.local.z + choose(2., 4., s.local.z < -3.);
        auto wobble = weather_noise(maps, s.local.xy * 15.3 + axial * 7.9) - 0.5;
        auto seam = weather_noise(maps, s.local.xy * 39.4 - axial * 14.1) - 0.5;
        cut = smoothstep(0.547, 0.641, abs(axial));
        core = 1. - smoothstep(0.095, 0.43, r);
        winding = r / 0.12 - turns + wobble * 0.28 + seam * 0.089;
        // Continue through the pressed shoulder without splitting a
        // triangle at the join between the barrel and the end grain.
        auto across = axial + sign(axial) * cut * (0.707 - r) + wobble * 0.016 + seam * 0.005;
        uv = float2(turns * 10. + seam * 0.045, across * 2.85);
        gap = 0.69 * wobble + 0.31 * seam;
        chaff = float2(3.6 * s.local.x - 1.6 * s.local.y + 1.86 * axial + 0.21 * wobble,
                       3.8 * s.local.y + 2.32 * s.local.x - 2.37 * axial + 0.074 * seam);
    }
    auto dx = dfdx(uv);
    auto dy = dfdy(uv);
    auto cross_x = dfdx(chaff);
    auto cross_y = dfdy(chaff);
    if (bale) {
        // The branch cut of atan2 is not a change of mip level.
        dx.x -= 10. * round(dx.x / 10.);
        dy.x -= 10. * round(dy.x / 10.);
    }
    auto det = dx.x * dy.y - dx.y * dy.x;
    auto area = relief_area(maps, dx, dy, det);
    auto nx = dfdx(s.normal);
    auto ny = dfdy(s.normal);
    auto curvature = min(1., 2.5 * sqrt(dot(nx, nx) + dot(ny, ny)));
    auto occlusion = 0.;
    auto basis = ReliefFrame{float3(scale, 0., 0.), float3(0., scale, 0.)};
    if (!deck) {
        basis = relief_frame(face, dx, dy, px, py);
    }
    // Smooth coatings have subpixel displacement. Spend their saved
    // height reads on the layered response of the actual coating.
    auto planks = (timber || painted) && (boardwalk || siding);
    auto deep = ((timber || painted) && !planks) || id == 14u || id == 19u;
    auto depth = choose(0., RELIEF_M[scan] * strength, deep);
    auto relief =
        depth * (1. - smoothstep(0.52, 2.4, footprint / max(depth, 0.00001))) * (1. - smoothstep(6., 16., d));
    auto a = Sampled{float3(1.), 1., float2(0.), roughness, 0.5};
    auto near = 1. - smoothstep(0.007, 0.039, footprint);
    auto micro = micro_weight(footprint);
    auto granite = float3(0.);
    // Dressed quay caps and stair treads share the granite scan. Only
    // natural stone carries glacial wear, cross joints and coastal turf.
    auto bedrock = id == 17u && (role == OUTCROP || mine || edit);
    if (bedrock) {
        // The coastal granite scan blends over walls, crown and crosscuts.
        // Keep its world gradient separate from the cuts in the joint chart.
        a = stone(maps, p * scale, face, px * scale, py * scale, field, footprint * scale, &granite);
    } else if (id == 17u) {
        a = planed_scan(maps, scan, uv, dx, dy);
        if (near > 0.) {
            auto chips = microstructure(maps, GRAVEL, uv * 1.71, dx * 1.71, dy * 1.71);
            a.tint *= 1. + 0.53 * near * (chips.w - 0.5);
            a.slope += chips.xy * (0.43 * near);
            a.rough = mix(a.rough, chips.z, 0.41 * near);
        }
    } else if (deck && id == 13u) {
        a = jetty_board(maps, offset.xy, dx, dy, footprint);
    } else if (cloth) {
        // Warp and weft stay attached as the cloth moves. Attenuate each
        // independently as the corresponding thread becomes subpixel.
        auto rate = float2(572., 494.);
        auto span = sqrt(dx * dx + dy * dy) * rate;
        auto fiber = sin(uv * rate * 6.2831853) * (1. - smoothstep(float2(0.17), float2(0.49), span));
        auto slub = weather_noise(maps, uv * float2(23., 117.)) - 0.5;
        a = Sampled{float3(1. + 0.056 * slub + 0.022 * fiber.x * fiber.y), 1., fiber * 0.095, 0.87, 0.5};
    } else if (bale) {
        auto straw = ground_detail(maps.grain_maps.sample(detail_filter, uv, 19, gradient2d(dx, dy)));
        auto loose =
            ground_detail(maps.grain_maps.sample(detail_filter, chaff, 19, gradient2d(cross_x, cross_y)));
        auto roll = abs(fract(winding + 0.5) - 0.5);
        auto groove =
            cut * (1. - smoothstep(0.004, 0.125, roll)) * (1. - smoothstep(0.009, 0.054, footprint));
        auto share = clamp(0.217 + 0.473 * core + 0.38 * gap, 0.08, 0.89);
        auto stems = mix(straw.w, loose.w, share) + 0.163 * gap;
        auto hue = float3(0.957, 0.986, 1.04) + stems * float3(1.05, 1.42, 1.76) + 0.058 * cut;
        a = Sampled{hue * (1. - 0.115 * groove), 1. - 0.12 * groove, straw.xy * 0.58 + loose.xy * 0.26,
                    straw.z, 0.5};
    } else if (id == 24u) {
        auto view = float3(projected(basis, -ray), -dot(face, ray));
        auto sun = float3(projected(basis, maps.flight.sun.xyz), dot(face, maps.flight.sun.xyz));
        auto kerb = choose(0.5 - abs(local.x), 0.5 - abs(local.y), extent.x > extent.y);
        a = cobbles(maps, uv, dx, dy, footprint, view, sun, field, kerb * min(extent.x, extent.y),
                    saturate(moisture_delta) * rain * saturate(face.z), &occlusion);
    } else if (bark) {
        // Whole repeats on either side of the cylindrical seam, even on
        // pale, horizontally flaking birch and the finer bark of a limb.
        auto birch = place_id(maps) == 2. && color.r > 0.497 && color.b > 0.403;
        auto rate = choose(float2(1.), float2(1., 3.1), birch);
        auto grain = maps.grain_maps.sample(detail_filter, uv * rate, 11, gradient2d(dx * rate, dy * rate));
        auto fissure = 1. - grain.w;
        auto bloom = solid_field(maps, p * float3(6.7, 6.7, 4.1));
        auto above = p.z - as_type<float>(s.stock);
        auto damp_root = 1. - smoothstep(0.05, 0.68, above + 0.29 * (bloom.y - 0.5) - 0.17 * fissure);
        auto habitat = 0.46 * field.y + 0.54 * bloom.x + 0.18 * face.z + 0.21 * fissure + 0.25 * damp_root;
        auto tint =
            float3(1.16, 1.144, 1.125) * (0.14 + 1.276 * grain.z) * (0.62 + 0.37 * patina + 0.28 * bloom.y);
        auto slope = grain.xy * 2. - 1.;
        auto crust = habitat;
        if (near > 0.) {
            auto fibre = microstructure(maps, STRAW, uv.yx * 3., dx.yx * 3., dy.yx * 3.);
            tint *= 1. + near * (fibre.w - 0.49) * 0.55;
            slope -= fibre.yx * (near * 0.39);
            crust += near * 0.37 * (fibre.w - 0.49);
            if (birch) {
                auto split = smoothstep(0.38, 0.68, fissure + 0.23 * (0.5 - fibre.w));
                tint *= 1. - 0.67 * split * near;
            }
        }
        if (birch && footprint < 0.086) {
            // Silvery peeling bands and interrupted horizontal lenticels
            // wrap the trunk. Keep their height in metres across forks.
            auto band = float2((p.x + p.y * 0.68) * 2.1, (p.z + 0.018 * grain.z) * 8.7);
            auto flecks = weather_noise(maps, band * float2(4.4, 6.45));
            auto marks = weather_noise(maps, band) + 0.24 * (flecks - 0.5) + 0.117 * grain.z;
            auto flakes = smoothstep(0.804, 0.971, marks) * (1. - smoothstep(0.014, 0.086, footprint));
            auto slits = smoothstep(0.739, 0.92, flecks) * (1. - smoothstep(0.004, 0.021, footprint));
            tint = mix(float3(0.918 + 0.37 * grain.z), tint, 0.247) * (1. - 0.652 * flakes - 0.304 * slits);
            slope *= 0.29 + flakes + 0.38 * slits;
        }
        auto lichen = smoothstep(0.69, 0.914, crust) * (1. - 0.79 * fissure);
        auto moss = mix(float3(1.57, 1.87, 1.44), float3(0.89, 1.71, 0.78), damp_root);
        tint = mix(tint, moss * (0.51 + 0.63 * grain.z), lichen * 0.86);
        tint *= 1. - 0.21 * damp_root;
        if (micro > 0.) {
            // Small scales break across every growth furrow, even on the
            // fibrous roots. A full winding still crosses an integer tile.
            auto rate = float2(11., 6.2);
            auto scale = microstructure(maps, GRAVEL, uv * rate, dx * rate, dy * rate);
            auto grain = micro * (scale.w - 0.5);
            tint *= 1. + grain * (0.66 + 0.67 * lichen);
            slope += scale.xy * (0.57 * micro);
        }
        a = Sampled{tint, 1. - 0.51 * fissure, slope, 0.913 - 0.14 * damp_root, grain.w};
    } else if (turf) {
        // Mown verges share the soil scan with the fields. Expose a
        // narrow cut edge where the sod meets the granite kerb.
        a = planed_scan(maps, 5u, uv, dx, dy);
        auto rim_turf = (0.5 - abs(local.xy)) * extent.xy;
        auto edge = 1. - smoothstep(0.021, 0.22 + 0.32 * field.y, min(rim_turf.x, rim_turf.y));
        auto sod = saturate(0.47 * edge + 0.87 * (1. - abs(face.z)) + 0.19 * (a.height - 0.5));
        a.tint *= mix(float3(0.96, 0.89, 1.14), float3(0.82, 0.56, 0.47), sod);
        a.ao *= 1. - 0.49 * sod;
    } else if (id == 23u) {
        auto straw = microstructure(maps, STRAW, uv * 1.93, dx * 1.93, dy * 1.93);
        a = Sampled{float3(0.47 + straw.w), 0.68 + 0.31 * straw.w, straw.xy, straw.z, straw.w};
    } else if (canvas || vinyl) {
        // Sailcloth and the truck seat use the same physical weave and
        // hide as the interior, at a coarser scale for outdoor stock.
        auto pitch = choose(6.7, 17.4, canvas);
        auto layer = choose(HIDE, WEAVE, canvas);
        auto cloth = microstructure(maps, layer, uv * pitch + seed, dx * pitch, dy * pitch);
        a = Sampled{float3(0.52 + cloth.w), 0.84 + 0.29 * cloth.w, cloth.xy * 0.76, cloth.z, cloth.w};
    } else if (id == 7u || id == 4u || id == 3u || id == 5u || sheet || plated) {
        auto layer = choose(1u, 3u, id == 4u || id == 7u);
        auto pitch = choose(3.1, 0.81, sheet);
        auto top = microstructure(maps, layer, uv * pitch, dx * pitch, dy * pitch);
        a = Sampled{float3(0.65 + 0.7 * top.w), 1., top.xy * 0.29, top.z, top.w};
    } else if (!is_glass && id != 2u && id != 12u) {
        auto st = uv;
        auto info = SCANS[scan];
        auto rate = info.w;
        auto lod = 0.5 * log2(max(1., area * rate * rate));
        if (planks && near > 0.) {
            // The analytic cut below replaces the scan's soft, compressed
            // joint. Keep the centre of each board on its original swatch.
            auto v = uv.y * board_rate;
            st.y -= (v - round(v)) * (0.16 * near / board_rate);
            lod = max(lod, 0.42 * near);
        }
        if (relief > 0.0001) {
            auto eye = projected(basis, -ray) / max(0.30, -dot(ray, face));
            st = surface_uv(maps, scan, uv, dx, dy, det, eye * relief, lod);
        }
        // Filter height, colour and slope over the same projected area.
        // Ground and interior scans retain their own directional filtering.
        auto albedo = maps.decal_map.sample(detail_filter, st * rate, scan * 2u, level(lod));
        auto detail = maps.decal_map.sample(detail_filter, st * rate, scan * 2u + 1u, level(lod));
        a = unpack_scan(albedo, detail, info.rgb);
        auto nl = dot(face, maps.flight.sun.xyz);
        if (deep_relief(scan) && relief > 0.0001 && nl > 0. && a.height + 0.54 * nl < 0.985) {
            auto advance = projected(basis, maps.flight.sun.xyz) * depth * 0.54;
            auto block = height_at(maps, scan, st + advance, lod) - a.height - 0.54 * nl;
            occlusion = 0.74 * smoothstep(0.015, 0.19, block) * relief / depth;
        }
    }
    auto shade_var = 1. + (patina - 0.5) * wear * 0.43;
    auto scan_gain = choose(0.91, 0.53, painted || steel || id == 6u) - choose(0., 0.22 * near, planks);
    auto variation = choose(0.39, scan_gain, id >= 13u || id == 6u);
    auto tint = color * mix(float3(1.), a.tint, variation) * shade_var;
    if (id == 6u) {
        // Old lime paste is less mottled than the general rubble scan.
        // Fine aggregate stays sharp where the cement has been worn away.
        auto paste = 0.76 * micro;
        tint = mix(tint, color * shade_var, paste) * (0.971 + 0.098 * field.y);
        a.ao = mix(a.ao, 0.93, paste);
        a.slope *= 0.76;
    }
    auto metalness = metallic;
    auto rough = choose(roughness + (a.rough - 0.66) * 0.38, a.rough, id == 17u);
    // Root mats follow the contact between an exposed slab and the
    // hillside. The depth atlas also holds dry land up to eight metres.
    if (bedrock && role == OUTCROP && extent.x > 2. && face.z > 0.53 && !sample_mode &&
        (place_id(maps) == 1. || place_id(maps) == 3.) && maps.flight.water.y > 0. && p.z > 0.83 && p.z < 8.) {
        auto gap = p.z - mean_level(maps) + bed_at(maps, p.xy).x;
        if (gap < 0.51) {
            auto fibre = solid_field(maps, p * 3.47);
            auto broken = gap + 0.28 * (fibre.x - 0.5) + 0.26 * (a.height - 0.5);
            auto trap = (1. - smoothstep(0.035, 0.28, broken)) * smoothstep(0.53, 0.79, face.z);
            auto mat = trap * smoothstep(0.83, 1.56, p.z) * (1. - smoothstep(7.5, 8., p.z));
            auto dry = smoothstep(0.24, 0.86, field.y + 0.27 * (fibre.y - 0.5));
            auto earth = mix(float3(0.24, 0.30, 0.116), float3(0.461, 0.375, 0.179), dry);
            tint = mix(tint, earth * (0.62 + 0.71 * fibre.y + 0.76 * (a.height - 0.5)), mat);
            a.ao *= 1. - 0.19 * mat;
            rough = mix(rough, 0.91, mat);
            granite *= 1. + mat;
        }
    }
    if (place_id(maps) == 1. && abs(local.y) > 0.475) {
        auto tag = round(s.color.w);
        if (id == 0u && tag >= 11. && tag <= 14.) {
            tint = plate_print(maps, s, tag, float3(patina, field.y, age), footprint, color);
            rough = 0.361 + 0.24 * field.y;
        } else if (id == 2u && s.color.g > 2. * s.color.r && extent.x > 2. * extent.z) {
            auto label = float2(0.5 + choose(local.x, -local.x, local.y > 0.), 0.5 - local.z);
            auto st = (float2(66., 194.) + label * float2(156., 60.)) / 256.;
            auto lod = clamp(log2(max(1., footprint * 160. / extent.x)), 0., 4.);
            auto ink = maps.grain_maps.sample(detail_filter, st, PLATES, level(lod)).x;
            tint = mix(color, float3(0.971, 1., 0.93), ink);
        }
    }
    auto wet = 0.;
    auto damp = 0.;
    auto response = maps.flight.palette[id].zw;
    auto exposed = rain;
    auto wick = 0.;
    auto rim = (0.5 - abs(local)) * extent;
    auto edge = edge_distance(rim);
    auto abrasion = 1. - smoothstep(0., 0.023 + footprint, edge + 0.49 * footprint);
    auto bottom = max(0., (local.z + 0.5) * extent.z);
    auto sky = saturate(0.44 + 0.41 * face.z + 0.4 * (patina - 0.5)) * rain;
    auto faded = wear * age * sky;
    auto seepage = 0.;
    if (mine) {
        // Invert the fissure map's (u-v, u+2v) so both signed distances
        // follow the two displaced joints through a change in wall direction.
        auto phase = local.xy;
        auto st = float2(2. * phase.x + phase.y, phase.y - phase.x) / 3.;
        auto x = dfdx(st);
        auto y = dfdy(st);
        auto span = pixel_span(float3(x, 0.), float3(y, 0.));
        auto crack = fracture(maps, st, x, y, span, a.height - 0.5);
        auto split = dot(crack, float2(0.61, 0.21)) * (1. - smoothstep(0.008, 0.032, span));
        auto gap = abs(phase - round(phase)) * float2(1.79, 2.73);
        auto rim = min(gap.x, gap.y) + 0.041 * (a.height - 0.5);
        auto lip = 1. - smoothstep(0.012, 0.13 + footprint, rim);
        auto spar = lip * smoothstep(0.5, 0.82, field.x + 0.27 * a.height);
        auto oxide = lip * smoothstep(0.37, 0.81, field.y + 0.21 * (1. - a.height));
        tint *= 1. + float3(0.32, 0.34, 0.38) * spar - float3(0.08, 0.29, 0.41) * oxide;
        tint *= 1. - split;
        a.ao *= 1. - 0.51 * split;
        a.slope += cut_slope(0.007 * split, dx, dy);
        rough += 0.14 * split;
        seepage = 0.16 * oxide + 0.09 * lip;
    }
    if (!bark && !leaf && !is_glass && id != 2u && id != 12u) {
        tint *= 1. + (seed - 0.5) * 0.128 * wear;
    }
    if (id == 24u) {
        rough = a.rough;
        auto joint = 1. - smoothstep(0.31, 0.63, a.height);
        response = mix(response, maps.flight.palette[21].zw, joint);
        if (lane) {
            auto wheel = abs(abs(offset.y + 0.15 * (patina - 0.5)) - 0.725);
            auto traffic = (1. - smoothstep(0.077, 0.368 + footprint, wheel)) * (1. - joint);
            tint *= 1. - 0.091 * traffic;
            a.slope *= 1. - 0.21 * traffic;
            rough -= 0.155 * traffic;
        }
        if (place_id(maps) == 3. && face.z > 0.95) {
            // Water drains towards the 22 mm drop from street to gutter.
            auto gutter = abs(extent.y - 0.364) < 0.001;
            auto fall = choose(0.19, smoothstep(0.79, 1.93, abs(offset.y)), lane);
            auto catchment = choose(0.49 * fall, 0.711, gutter);
            auto run = catchment + 0.28 * field.y + 0.19 * patina + 0.126 * joint;
            auto moisture = smoothstep(0.467, 0.848, run + 0.18 * moisture_delta) * saturate(1. + moisture_delta);
            damp = moisture;
            wet = moisture * moisture * (0.269 + 0.41 * joint);
        }
    }
    if (timber || painted) {
        auto chip = 0.;
        auto pin = Fastener{};
        auto joint = 0.;
        auto wood_tone = 1.;
        if (deck) {
            // The promenade's joints and fixings are on its own joist
            // grid. Only close, open pores carry on across a board.
            chip = 0.61 * max(0., 0.5 - a.height);
        } else if (planks) {
            // Register all eight rows of fixings with the actual seams,
            // half a board from the boundary of the scanned repeat.
            auto pitch = float2(1. / 1.92, board_rate / 8.);
            auto st = uv * pitch + float2(-3.12 * seed * pitch.x, 0.5 / 8.);
            auto far = float4(0., 0., 0.68, 0.48);
            auto section = far;
            if (near > 0.) {
                section = mix(far, microstructure(maps, BOARDS, st, dx * pitch, dy * pitch), near);
            }
            auto dark = max(0., 0.48 - section.w);
            auto check = 1. - smoothstep(0.13, 0.41, section.w);
            auto stain = check * smoothstep(0.28, 0.6, section.z);
            tint *= 1. + (section.w - 0.486) * 0.87;
            tint = mix(tint, float3(0.242, 0.129, 0.078), stain * 0.52);
            a.ao *= 1. - 0.42 * dark;
            a.slope = a.slope * (0.63 - 0.46 * near) + section.xy * (0.73 - 0.54 * near);
            rough += 0.54 * (section.z - 0.68);
            chip = dark * 1.35;
            if (near > 0.) {
                // In a 2 mm cut a steep view sees the bed. A grazing view
                // sees the side of the upper board. Work in physical metres
                // so that the bevel stays sharp under magnification.
                auto v = uv.y * board_rate;
                auto slot = (v - round(v)) / board_rate;
                auto gap = 0.5 / board_rate - abs(slot);
                auto aa = 0.00006 + 0.57 * max(abs(dx.y), abs(dy.y));
                auto width = 0.00142 + 0.00161 * chip + 0.00089 * field.y;
                auto seam = 1. - smoothstep(width - aa, width + aa, gap);
                joint = seam * min(1., width / aa) * near;
                auto lip = 1. - smoothstep(width, width + 0.0026 + aa, gap);
                a.slope.y -= sign(slot) * lip * (1. - seam) * near * 0.93;
                if (joint > 0.) {
                    auto along = dot(basis.v, -ray);
                    auto wall = smoothstep(0., width * 2., 0.014 * abs(along));
                    a.slope.y = mix(a.slope.y, -sign(along) * 2.1, joint * wall);
                    a.ao *= 1. - joint * (0.81 - 0.47 * wall);
                }
                if (footprint < 0.005) {
                    pin = nail(st.x, slot, board_rate, footprint, seed, section.z);
                    a.slope += pin.slope;
                }
            }
        } else {
            // The same annual rings are visible on the cross cut and
            // along the shaft. Mip gradients include the log's curvature.
            auto st = log_frame(offset, extent, seed);
            auto u = log_frame(offset + tangent, extent, seed) - st;
            auto v = log_frame(offset + bitangent, extent, seed) - st;
            if (near > 0.) {
                auto grain = microstructure(maps, RINGS, st, u, v);
                auto end = 1. - smoothstep(0.015, 0.28, (abs(u.x) + abs(v.x)) / max(footprint, 1e-7));
                auto radial = relief_frame(face, u, v, px, py);
                auto slope = from_slope(face, radial, grain.xy) - face;
                a.slope += projected(basis, slope) * float2(0.42, -0.42) * near;
                tint *= 1. + near * (grain.w - 0.5) * (1.12 + 0.94 * end);
                rough += near * (grain.z - 0.54) * 0.37;
                chip += max(0., 0.45 - grain.w);
                wick += 0.44 * end * near;
            }
        }
        if (micro > 0.) {
            auto fibre = pores(maps, uv, dx, dy);
            auto weight = micro * choose(0.84, 0.481 + 0.44 * chip, painted);
            wood_tone = 1. + (fibre.w - 0.494) * weight;
            a.slope += fibre.xy * (0.61 * weight);
            rough += 0.42 * weight * (fibre.z - 0.53);
            // Paint breaks first over open vessels. A continuous scar
            // should still have small islands of pigment. Let the same
            // fibres decide both its outline and the lifted edge normal.
            chip += micro * (0.47 - fibre.w + 0.38 * (fibre.z - 0.56));
        }
        auto salt = choose(0., 1. - smoothstep(0.43, 3.8, p.z - mean_level(maps)), place_id(maps) == 3.);
        auto bleach = saturate(0.52 * faded + 0.165 * salt * rain);
        auto sunwood = float3(0.68, 0.627, 0.551) * mix(float3(1.), a.tint, 0.47 - 0.23 * micro);
        if (painted) {
            auto splash = 0.;
            if (siding) {
                // A red mineral distemper is more porous and scatters
                // a broader highlight than the oil paint on the trim.
                auto ochre = smoothstep(0.17, 0.38, color.r - max(color.g, color.b));
                rough += ochre * (0.092 + 0.079 * age);
                auto run = weather_noise(maps, float2(dot(p.xy, float2(4.63, 5.17)), p.z * 0.442));
                splash = (1. - smoothstep(0., 0.14 + 0.43 * run, bottom)) * (0.47 + 0.53 * run);
                auto stain = (splash + 0.38 * smoothstep(0.68, 0.92, run)) * rain;
                tint *= 1. - stain * float3(0.27, 0.22, 0.32);
                rough += 0.09 * stain;
            }
            auto damage =
                0.56 * (1. - a.ao) + 0.41 * (1. - a.tint.b) + chip + 0.39 * abrasion + 0.31 * splash;
            auto exposure = damage + age * wear * 0.57 + 0.16 * field.y + 0.23 * pin.oxide;
            auto lost = smoothstep(0.67, 1.08, exposure);
            auto wood = mix(float3(0.572, 0.418, 0.29) * a.tint, sunwood, bleach);
            // The film is thinner than a millimetre. Keep the line of
            // pale lifted pigment on the painted side of the recess.
            auto peel = micro * 4. * lost * (1. - lost);
            a.slope *= 1. + 1.47 * peel;
            a.ao *= 1. - 0.16 * micro * lost;
            tint = mix(tint + (bleach + peel) * float3(0.125, 0.095, 0.072), wood, lost);
            rough = mix(rough, 0.83, lost);
            response = mix(response, maps.flight.palette[13].zw, lost);
        } else {
            tint = mix(tint, sunwood, bleach);
            rough -= 0.075 * abrasion;
        }
        // Open vessels and end grain wick first. Leave the nail heads sealed.
        wick += 0.51 * chip + 0.43 * joint + 0.72 * (1. - wood_tone);
        response = mix(response, maps.flight.palette[10].zw, pin.head);
        tint *= wood_tone * (1. - 0.465 * joint);
        if (planks) {
            auto head = mix(float3(0.45, 0.469, 0.487), float3(0.271, 0.151, 0.087), age);
            tint = mix(tint, head, pin.head) * (1. - 0.396 * pin.oxide);
            rough = mix(rough, 0.32 + 0.33 * age, pin.head);
            metalness = mix(metalness, 1. - 0.72 * age, pin.head);
        }
    }
    if (id == 19u) {
        auto fired = smoothstep(0.24, 0.84, 0.71 * patina + 0.29 * a.tint.r);
        tint *= mix(float3(0.85, 0.88, 0.97), float3(1.14, 1.21, 1.02), fired);
        tint *= 0.79 + 0.21 * a.ao;
    }
    if (steel || sheet) {
        // Runoff starts at the welds and their fixing holes. A dry
        // rolled seam remains a shallow ridge even under a canopy.
        auto span_m = min(span.x, span.y);
        auto plate = sheet || container || span_m > 0.29;
        auto streak = 0.;
        auto bright = 0.;
        auto fixing = Fastener{};
        if (plate && footprint < 0.064) {
            auto pitch = choose(float2(0.68, 0.88), float2(0.96, 0.26), role == ROOF_SHEET);
            auto seam = microstructure(maps, FLASHING, uv * pitch, dx * pitch, dy * pitch);
            auto weight = 1. - smoothstep(0.019, 0.064, footprint);
            streak = smoothstep(0.14, 0.88, seam.w) * weight;
            bright = (1. - smoothstep(0.19, 0.35, seam.z)) * weight;
            a.slope += seam.xy * (0.77 * weight);
            if (footprint < 0.009) {
                fixing = bolt(uv * pitch, pitch, footprint);
            }
        }
        auto scuff = abrasion;
        auto leak = 0.;
        if (container) {
            // Door bars on the +X end of the 40-foot box and the 37
            // pressed folds on the long sides (engine/art/container.blood).
            auto door = smoothstep(0.462, 0.49, local.x);
            auto bar = abs(abs(abs(offset.y) - 0.556) - 0.276);
            auto lock = door * (1. - smoothstep(0.022, 0.11, bar));
            auto proud = smoothstep(0.467, 0.492, abs(local.y));
            auto rail = 1. - smoothstep(0.02, 0.23, rim.z);
            auto impact = 1. - smoothstep(0.08, 0.64, bottom);
            scuff = max(scuff, saturate((0.18 + rail * 0.56 + impact * 0.35) * proud + 0.62 * lock));
            leak = rain * max(lock, rail * 0.37);
        }
        auto run = streak * (0.38 + rain * 0.62);
        if (steel) {
            // Primer, cold steel and insulating iron oxide have different
            // roughness and conductivity. Paint itself is a dielectric.
            auto scale_rust = smoothstep(0.081, 0.57, a.tint.r - a.tint.b);
            auto scratch =
                0.59 * (1. - a.ao) + 0.35 * (1. - a.tint.b) + 0.18 * (1. - a.height) + 0.35 * cavity;
            // Paint survives on the broad face longer than on the
            // folded ribs, lower rails and handled locks. Keep the
            // primer visible on newer boxes before oxide takes over.
            auto intact = choose(0., (0.27 + 0.49 * (1. - age)) * (1. - scuff), container);
            auto breakage = scratch + 0.48 * scuff + 0.28 * scale_rust + 0.22 * field.y + 0.32 * run - intact;
            // Most buried steel keeps its enamel. Rust collects along wet
            // seams and the bottom edge before it reaches the broad faces.
            if (place_id(maps) == 5.) {
                auto dry = smoothstep(0.06, 0.72, bottom) * (1. - 0.63 * scuff);
                breakage -= 0.06 + dry * (0.12 + 0.14 * patina);
            }
            auto flakes = 0.;
            auto score = 0.;
            if (micro > 0.) {
                // Mill scale lifts the edge of a chip. Keep the primer
                // distinct from both the remaining paint and the rust.
                auto oxide = crystals(maps, uv, dx, dy);
                flakes = micro * (oxide.w - 0.5);
                // Broken mill scale scatters more than the rolled base.
                // Thin tool scores cut through the paint before rusting.
                auto k = (seed - 0.5) * 0.084;
                auto scratch_axis = float2x2(3.9, 9.3 * k, 0., 9.3);
                auto cut = scratch_axis * uv + float2(0., 0.008 * flakes);
                auto scratch = microstructure(maps, 1u, cut, scratch_axis * dx, scratch_axis * dy);
                // Scores catch on the exposed folds first. Break up long
                // passes where intact enamel covers the rolled steel.
                auto nick = saturate(0.125 + 0.68 * scuff + 0.31 * scale_rust - 0.47 * flakes);
                score = micro * smoothstep(0.116, 0.271, 0.5 - scratch.w) * nick;
                a.slope *= 1. - 0.65 * micro;
                a.slope += oxide.xy * micro * (0.66 + 0.76 * scale_rust) + scratch.xy * (0.43 * micro * nick);
                rough += micro * (0.47 * (oxide.z - 0.67) + 0.23 * (scratch.z - 0.5) * nick);
            }
            auto loss = smoothstep(0.69, 1.03, breakage + age * wear * 0.44 + flakes * 0.47 + score * 0.43);
            auto through = smoothstep(0.33, 0.96, loss);
            auto rust = saturate((0.69 * scale_rust + 0.52 * rain + 0.24 * leak - 0.36 * scuff) * through +
                                 run * 0.86);
            auto iron = mix(float3(0.31, 0.326, 0.319), float3(0.614, 0.617, 0.598), scuff);
            // Red hydrated oxide survives around a chip. Older crust
            // darkens towards the pitted centre of exposed metal.
            auto bloom =
                saturate(0.213 + 0.86 * patina + 1.04 * flakes + 0.28 * field.y - 0.59 * rust * loss);
            auto oxide = mix(float3(0.168, 0.103, 0.076), float3(0.536, 0.321, 0.165), bloom);
            auto primer = float3(0.53, 0.415, 0.326);
            auto coated = mix(tint, color * (0.964 + 0.07 * patina), saturate(intact * 1.72));
            auto paint_color =
                coated * (1. - 0.14 * leak) + faded * (1. - cavity) * float3(0.106, 0.105, 0.091);
            tint = mix(paint_color, mix(primer, iron, through), loss);
            tint = mix(tint, oxide * clamp(a.tint, float3(0.76), float3(1.15)), rust);
            tint *= 1. + (0.29 + 0.39 * rust) * flakes - 0.23 * score;
            // Chalking leaves the broad panels matte. Polishing at a
            // lock or a folded lip also tightens the reflection lobe.
            auto enamel = max(rough, mix(0.64 + 0.082 * age, 0.41, scuff));
            rough = mix(enamel + 0.13 * loss, 0.314, through);
            rough = mix(rough, 0.879, rust);
            metalness = metallic * max(bright, through) * (1. - rust);
            response = mix(response, float2(0.82, 0.42), rust);
            wick += 0.29 * run + 0.34 * leak;
            a.slope *= 0.71;
            if (micro > 0.) {
                // A lifted perimeter around the thinner, scored centre.
                auto rim = 4. * loss * (1. - loss);
                auto recess = 0.00029 * through + 0.00011 * score - 0.00016 * rim;
                a.slope += cut_slope(recess, dx, dy) * micro;
                a.ao *= 1. - 0.21 * micro * (through + 0.61 * rim);
            }
        } else {
            auto dirt = saturate(run + 0.38 * (1. - patina) * age + 0.24 * scuff);
            tint *= 1. - 0.24 * dirt;
            tint += faded * float3(0.15, 0.144, 0.114);
            tint = mix(tint, float3(0.414, 0.209, 0.084), 0.73 * run);
            rough += 0.25 * dirt;
            metalness *= 1. - 0.83 * run;
        }
        if (fixing.head + fixing.oxide > 0.) {
            auto corrosion = age * (0.42 + 0.48 * rain);
            auto zinc = mix(float3(0.557, 0.569, 0.58), float3(0.304, 0.207, 0.137), corrosion);
            tint = mix(tint, zinc * (0.81 + 0.42 * a.height), fixing.head) * (1. - 0.29 * fixing.oxide);
            rough = mix(rough, 0.31 + corrosion * 0.46, fixing.head);
            metalness = mix(metalness, 0.91 - 0.81 * corrosion, fixing.head);
            a.slope = a.slope * (1. - 0.79 * fixing.head) + fixing.slope;
        }
    }
    if (machine && (steel || sheet || id == 3u || id == 4u || id == 5u)) {
        auto polish = max(abrasion, saturate(0.35 * curvature + 0.33 * face.z)) * (1. - cavity);
        auto recess = saturate(1. - a.ao + 0.27 * (1. - a.height) + 0.59 * cavity);
        auto grease = smoothstep(0.31, 0.71, recess + 0.24 * patina) * (1. - polish);
        // Rolled edges expose fresh steel. A thin oil film on darkened
        // steel still reflects the surrounding workshop in the recess.
        auto iron = float3(0.69, 0.713, 0.731);
        auto bare = choose(0., 0.24 * (1. - cavity), id == 3u || id == 5u);
        tint = mix(tint, iron, 0.46 * polish + bare);
        tint = mix(tint, float3(0.137, 0.111, 0.089), 0.71 * grease);
        rough = mix(rough, 0.283, max(grease, polish));
        metalness = max(metalness, polish * 0.85) * (1. - grease);
    }
    if (plated) {
        // Copper, brass and zinc fittings share the older building trim
        // swatch. Patina and green enamel interrupt conductivity.
        auto patina_mask = smoothstep(0.047, 0.213, color.g - color.r + 0.12 * (field.y - 0.5));
        metalness = 0.83 * (1. - patina_mask);
        rough = 0.391 + 0.44 * (a.rough - 0.49) + 0.29 * patina_mask - 0.13 * abrasion;
        tint *= 1. + (a.tint - 1.) * 0.38;
    }
    if (canvas) {
        rough = 0.83 + 0.16 * (a.rough - 0.7);
        tint = mix(tint, float3(0.84, 0.762, 0.655), 0.26 * faded);
    } else if (vinyl) {
        rough = a.rough - 0.16 * abrasion;
        tint *= 1. + abrasion * 0.17;
    } else if (id == 7u) {
        // Dust embedded in rubber. Clean tread ridges are smoother.
        auto grit = (1. - a.height) * (0.33 + patina * 0.37);
        tint += grit * float3(0.105, 0.092, 0.066);
        rough = 0.72 + 0.12 * grit - 0.19 * abrasion;
    }
    if (id == 14u) {
        auto grout = smoothstep(0.22, 0.49, a.tint.b - a.tint.r + 0.43 * (1. - a.ao));
        tint = mix(tint, float3(0.61, 0.56, 0.51) * a.tint, grout * 0.79);
    }
    if (id == 6u || id == 16u) {
        // The large aggregate belongs to a solid volume. Varying the
        // section through a cut exposes the same stones on adjoining faces.
        auto mineral = id == 6u;
        if (near > 0.) {
            // Coarser road stone, smaller aggregate in a 14 mm mix.
            // Cement buries most of each chip, leaving a broken rim.
            // Rotate the small aggregate away from the underlying scan.
            // One filtered lookup for either material, also on wet decks.
            auto r = float2x2(0.8, 0.6, -0.6, 0.8);
            auto rate = choose(2.42, 3.31, id == 6u);
            auto layer = choose(15, 16, id == 6u);
            auto texels = float(uint2(maps.grain_maps.get_width(), maps.grain_maps.get_height()).x) /
                          float(uint2(maps.decal_map.get_width(), maps.decal_map.get_height()).x);
            // The very fine stones on asphalt can cross a pixel in one roll.
            // Water bridges the fine grains. Widen their footprint as the
            // film fills in, keeping the coarser fracture map independent.
            auto shine = saturate(moisture_delta) * rain;
            auto width = choose(1., 1.4 + 1.55 * shine, id == 16u);
            auto area_scale = rate * texels * width;
            auto lod = 0.5 * log2(max(1., area * area_scale * area_scale));
            auto grain_uv = choose(uv, painted_surface(p, face) * scale, id == 16u);
            auto stones = ground_detail(
                maps.grain_maps.sample(detail_filter, r * grain_uv * rate, layer, level(lod)));
            // OpenGL slopes have inverted V on both sides of the rotation.
            auto grit = float4(r * stones.xy, stones.z, stones.w + 0.5);
            auto clast = grit.w - 0.496;
            // The broad normal of the scan becomes the substrate as its
            // individual pores leave the resolving range of the source.
            a.slope *= 1. - micro * 0.63;
            a.slope += grit.xy * (near * choose(0.77, 0.43, mineral));
            tint *= 1. + near * choose(0.94, 0.63, mineral) * clast;
            if (id == 6u) {
                auto stone = smoothstep(0.042, 0.21, clast) * micro;
                tint += float3(0.049, 0.044, 0.041) * stone;
            }
            if (id == 16u) {
                auto stone = smoothstep(0.18, 0.39, clast) * micro;
                tint += float3(0.095, 0.089, 0.083) * stone;
            }
            rough += near * 0.28 * (grit.z - 0.73);
            if (mineral && !deck) {
                auto fleck = solid_field(maps, p * 27.3);
                auto grain = smoothstep(0.53, 0.85, fleck.x + 0.32 * clast);
                auto pit = 1. - smoothstep(0.08, 0.31, fleck.y + 0.24 * a.height);
                auto weight = near * (1. - smoothstep(0.009, 0.027, footprint));
                tint *= 1. + (0.17 * grain - 0.44 * pit - 0.045) * weight;
            }
        }
        rough = max(rough, 0.763 + 0.127 * (patina - 0.5));
        if (micro > 0.) {
            auto gravel = crystals(maps, uv, dx, dy);
            auto fleck = gravel.w - 0.5;
            auto binder = choose(1., 0.53 + 0.47 * smoothstep(0.22, 0.82, a.height), id == 6u);
            auto gain = micro * binder;
            tint *= 1. + gain * fleck * 0.97;
            a.slope += gravel.xy * (gain * choose(0.81, 0.53, mineral));
            rough += 0.41 * gain * (gravel.z - 0.67);
            auto scale_cut = choose(0.624, 0.96, id == 6u);
            auto crack =
                fracture(maps, uv * scale_cut, dx * scale_cut, dy * scale_cut, footprint * scale_cut, fleck);
            auto bare = choose(0.57, 1., id == 6u);
            auto depth = micro * bare * dot(crack, float2(0.62, 0.155));
            tint *= 1. - depth;
            a.ao *= 1. - 0.49 * depth;
            a.slope += cut_slope(0.00146 * depth, dx, dy) * micro;
            rough += 0.177 * depth;
        }
        if (id == 6u && face.z < 0.7) {
            auto run = weather_noise(maps, float2(dot(p.xy, float2(3.12, 3.55)), p.z * 0.46));
            auto leach = smoothstep(0.56, 0.97, run + 0.28 * (1. - a.ao));
            auto fault = max(0., 0.66 - a.height - 0.31 * a.ao);
            auto spall = saturate(0.64 * abrasion + fault + 0.22 * field.y);
            tint += float3(0.143, 0.136, 0.114) * (rain * leach);
            tint *= 1. - 0.37 * spall * age;
            if (place_id(maps) == 1. && max(extent.x, extent.y) > 2. && extent.z >= 1.55) {
                auto st = painted_surface(p, face);
                auto pitch = float2(2.42, 0.93);
                auto joints = abs(fract((st - float2(0.24, 0.11)) / pitch + 0.5) - 0.5) * pitch;
                auto seam = 1. - smoothstep(0., 0.009 + footprint, min(joints.x, joints.y));
                auto tie = length(joints - float2(0.385, 0.213));
                auto hole = 1. - smoothstep(0.009, 0.023 + footprint, tie);
                auto fade = saturate(float2(0.014, 0.025) / max(0.001, footprint));
                tint *= 1. - 0.19 * seam * fade.x - 0.64 * hole * fade.y;
            }
            rough += 0.12 * spall;
        }
        if (face.z > 0.93 && id == 6u && min(extent.x, extent.y) > 5.) {
            auto size = float2(6.14, 4.52);
            auto joint = (fract((p.xy + float2(0.71, 0.83)) / size + 0.5) - 0.5) * size;
            auto width = 0.005 + 0.012 * (1. - a.height);
            auto aa = max(footprint, 0.002);
            auto channel =
                (1. - smoothstep(float2(width - aa), float2(width + aa), abs(joint))) * min(1., width / aa);
            // Porous edges retain a wider stain than the expansion gap.
            auto margin = min(abs(joint.x), abs(joint.y));
            auto stain = 1. - smoothstep(0., 0.046 + 0.15 * patina, margin + 0.5 * aa);
            tint *= 1. - 0.43 * max(channel.x, channel.y) - stain * wear * float3(0.17, 0.20, 0.24);
            rough += 0.08 * stain * wear;
            a.slope -= sign(joint) * channel * 0.51;
        }
        // The kart track is laid in overlapping runs along local X. The
        // worn line follows the bend, with loose stone at the margins.
        if (id == 16u && place_id(maps) == 2. && face.z > 0.93) {
            auto track = abs(offset.y + 0.67 * (patina - 0.5));
            auto rub = 1. - smoothstep(0.13, 0.64 + footprint, abs(track - 0.68));
            auto weight = rub * wear * (0.52 + 0.73 * patina) * (1. - smoothstep(0.09, 0.43, footprint));
            a.slope *= 1. - 0.38 * weight;
            tint *= 1. - 0.21 * weight;
            rough -= 0.16 * weight;
        }
    }
    if (passage) {
        // Moisture seeps through the gallery joints. The repaired patch
        // below the western lights has a low lip and drains last.
        auto hollow = abs(p.xy + float2(12., 0.)) / float2(3.5, 2.1);
        auto lip = max(hollow.x, hollow.y) + 0.31 * hollow.x * hollow.y;
        auto low = 1. - smoothstep(0.28, 1.26, lip + 0.53 * (field.y - 0.5) + 0.26 * (a.height - 0.5));
        auto basin = dot(field, float2(0.54, 0.28)) + 0.18 * (1. - a.height);
        // Rust carried by seepage collects around the eight iron drain grilles.
        auto drain = abs(abs(abs(p.x) - 19.) - 12.);
        auto lip_distance = length(max(float2(drain, abs(abs(p.y) - 2.79)) - float2(0.905, 0.265), float2(0.)));
        auto stain = 1. - smoothstep(0.04, 0.36 + 0.62 * patina, lip_distance + 0.19 * (a.height - 0.5));
        tint *= 1. - float3(0.22, 0.44, 0.56) * stain;
        auto level = max(basin, 0.38 + 0.36 * low + 0.10 * (0.5 - a.height)) + 0.118 * moisture_delta + 0.11 * stain;
        wet = smoothstep(0.58, 0.644, level);
        damp = 0.16 + 0.84 * smoothstep(0.36, 0.59, level);
    } else if (place_id(maps) == 5. && (id == 17u || id == 6u)) {
        auto seep = 0.36 * patina + 0.43 * field.y + 0.21 * (1. - a.height) + seepage;
        auto foot = 1. - smoothstep(0.08, 1.57, p.z);
        damp = smoothstep(0.36, 0.86, seep + 0.12 * moisture_delta + 0.17 * foot);
        wet = damp * damp * 0.36;
    } else if (puddles) {
        // The rotor jet lifts dust. Drainage still sets the extent of the puddle.
        auto yard = float4(rain, 0., 0., 0.);
        auto polish = 0.;
        auto stain = 0.;
        if (place_id(maps) == 1.) {
            if (!sample_mode && abs(p.z - 7.) < 0.17) {
                auto apron = apron_field(maps, p.xy);
                auto support = saturate(1.94 * apron.g);
                auto foot = 1. - smoothstep(0.177, 0.274 + 0.119 * support, apron.r);
                apron_access = (1. - 0.76 * apron.g) * (1. - foot * (0.21 + 0.37 * support));
                auto rail = abs(abs(p.y - 20.) - 5.);
                auto rust = (1. - smoothstep(0.08, 0.49 + 0.44 * patina, rail)) *
                            (1. - smoothstep(66., 68., abs(p.x - 8.)));
                auto edge = 1. - smoothstep(0.2, 0.69, apron.r);
                stain = saturate(0.53 * edge * (0.43 + 0.57 * support) + rust + 0.14 * apron.g) * (0.41 + patina);
                auto rubber = apron.b * saturate(0.4 + 0.78 * patina + 0.53 * (a.height - 0.5));
                polish = 0.38 * apron.a + 0.64 * rubber;
                tint *= (1. - 0.37 * rubber) * (1. - stain * float3(0.169, 0.298, 0.38));
                a.slope *= 1. - 0.4 * polish;
            }
            yard = traffic(maps, p.xy, float4(1., 0., 0., 0.));
        }
        auto track = smoothstep(0.1, 0.89, yard.y + 0.27 * (a.height - 0.5));
        auto repair = smoothstep(0.26, 0.69, yard.z + 0.38 * (a.height - 0.5));
        auto oil = smoothstep(0.13, 0.63, yard.w + 0.24 * (field.y - 0.5));
        auto path = track * (1. - 0.42 * repair);
        tint *= 1. - 0.21 * path - 0.19 * repair;
        tint = mix(tint, tint * float3(0.29, 0.263, 0.211), oil);
        a.slope *= 1. - 0.39 * repair - 0.31 * path;
        // A roof excludes direct rain, but runoff still reaches the
        // deeper basins along the rails. Oil alone never forms a mirror.
        // Tyres compact the aggregate and fresh patches shed water.
        auto basin = dot(field, float2(0.49, 0.31));
        auto supply = mix(yard.x, 1., smoothstep(0.52, 0.61, basin)) * saturate(1. + moisture_delta);
        // A broad film precedes ponding. Retain the original low-water
        // drawdown, but let only the deeper basins overflow after rain.
        auto raise = min(0.175 * moisture_delta, 0.081 * moisture_delta);
        auto pool = basin + 0.2 * (1. - a.height) + 0.062 * track - 0.084 * repair + raise;
        exposed = yard.x * smoothstep(0.14, 0.46, apron_access);
        wick += 0.18 * track - 0.21 * repair + 0.15 * stain;
        pool += 0.049 * stain - 0.068 * polish;
        wet = smoothstep(0.606, 0.704, pool) * supply * smoothstep(0.16, 0.54, apron_access);
        damp = max(smoothstep(0.48, 0.64, pool), 0.7 * moisture_delta) * supply;
        rough = mix(rough - 0.14 * polish - 0.17 * path - 0.128 * repair, 0.244, oil);
    } else if (exposure == SHORE && maps.flight.water.y > 0. && abs(p.z - mean_level(maps)) < 0.8 &&
               !sample_mode) {
        auto porous = choose(0.52, 0.94, painted || id == 13u || id == 6u);
        auto film = film_at(maps, p, choose(porous, 0.16, metallic > 0.4), patina - a.height * 0.19);
        wet = max(wet, film.x);
        damp = max(damp, film.y);
        // Capillary staining follows individual planks and the grain of
        // the jetty piles. Gloss follows the shorter-lived wet front.
        if (id == 13u && place_id(maps) == 3. && p.z < mean_level(maps) + 0.4) {
            auto streak = weather_noise(maps, p.xy * 15.3 + float2(2.84, -1.23) * p.z);
            auto band = 0.107 + 0.12 * streak + 0.09 * (a.height - 0.44) + 0.05 * (patina - 0.5);
            auto exposure_height = p.z - mean_level(maps) - 0.028 * wet;
            auto stain = 1. - smoothstep(band - 0.046, band + 0.042, exposure_height);
            tint *= mix(float3(1.), float3(0.674, 0.758, 0.604) + 0.21 * (streak - 0.5), stain);
            damp = max(damp, stain * 0.83);
        }
        auto z = p.z - mean_level(maps) + 0.13 * (a.height - 0.5) + 0.17 * (field.y - 0.5);
        auto sea = place_id(maps) == 1. || place_id(maps) == 3.;
        auto algae = (1. - smoothstep(0.083, 0.34, z)) * smoothstep(0.17, 0.75, patina + 0.23 * (1. - a.ao));
        auto salt = choose(0., 1. - smoothstep(0.018, 0.137, abs(z - 0.32)), sea && !bedrock);
        tint = mix(tint, float3(0.184, 0.242, 0.119) * a.tint, algae * 0.84);
        tint += float3(0.239, 0.226, 0.183) * salt * (1. - 0.83 * wet) * porous;
        metalness *= 1. - algae;
        rough += 0.15 * salt;
    }
    // Do not feed the tide, gallery seepage or a standing pool back
    // into the rain sampler. They have their own contact and drainage.
    auto coating = float2(0.);
    if (moisture_delta > 0. && !sample_mode && place_id(maps) > 0. && place_id(maps) < 4. &&
        !is_glass && id != 2u && id != 12u) {
        auto up = saturate(face.z);
        auto wall = 1. - abs(face.z);
        auto catchment = up + wall * 0.34;
        auto shadow = choose(exposed, 1., bark);
        auto dose = moisture_delta * shadow * catchment;
        auto hollow = saturate(0.78 - 0.68 * a.height + 0.31 * (field.y - 0.5) + 0.25 * (1. - a.ao) + wick);
        if (!deck && wall > 0.24 && near > 0. && dose > 0.) {
            // Downward streaks follow the same vertical on either side
            // of a corner. Vary their width as the film drains.
            auto column = dot(p.xy, float2(8.43, 9.91)) + 0.41 * patina;
            auto run = weather_noise(maps, float2(column, p.z * 0.72));
            dose *= 1. + smoothstep(0.24, 1., wall) * near * (1.43 * smoothstep(0.46, 0.85, run) - 0.34);
        }
        coating = water_load(response, dose, hollow);
        coating.x *= 1. - metalness;
        coating.y *= 1. - wet;
        // Once a pixel spans a paving joint, the broken meniscus
        // reflects a smaller part of the directional highlight.
        if (id == 24u) coating.y *= 1. - 0.39 * smoothstep(0.002, 0.023, footprint);
        auto beads = micro * (1. - smoothstep(0.11, 0.47, response.x));
        if (beads > 0. && dose > 0. && (painted || conductor || (id < 11u && id != 6u))) {
            auto up = float2(basis.u.z, basis.v.z);
            up *= rsqrt(max(1., dot(up, up)));
            auto bead = bead_cap(uv, up, seed, dose, footprint);
            a.slope += bead.xy * (beads * 1.09);
            coating.y = mix(coating.y, 1. - wet, beads * bead.z);
        }
    }
    if (!sample_mode && place_id(maps) == 5. && moisture_delta > 0. && (id == 17u || id == 6u)) {
        // Underground the water source is a wet joint or a low point.
        // Leave the tunnel lights and suspended fittings dry.
        coating = water_load(response, moisture_delta * damp, saturate(1. - a.height + seepage));
        coating.y *= 1. - wet;
    }
    if (edit && (painted || steel)) {
        rough = roughness + (a.rough - 0.66) * 0.38;
        metalness = metallic;
    }
    if (is_glass && near > 0. && !sample_mode) {
        auto reach = 1. - smoothstep(0.0015, 0.009, footprint);
        if (reach > 0.) {
            rough += 0.36 * handling(maps, uv, dx, dy, seed) * reach;
        }
    }
    auto bump = choose(0.88, 1.22, organic || id == 6u || id == 16u || bark) * strength * (1. - 0.98 * wet);
    // Capillarity levels the film across the small voids between road
    // stones. Keep their colour and cracks sharp while filtering the
    // much steeper normal fluctuations that break up a moving highlight.
    auto bridge = choose(0.39, 0.91, id == 16u || id == 6u || id == 24u);
    auto detail_n = from_slope(face, basis, a.slope * (bump * (1. - bridge * coating.y)));
    if (bedrock) {
        auto tangent = granite - face * dot(granite, face);
        detail_n = normalize(detail_n + tangent * bump * (1. - 0.31 * micro));
    }
    // Normals facing away from the pilot should not become pinpricks of
    // sky. Fade perturbations close to the geometric horizon.
    auto g = smoothstep(0., 0.35, -dot(face, ray));
    auto n = normalize(mix(face, detail_n, 0.24 + 0.76 * g));
    rough = clamp(mix(rough - 0.14 * damp, 0.096, wet) + 0.24 * curvature, 0.078, 0.98);
    auto variance = distant * smoothstep(0.405, 0.596, rough) * (1. - saturate(metalness * 8.));
    rough += max(0., 0.74 - rough) * variance;
    if (place_id(maps) == 5. && (steel || id == 4u)) {
        auto gray = dot(tint, float3(0.26, 0.63, 0.11));
        tint = mix(tint, float3(gray), choose(0.14, 0.20, steel));
    }
    auto dry = pigment(clamp(tint, float3(0.), float3(1.)));
    auto base = dry * (1. - damp * 0.27) * (1. - wet * 0.24);
    if (coating.x > 0.) base = min(base, wetted_albedo(dry, coating.x));
    auto gi = float3(0.48, 0.56, 0.70) + 0.23 * face.z;
    auto access = 1.;
    if (!sample_mode) {
        auto contact = min(foot_light(maps, p, face), float3(apron_access));
        // At a tilted face the ground fills (1 - cos(theta)) / 2 of the
        // diffuse hemisphere. Limit that occlusion to a patch of bank under
        // the stone, even beyond the central contact atlas.
        if (bedrock && role == OUTCROP && maps.flight.water.y > 0. &&
            extent.x < 2.4 && face.z < 0.76 && abs(p.z - mean_level(maps)) < 7.9) {
            auto bed = bed_at(maps, p.xy);
            auto up = normalize(float3(bed.yz, 1.));
            auto height = max(0., p.z - mean_level(maps) + bed.x) * up.z;
            auto radius = max(0.055, 0.41 * extent.z);
            auto disk = radius * radius / (height * height + radius * radius);
            auto hidden = 0.5 * (1. - dot(face, up)) * disk * (1. - smoothstep(0.31, 0.76, face.z));
            contact = min(contact, float3(1. - 0.91 * hidden));
        }
        access = contact.g;
        gi = surface_bounce(maps, s, face, n, deck) * contact;
    }
    gi *= (0.24 + 0.76 * a.ao) * clamp(1. + 0.26 * (a.height - 0.5), 0.81, 1.11);
    // Narrow members can straddle two dark volume cells while still
    // receiving fill from the floor. Bound that second bounce by the SH
    // irradiance and modulate it by cavity visibility.
    auto ceiling = 0.36 * maps.flight.ambient.rgb *
                   float3(maps.flight.skylight[0].x, maps.flight.skylight[1].x, maps.flight.skylight[2].x);
    auto fill = ceiling * (0.78 - 0.26 * face.z) * a.ao;
    if (bark) {
        // Light returned from the leaves above reaches the outer ridges
        // of a shaded trunk, with much less fill inside bark fissures.
        fill += maps.flight.ambient.rgb * float3(0.081, 0.097, 0.065) * a.height * a.ao;
    }
    if (exposure == SHORE) {
        // Open water returns cool diffuse light beneath the pier. The
        // contribution vanishes with height and on upward-facing boards.
        auto lift = 1. - smoothstep(0.16, 1.97, p.z - mean_level(maps));
        fill += ceiling * float3(0.38, 0.92, 1.18) * lift * (1. - face.z);
    }
    // Reflected skylight cannot bypass a contact at the base of a prop.
    gi += max(fill * access - gi, float3(0.)) * 0.74;
    // Test the final relief normal. Translucent finishes and the shadow
    // inspector still need visibility on the side facing away from the sun.
    // A steep chip cannot see through the back of its own panel. Fade
    // along the geometric terminator before the perturbed slope turns
    // towards the light. Thin leaves and glass transmit from either side.
    auto transmit = leaf || cloth || (id == 23u && !turf) || is_glass || choices(maps).y == 5u;
    auto sun = choose(smoothstep(-0.02, 0.12, dot(face, maps.flight.sun.xyz)), 1., transmit);
    if (place_id(maps) == 5.) sun = 0.;
    if (!sample_mode && sun > 0. && (transmit || dot(n, maps.flight.sun.xyz) > 0.)) {
        if (deck) {
            sun *= deck_shadow(maps, p);
        } else if (cloth) {
            auto side = choose(-face, face, dot(face, maps.flight.sun.xyz) > 0.);
            sun *= surface_shadow(maps, p + side * 0.023, side);
        } else {
            sun *= surface_shadow(maps, p, face);
        }
    }
    if (sun > 0.02) {
        sun *= 1. - occlusion;
    }
    if (!sample_mode) {
        gi += electric(maps, p + face * 0.16);
        if (place_id(maps) == 5.) gi += tunnel_light(maps, p, n) * access * (0.25 + 0.75 * a.ao);
    }
    if (choices(maps).y != 0u && choices(maps).y != 7u) {
        return inspect_surface(maps, p, base, n, surface_roughness(rough, coating.y), gi, sun, reduced_profile(s));
    }
    auto lit = float3(0.);
    if (cloth) {
        auto cosine = dot(n, maps.flight.sun.xyz);
        auto back = saturate(-cosine) * (0.24 + 0.22 * saturate(dot(ray, maps.flight.sun.xyz)));
        auto wrap = saturate(0.84 * cosine + 0.16);
        auto fuzz = 1. - saturate(-dot(ray, n));
        lit = base * (gi + maps.flight.key.rgb * (sun * (1.61 * wrap + back))) + 0.112 * fuzz * fuzz * gi;
    } else if (leaf || (id == 23u && !turf)) {
        auto light = dot(n, maps.flight.sun.xyz);
        auto transmission = saturate(-dot(ray, maps.flight.sun.xyz));
        auto wrap = saturate(light * 0.68 + 0.39);
        auto through =
            0.72 * (1. - transmission) * (1. - transmission) * (1. - transmission) * saturate(-light) + 0.12;
        lit = base * (gi + maps.flight.key.rgb * (sun * (1.71 * wrap + through)));
        if (coating.y > 0.) lit = leaf_sheen(maps, lit, n, -ray, sun, coating.y);
    } else if (is_glass) {
        auto f = fresnel(dot(-ray, n), float3(0.045));
        auto outward = reflect(ray, n);
        auto reflection = radiance(maps, p, outward, rough);
        if (choices(maps).z != 0u) {
            // The broad probe sees the opaque frame. Return skylight lost
            // to self-occlusion on thin glazing, weighted by local exposure.
            auto sky = fogged_sky(maps, maps.dome.sample(linear_filter, outward, level(rough * 3.)).rgb, outward, p.z);
            auto open = smoothstep(0.06, 0.42, gi.b + 0.21 * sun);
            auto coverage = smoothstep(-0.34, 0.23, outward.z) * open;
            reflection = mix(reflection, sky, 0.63 * coverage);
            reflection = airframe_reflection(maps, p, outward, rough, reflection);
        }
        auto interior = base * (gi + 0.068) * 1.31;
        auto front = f + 0.236 * (1. - f);
        lit = mix(interior, reflection, front) + base * gi * 0.36;
    } else {
        // A pool has one air interface. Apply its reflection only once.
        auto direct = maps.flight.key.rgb * (sun * 1.72 * saturate(dot(n, maps.flight.sun.xyz)));
        if (puddles && wet >= 0.985) {
            lit = base * (gi + direct);
        } else {
            lit = shade_layer(maps, p, n, -ray, base, rough, metalness, 0., 0., gi, sun,
                              access * (0.24 + 0.76 * a.ao), id == 3u || id == 5u || id == 10u, coating.y);
        }
    }
    if (puddles && wet > 0.001 && !sample_mode) {
        auto outward = reflect(ray, n);
        auto mirror = lit;
        if (passage) {
            if (choices(maps).z != 0u) mirror = tunnel_mirror(maps, p, outward, rough, footprint);
        } else {
            mirror = planar_light(maps, p, outward, true, 4.7);
        }
        auto film = fresnel(dot(-ray, n), float3(0.0204));
        lit = mix(lit, mirror * access, film * wet);
    }
    if (id == 12u || id == 2u) {
        lit += base * (1.72 * lamp_output(maps, p));
    }
    if (sample_mode) {
        return output_light(lit);
    }
    if (exposure == SHORE || exposure == CAUSTICS) {
        lit += base * reflected_web(maps, p, face, px, py, d);
    }
    return output_light(mist(maps, lit, ray, d, s.clip.xy));
}

// These entry points keep the finish constant without forking shading or
// giving up the inspector's live tint, wear and lighting edits.
inline float4 fixed_finish(thread const Maps &maps, Surface s, uint id, uint exposure) {
    auto edit = LIVE && maps.flight.finish.w >= 0. && id == maps.flight.selected.x;
    auto face = float3(0., 0., 1.);
    if (exposure != DECK) {
        face = distant_normal(s);
    }
    return regional(maps, s, face, id, edit, false, exposure);
}

inline float4 cement(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 6u, DRY);
}

inline float4 timber(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 13u, DRY);
}

inline float4 brick(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 14u, DRY);
}

inline float4 oxidised(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 15u, DRY);
}

inline float4 paving(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 16u, DRY);
}

inline float4 setts(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 24u, DRY);
}

inline float4 granite(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 17u, DRY);
}

inline float4 tiles(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 19u, DRY);
}

inline float4 cladding(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 22u, DRY);
}

inline float4 glazing(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 11u, DRY);
}

inline float4 bare_steel(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 3u, DRY);
}

inline float4 enamel(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 4u, DRY);
}

inline float4 zinc(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 10u, DRY);
}

inline float4 rubber(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 7u, DRY);
}

inline float4 beam(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 13u, CAUSTICS);
}

inline float4 weatherboard(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 22u, CAUSTICS);
}

inline float4 buoy_skin(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 0u, SHORE);
}

inline float4 wet_steel(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 3u, SHORE);
}

inline float4 wet_enamel(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 4u, SHORE);
}

inline float4 fender(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 7u, SHORE);
}

inline float4 wet_zinc(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 10u, SHORE);
}

inline float4 quay(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 6u, SHORE);
}

inline float4 pier(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 13u, SHORE);
}

inline float4 ironwork(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 15u, SHORE);
}

inline float4 apron(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 16u, SHORE);
}

inline float4 shore_granite(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 17u, SHORE);
}

inline float4 boathouse(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 22u, SHORE);
}

inline float4 landing(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 24u, SHORE);
}

inline float4 level_cement(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 6u, DECK);
}

inline float4 level_paving(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 16u, DECK);
}

inline float4 level_timber(thread const Maps &maps, Surface s) {
    return fixed_finish(maps, s, 13u, DECK);
}

// A thin sheet in front of actual geometry. Ordinary sealed windows still
// use the opaque finish, as do the lower-resolution probe captures. Source
// alpha encodes Fresnel loss plus extinction on the path through the glass.
inline float4 pane(thread const Maps &maps, Surface s, bool inside) {
    auto edit = LIVE && maps.flight.finish.w >= 0. && maps.flight.selected.x == 11u;
    auto tint = linear_rgb(choose(s.color.rgb, maps.flight.finish.rgb, edit));
    auto delta = s.point - maps.flight.eye_showcase.xyz;
    auto ray = normalize(delta);
    auto n = normalize(s.normal) * choose(1., -1., inside);
    auto density = choose(0.195, 0.11, inside);
    auto finish = choose(maps.flight.palette[11].x, maps.flight.finish.w, edit);
    if (place_id(maps) == 1. && !edit) {
        // Match the eight leaves and three sills of the factory fanlight.
        auto cell = float2(0.);
        auto rim = float2(1.);
        if (s.size.x > 9. && s.size.z > 4. && s.size.y < 1.) {
            auto u = s.local.x * (11.67 / 1.425) + 4.;
            auto z = (s.local.z - choose(0., 2., s.local.z > 1.)) * 4.74;
            auto row = step(-0.608, z) + step(1.103, z);
            auto sill = choose(choose(-2.219, -0.527, row > 0.), 1.17, row > 1.);
            cell = float2(floor(u), row);
            rim = float2((0.5 - abs(fract(u) - 0.5)) * 1.425, z - sill);
        }
        auto age = hash(cell + float2(0.018, 0.247) * float(receiver_id(s) % 1009u));
        auto st = painted_surface(s.point, n);
        auto film = float2(weather_noise(maps, st * 1.41), weather_noise(maps, st * float2(13.7, 1.73)));
        auto rain = smoothstep(0.55, 0.91, film.y + 0.12 * age);
        auto settle = 1. - smoothstep(0.06, 0.23 + 0.21 * rain, min(rim.y, 1.97 * rim.x));
        auto dirt = saturate(0.29 * age + 0.32 * rain + 0.39 * settle + 0.26 * film.x);
        auto bow = (film.x - 0.5) * 0.041 + (age - 0.5) * 0.029;
        n = normalize(n + float3(n.y * bow, -n.x * bow, 0.031 * (film.y - 0.5)));
        density = 0.058 + 0.29 * dirt + 0.081 * age;
        finish = 0.085 + 0.269 * dirt;
        tint = mix(tint, float3(0.224, 0.205, 0.159), 0.73 * dirt);
    }
    auto cos_i = saturate(dot(-ray, n));
    auto uv = painted_surface(s.point, n);
    auto dx = dfdx(uv);
    auto dy = dfdy(uv);
    auto grease = 0.;
    auto reach = 1. - smoothstep(0.0018, 0.009, sqrt(dot(dx, dx) + dot(dy, dy)));
    if (reach > 0. && !inside) {
        auto accessible = 1. - smoothstep(1.38, 1.91, (s.local.z + 0.5) * s.size.z);
        grease = handling(maps, uv, dx, dy, unpack4x8unorm(s.stock).x) * reach * accessible;
    }
    auto rough = clamp(finish + 0.47 * grease, 0.04, 0.91);
    auto fres = fresnel(cos_i, float3(0.042)).x;
    auto absorption = (density + 0.109 * grease) / max(0.51, cos_i);
    auto alpha = fres + (1. - fres) * absorption;
    auto r = reflect(ray, n);
    auto sky = maps.dome.sample(linear_filter, r, level(rough * 3.)).rgb;
    auto light = mix(radiance(maps, s.point, r, rough), sky, 0.44 * smoothstep(-0.4, 0.6, r.z));
    auto haze = tint * (0.14 * maps.flight.ambient.rgb + bounce(maps, s.point + 0.12 * n, n));
    auto color = mix(haze, airframe_reflection(maps, s.point, r, rough, light), fres / alpha);
    return float4(mist(maps, color, ray, length(delta), s.clip.xy), alpha);
}

inline float4 inside_pane(thread const Maps &maps, Surface s) {
    return pane(maps, s, true);
}

inline float4 outside_pane(thread const Maps &maps, Surface s) {
    return pane(maps, s, false);
}

} // namespace scene
