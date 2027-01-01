namespace scene {

inline uint4 choices(thread const Maps &maps) {
    return choose(PRESET, maps.flight.switches, LIVE);
}

inline float place_id(thread const Maps &maps) {
    return choose(PLACE, maps.flight.location.x, LIVE);
}

inline bool regional_scene(thread const Maps &maps) {
    return place_id(maps) > 0.;
}

inline bool wet_deck(thread const Maps &maps) {
    return choose(WET_DECK, maps.flight.water.y > 0. && maps.flight.water.w > -90., LIVE);
}

inline float weather_wetness(thread const Maps &maps) {
    return as_type<float>(maps.flight.selected.w);
}

inline float softness(thread const Maps &maps) {
    return choose(maps.flight.air.z, 1., UNIT_SOFTNESS);
}

inline float4 display(thread const Maps &maps, float3 color) {
    auto c = saturate(color);
    return float4(choose(c, linear_rgb(c), maps.flight.sun.w > 0.5), 1.);
}

inline float visibility(thread const Maps &maps, float3 position) {
    return projected_visibility(maps, (maps.flight.light * float4(position, 1.)).xyz);
}

inline float projected_visibility(thread const Maps &maps, float3 p) {
    auto uv = p.xy * float2(0.5, -0.5) + 0.5;
    auto lit = maps.atlas.sample_compare(filtering, uv, p.z - 0.00006, level(0));
    return mix(lit, 1., smoothstep(0.97, 1., max(abs(p.x), abs(p.y))));
}

// Shortest rotation from the vertical to the fitted waterplane normal.
// Using the surveyed centre as pivot keeps disjoint swatches watertight.
inline float3x3 float_rotation(Mooring m) {
    auto n = normalize(float3(-m.tilt.xy, 1.));
    auto a = n.xy / (1. + n.z);
    return float3x3(float3(float2(1., 0.) - a * n.x, -n.x), float3(float2(0., 1.) - a * n.y, -n.y), n);
}

inline float3 float_point(Mooring m, float3x3 r, float3 p) {
    return m.pivot.xyz + r * (p - float3(m.pivot.xy, 0.));
}

inline float finish_tag(Instance i) {
    return round(i.color.w * 65535.);
}

inline float4x3 transform(thread const Maps &maps, Instance i) {
    auto model = transpose(float3x4(i.x, i.y, i.z));
    if (place_id(maps) == 2. && (i.bevel.z == 15. || i.bevel.z == 16.)) {
        auto wheels = maps.flight.moorings[0].pivot;
        auto pair = choose(wheels.xy, wheels.zw, i.bevel.z == 16.);
        auto y = normalize(model[1]);
        auto z = normalize(model[2]);
        auto along = y * pair.x + z * pair.y;
        auto up = z * pair.x - y * pair.y;
        auto origin = model[3] + (along - y) * i.bevel.x + (up - z) * i.bevel.y;
        return float4x3(model[0], along * length(model[1]), up * length(model[2]), origin);
    }
    auto slot = (i.id >> 24u) & 31u;
    if (place_id(maps) != 3. || slot == 0u) {
        return model;
    }
    auto m = maps.flight.moorings[slot];
    if (m.pivot.w == 0.) {
        return model;
    }
    auto r = float_rotation(m);
    if ((i.id & 0x20000000u) != 0u) {
        auto stem = model[3] - 0.5 * model[2];
        auto d = float_point(m, r, stem) - stem;
        return float4x3(model[0], model[1], model[2] - d, model[3] + 0.5 * d);
    }
    return float4x3(r * model[0], r * model[1], r * model[2], float_point(m, r, model[3]));
}

inline float edge_width(float3 size, float tag) {
    // Soft boots, rolled lips, powder coat and sawn metal have distinct radii.
    auto metalness = tag == 3. || tag == 5. || tag == 10.;
    auto soft = tag == 7. || tag == 16.;
    auto radius = choose(choose(0.012, 0.004, metalness), 0.022, soft || tag == 6.);
    auto fraction = choose(0.16, 0.30, soft);
    return min(radius, min(size.x, min(size.y, size.z)) * fraction);
}

inline float3 position(Instance i, float3 size) {
    // Imported models and foliage use this lane for exposure and UVs.
    auto displacement = choose(i.bevel.xyz, float3(0.), abs(i.bevel.w) >= 2.);
    return i.p + displacement * edge_width(size, finish_tag(i)) / size;
}

inline float4 shadow(thread const Maps &maps, Instance i) {
    auto m = transform(maps, i);
    auto size = float3(length(m[0]), length(m[1]), length(m[2]));
    // Architectural glass filters skylight. Opaque frame members retain
    // their shadows. Panes still have physical collision surfaces.
    if (finish_tag(i) == 29. || (regional_scene(maps) && finish_tag(i) == 15.)) {
        return float4(0., 0., 2., 1.);
    }
    auto p = m * float4(position(i, size), 1.);
    if (place_id(maps) == 5.) return beam_clip(work_light(uint(maps.flight.light[0].x)), p);
    return maps.flight.light * float4(p, 1.);
}

// A reduced quad has a single chart for all four vertices. Its descriptor
// can travel flat in the ID word. The third ambient component is normally
// a nonnegative light value or the positive stride of a deck chart.
inline bool quad_chart(Surface s) {
    return s.ambient.z < -0.5;
}

inline bool reduced_profile(Surface s) {
    return (s.id & REDUCED) != 0u || quad_chart(s);
}

// For reduced profiles reconstruct a fillet from the local distance to the
// two free edges. Screen derivatives map the slope back into world space,
// including on arbitrarily rotated parts, without a tangent stream.
inline float3 distant_normal(Surface s) {
    auto n = normalize(s.normal);
    if (!reduced_profile(s)) {
        return n;
    }
    auto d = max((0.5 - abs(s.local)) * s.size, float3(0.));
    auto r = edge_width(s.size, round(s.color.w));
    auto inset = max(float3(r) - d, float3(0.));
    // Reconstruct the two adjacent samples of this same fillet. The
    // helper lanes outside a face need not carry its finish or its size.
    auto side = 1.f - 2.f * float2(uint2(s.clip.xy) & 1u);
    auto x = s.local + side.x * dfdx(s.local);
    auto y = s.local + side.y * dfdy(s.local);
    auto a = clamp((abs(x) - 0.5f) * s.size + r, 0.f, r);
    auto b = clamp((abs(y) - 0.5f) * s.size + r, 0.f, r);
    auto p = dfdx(s.point);
    auto q = dfdy(s.point);
    auto slope = side * (float2(dot(a, a), dot(b, b)) - dot(inset, inset)) / (2.f * max(r, 0.00001f));
    auto du = cross(q, n);
    auto dv = cross(n, p);
    auto det = dot(p, du);
    auto gradient = du * slope.x + dv * slope.y;
    auto k = choose(-1., 1., det >= 0.) / max(abs(det), 0.0000001);
    return normalize(n + gradient * k);
}

inline Surface assemble(thread const Maps &maps, Instance i) {
    auto m = transform(maps, i);

    auto size = float3(length(m[0]), length(m[1]), length(m[2]));
    auto local = position(i, size);
    auto p = m * float4(local, 1.);
    // PLACE is constant in flight. Only the kitchen keeps the imported
    // stem path. The pot, vase and roots never carry the flex tag.
    if (place_id(maps) == 4. && i.bevel.z == 12.) {
        auto jet = rotor_jet(maps, p);
        if (jet.z > 0.) {
            auto load = jet.z * (1. - smoothstep(0.13, 0.71, length(jet.xy)));
            auto flutter = 0.9 + 0.1 * sin(27. * maps.flight.location.y + dot(p, float3(13., -23., 17.)));
            p += i.bevel.x * flutter * load * float3(jet.xy * 1.7, -0.73);
        }
    }
    auto n = m * float4(i.normal / choose(size * size, size, i.bevel.w > 0.5 && i.bevel.w < 1.5), 0.);
    if (place_id(maps) == 2. && i.bevel.z == 14.) {
        auto across = m[1] / size.y;
        auto cloth = linen(maps, p, m[0] / size.x, across, i.bevel.xy);
        p += cloth[0];
        n -= cloth[1] * dot(n, across);
    }
    auto clip = maps.flight.vp * float4(p, 1.);
    // Imported proxies already carry transferred normals. Rounding the edges
    // of their bounding box would put false moving highlights on the mesh.
    // Retain the full LOD mask when the inspector displays that mask.
    auto proxy = i.bevel.w > -2. && i.bevel.z != 11.;
    auto reduced = i.bevel.w < 0. && (proxy || choices(maps).y == 8u);
    auto id = (i.id & ~REDUCED) | choose(0u, REDUCED, reduced);
    auto chart = local;
    if (i.bevel.z == 11.) {
        // A whole number of repeats winds around each bough. The duplicate
        // seam vertices are coincident and differ by exactly that count.
        auto wraps = max(1., round(size.x * 3.47));
        auto phase = fract(dot(m[3], float3(0.107, 0.313, 0.279)));
        chart = float3(i.bevel.xy * float2(wraps, size.z * 0.888) + phase, choose(-2., -4., i.bevel.w < 0.));
    } else if (i.bevel.z == 18.) {
        // Unwrapped bed and cross-joint phases before the rock was split.
        chart = float3(i.bevel.xy, -2.);
    } else if (i.bevel.z == 14.) {
        chart = float3(i.bevel.xy, choose(-2., -4., i.bevel.w < 0.));
    } else if (i.bevel.z == 13.) {
        // The coiled straw and the cut ends share a physical cylinder
        // axis even when a group of loose stems has a different centre.
        chart = float3(i.bevel.xy, local.z * size.z - choose(2., 4., i.bevel.w < 0.));
    }
    auto exposure = choose(1., abs(i.bevel.w) - 2., abs(i.bevel.w) >= 2.);
    // The integer finish is flat over an instance. Carry the imported
    // vertex cavity in its fractional part without an extra interpolant.
    auto finish = finish_tag(i) + 0.25 * (1. - exposure);
    return Surface{clip, p,          normalize(n), float4(i.color.rgb * exposure, finish), chart, size,
                   id,   float3(0.), i.stock};
}

// Shared 16th material slot. Explicit levels keep the footprint inside
// each guarded tile. The final layers always follow the optional room scans.
inline float4 distance_map(thread const Maps &maps, uint tile, float2 uv, float lod) {
    auto compressed = uint2(maps.decal_map.get_width(), maps.decal_map.get_height()).x == 1024u;
    auto width = choose(2u, 16u, compressed);
    auto count = width * width;
    auto layer = maps.decal_map.get_array_size() - 512u / count + tile / count;
    auto cell = float2(float(tile % width), float((tile / width) % width));
    auto gutter = choose(2., 4., !compressed && lod > 1.);
    auto pixel = clamp(2. + 60. * uv, float2(gutter), float2(64. - gutter));
    auto st = (cell + pixel / 64.) / float(width);
    return maps.decal_map.sample(linear_filter, st, layer, level(lod));
}

// Filter the high-resolution normals, AO and orthographic depth at the
// reduced vertices. Reject the reverse wall and hidden interior surfaces.
// This adds no interpolator or per-fragment material lookup.
inline Surface transfer(thread const Maps &maps, Instance i, Surface surface) {
    auto s = surface;
    auto code = i.bevel.z - 32.;
    auto tile = uint(code * 0.5);
    auto depth = code - 2. * float(tile);
    auto texel = distance_map(maps, tile, i.bevel.xy, 0.);
    auto xy = texel.xy * 2. - 1.;
    auto z = sqrt(max(0., 1. - dot(xy, xy))) * choose(1., -1., (tile & 1u) != 0u);
    auto axis = (tile % 6u) / 2u;
    auto n = float3(xy, z);
    if (axis == 0u) {
        n = n.zxy;
    }
    if (axis == 1u) {
        n = n.yzx;
    }
    auto mapped = normalize(transform(maps, i) * float4(n / s.size, 0.));
    auto agree = smoothstep(0.35, 0.85, dot(mapped, s.normal));
    auto residual = texel.a - depth;
    auto match_depth = 1. - smoothstep(0.025, 0.095, abs(residual));
    auto weight = agree * match_depth * smoothstep(0.38, 0.65, texel.b);
    s.normal = normalize(mix(s.normal, mapped, weight * 0.63));
    auto occlusion = max(0.59, abs(i.bevel.w) - 2.);
    auto cavity = 1. - 0.09 * smoothstep(0.005, 0.06, residual);
    auto brightness = mix(1., clamp(texel.b / occlusion, 0.75, 1.18) * cavity, weight * 0.75);
    s.color = float4(s.color.rgb * brightness, s.color.a);
    return s;
}

// Probe captures and transparent sheets have their own lighting model.
inline Surface mesh(thread const Maps &maps, Instance i) {
    return assemble(maps, i);
}

inline Surface lit_mesh(thread const Maps &maps, Instance i) {
    auto s = assemble(maps, i);
    if (regional_scene(maps) && i.bevel.w <= -2. && i.bevel.z >= 32.) {
        s = transfer(maps, i, s);
    }
    // world.Geometry.classify updates the chart flags at each rebake.
    // Collision inspection deliberately bypasses the lightmaps.
    if (regional_scene(maps) && choices(maps).x != 1u) {
        // Only a reduced box has a distinct quad per chart. Vertices on
        // rounded edges are shared by several faces, so leave those on
        // the general path. Bake order is -X,+X,-Y,+Y,-Z,+Z.
        if (i.bevel.w < -1. && i.bevel.w > -2. && (i.id & 0x80000000u) == 0u) {
            auto face = uint(-8. * i.bevel.w - 9.);
            auto desc = chart_descriptor(maps, s, face);
            if (desc != 0u) {
                s.id = desc;
                s.ambient = float3(face_uv(s.local, face / 2u), -1.);
                return s;
            }
            s.id |= 0x80000000u;
        }
        if ((s.id & 0x80000000u) != 0u || (i.id & 0x40000000u) == 0u || choices(maps).y == 7u) {
            s.ambient = bounce(maps, s.point + 0.12 * s.normal, s.normal);
            if (place_id(maps) == 1. && i.bevel.z == 15.) {
                s.ambient += i.bevel.x * float3(1., 0.649, 0.372);
            }
        }
    }
    return s;
}

// Level tops use the same +Z chart across both triangles. Its coordinates
// are affine in local XY, so interpolation avoids a dependent address read
// per pixel. A missing chart still uses the normal volume-lighting path.
inline Surface level_mesh(thread const Maps &maps, Instance i) {
    auto s = assemble(maps, i);
    auto desc = chart_descriptor(maps, s, 5u);
    if (desc == 0u) {
        s.id |= 0x80000000u;
        s.ambient = bounce(maps, s.point + 0.12 * s.normal, s.normal);
    } else {
        s.ambient = chart_coordinates(maps, desc, s.local.xy);
    }
    return s;
}

// Compact stencil numerals for the four tower faces.
inline float digit(float2 p, uint number) {
    auto bits = array<uint, 10>{63u, 6u, 91u, 79u, 102u, 109u, 125u, 7u, 127u, 111u}[number];
    auto horizontal = abs(p.x) < 0.27;
    auto band = choose(choose(6u, 0u, p.y > 0.35), 3u, p.y < -0.35);
    auto vertical = choose(choose(4u, 5u, p.y > 0.), choose(2u, 1u, p.y > 0.), p.x > 0.);
    auto h = abs(abs(p.y) - choose(0., 0.7, abs(p.y) > 0.35));
    auto painted = choose(abs(abs(p.x) - 0.345) < 0.075 && abs(p.y) < 0.775, h < 0.075, horizontal);
    return choose(0., 1., painted && (bits & (1u << choose(vertical, band, horizontal))) != 0u);
}

inline float line(float d, float radius, float aa) {
    return 1. - smoothstep(max(0., radius - aa), radius + aa, abs(d));
}

// Opposite sides of a pixel quad can round the two equal components
// of a 45 degree chamfer in opposite directions. Break that tie before
// choosing both the material coordinates and their physical extent.
inline float3 stock_plane(float3 dx, float3 dy) {
    return cross(dx, dy) * float3(1.007, 1., 0.993);
}

inline float2 painted_surface(float3 p, float3 n) {
    auto a = abs(n);
    return choose(choose(p.xy, p.xz, a.y > a.z), p.yz, a.x > max(a.y, a.z));
}

// Set the layer at quay and farmyard height. A layer tied to
// sea level alone would leave the farm clear even at maximum density.
inline float fog_floor(thread const Maps &maps) {
    return choose(choose(0., 6., place_id(maps) == 1.), 24., place_id(maps) == 2.);
}

inline float layer_density(float a, float b) {
    auto span = abs(a - b);
    return exp(-0.09 * min(a, b)) / (1. + 0.045 * span * (1. + 0.012 * span));
}

inline float room_mist(thread const Maps &maps, float3 ray, float d) {
    auto extinction = maps.flight.shadow_scale.w;
    // The sealed galleries have suspended dust even when the air outside is clear.
    if (place_id(maps) == 5.) {
        return 1. - exp(-d * (0.012 + extinction));
    }
    // Approximate the mean density along the ray through an exponential
    // height layer. Integrating from the lower endpoint keeps the far shore
    // in the salt haze even when the camera climbs well above it.
    auto a = max(0., maps.flight.eye_showcase.z);
    auto b = max(0., maps.flight.eye_showcase.z + ray.z * d);
    auto low = layer_density(a, b);
    auto sea = choose(0.0031, 0.0043, place_id(maps) == 3.);
    auto density = 0.00106 + choose(sea, 0.0014, place_id(maps) == 4.) * low;
    auto path = d * (0.22 + 0.78 * smoothstep(3., 68., d));
    auto depth = (path * density + 0.000009 * d * d) * maps.flight.air.x;
    if (extinction > 0.) {
        auto outdoor = d;
        if (place_id(maps) == 4.) {
            // Exclude the kitchen itself, right up to the window panes.
            auto eye = maps.flight.eye_showcase.xy;
            auto inv = choose(float2(-1.), float2(1.), ray.xy >= float2(0.)) / max(abs(ray.xy), float2(0.00001));
            auto center = -eye * inv;
            auto extent = float2(4.93, 3.38) * abs(inv);
            auto near = center - extent;
            auto far = center + extent;
            outdoor -= max(0., min(d, min(far.x, far.y)) - max(0., max(near.x, near.y)));
        }
        auto floor_z = fog_floor(maps);
        auto cloud = layer_density(max(0., a - floor_z), max(0., b - floor_z));
        depth += extinction * cloud * outdoor;
    }
    return 1. - exp(-depth);
}

inline float3 airlight(thread const Maps &maps, float3 ray) {
    if (place_id(maps) == 5.) {
        return maps.flight.ambient.rgb * float3(0.235, 0.31, 0.32);
    }
    auto cosine = saturate(dot(ray, maps.flight.solar.xyz));
    auto facing = cosine * cosine;
    auto gold = (1. - smoothstep(0.08, 0.58, maps.flight.solar.z)) * (1. - maps.flight.solar.w);
    auto veil = mix(float3(0.405, 0.603, 0.84), float3(1.14, 0.77, 0.48), gold * (0.09 + 0.91 * facing));
    // Broad skylight plus a narrow forward lobe shared with water and sky.
    auto scatter = 0.195 * facing * facing + 0.19 / (1. + 31. * (1. - cosine));
    auto overcast = saturate(18. * maps.flight.shadow_scale.w);
    return maps.flight.ambient.rgb * mix(veil, float3(0.68, 0.72, 0.76), overcast)
         + maps.flight.key.rgb * (scatter * (1. - 0.65 * overcast));
}

// Limit of the same low cloud layer along an unobstructed ray. Apply it
// after sampling the baked dome so slider edits never rebuild the sky.
inline float3 fogged_sky(thread const Maps &maps, float3 sky, float3 ray, float height) {
    auto extinction = maps.flight.shadow_scale.w;
    if (extinction == 0.) {
        return sky;
    }
    auto z = height - fog_floor(maps);
    auto path = (max(0., -z) + exp(-0.09 * max(0., z)) / 0.09) / max(0.035, ray.z);
    return mix(airlight(maps, ray), sky, exp(-extinction * path));
}

// The three open decks are the only places where the camera can fly
// through alternating sunlight and shade. Reuse the static sun atlas there.
inline float3 mist(thread const Maps &maps, float3 color, float3 ray, float d, float2 pixel) {
    if (regional_scene(maps)) {
        // Studio material swatches have no scene-light volume.
        if (choices(maps).x == 1u) {
            return color;
        }
        if (maps.flight.immersion.x > 0.) {
            return water_path_light(maps, color, ray, d);
        }
        auto radiance = color;
        if (place_id(maps) == 4.) {
            radiance *= garden_exposure(maps, maps.flight.eye_showcase.xyz + ray * d);
        }
        auto layer = air_at(maps, pixel * maps.flight.atmosphere.xy, d);
        return radiance * layer.w + layer.rgb;
    }
    auto haze = airlight(maps, ray);
    auto eye = maps.flight.eye_showcase.xyz;
    auto id = choose(choose(2u, 3u, eye.x > 15.), 1u, eye.y > 0.);
    auto offset = eye - maps.flight.probes[id].xyz;
    auto box = abs(offset) / float3(16., 13., 13.);
    auto inside = 1. - smoothstep(0.65, 1., max(box.x, max(box.y, box.z)));
    auto facing = smoothstep(0.3, 1., dot(ray, maps.flight.sun.xyz));
    if (inside * facing > 0.) {
        auto span = min(d, 14.);
        auto step = ray * (span * 0.25);
        auto sun = 0.;
        for (auto i = 0; i < 4; i++) {
            sun += visibility(maps, eye + step * (float(i) + 0.5));
        }
        haze += maps.flight.key.rgb * (inside * facing * sun * 0.35 * span / max(d, 0.01));
    }
    return mix(color, haze, room_mist(maps, ray, d));
}

// Machined insert in the training floor. Radii come from runway_lights.
// XY is a slope, Z adjusts roughness, W modulates the face colour.
inline float4 insert_finish(float2 q, uint id, float span) {
    auto r = length(q);
    auto axis = q / max(0.0001, r);
    auto near = 1. - smoothstep(0.00037, 0.0026, span);
    auto aa = 0.000076 + 0.6 * span;
    if (id == 2u) {
        // A moulded optic over the light, with softly diffusing cells.
        auto cell = q * 137.;
        auto local = cell - round(cell);
        auto edge = 1. - smoothstep(0.024, 0.068, r);
        auto lens_cap = 1. - smoothstep(0.26, 0.51, length(local));
        auto lens = 0.57 + 0.34 * edge + 0.18 * lens_cap;
        return float4(local * (0.39 * lens_cap) + axis * 0.16, -0.025, lens - 1.) * near;
    }
    if (id == 5u) {
        // Fold an octant onto one of the eight recessed slotted screws.
        auto p = abs(q);
        auto side = float2(max(p.x, p.y), min(p.x, p.y));
        auto diag = side.y > 0.41421356 * side.x;
        auto screw =
            choose(side, float2(side.x + side.y, side.x - side.y) * 0.70710678, diag) - float2(0.098, 0.);
        auto radius = length(screw);
        auto seat = 1. - smoothstep(0.005 - aa, 0.005 + aa, radius);
        auto head = 1. - smoothstep(0.004 - aa, 0.004 + aa, radius);
        auto slot = 1. - smoothstep(0.00049 - aa, 0.00049 + aa, max(abs(screw.x) - 0.0026, screw.y));
        auto lathe = (fract(r * 620.) - 0.5) * (1. - smoothstep(0.00028, 0.00091, span));
        auto cut = 0.00092 * seat - 0.00077 * head + slot * 0.0011;
        auto groove = cut_slope(cut, dfdx(q), dfdy(q));
        auto turn = axis * lathe * (1. - head) * 0.23;
        return float4(turn + groove * float2(1., -1.), 0.12 * seat - 0.087 * head,
                      0.26 * lathe - 0.74 * seat + 0.58 * head - 0.61 * slot) *
               near;
    }
    // A gasket and a rounded edge on the smoked glass cover.
    auto radius = choose(0.117, 0.085, id == 11u);
    auto d = r - radius;
    auto groove = 1. - smoothstep(0.00021, 0.00089 + aa, abs(d));
    return float4(-axis * sign(d) * groove * 0.67, 0.083 * groove, -0.43 * groove) * near;
}

// Tags 11–14 are numbered towers, 15 and 16 carry the optical finishes.
inline uint finish_id(float tag) {
    return choose(choose(uint(tag), 0u, tag > 10.), uint(max(0., tag - 4.)), tag >= 15.);
}

// Most garden foliage has a dedicated pipeline. Leaves on plain solids
// still use the outdoor response, with a constant finish for the compiler.
inline float4 furnishings(thread const Maps &maps, Surface s) {
    auto n = distant_normal(s);
    auto id = finish_id(round(s.color.w));
    if (id == 18u) {
        return regional(maps, s, n, 18u, false, false, SHORE);
    }
    return interior(maps, s, n, min(id, 25u), false);
}

inline float4 paint(thread const Maps &maps, Surface s) {
    auto face_n = distant_normal(s);
    auto tag = round(s.color.w);
    auto sample_mode = choices(maps).x == 1u;
    auto id = choose(finish_id(tag), maps.flight.selected.x, sample_mode);
    auto edit = maps.flight.finish.w >= 0. && id == maps.flight.selected.x;
    if ((sample_mode && id >= 13u) || (!sample_mode && regional_scene(maps))) {
        return regional(maps, s, face_n, min(id, 25u), edit, sample_mode, SHORE);
    }
    auto view = s.point - maps.flight.eye_showcase.xyz;
    auto dist = length(view);
    auto ray = normalize(view);
    auto params = maps.flight.palette[min(id, 12u)];
    auto glass = id == 11u;
    auto surface = painted_surface(s.point, face_n);
    auto stock = unpack4x8unorm(s.stock);
    auto coat_scale = choose(1.38, 4.7, id == 5u || id == 3u);
    auto uv = surface * choose(coat_scale, maps.flight.material.z, edit) + stock.x;
    auto brush = uint(id == 5u || id == 3u);
    auto layer = choose(choose(3u, 1u, brush != 0u), 2u, id == 6u);
    auto dx = dfdx(uv);
    auto dy = dfdy(uv);
    auto curvature = length(fwidth(face_n));
    auto sx = dfdx(surface);
    auto sy = dfdy(surface);
    auto aa = max(abs(sx) + abs(sy), float2(0.001));
    // Clamp a single trim row to the narrow side of each panel, with a
    // four-texel guard before the next row. Align it to the part, not the lab.
    auto local = s.local;
    auto plane = painted_surface(local, face_n);
    auto extent = painted_surface(s.size, face_n);
    auto across = extent.x < extent.y;
    auto size = choose(extent, extent.yx, across);
    auto section = choose(plane, plane.yx, across);
    auto strip = choose(choose(0., 1., id == 3u), choose(2., 3., id == 10u), id == 5u || id == 10u);
    auto u = section.x * size.x / max(4. * size.y, 0.12);
    auto band = float2(u, (strip + 0.5 + section.y * 0.875) * 0.25);
    auto du = dfdx(band);
    auto dv = dfdy(band);
    auto footprint = max(length(du), length(dv)) * 256.;
    auto insert = float4(0.);
    if ((s.stock >> 24u) == INSET_LAMP && face_n.z > 0.98 && max(aa.x, aa.y) < 0.004) {
        insert = insert_finish(local.xy * s.size.xy, id, max(length(sx), length(sy)));
        // A screw slot cannot extend below zero albedo.
        insert.w = max(-0.93, insert.w);
    }
    auto detail = float4(0.5);
    auto trim = float4(0.5, 0.5, 0.5, 1.);
    if (dist < 48.) {
        auto a = microstructure(maps, layer, uv, dx, dy);
        detail = float4(a.xy * 0.5 + 0.5, a.zw);
        auto micro = micro_weight(max(length(sx), length(sy)));
        if (micro > 0. && id == 6u) {
            auto stone = crystals(maps, surface, sx, sy);
            detail += float4(stone.xy * 0.38, 0.5 * (stone.z - 0.67), stone.w - 0.5) * micro;
        }
        if ((brush != 0u || id == 10u || id == 4u) && size.x > 0.3 && size.y < 0.7 && footprint < 9.) {
            auto map = maps.grain_maps.sample(detail_filter, band, 4, gradient2d(du, dv));
            trim = mix(float4(choose(map.xy, map.yx, across), map.zw), trim, smoothstep(4., 9., footprint));
        }
    }
    auto wear = choose(0.285 + 0.29 * stock.z, maps.flight.material.w, edit);
    auto color = choose(s.color.rgb, maps.flight.finish.rgb, edit) * (1. + insert.w);
    auto rough = choose(params.x, maps.flight.finish.w, edit) + insert.z;
    auto metalness = choose(params.y, maps.flight.material.x, edit);
    auto a = abs(face_n);
    auto micro = insert.xy + (detail.xy - 0.5) * float2(1., -1.) * choose(0.33, 0.73, id == 6u) +
                 (trim.xy - 0.5) * 0.45;
    auto perturb = choose(choose(float3(micro, 0.), float3(micro.x, 0., micro.y), a.y > a.z),
                          float3(0., micro), a.x > max(a.y, a.z));
    auto n = normalize(face_n + perturb * choose(1., maps.flight.material.y, edit));
    auto variance = curvature + min(0.35, length(fwidth(n - face_n)) * 2.5);
    auto face = float2(choose(s.local.y * n.x, -s.local.x * n.y, a.y > 0.5), s.local.z);
    auto scale = float2(choose(s.size.y, s.size.x, a.y > 0.5), s.size.z);
    auto edge = (0.5 - abs(face)) * scale;
    auto border = max(0., min(edge.x, edge.y));
    auto ink = 1. - smoothstep(0.001, 0.009 + aa.y, border);
    if (tag >= 11. && tag < 15. && a.z < 0.5 && !sample_mode) {
        auto q = (face + float2(0., -0.5)) * scale + float2(0., 5.8);
        auto letter =
            digit(q * 0.29 + float2(0.5, 0.), 0u) + digit(q * 0.29 - float2(0.5, 0.), uint(tag) - 10u);
        auto seams = grid(surface, aa, 2.0, 0.013);
        color = mix(color * (1. - 0.49 * seams), float3(0.96, 0.98, 1.), letter);
        rough += 0.12 * letter;
    }
    // Keep numbers, luminaires and gate colours clear. Freshly rounded
    // edges on powder coat reveal a narrower polished layer underneath.
    auto flake = detail.w - 0.5;
    if (id == 6u || id == 10u) {
        color *= 1. + wear * (0.32 * (weather_noise(maps, surface * 0.73) - 0.5) + 0.68 * flake);
    }
    if ((id == 4u || id == 10u || brush != 0u) && !sample_mode) {
        auto rim = (0.5 - abs(local)) * s.size;
        auto edge = 1. - smoothstep(0.003, 0.024 + aa.y, edge_distance(rim) + 0.55 * aa.y);
        auto rub = saturate(0.36 * edge + 0.32 * (1. - detail.w) + 0.31 * (1. - trim.w));
        auto lost = smoothstep(0.4, 0.85, rub + wear * 0.24);
        color = mix(color, float3(0.62, 0.646, 0.661), lost * 0.59);
        rough -= 0.146 * lost;
    }
    auto coat = choose(0., 1., id == 1u || id == 4u || glass);
    rough =
        clamp(rough + (detail.z - 0.5) * 0.18 + (trim.z - 0.5) + 0.3 * variance - 0.07 * ink, 0.095, 0.96);
    auto base = pigment(clamp(color, float3(0.), float3(1.))) * (1. + wear * flake * 0.65) * trim.w;
    auto sun = 1.;
    auto indirect = float3(0.4, 0.52, 0.67) + n.z * 0.18;
    if (!sample_mode) {
        sun = direct_shadow(maps, s.point, face_n);
        indirect = static_bounce(maps, s, face_n, n) + electric(maps, s.point + face_n * 0.12);
        indirect *= 0.68 + 0.32 * smoothstep(0., 0.36, s.point.z);
    }
    if (choices(maps).y != 0u && choices(maps).y != 7u) {
        return inspect_surface(maps, s.point, base, n, rough, indirect, sun, reduced_profile(s));
    }
    auto lit = shade_layer(maps, s.point, n, -ray, base, rough, metalness, coat, 0.74 * float(brush),
                           indirect, sun, 1., metalness > 0.1 || rough < 0.155);
    if (id == 2u) {
        auto edge_light = smoothstep(0., 0.018, border);
        lit = mix(lit, base * (1.55 + 0.75 * edge_light) + lit * 0.13, abs(maps.flight.ambient.w));
    }
    if (glass) {
        // Thin tinted cover over an opaque fixture. Use transmitted probe
        // radiance without a second scene pass or screen-space disocclusions.
        auto through = refract(ray, n, 0.658);
        auto transmit = 1. - fresnel(dot(-ray, n), float3(0.043)).x;
        lit += transmit * radiance(maps, s.point, through, rough) * (0.13 + 0.61 * base);
    }
    if (id == 12u) {
        auto thickness = smoothstep(0., 0.028, border);
        lit = mix(lit, lit * 0.21 + base * (0.81 + 1.06 * thickness + 0.33 * saturate(dot(n, -ray))),
                  abs(maps.flight.ambient.w));
    }
    if (id == 9u) {
        lit += base * maps.flight.key.rgb * (sun * beads(maps, -ray) * 1.45);
    }
    return output_light(mist(maps, lit, ray, dist, s.clip.xy));
}

inline Background screen(thread const Maps &maps, uint i) {
    auto ndc = float2(float(i & 1u), float(i >> 1u)) * 4. - 1.;
    return Background{float4(ndc, 0., 1.), (maps.flight.rays * float4(ndc, 0.5, 1.)).xyz};
}

inline float hash(float2 p) {
    auto a = fract(p.xyx * float3(0.1031, 0.103, 0.0973));
    a += dot(a, a.yzx + 33.33);
    return fract((a.x + a.y) * a.z);
}

inline float noise(float2 p) {
    auto i = floor(p);
    auto f = smoothstep(float2(0.), float2(1.), fract(p));
    return mix(mix(hash(i), hash(i + float2(1., 0.)), f.x), mix(hash(i + float2(0., 1.)), hash(i + 1.), f.x),
               f.y);
}

inline float grid(float2 p, float2 aa, float spacing, float width) {
    auto footprint = aa / spacing;
    auto w = width / spacing;
    auto draw = clamp(footprint, float2(w), float2(0.5));
    auto d = abs(fract(p / spacing + 0.5) - 0.5) * 2.;
    auto spread = 1.5 * footprint;
    auto coverage = (1. - smoothstep(draw - spread, draw + spread, d)) * w / draw;
    auto lines = mix(coverage, float2(w), saturate(footprint * 2. - 1.));
    return max(lines.x, lines.y);
}

inline float4 tile_lights(thread const Maps &maps, Mip s) {
    auto p = RUNWAY_ORIGIN + (s.uv * float2(0.5, -0.5) + 0.5) * RUNWAY_SPAN;
    auto i = uint(clamp(choose(p.x / 3. - 1., p.x / 4., p.x >= 12.), 0., 6.));
    auto j = i + 1u;
    auto x = float4(maps.flight.lamps[i / 4u][i % 4u], maps.flight.lamps[j / 4u][j % 4u],
                    maps.flight.lamps[i / 4u][i % 4u], maps.flight.lamps[j / 4u][j % 4u]);
    auto y = float4(1.4, 1.4, -1.4, -1.4);
    auto dx = p.x - x;
    auto dy = p.y - y;
    auto r2 = dx * dx + dy * dy;
    auto window = saturate(1. - r2 / 7.84);
    auto w = window * window / (r2 + 0.035);
    // Keep positive probability at the cutoff and bound inverse PDF in f16.
    auto q = w + float4(0.001);
    auto total = dot(q, float4(1.));
    auto tap = hash(s.clip.xy) * total;
    auto k = uint(tap >= q.x) + uint(tap >= q.x + q.y) + uint(tap >= q.x + q.y + q.z);
    return float4(x[k], y[k], total / q[k], dot(w, float4(1.)));
}

inline float3 runway(thread const Maps &maps, float2 p, float3 v) {
    auto uv = (p - RUNWAY_ORIGIN) / RUNWAY_SPAN;
    if (any(abs(uv - 0.5) >= float2(0.5))) {
        return float3(0.);
    }
    auto amount = 0.;
    if (choices(maps).w == 0u) {
        amount = maps.plane_light.sample(linear_filter, uv, level(0.)).w;
    } else {
        auto tile = maps.plane_light.read(
            uint2(int2(uv * float2(uint2(maps.plane_light.get_width(), maps.plane_light.get_height())))), 0);
        auto delta = p - tile.xy;
        auto r2 = dot(delta, delta);
        auto window = saturate(1. - r2 / 7.84);
        amount = window * window * tile.z / (r2 + 0.035);
    }
    auto grazing = 1. - saturate(v.z);
    return float3(0.002, 0.008, 0.013) * amount * (0.46 + 0.54 * grazing * grazing);
}

inline float3 ground(thread const Maps &maps, float2 p, float2 aa, float3 ray, float distance, float2 dx,
                     float2 dy) {
    auto width = max(aa.x, aa.y) * 0.5;
    auto regular = grid(p, aa, 1., 0.011);
    auto major = grid(p, aa, 5., 0.040);
    auto thin = grid(p, aa, 0.2, 0.0025);
    auto d = abs(fract(p / 5. + 0.5) - 0.5) * 5.;
    auto ticks = 1. - smoothstep(0.07, 0.12, max(d.x, d.y));
    auto tile_value = hash(floor((p - 0.050) / 5.));
    auto edit = maps.flight.selected.x == 8u && maps.flight.finish.w >= 0.;
    auto scale = choose(1., maps.flight.material.z, edit);
    auto grain = float4(0.5);
    auto bead = 0.;
    auto micro = micro_weight(width * 1.41);
    if (distance < 45.) {
        auto a = microstructure(maps, 3u, p * scale, dx * scale, dy * scale);
        auto tap = float4(a.xy * 0.5 + 0.5, a.zw);
        grain = mix(tap, grain, smoothstep(28., 45., distance));
        if (micro > 0.) {
            // Fine filler sealed under the resin. The same grains lift
            // the lip of the top coat and catch the runway light.
            auto grit = crystals(maps, p, dx, dy);
            bead = (grit.w - 0.5) * micro;
            grain += float4(grit.xy * 0.31, 0.55 * (grit.z - 0.67), 0.63 * (grit.w - 0.5)) * micro;
        }
    }
    auto b = microstructure(maps, 2u, p * 0.071, dx * 0.071, dy * 0.071);
    auto broad = float4(b.xy * 0.5 + 0.5, b.zw);
    auto wear = choose(0.25, maps.flight.material.w, edit);
    auto epoxy = choose(float3(0.118, 0.35, 0.605), maps.flight.finish.rgb, edit);
    auto joint = grid(p - float2(0.050), aa, 5., 0.018);
    auto ink = saturate(0.085 * thin + 0.23 * regular + 0.58 * major + 0.52 * ticks);
    auto floor_color = mix(epoxy, float3(0.57, 0.8, 0.93), ink);
    auto spray = bead * 0.00189;
    auto axis = abs(p.y + spray);
    auto paint = 0.;
    if (width < 0.9 && axis < 3.25 && p.x > -3. && p.x < 64.) {
        if (p.x < 3.) {
            auto radius = length(p) + spray;
            paint = line(radius - 1.6, 0.045, width) + line(radius - 1.8, 0.012, width);
        }
        if (p.x > 1.8) {
            auto lane = line(axis - 1.4, 0.022, aa.y) * smoothstep(0.4, 0.43, fract(p.x * 0.5));
            auto chevron = line(fract((p.x + axis * 0.7) / 5.) - 0.5, 0.035, aa.x / 5.) *
                           (1. - smoothstep(0.32, 0.38, axis));
            paint = max(paint, max(lane, chevron));
        }
        paint = saturate(paint) * (1. - smoothstep(0.12, 0.9, width));
        auto pore = smoothstep(0.231, 0.449, 0.53 - grain.w - 0.28 * bead);
        auto fresh = 1. - saturate(wear * 2.9) * micro * pore;
        paint *= fresh;
        floor_color = mix(floor_color, float3(0.919, 0.967, 0.997) * (1. + bead * 0.27), paint);
    }
    auto uv = field_uv(maps, p);
    auto light = maps.ground_light.sample(linear_filter, uv, level(0.));
    auto gi = mix(float4(0., 0., 0., 1.), light, field_weight(uv) * maps.flight.air.y);
    auto gap = maps.flight.body[3].xyz - float3(p, 0.);
    auto contact = choose(0., 0.48 * saturate(1. - dot(gap, gap) * 24.), choices(maps).x == 0u);
    auto point = float3(p, 0.);
    auto indirect =
        (maps.flight.ambient.rgb * (float3(0.39, 0.54, 0.76) * (0.29 + 0.71 * gi.a) + gi.rgb * 1.36) +
         electric(maps, point)) *
        (1. - contact);
    auto sun = floor_shadow(maps, point, uv);
    auto decal = floor_decal(maps, p, dx, dy);
    // The survey lines are paint. Only the offset expansion joints
    // interrupt the clear epoxy. Filter their rolled shoulders in metres.
    auto seam = (fract((p - 0.05) / 5. + 0.5) - 0.5) * 5.;
    auto gap_aa = max(aa, float2(0.001));
    auto lip = abs(seam) - 0.021;
    auto bevel = saturate((0.012 - abs(lip)) / gap_aa + 0.5) * min(float2(1.), 0.024 / gap_aa);
    auto edge = max(bevel.x, bevel.y);
    auto bump = decal.xy +
                ((grain.xy - 0.5) * (0.22 + micro * 0.27) + (broad.xy - 0.5) * 0.027) * float2(1., -1.) -
                sign(seam) * bevel * 0.091;
    // The sealed resin retains water above the pigment. Tile joints
    // drain the film without changing the colour of the markings.
    auto hollow = saturate(broad.w + 0.12 * (tile_value - 0.5));
    auto film = water_load(maps.flight.palette[8].zw, saturate(weather_wetness(maps)), hollow).y * (1. - joint);
    auto n = normalize(float3(bump * choose(1., maps.flight.material.y, edit) * (1. - 0.68 * film), 1.));
    auto variation = 0.928 + 0.144 * tile_value +
                     wear * ((grain.w - 0.5) * (1.12 + 0.97 * micro) + (broad.w - 0.5) * 0.54);
    auto base = pigment(floor_color) * decal.w * variation * (1. - joint * 0.64) * (1. + edge * 0.052);
    // A maintained strip along the runway still takes a reflection.
    // Keep the lane paint, rubber seals and scuffs substantially duller.
    auto apron = 1. - smoothstep(2.2, 5.1, axis);
    auto lane = apron * (1. - smoothstep(28., 38., abs(p.x - 28.)));
    auto polish = (1. - paint) * (1. - joint) * lane;
    auto dry =
        clamp(choose(0.504 - 0.248 * polish, maps.flight.finish.w, edit) + 0.085 * ink + paint * 0.19 +
                  (grain.z - 0.5) * 0.32 + (broad.z - 0.5) * 0.19 + 0.12 * joint + decal.z,
              0.17, 0.92);
    auto rough = surface_roughness(dry, film);
    if (choices(maps).y != 0u && choices(maps).y != 7u) {
        return inspect_surface(maps, point, base, n, rough, indirect, sun, distance > 45.).rgb;
    }
    auto metalness = choose(0., maps.flight.material.x, edit);
    auto lit = shade_layer(maps, point, n, -ray, base, dry, metalness, 0.102 * polish, 0., indirect, sun,
                           1., rough < 0.35, film) +
               abs(maps.flight.ambient.w) * runway(maps, p, -ray) +
               maps.flight.key.rgb * (paint * sun * beads(maps, -ray));
    return mist(maps, lit, ray, distance, float2(0.));
}

// A separate still backdrop for the hangar portrait. No work during flight.
inline float3 dusk(float3 ray) {
    auto uv = ray.yz / ray.x * float2(-1., 1.);
    auto p = uv * float2(3., 7.);
    auto cloud = 0.;
    auto gain = 0.55;
    auto q = p;
    for (auto i = 0; i < 6; i++) {
        cloud += gain * noise(q);
        q = float2x2(1.82, 0.83, -0.83, 1.82) * q + 2.25;
        gain *= 0.53;
    }
    auto glow = exp(-length((uv - float2(0.32, 0.055)) * float2(3.2, 6.)));
    auto sun = exp(-length(uv - float2(0.32, 0.055)) * 24.);
    auto base = mix(float3(0.03, 0.095, 0.16), float3(0.4, 0.57, 0.69), smoothstep(0.15, 0.8, cloud));
    auto c = base * (0.6 + 0.58 * smoothstep(-0.3, 0.1, -uv.y));
    c += float3(1.06, 0.60, 0.27) * glow + float3(0.9, 0.57, 0.26) * sun;
    for (auto layer = 0; layer < 4; layer++) {
        auto f = float(layer);
        auto x = uv.x * 10. + f * 246.;
        auto crest = noise(float2(x, 6.)) * 0.064 + noise(float2(x * 2.7, 1.)) * 0.018 +
                     noise(float2(x * 9., 0.)) * 0.007;
        auto ridge = crest - 0.086 - f * 0.041;
        auto haze = exp(-f * 0.62);
        auto falloff =
            float3(0.035, 0.065, 0.105) + haze * (float3(0.18, 0.26, 0.33) + float3(0.77, 0.34, 0.1) * glow);
        c = mix(c, falloff, 1. - smoothstep(ridge - 0.004, ridge + 0.004, uv.y));
    }
    return c;
}

// A sphere lit 28 degrees off-axis gives a waxing gibbous phase.
// Keep the limb analytic at flight resolution, independent of cube texels.
inline float3 moon(thread const Maps &maps, float3 ray, float3 sky, float delta) {
    auto axis = maps.flight.sun.xyz;
    auto rise = smoothstep(0.01, 0.10, axis.z);
    if (delta > 0.015 || rise == 0.) {
        return sky;
    }
    auto east = normalize(cross(float3(0., 0., 1.), axis));
    auto uv = float2(dot(ray, east), dot(ray, cross(axis, east))) / 0.013;
    auto z = sqrt(saturate(1. - dot(uv, uv)));
    auto incidence = dot(float3(uv, z), float3(0.455, 0.114, 0.883));
    auto maria = noise(uv * 3.4 + 4.2) + noise(uv * 9.1) * 0.42 + noise(uv * 22.3) * 0.18;
    auto albedo = 1.48 - 0.64 * smoothstep(0.48, 1.09, maria);
    auto lit = albedo * smoothstep(-0.025, 0.11, incidence) * (0.66 + 0.52 * saturate(incidence));
    auto disc = float3(0.017, 0.028, 0.05) + float3(0.87, 0.92, 1.) * lit;
    return mix(sky, disc, rise * (1. - smoothstep(0.0124, 0.0136, delta)));
}

inline float4 landscape(thread const Maps &maps, Background i) {
    // The studio passes screen coordinates so the backdrop stays still while orbiting.
    if (maps.flight.eye_showcase.w == 2.) {
        auto uv = i.ray.xy;
        auto glow = exp(-1.25 * dot(uv, uv) + 0.48 * uv.y);
        return display(maps, mix(float3(0.095, 0.129, 0.166), float3(0.38, 0.45, 0.51), glow));
    }
    auto ray = normalize(i.ray);
    if (maps.flight.eye_showcase.w > 0.) {
        return display(maps, dusk(ray));
    }
    auto eye = maps.flight.eye_showcase.xyz;
    auto distance = max(eye.z, 0.001) / max(-ray.z, 0.00001);
    auto p = eye.xy + ray.xy * distance;
    auto dx = dfdx(p);
    auto dy = dfdy(p);
    auto aa = max(sqrt(dx * dx + dy * dy), float2(0.00001));
    if (choices(maps).x == 1u) {
        return display(maps, mix(float3(0.16, 0.19, 0.23), float3(0.48, 0.54, 0.62), 0.5 + 0.5 * ray.z));
    }
    if (maps.flight.immersion.x > 0.) {
        return output_light(below_horizon(maps, ray));
    }
    if (ray.z >= 0.) {
        auto sky = maps.dome.sample(linear_filter, ray, level(0.)).rgb;
        auto delta = length(ray - maps.flight.sun.xyz);
        float3 radiance;
        if (maps.flight.solar.z < 0.) {
            radiance = moon(maps, ray, sky, delta);
        } else if (regional_scene(maps)) {
            // The halo is in the captured radiance. Keep only the 0.53°
            // solar disc analytic so it stays sharp through a camera roll.
            auto disc = 1. - smoothstep(0.0038, 0.0055, delta);
            auto gain = choose(1., 1. + maps.flight.ambient.r * 2.7, place_id(maps) == 4.);
            radiance = sky * gain + maps.flight.key.rgb * (12. * disc);
        } else {
            radiance = sky + maps.flight.key.rgb * (10. * (1. - smoothstep(0.008, 0.010, delta)) +
                                                     0.79 * exp(-26. * delta));
        }
        return output_light(fogged_sky(maps, radiance, ray, eye.z));
    }
    if (maps.flight.effects.y > 0.) {
        return float4(0.);
    }
    if (regional_scene(maps)) {
        return output_light(airlight(maps, ray));
    }
    if (distance > 800.) {
        return output_light(airlight(maps, ray));
    }
    return output_light(ground(maps, p, aa, ray, distance, dx, dy));
}

} // namespace scene
