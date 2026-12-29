// All bench measurements are millimetres. The lens operates in metres.
struct BenchCamera {
    float4x4 vp;
    float4 eye, frame, animation;
    float4x4 open, close;
};
struct BenchSurface {
    float4 clip [[position]];
    float3 p, n;
    float4 paint;
    float3 st;
};
struct BenchOutput {
    half4 radiance [[color(0)]];
    half depth [[color(1)]];
};

namespace bench {
template <typename T> inline T choose(T a, T b, bool condition) {
    return condition ? b : a;
}
inline float2 choose(float2 a, float2 b, bool2 mask) {
    return select(a, b, mask);
}
constant float3 LAMP(311, 57, 455);
constant float3 DOWN(0, 0, -1);
constant float3 LIGHT(0.47, 1, 0.36);
constant float2 TABLE(900, 450);
constexpr sampler blocker(filter::linear, compare_func::less_equal, address::clamp_to_edge);
constexpr sampler grain(filter::linear, mip_filter::linear, address::repeat);
constexpr sampler lens_filter(filter::linear, address::clamp_to_edge);

template <typename T> inline float2 size_of_image(T image) {
    return float2(image.get_width(), image.get_height());
}
inline float4 swatch(texture2d_array<float> material, float2 uv, uint layer, float lod) {
    return material.sample(grain, uv, layer, level(lod));
}
inline float bench_hash(float2 p) {
    auto a = fract(float3(p.xyx) * float3(0.1031, 0.103, 0.0973));
    a += dot(a, a.yzx + 33.33);
    return fract((a.x + a.y) * a.z);
}
inline float bench_noise(float2 p) {
    auto i = floor(p);
    auto f = smoothstep(float2(0.), float2(1.), fract(p));
    return mix(mix(bench_hash(i), bench_hash(i + float2(1., 0.)), f.x),
               mix(bench_hash(i + float2(0., 1.)), bench_hash(i + 1.), f.x), f.y);
}
inline float ink(float d, float w, float aa) {
    return 1. - smoothstep(w - aa, w + aa, abs(d));
}
inline float3 linear(float3 c) {
    return pow(max(c, float3(0.)), float3(2.2));
}

// Intersection length of the view segment with the daylight prism through
// the open garage door. Map the far plane to the same physical aperture.
inline float3 daylight(float3 a, float3 b) {
    auto slope = float2(0.47, 0.36);
    auto u = a.xz + (1760. - a.y) * slope;
    auto v = b.xz + (1760. - b.y) * slope;
    auto delta = v - u + float2(0.0001);
    auto t0 = (float2(340., -850.) - u) / delta;
    auto t1 = (float2(2540., 1188.) - u) / delta;
    auto near = max(min(t0, t1), float2(0.));
    auto far = min(max(t0, t1), float2(1.));
    auto lo = max(near.x, near.y);
    auto hi = min(far.x, far.y);
    auto thickness = max(0., hi - lo);
    // Two bands of hard sun through the garden canopy.
    auto l = (float2(615., 1038.) - u.x) / delta.x;
    auto r = (float2(775., 1136.) - u.x) / delta.x;
    auto bands = max(float2(0.), min(max(l, r), float2(hi)) - max(min(l, r), float2(lo)));
    auto lit = smoothstep(340., 445., v.x) * (1. - smoothstep(1120., 1188., v.y));
    return float3(thickness * 0.17 + bands.x + bands.y, lit, v.x);
}
inline float3 shadow(float3 p, float3 l) {
    return float3((p.xy - p.z * l.xy / l.z) / TABLE, 0.75 - p.z / 740.);
}

inline float contact(float3 p, depth2d<float> clearance) {
    if (abs(p.x) > 871. || abs(p.y) > 431.) {
        return 1.;
    }
    auto uv = 0.5 - p.xy / (2. * TABLE);
    auto reach = mix(38., 16., smoothstep(134., 184., p.x));
    auto total = 0.;
    for (auto k = 0; k < 18; k++) {
        auto a = 2.4 * float(k);
        auto t = float(k) / 17.;
        auto r = 0.52 + t * t * reach * 0.52;
        total += clearance.sample_compare(blocker, uv + float2(cos(a), sin(a)) * r / (2. * TABLE),
                                          (p.z + 5.7 + 2.6 * r) / 256.);
    }
    return 0.065 + 0.935 * pow(total / 18., 1.61);
}

// Keep each shadow tap independent. On Metal, folding the spiral
// at compile time also avoids evaluating sin and cos per pixel.
inline float2 offset(float k) {
    return float2(cos(2.4 * k), sin(2.4 * k)) * sqrt(k * 0.091);
}

inline float visible(depth2d<float> map, float3 source, float3 p, float3 n, float softness) {
    auto q = shadow(p + n * 0.57, source);
    if (max(abs(q.x), abs(q.y)) > 0.977) {
        return 1.;
    }
    auto uv = q.xy * float2(0.5, -0.5) + 0.5;
    auto depth = map.read(uint2(uv * size_of_image(map)));
    auto extent = clamp((q.z - depth) * 740., 0., 67.);
    auto scale = choose(0., mix(15., 6.4, smoothstep(134., 184., p.x)), p.z <= 3.1 && n.z > 0.85);
    auto penumbra = (0.51 + max(extent, scale) * softness) / (2. * TABLE);
    auto ref_z = q.z - 0.001;
    auto total = map.sample_compare(blocker, uv, ref_z) +
                 map.sample_compare(blocker, uv + offset(1.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(2.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(3.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(4.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(5.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(6.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(7.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(8.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(9.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(10.) * penumbra, ref_z) +
                 map.sample_compare(blocker, uv + offset(11.) * penumbra, ref_z);
    return total / 12.;
}

} // namespace bench
vertex float4 bench_cast(uint ix [[vertex_id]], device const Airframe *vertices [[buffer(1)]],
                         constant float4 &projector [[buffer(0)]]) {
    const auto v = vertices[ix];
    if (v.swatch.w == 5 || v.swatch.w == 7) return float4(0, 0, -1, 1);
    float3 p = float3(v.p) + projector.xyz;
    if (projector.w == 1) return float4(p.xy * float2(-1, 1) / bench::TABLE, (p.z + 4) / 256, 1);
    return float4(bench::shadow(p, projector.w == 2 ? bench::LIGHT : bench::LAMP), 1);
}
vertex BenchSurface bench_room(uint ix [[vertex_id]], device const Airframe *vertices [[buffer(1)]],
                               constant BenchCamera &camera [[buffer(0)]]) {
    const auto v = vertices[ix];
    float3 point = v.p;
    return {camera.vp * float4(point * 0.001f, 1), point, v.n, v.swatch, v.rotor};
}
fragment half4 bench_imprint(float4 pixel [[position]], depth2d<float> lamp_map [[texture(0)]],
                             depth2d<float> clearance [[texture(1)]], depth2d<float> sun_map [[texture(2)]]) {
    using namespace bench;
    auto xy = (pixel.xy / size_of_image(lamp_map) - 0.5) * (2. * TABLE);
    auto mat = all(abs(xy - float2(95., 0.)) < float2(365., 185.));
    auto p = float3(xy, choose(0., 3., mat));
    auto up = float3(0., 0., 1.);
    auto lamp = visible(lamp_map, LAMP, p, up, 0.11);
    auto sun = visible(sun_map, LIGHT, p, up, 0.075);
    auto to_lamp = LAMP - p;
    auto key = normalize(to_lamp);
    auto cone = smoothstep(0.49, 0.95, dot(key, normalize(LAMP)));
    auto power = 1.53 * cone * cone * min(1.53, 310000. / dot(to_lamp, to_lamp)) * lamp;
    auto window = daylight(p - float3(0., 0., 1.), p);
    auto mottled = bench_noise(float2(window.z * 0.011, p.y * 0.002));
    auto spill = window.y * (0.31 + 1.24 * smoothstep(0.39, 0.87, mottled)) * sun;
    auto irradiance = float3(0.11, 0.15, 0.23) * 0.94 + float3(1., 0.78, 0.53) * power * key.z +
                      float3(1.34, 1.12, 0.81) * spill * normalize(LIGHT).z;
    auto occlusion = contact(p, clearance);
    if (!mat) {
        auto edge = max(abs(p.x - 95.) - 365., abs(p.y) - 185.);
        occlusion *= 0.46 + 0.54 * smoothstep(0., 8., edge);
        occlusion *= 0.15 + 0.85 * smoothstep(88., 122., length(p.xy - float2(673., 265.)));
    }
    auto indirect = mix(0.17, 1., 0.52 * lamp + 0.48 * sun);
    return half4(half3(sqrt(0.25 * irradiance * occlusion)), half(indirect * occlusion));
}

namespace bench {
inline float3 workshop(float3 p, constant BenchCamera &camera, texture2d_array<float> material) {
    auto uv = float2(0.626, 0.476) + p.xz / float2(5840., -3286.);
    // The crane's wider entry sees the sides on panoramic displays.
    // Ease into the dark wings without mirroring the garden threshold.
    auto fringe = max(abs(uv - 0.5) - 0.37, float2(0.));
    auto coord = clamp(uv, float2(0.13), float2(0.87)) + sign(uv - 0.5) * 0.13 * (1. - exp(-fringe / 0.13));
    auto outside = max(fringe - 0.13, float2(0.));
    auto shimmer =
        float2(sin(p.z * 0.008 + camera.animation.x), cos(p.x * 0.013 + camera.animation.x * 0.64));
    auto foliage = smoothstep(0.756, 0.797, coord.x) * (1. - smoothstep(0.43, 0.71, coord.y));
    auto wall = linear(
        swatch(material, clamp(coord + shimmer * foliage * 0.00087, float2(0.002), float2(0.998)), 0, 0.)
            .rgb);
    auto sunlight = smoothstep(0.714, 0.763, uv.x);
    return wall * mix(0.66, 2.1, sunlight) * exp(-17. * length(outside));
}

// Broad workshop reflections use a blurred sample of the same back wall.
// The garage aperture and task lamp form the other two light sources.
inline float panel(float3 r, float3 axis, float w, float h, float soft) {
    auto x = normalize(cross(axis, DOWN));
    auto y = cross(axis, x);
    auto d = max(abs(float2(dot(r, x), dot(r, y))) - float2(w, h), float2(0.));
    return exp(-dot(d, d) / (0.0005 + soft * soft * 0.16)) * smoothstep(0.38, 0.96, dot(r, axis));
}

inline float3 specular(float3 r, float rough, float3 key, float3 sun, texture2d_array<float> material) {
    auto uv = clamp(float2(0.62, 0.46) + r.xz * float2(0.46, -0.43), float2(0.03), float2(0.97));
    auto image = linear(swatch(material, uv, 0, 1.1 + rough * 6.).rgb);
    auto lamp = pow(saturate(dot(r, key)), 8. / (0.025 + rough * rough));
    auto portal = panel(r, normalize(float3(-0.49, 0.77, 0.48)), 0.24, 0.08, rough);
    auto fill = panel(r, normalize(float3(0.19, -0.87, 0.42)), 0.082, 0.48, rough);
    auto rim = panel(r, sun, 0.1, 0.49, rough);
    auto edge = panel(r, normalize(float3(-0.89, -0.42, 0.14)), 0.03, 0.26, rough);
    return image * 1.35 + float3(1., 0.68, 0.46) * (lamp * 14. + rim * 3.5) +
           float3(1., 0.88, 0.69) * portal * 2.7 + float3(0.83, 0.91, 1.) * (fill * 2.7 + edge * 4.9);
}

inline float3 illuminate(BenchSurface i, float3 eye, float3 window, constant BenchCamera &camera,
                         depth2d<float> lamp_map, depth2d<float> sun_map, texture2d_array<float> material,
                         texture2d<float> table_light) {
    auto p = i.p;
    auto view = normalize(eye - p);
    auto n = normalize(i.n);
    auto kind = round(i.paint.w);
    auto base = i.paint.rgb;
    auto uv = choose(choose(p.xz, p.yz, abs(n.x) > abs(n.y)), p.xy, abs(n.z) > 0.6);
    auto aa = max(0.03, length(fwidth(uv)) * 0.33);
    auto level = log2(aa * 2.15);
    auto label_level = log2(max(1., length(fwidth(i.st.xy)) * 1550.));
    if (kind == 17.) {
        auto beneath = exp(-0.0024 * max(0., abs(p.x) - 740.) - 0.0048 * max(0., p.z + 1120.));
        return workshop(p, camera, material) * (1. - 0.89 * beneath);
    }
    auto metallic = kind == 12.;
    auto rough = choose(0.47, 0.17, metallic);
    if (kind == 10.) {
        auto u = uv / float2(915., -915.) + float2(0.465, 0.714);
        auto timber = swatch(material, u, 2, level + 1.);
        auto micro = swatch(material, u, 3, level + 1.);
        base = timber.rgb * float3(1.05, 1.08, 1.18) * timber.a;
        auto scratches = bench_noise(float2(uv.x * 0.16, uv.y * 1.6)) - 0.5;
        auto slope = (micro.xy - 0.5) * float2(1.12, -1.12);
        n = normalize(n + choose(float3(slope.x, 0., slope.y), float3(slope, 0.), abs(n.z) > 0.7));
        rough = clamp(micro.z * 0.675 + scratches * 0.13, 0.18, 0.76);
    }
    if (kind == 11. && n.z > 0.8) {
        auto u = (uv - float2(95., 0.)) / float2(730., -370.) + 0.5;
        base = swatch(material, u, 1, level + 2.).rgb * 1.33;
        auto coarse = bench_noise(uv * 1.85) - 0.5;
        auto grainy = bench_hash(floor(uv * 6.8)) - 0.5;
        auto wear = bench_noise(uv * 0.061) - 0.5;
        auto fine = 1. - smoothstep(0.12, 0.4, aa);
        auto score = ink(fract(uv.x * 0.12 + uv.y * 0.043) - 0.5, 0.013, aa * 0.12);
        base *= 1. + 0.078 * wear + 0.128 * coarse + 0.17 * grainy * fine +
                0.07 * score * smoothstep(0.18, 0.38, wear);
        n = normalize(n + float3(coarse, grainy * fine, 0.) * 0.135);
        rough = 0.52 + 0.09 * coarse;
    }
    if ((kind == 10. || kind == 11.) && p.z < 3.1 && n.z > 0.8) {
        // Radiance and contact in worktop space. Only the fine normal
        // response and the reflection of the softboxes move with the eye.
        auto baked = table_light.sample(grain, p.xy / (2. * TABLE) + 0.5, metal::level(0.));
        auto direct = 4. * baked.rgb * baked.rgb;
        auto key = normalize(LAMP - p);
        auto sun = normalize(LIGHT);
        auto r = reflect(-view, n);
        auto uv_wall = clamp(float2(0.62, 0.46) + r.xz * float2(0.46, -0.43), float2(0.03), float2(0.97));
        auto wall = swatch(material, uv_wall, 0, 1.1 + rough * 6.).rgb;
        auto lamp = pow(saturate(dot(r, key)), 8. / (0.025 + rough * rough));
        auto rim = panel(r, sun, 0.1, 0.49, rough);
        auto portal = panel(r, normalize(float3(-0.49, 0.77, 0.48)), 0.24, 0.08, rough);
        auto sheen = wall * wall * 1.16 + float3(1., 0.68, 0.46) * (lamp * 14. + rim * 3.5) +
                     float3(1., 0.88, 0.69) * portal * 2.7;
        auto nv = 1. - saturate(dot(view, n));
        auto fresnel = 0.038 + 0.962 * nv * nv * nv * nv * nv;
        auto relief = 1. + dot(n.xy, key.xy + sun.xy * 0.34);
        return linear(base) * direct * relief + sheen * (fresnel * (1. - rough * 0.77) * 0.86 * baked.a);
    }
    if (kind == 19.) {
        auto bar = step(0.36, bench_hash(float2(floor(uv.x * 1.6), 2.)));
        base *= 1. - 0.56 * bar * step(fract(uv.y / 12.), 0.35);
    }
    if (kind == 20.) {
        base *= 0.9 + 0.1 * sin(uv.x * 6. + uv.y * 5.);
    }
    if (kind == 14.) {
        rough = 0.215;
    }
    if (kind == 25.) {
        rough = 0.165;
    }
    if (kind == 21. || kind == 22.) {
        base = swatch(material, i.st.xy, 4, label_level).rgb;
        rough = 0.32;
    }
    if (kind == 24.) {
        auto worn = swatch(material, uv * 0.002, 3, level + 1.).w;
        auto edge = pow(1. - abs(n.y), 3.);
        base = mix(base, float3(0.51, 0.29, 0.18), smoothstep(0.55, 0.79, worn + edge * 0.13));
        rough = 0.47;
    }
    if (kind > 11.) {
        auto scuff = bench_noise(uv * 1.58) - 0.5;
        auto brushed = bench_hash(floor(uv * float2(0.15, 10.))) - 0.5;
        base *= 1. + 0.086 * scuff;
        rough += 0.076 * scuff + 0.044 * brushed;
        n = normalize(n + float3(scuff, brushed, 0.) * 0.046);
    }
    auto to_lamp = LAMP - p;
    auto key = normalize(to_lamp);
    auto cone = smoothstep(0.49, 0.95, dot(key, normalize(LAMP)));
    auto sun = normalize(LIGHT);
    auto shadowed = visible(lamp_map, LAMP, p, n, 0.11);
    auto daylight_weight = visible(sun_map, LIGHT, p, n, 0.075);
    auto key_power = 1.53 * cone * cone * min(1.53, 310000. / max(1000., dot(to_lamp, to_lamp))) * shadowed;
    auto t = camera.animation.x;
    auto mottled =
        bench_noise(float2(window.z * 0.011 + sin(t * 0.19) * 0.07, p.y * 0.002 + cos(t * 0.37) * 0.052));
    auto spill = window.y * (0.31 + 1.24 * smoothstep(0.39, 0.87, mottled)) * daylight_weight;
    auto under = 1. - 0.93 * smoothstep(0., 354., -p.z);
    auto sky = float3(0.11, 0.15, 0.23) * (0.67 + 0.27 * n.z) * under;
    auto soft = float3(1., 0.78, 0.53) * key_power;
    auto rim = float3(1.34, 1.12, 0.81) * spill;
    auto brdf = saturate(dot(n, key)) * soft + saturate(dot(n, sun)) * rim;
    auto r = reflect(-view, n);
    auto sheen = specular(r, rough, key, sun, material);
    auto pigment = linear(base);
    auto spec = choose(float3(0.038), pigment, metallic);
    auto fresnel = mix(spec, float3(1.), pow(1. - saturate(dot(view, n)), 5.));
    auto glint = choose(0.86, 1.85, kind == 25. || kind == 14.);
    auto indirect = mix(0.17, 1., 0.52 * shadowed + 0.48 * daylight_weight);
    auto reflection = fresnel * sheen * (1. - rough * 0.77) * indirect * glint;
    auto c = pigment * (sky + brdf) + reflection;
    if (metallic) {
        auto edge = pow(1. - saturate(dot(n, view)), 2.);
        c = reflection + pigment * (sky * 0.51 + brdf * 0.112 + 0.072 * smoothstep(-0.1, 0.3, r.z)) +
            edge * 0.085;
    }
    if (kind == 15.) {
        c = pigment * 4.4;
    }
    if (kind == 26.) {
        auto radial = length(p - LAMP);
        c = float3(1., 0.56, 0.24) * mix(13., 0.95, smoothstep(0., 104., radial));
    }
    if (kind == 22.) {
        c = pigment * 2.05 + reflection * 0.42;
    }
    if (kind == 24.) {
        c *= 0.41 + 0.58 * smoothstep(-247., -71., p.z);
    }
    return c;
}

} // namespace bench

fragment BenchOutput bench_paint(BenchSurface i [[stage_in]], constant BenchCamera &camera [[buffer(0)]],
                                 depth2d<float> lamp_map [[texture(0)]],
                                 depth2d<float> sun_map [[texture(2)]],
                                 texture2d_array<float> material [[texture(3)]],
                                 texture2d<float> table_light [[texture(4)]]) {
    using namespace bench;
    auto p = i.p;
    auto eye = camera.eye.xyz * 1000.;
    auto window = daylight(eye, p);
    auto c = illuminate(i, eye, window, camera, lamp_map, sun_map, material, table_light);
    // In-scattering from the open door and the warm desk shade.
    auto sun = normalize(LIGHT);
    auto ray = normalize(p - eye);
    auto dist = length(p - eye);
    auto closest = eye + ray * clamp(dot(LAMP - eye, ray), 0., dist);
    auto halo = length(closest - LAMP);
    auto reaches = choose(0.0, 1.0, dot(p - LAMP, LAMP) < 0. || length(p - eye) > length(LAMP - eye) + 60.);
    c += float3(1., 0.93, 0.76) * window.x * min(dist, 3300.) * 0.00013 *
         pow(saturate(0.51 + 0.49 * dot(ray, sun)), 3.);
    // Project the ray onto the plane normal to the lamp. Approximate
    // the cone by its Gaussian section at closest approach. Integrating
    // that section between the eye and the surface avoids marching in air.
    auto axis = normalize(LAMP);
    auto h0 = dot(LAMP - eye, axis);
    auto slope = dot(ray, axis);
    auto u = LAMP - eye - axis * h0;
    auto v = ray - axis * slope;
    auto speed2 = max(0.0001, dot(v, v));
    auto mid = clamp(dot(u, v) / speed2, 0., dist);
    auto h = max(0., h0 - mid * slope);
    auto width = 48. + 0.19 * h;
    auto radial = u - v * mid;
    auto sigma = width * rsqrt(speed2 + 0.037);
    auto t = float2(mid, dist - mid) / sigma;
    auto integral = dot(t * rsqrt(t * t + 1.57), float2(1.2533)) * sigma;
    auto fog =
        integral * exp(-0.004 * h - 0.5 * dot(radial, radial) / (width * width)) * smoothstep(0., 55., h);
    c += float3(1., 0.69, 0.36) * (0.000352 * fog + reaches * 0.37 * exp(-halo * 0.009));
    return {half4(half3(c), 1), half(i.clip.z)};
}

fragment float4 bench_prefilter(float4 point [[position]], texture2d<float> scene [[texture(0)]]) {
    using namespace bench;
    auto size = float2(size_of_image(scene));
    auto uv = point.xy / ceil(size / 3.);
    auto d = float2(0.667) / size;
    auto e = d * float2(1., -1.);
    return 0.25 *
           (scene.sample(lens_filter, uv + d, level(0.0)) + scene.sample(lens_filter, uv - d, level(0.0)) +
            scene.sample(lens_filter, uv + e, level(0.0)) + scene.sample(lens_filter, uv - e, level(0.0)));
}

namespace bench {
inline float3 iris(texture2d<float> image, float2 uv, float2 r) {
    auto x = float2(r.x, 0.);
    auto y = r * float2(0.5, 0.866);
    auto z = r * float2(-0.5, 0.866);
    auto ring = image.sample(lens_filter, uv + x, level(0.0)).rgb +
                image.sample(lens_filter, uv - x, level(0.0)).rgb +
                image.sample(lens_filter, uv + y, level(0.0)).rgb +
                image.sample(lens_filter, uv - y, level(0.0)).rgb +
                image.sample(lens_filter, uv + z, level(0.0)).rgb +
                image.sample(lens_filter, uv - z, level(0.0)).rgb;
    return (ring + 1.5 * image.sample(lens_filter, uv, level(0.0)).rgb) / 7.5;
}

// Project ten points on one golden-angle spiral through the moving
// pupil. Resolve the lens footprint once so the sampler is uniform
// over the exposure and every tap can start independently.
inline float3 shutter(texture2d<float> image, float2 uv, float2 delta, float2 aperture) {
    const float2x2 turn(float2(-0.73737, 0.67549), float2(-0.67549, -0.73737));
    const float2 a = float2(0.577, 0.411);
    const float2 b = turn * a;
    const float2 c = turn * b;
    const float2 d = turn * c;
    const float2 e = turn * d;
    const float2 f = turn * e;
    const float2 g = turn * f;
    const float2 h = turn * g;
    const float2 i = turn * h;
    const float2 j = turn * i;
    auto color = image.sample(lens_filter, uv + aperture * a, level(0.0)).rgb +
                 image.sample(lens_filter, uv + delta + aperture * b, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 2. * delta + aperture * c, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 3. * delta + aperture * d, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 4. * delta + aperture * e, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 5. * delta + aperture * f, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 6. * delta + aperture * g, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 7. * delta + aperture * h, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 8. * delta + aperture * i, level(0.0)).rgb +
                 image.sample(lens_filter, uv + 9. * delta + aperture * j, level(0.0)).rgb;
    return color * 0.1;
}

} // namespace bench

fragment float4 bench_focus(float4 point [[position]], constant BenchCamera &camera [[buffer(0)]],
                            texture2d<float> scene [[texture(0)]], texture2d<float> lens_depth [[texture(1)]],
                            texture2d<float> soft_scene [[texture(2)]]) {
    using namespace bench;
    auto size = float2(size_of_image(scene));
    auto uv = point.xy / size;
    // Reverse infinite depth is near / distance. The thin-lens circle of
    // confusion is proportional to |1 - focal distance / pixel distance|.
    auto z = lens_depth.read(uint2(point.xy)).r;
    auto distance = camera.animation.z;
    auto coc = abs(1. - distance * z / 0.007);
    auto blur = mix(0.0045, 0.0095, camera.frame.w) * smoothstep(0.135, 0.62, coc);
    auto radius = size.y * blur;
    float3 c;
    // Both endpoints are projections of the same visible world-space
    // point during one shutter exposure. A slide across the bench gives
    // larger streaks on the near tools than on the wall behind them.
    auto path = float2(0.);
    if (camera.animation.y > 0.) {
        auto clip = float4((uv - 0.5) * float2(2., -2.), z, 1.);
        auto a = camera.open * clip;
        auto b = camera.close * clip;
        path = (b.xy / max(0.1, b.w) - a.xy / max(0.1, a.w)) * float2(0.5, -0.5) * size;
    }
    if (dot(path, path) > 1.) {
        // Clip the exposure interval at the edges of the sensor. Sampling
        // a clamped border pixel repeatedly would drag a solid stripe.
        auto step = abs(path) + 0.0001;
        auto before = choose(size - point.xy, point.xy, path > float2(0.)) / step;
        auto after = choose(point.xy, size - point.xy, path > float2(0.)) / step;
        auto lo = -min(0.5, min(before.x, before.y));
        auto hi = min(0.5, min(after.x, after.y));
        auto broad = dot(path, path) > 144. || radius > 2.6;
        auto step_uv = (hi - lo) * 0.1 * path / size;
        auto start = uv + lo * path / size + step_uv * bench_hash(floor(point.xy));
        if (broad) {
            c = shutter(soft_scene, start, step_uv, radius / size);
        } else {
            c = shutter(scene, start, step_uv, radius / size);
        }
    } else if (radius > 2.6) {
        c = iris(soft_scene, uv, 0.72 * radius / size);
    } else if (radius > 0.35) {
        c = iris(scene, uv, 0.74 * radius / size);
    } else {
        c = scene.read(uint2(point.xy)).rgb;
    }
    auto off = (uv - 0.5) * 1.31;
    c *=
        float3(1., 0.984, 0.963) * max(0.34, 1. - 0.49 * dot(off, off)) * (0.94 + 0.042 * camera.animation.w);
    auto mapped = (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14);
    return float4(saturate(mapped), 1.);
}

struct BenchMote {
    float4 clip [[position]];
    float2 uv;
    float glow;
};
vertex BenchMote bench_dust(uint corner [[vertex_id]], uint index [[instance_id]],
                            constant BenchCamera &camera [[buffer(0)]]) {
    using namespace bench;
    constexpr float2 corners[] = {{-1, 1}, {-1, -1}, {1, -1}, {-1, 1}, {1, -1}, {1, 1}};
    auto seed = float(index);
    auto a = bench_hash(float2(seed, 0.11));
    auto b = bench_hash(float2(seed, 0.26));
    auto c = bench_hash(float2(seed, 0.79));
    auto t = camera.animation.x;
    auto drift = float3(0.026 * sin(7. * b + 0.89 * t), 0.018 * cos(18. * a + 0.74 * t),
                        0.029 * sin(9. * a + 1.26 * t));
    auto spread = choose(float3(1.62, 1.4, 0.92), float3(0.76, 0.55, 0.34), index > 1400u);
    auto p = float3(a - 0.43, b - 0.35, c) * spread + drift;
    auto uv = corners[corner];
    auto d = LAMP - p * 1000.;
    auto weight = smoothstep(0.62, 0.98, dot(normalize(d), normalize(LAMP)));
    auto shaft = daylight(p * 1000., p * 1000. + float3(0., 0., 1.)).x;
    auto light = (weight + shaft * 0.41) * smoothstep(0.1, 0.56, distance(camera.eye.xyz, p));
    auto clip = camera.vp * float4(p, 1.);
    auto radius = (0.00048 + 0.0012 * a * b) * max(0.68, camera.frame.w) * min(1., clip.w * 2.33);
    clip = float4(clip.xy + uv * radius * float2(length(camera.vp[1].xy), 1.9), clip.zw);
    return {clip, uv, light * (0.33 + 0.37 * c)};
}

fragment half4 bench_particle(BenchMote i [[stage_in]]) {
    return half4(1, 0.9, 0.7, i.glow * (1 - smoothstep(0.0f, 1.0f, dot(i.uv, i.uv))));
}

// Each parked airframe has four lights in its own 1536-pixel depth atlas.
struct Mount {
    float4 center;
    float4 prop;
};
namespace bench {
constant float3 BENCH_LAMP(0.311, 0.057, 0.455);
inline float key_extent(constant Mount &m) {
    return max(60.0f, 196.0f * m.prop.y / 63.5f);
}
inline float schlick(float c) {
    auto t = 1. - saturate(c);
    auto t2 = t * t;
    return t2 * t2 * t;
}

inline float3 fresnel(float c, float3 f0) {
    return f0 + (1. - f0) * schlick(c);
}

// GGX distribution times pi. Stretch the tangent axes reciprocally so the
// total projected area is unchanged when a brushed finish is selected.
inline float ggx_denominator(float3 n, float3 h, float nh, float a, float brush) {
    auto d = 1. + nh * nh * (a * a - 1.);
    if (brush > 0.) {
        auto axis = choose(float3(0., 0., 1.), float3(0., 1., 0.), abs(n.z) > 0.95);
        auto t = normalize(cross(axis, n));
        auto aspect = 1. - 0.68 * brush;
        auto slope = float3(dot(h, t) * aspect, dot(h, cross(n, t)) / aspect, nh * a);
        d = dot(slope, slope);
    }
    return max(d * d, 1e-8);
}

// Combine GGX and Smith before taking the reciprocal. Keep their two
// grazing-angle limits separate, including for the clear coat.
inline float specular(float3 n, float3 h, float nh, float nv, float nl, float a, float brush) {
    auto smith = max(2. * nl * nv * (1. - a) + a * (nl + nv), 0.0001);
    return (0.5 * a * a) / (smith * ggx_denominator(n, h, nh, a, brush));
}

// The four quadrants of the cached self-shadow hold the lamp, daylight,
// a soft overhead source and a cool strip above the parts shelves.
inline float3 bench_axis(constant Mount &m, uint i) {
    if (i == 0u) {
        return normalize(BENCH_LAMP - m.center.xyz);
    }
    if (i == 1u) {
        return normalize(float3(0.47, 1., 0.36));
    }
    if (i == 2u) {
        return normalize(float3(-0.15, -0.23, 1.));
    }
    return normalize(float3(-0.19, -1., 0.49));
}

inline float3 bench_shadow(constant Mount &m, float3 p, uint i) {
    auto light = bench_axis(m, i);
    auto right = normalize(cross(float3(0., 0., 1.), light));
    auto up = cross(light, right);
    auto centre = float2(float(i & 1u) - 0.5, 0.5 - float(i >> 1u));
    auto ray = float3(dot(p, right), dot(p, up), -dot(p, light));
    return float3(centre, 0.5) + ray / (2. * key_extent(m));
}

inline float bench_visible(depth2d<float> key_shadow, constant Mount &m, float3 p, float3 n, uint i) {
    auto q = bench_shadow(m, p + 0.0026 * key_extent(m) * n, i);
    auto uv = q.xy * float2(0.5, -0.5) + 0.5;
    auto occluder = key_shadow.read(uint2(uv * size_of_image(key_shadow)));
    auto spread = choose(0.12, 0.04, i == 1u);
    auto width = clamp(spread * (q.z - occluder), 0.00052, 0.007);
    auto reference_depth = q.z - 0.00091;
    // The hardware comparison already filters four texels at the narrowest
    // penumbra. Only a separated blocker needs a wider kernel.
    auto centre = key_shadow.sample_compare(blocker, uv, reference_depth);
    if (width <= 0.00053) {
        return centre;
    }
    auto d = float2(0.73, 0.26) * width;
    auto e = float2(-d.y, d.x);
    return 0.2 * (centre + key_shadow.sample_compare(blocker, uv + d, reference_depth) +
                  key_shadow.sample_compare(blocker, uv - d, reference_depth) +
                  key_shadow.sample_compare(blocker, uv + e, reference_depth) +
                  key_shadow.sample_compare(blocker, uv - e, reference_depth));
}

// Project a reflected ray onto the open door and the bench. These landmarks
// stay still in the coating and lens reflections while the crane moves.
inline float3 bench_reflection(constant Mount &m, float3 p, float3 r, float rough) {
    auto window = p.xz + (1.76 - p.y) * r.xz / max(r.y, 0.001);
    auto edge = abs(window - float2(1.44, 0.169)) - float2(1.1, 1.019);
    auto blur = rough * rough + 0.025;
    auto door = (1. - smoothstep(-blur, blur, max(edge.x, edge.y))) * smoothstep(0., 0.27, r.y);
    auto sky = mix(float3(0.48, 0.77, 0.41), float3(1.76, 2.14, 2.57),
                   smoothstep(-0.1 - blur, 0.51 + blur, window.y + 0.11 * sin(window.x * 6.)));
    auto ground = p.xy + p.z * r.xy / max(-r.z, 0.001);
    auto mat = abs(ground - float2(0.095, 0.)) - float2(0.365, 0.185);
    auto wood = mix(float3(0.086, 0.16, 0.18), float3(0.28, 0.151, 0.069),
                    smoothstep(-0.14 * blur, 0.14 * blur, max(mat.x, mat.y)));
    auto ceiling = float3(0.163, 0.112, 0.091) + float3(0.23, 0.186, 0.136) * max(0., r.z);
    auto room = mix(wood, ceiling, smoothstep(-0.14 - blur, 0.07 + blur, r.z));
    // Narrow bright breaks between the door, lintel and shelves. At a
    // 5 mm radius these turn into vertical streaks on each motor bell.
    auto shelf = strip_light(r, bench_axis(m, 3u), blur * 0.16) * float3(1.9, 1.61, 1.47);
    auto seam = strip_light(r, normalize(float3(-0.37, 0.89, -0.39)), blur * 0.081) +
                0.46 * strip_light(r, normalize(float3(0.36, -0.8, 0.035)), blur * 0.12);
    auto jamb = (1. - smoothstep(0.028, 0.032 + blur, abs(edge.x))) * (1. - smoothstep(-0.11, 0., edge.y)) *
                smoothstep(0.01, 0.15, r.y);
    auto trim = float3(2.83, 2.38, 1.96) * (seam + 0.52 * jamb);
    auto vertical = abs(float2(0.56 * r.x + 0.828 * r.y, 0.24 * r.x - 0.971 * r.y));
    auto bars = 1. - smoothstep(float2(0.017, 0.007), float2(0.057, 0.025) + blur, vertical);
    auto posts = (bars.x + 0.62 * bars.y) * (1. - smoothstep(0.46, 0.69, abs(r.z + 0.071)));
    auto glint = posts * float3(2.68, 1.95, 1.52);
    return (room + door * sky + shelf + trim + glint) / (1. + 4.7 * blur);
}

inline float3 bench_direct(float3 n, float3 v, float3 l, float3 f0, float a, float brush) {
    auto h = normalize(v + l);
    auto nh = saturate(dot(n, h));
    auto nl = saturate(dot(n, l));
    auto nv = max(dot(n, v), 0.029);
    return fresnel(dot(v, h), f0) * specular(n, h, nh, nv, nl, a, brush) * nl;
}

// Break up long highlights with the scuffs that accumulate at the tips.
// Each patch contains a different mark in the local grain direction.
inline float scoring(float2 p, float foot) {
    auto grid = p * float2(0.122, 0.572);
    auto rnd = hash(floor(grid));
    auto q = fract(grid) - 0.5;
    auto width = max(0.027, 0.35 * foot);
    auto y = q.y + q.x * (fract(rnd * 41.) - 0.5) * 1.1 + 0.43 * (fract(rnd * 129.) - 0.5);
    auto taper = 1. - smoothstep(0.08, 0.38, abs(q.x));
    auto ink = 1. - smoothstep(0., width, abs(y));
    return ink * taper * smoothstep(0.71, 0.94, rnd) * min(1., 0.081 / width);
}

// Nylon webbing and carbon prepreg are both woven. Alternate two-over-two
// tows on the plate and individual, rounder loops on the straps.
inline float3 textile(float2 uv, float foot, bool strap) {
    auto diagonal = float2(uv.x + uv.y, uv.y - uv.x) * 0.313;
    auto grid = choose(diagonal, uv * float2(1.12, 0.96), strap);
    auto along = fract(dot(floor(grid), float2(choose(0.25, 0.5, strap)))) < 0.5;
    auto uvw = choose(grid, grid.yx, along);
    auto t = fract(uvw.x);
    auto roll = sin(3.141593 * t);
    auto profile = cos(3.141593 * t) * sin(3.141593 * fract(uvw.y));
    auto fiber = sin(6.283185 * uvw.x * 4.) * (1. - smoothstep(0.11, 0.32, foot));
    auto grain = hash(floor(grid));
    auto bright = choose(0.56, 1.39, along) + grain * 0.45;
    auto sheen = (0.22 + 0.78 * roll) * bright + 0.073 * fiber;
    auto fade = 1. - smoothstep(0.28, 1.3, foot * choose(0.46, 1.08, strap));
    return mix(float3(0.89, 0., 0.), float3(sheen, choose(float2(profile, 0.), float2(0., profile), along)),
               fade);
}

inline float4 bench_material(depth2d<float> key_shadow, constant Mount &m, Surface s, float3 normal, float3 v,
                             float3 base, float kind, float soft, bool metallic, float opacity) {
    auto local = (s.point - m.center.xyz) * 1000.;
    auto scale = clamp(57. / m.prop.y, 1., 2.92);
    auto uv = planar(local, normal) * scale;
    auto cell = length(fwidth(uv));
    auto curvature = min(1., length(fwidth(normal)));
    auto fine = 1. - smoothstep(0.19, 0.86, cell);
    auto grain = (noise(uv * 2.75) - 0.5) * fine;
    auto mould = noise(uv * 0.48) - 0.5;
    auto finger = noise(uv * 0.197) - 0.5;
    auto grooves = (noise(uv * float2(0.37, 4.6)) - 0.5) * fine;
    auto rib = sin(local.z * 24.) * (1. - smoothstep(0.055, 0.19, cell));
    auto coat = kind == -1. || kind == 1.;
    auto glass = kind == 5. || kind == -2. || kind == -4.;
    auto lens = kind == 5. || kind == 6.;
    auto brushed = kind == 9.;
    auto tooth = choose(grain, grooves, metallic);
    auto relief = choose(0.078, 0.013, glass || lens);
    auto bump = relief * float3(tooth, mould * 0.42 + grain, tooth + 0.23 * rib);
    auto finish = sqrt(soft) + tooth * 0.072 + 0.051 * mould + 0.046 * finger;
    auto dye = base * (1. + 0.053 * mould + 0.086 * grain + 0.023 * rib);
    auto speck = smoothstep(0.68, 0.91, grain + 0.5);
    auto scar = scoring(uv, cell);
    auto dust = (0.092 * speck + 0.23 * scar) * smoothstep(-0.16, 0.49, mould - finger);
    if (kind == 1. || kind == 4.) {
        auto strap = kind == 4.;
        auto yarn = textile(uv, cell, strap);
        auto cross_section = abs(normal.z) < 0.6 && !strap;
        if (cross_section) {
            auto strata = sin(10.43 * local.z) * (1. - smoothstep(0.2, 0.63, cell));
            dye = float3(0.269, 0.264, 0.26) * (1. + 0.18 * strata + 0.14 * grooves);
            bump.z += 0.12 * strata;
        } else {
            dye = choose(float3(0.272, 0.265, 0.26), float3(0.214, 0.201, 0.197), strap) * yarn.x *
                  (1. + 0.29 * grain);
            auto u = choose(float3(1., 0., 0.), float3(0., 1., 0.), abs(normal.x) > 0.78);
            auto warp = normalize(cross(normal, u));
            bump += choose(0.11, 0.24, strap) * (yarn.y * warp + yarn.z * cross(normal, warp));
        }
        finish = choose(0.248, 0.58, strap) + 0.085 * grain;
        dust += 0.17 * speck + 0.09 * scar;
    }
    if (kind == 3. || kind == -2.) {
        auto blade = kind == 3.;
        auto reach = length(s.local.xy);
        auto angle = atan2(s.local.y, s.local.x);
        auto polar = float2(reach, angle * 0.73) * m.prop.y;
        auto tip = smoothstep(0.71, 1., reach);
        auto lip = smoothstep(0.23, 0.86, 1. - abs(normal.z));
        auto scratch = scoring(polar * float2(0.64, 1.), cell);
        auto touch = saturate(0.84 * tip + 1.23 * lip + curvature);
        auto wear = saturate((touch + 0.27) * (scratch + 0.33 * scar + 0.27 * speck));
        if (blade) {
            dye = float3(0.554, 0.104, 0.119) * (0.94 + 0.119 * mould + 0.133 * finger);
            dye += float3(0.116, 0.135, 0.112) * touch * (1. + 0.61 * grain);
        }
        dust += wear * 0.87 + speck * 0.08;
        finish = 0.132 + 0.131 * wear + 0.064 * mould + 0.092 * finger;
        bump *= 0.51;
    }
    if (kind == -5. || kind == 8.) {
        // The soft foil pouches telegraph through stretched glossy shrink film.
        auto crease = noise(uv * float2(0.186, 0.062)) - 0.5;
        auto edge = pow(abs(sin((local.z - 9.83) * 0.518)), 10.);
        bump = float3(finger, crease, mould * 0.28 + edge) * 0.231;
        finish = 0.129 + 0.092 * crease + 0.075 * finger;
        dust += 0.19 * speck + 0.28 * scar;
    }
    if (kind == -6.) {
        // Fused filament on printed camera cradles.
        auto course = sin((local.z * 0.906 - local.x * 0.423) * 17.);
        auto ridge = course * (1. - smoothstep(0.17, 0.49, cell));
        bump.z += 0.16 * ridge;
        dye *= 0.86 + 0.086 * ridge;
        finish = 0.36 + 0.123 * grain;
        dust += 0.31 * speck + 0.56 * scar + 0.17 * curvature;
    }
    if (brushed) {
        finish = 0.183 + 0.082 * grooves + 0.033 * finger;
        dust += 0.32 * speck + 0.17 * scar;
    }
    if (lens) {
        dust = 0.;
    }
    auto n = normalize(normal + bump);
    // A pixel can span a bevel or several facets of the rotor hub. Widen
    // the lobe with unresolved normal variance to suppress glitter in motion.
    auto rough = clamp(sqrt(finish * finish + 0.122 * curvature) + 0.149 * dust, 0.057, 0.81);
    auto colour = linear_rgb(saturate(mix(dye, float3(0.82, 0.765, 0.679), saturate(dust))));
    auto nv = saturate(dot(n, v));
    auto f0 = choose(float3(choose(0.035, 0.051, coat || glass)), colour, metallic);
    auto edge = fresnel(nv, f0);
    auto to_lamp = BENCH_LAMP - s.point;
    auto key = normalize(to_lamp);
    auto power = min(1.65, 0.31 / max(0.001, dot(to_lamp, to_lamp)));
    auto lamp_shadow = bench_visible(key_shadow, m, local, normal, 0u);
    auto daylight = bench_visible(key_shadow, m, local, normal, 1u);
    auto canopy = bench_visible(key_shadow, m, local, normal, 2u);
    auto bounce_light = bench_visible(key_shadow, m, local, normal, 3u);
    auto sun = bench_axis(m, 1u);
    auto lamp = float3(1., 0.78, 0.53) * 1.7 * power * lamp_shadow;
    auto window = float3(1.34, 1.12, 0.81) * 0.41 * daylight;
    auto ao = 0.24 + 0.19 * (lamp_shadow + daylight + canopy + bounce_light);
    auto up = float3(0.201, 0.181, 0.176) * (1. + 0.28 * n.z);
    auto mat = float3(0.122, 0.173, 0.154) * saturate(-n.z);
    auto sky = (up + mat + 0.115 * saturate(dot(n, bench_axis(m, 3u)))) * ao;
    auto bounce = float3(0.384, 0.289, 0.216) * (0.26 + 0.74 * bounce_light);
    auto irradiance = sky + lamp * saturate(dot(n, key)) + window * saturate(dot(n, sun)) +
                      bounce * saturate(dot(n, bench_axis(m, 3u)));
    auto r = reflect(-v, n);
    auto environment = bench_reflection(m, s.point, r, rough) * (0.4 + 0.6 * ao);
    auto brush = choose(0., 0.43, brushed);
    auto a = rough * rough;
    auto key_spec = bench_direct(n, v, key, f0, sqrt(a * a + 0.0026), brush);
    auto sky_spec = bench_direct(n, v, sun, f0, sqrt(a * a + 0.007), brush);
    auto fill = bench_direct(n, v, bench_axis(m, 3u), f0, sqrt(a * a + 0.059), brush);
    auto spec =
        lamp * key_spec + window * sky_spec + bounce * fill + environment * edge * (1. - 0.71 * rough);
    auto diffuse = colour * (1. - edge) * irradiance * choose(1., 0.127, metallic);
    auto color = diffuse + spec;
    if (kind == -1.) {
        // A little light passes through the thin, smoke-coloured PP guard.
        color += colour * 0.55 * (lamp * saturate(-dot(n, key)) + window * saturate(-dot(n, sun)));
        return float4(color, 0.944 + 0.056 * schlick(nv));
    }
    if (kind == 3.) {
        // A polished, slightly translucent edge on the moulded red blades.
        auto rim = pow(1. - nv, 2.) + 0.39 * curvature;
        auto scatter = saturate(-dot(n, key)) * lamp_shadow;
        color += float3(0.168, 0.049, 0.039) * (0.31 * rim + 0.29 * scatter);
    }
    if (kind == 4.) {
        color += 0.097 * irradiance * pow(1. - nv, 3.) + 0.033 * speck * irradiance;
    }
    if (kind == 6.) {
        color = 0.33 * colour + spec * 0.064;
    }
    if (kind == 5.) {
        // Coated lens cover. The weak, differently coloured secondary
        // glint comes from the back surface of the same element.
        auto glint = pow(saturate(dot(r, key)), 390.);
        auto ghost = pow(saturate(dot(r, normalize(key + float3(-0.18, 0.08, 0.13)))), 290.);
        auto coat_tint = mix(float3(0.079, 0.051, 0.091), float3(0.044, 0.078, 0.067), saturate(r.y + 0.39));
        auto tint = coat_tint * (0.12 + min(environment, float3(0.83)) * 0.073 + 0.31 * schlick(nv));
        auto flare = glint * float3(0.81, 0.527, 0.462) + ghost * float3(0.123, 0.076, 0.257);
        auto alpha = saturate(0.18 + 0.42 * schlick(nv) + glint + ghost);
        return float4((flare + tint) / alpha, alpha);
    }
    if (glass) {
        auto film = schlick(nv);
        auto highlight = max(spec.x, max(spec.y, spec.z));
        // In the thicker pressed hub there is appreciably more scatter.
        auto thick = kind == -4.;
        auto density = choose(0.355, 0.51, thick);
        auto scatter = choose(0.149, 0.29, thick);
        auto alpha = clamp(density + 0.67 * film + 1.25 * highlight, 0., 0.96);
        auto body = colour * scatter * (0.45 + 0.35 * ao + 0.2 * irradiance);
        return float4((spec + body) / max(alpha, 0.18), alpha);
    }
    return float4(color, opacity);
}

} // namespace bench

vertex float4 parked_cast(uint ix [[vertex_id]], uint light [[instance_id]],
                          device const Airframe *vertices [[buffer(1)]], constant Mount &m [[buffer(2)]]) {
    const auto a = vertices[ix];
    if (a.swatch.w == -2 || a.swatch.w == 5 || a.swatch.w == 7) return float4(0, 0, -1, 1);
    return float4(bench::bench_shadow(m, a.p, light), 1);
}

vertex Surface bench_drone(uint ix [[vertex_id]], device const Airframe *vertices [[buffer(1)]],
                           constant BenchCamera &camera [[buffer(0)]], constant Mount &m [[buffer(2)]]) {
    auto a = vertices[ix];
    float3 pos = a.p, local = pos, shaft = a.rotor;
    float4 paint = a.swatch;
    if (paint.w == 7) return {float4(0, 0, -1, 1)};
    if (shaft.z != 0) {
        if (paint.w == 3 || paint.w == -2) {
            local = float3((pos.xy - shaft.xy) / m.prop.y, 0);
            pos.xy = shaft.xy + (pos.xy - shaft.xy) * m.prop.x;
        }
        if (paint.w == 9) local.xy -= shaft.xy;
    }
    const float3 p = m.center.xyz + 0.001f * pos;
    return {camera.vp * float4(p, 1), p, a.n, paint, local, float4(a.n, 1), 0};
}

fragment BenchOutput bench_coating(Surface s [[stage_in]], constant BenchCamera &camera [[buffer(0)]],
                                   constant Mount &m [[buffer(2)]],
                                   depth2d<float> key_shadow [[texture(5)]]) {
    const float3 v = normalize(camera.eye.xyz - s.point);
    const float3 n = normalize(s.normal);
    const float tag = round(s.tint.a);
    const float2 xy = planar(s.local, s.data.xyz);
    const float2 uv = float2(xy.x + xy.y, xy.y - xy.x) * 0.43f;
    const float fade = 1 - smoothstep(0.33f, 1.35f, length(fwidth(uv)));
    const float aa = clamp(0.49f * length(fwidth(xy)), 0.019f, 0.24f);
    const float3 base = print_marks(tag, s.local, s.data.xyz, s.tint.rgb, m.prop, aa, fade);
    const bool metallic = tag == 2 || tag == 9;
    const bool clear = tag == 5 || tag == 6 || tag == 3 || tag == -2 || tag == -4;
    const float blur = clear ? 0.004f : metallic ? 0.011f : tag == -1 ? 0.041f : 0.12f;
    const float soft = blur + min(0.13f, 0.07f * length(fwidth(n)));
    const float4 color = bench::bench_material(key_shadow, m, s, n, v, base, tag, soft, metallic, 1);
    return {half4(color), half(s.clip.z)};
}
