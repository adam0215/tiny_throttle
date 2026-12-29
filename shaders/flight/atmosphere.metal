namespace scene {

inline float2 particles(float h) {
    return exp(-max(h, 0.) / float2(8., 1.2));
}

inline float boundary(float3 p, float3 d) {
    auto b = dot(p, d);
    return sqrt(max(0., b * b + (EARTH + 80.) * (EARTH + 80.) - dot(p, p))) - b;
}

inline float3 extinction(float2 depth) {
    return exp(-BETA_R * depth.x - BETA_M * 1.11 * depth.y);
}

inline float3 scattered(float3 ray, float3 sun) {
    auto eye = float3(0., 0., EARTH + 0.9);
    auto extent = boundary(eye, ray);
    auto view = float2(0.);
    auto gas = float3(0.);
    auto aerosol = float3(0.);
    for (auto i = 0; i < 12; i++) {
        // Quadratic steps resolve the thin aerosol layer near the observer.
        auto a = float(i) / 12.;
        auto b = a + 1. / 12.;
        auto p = eye + ray * (extent * 0.5 * (a * a + b * b));
        auto mass = particles(length(p) - EARTH) * (extent * (b * b - a * a));
        auto path = boundary(p, sun);
        auto beam = float2(0.);
        for (auto j = 0; j < 5; j++) {
            auto u = float(j) / 5.;
            auto v = u + 0.2;
            beam += particles(length(p + sun * (0.5 * path * (u * u + v * v))) - EARTH) *
                    (path * (v * v - u * u));
        }
        auto trans = extinction(view + mass * 0.5 + beam);
        gas += mass.x * trans;
        aerosol += mass.y * trans;
        view += mass;
    }
    auto mu = dot(ray, sun);
    auto g = 0.76;
    auto rayleigh = 0.0596831 * (1. + mu * mu);
    auto mie = 0.0795775 * (1. - g * g) / pow(max(0.001, 1. + g * g - 2. * g * mu), 1.5);
    return 17. * (gas * BETA_R * rayleigh + aerosol * BETA_M * mie) + float3(0.035, 0.066, 0.11);
}

// Continuous three-dimensional density sampled through a 1.1 km layer.
// Integrate direct illumination through the same density for self-shadowing.
inline float weather(float3 p) {
    auto plane = p.xy * 0.56 + float2(3.2, 1.1);
    auto z = p.z * 3.1;
    auto slice = floor(z);
    auto phase = float2(4.27, 8.16);
    auto m = mix(noise(plane * 2.7 + slice * phase), noise(plane * 2.7 + (slice + 1.) * phase),
                 smoothstep(0., 1., fract(z)));
    auto bank = 0.62 * noise(plane) + 0.23 * m + 0.15 * noise(plane * 8. + m + z);
    auto shape = saturate(1. - abs(p.z - 2.55) * 1.82);
    return smoothstep(0.52, 0.74, bank + 0.12 * shape) * shape;
}

inline float3 cloud_layer(thread const Maps &maps, float3 ray, float3 clear) {
    if (ray.z < 0.042) {
        return clear;
    }
    auto sun = maps.flight.sun.xyz;
    auto count = choose(18, 36, ray.z < 0.31);
    auto step = 1.1 / (float(count) * ray.z);
    // Erode the cloud silhouette once per baked sky texel. At low
    // elevations the layer spans many kilometres, so fade the finer bands.
    auto st = ray.xy * (2.49 / ray.z);
    auto curls = float2(noise(st * 2.7), noise(st * 3.1 + 3.4));
    auto fine = st + curls * 0.056;
    auto billow = 0.16 * (noise(fine * 7.1) - 0.5) + 0.085 * (noise(fine * 17.73) - 0.5) +
                  0.041 * (noise(fine * 39.7) - 0.5);
    auto erosion = billow * smoothstep(0.08, 0.38, ray.z);
    auto trans = 1.;
    auto result = float3(0.);
    for (auto i = 0; i < count; i++) {
        auto p = ray * (2. / ray.z + step * (float(i) + 0.5));
        auto density = weather(p);
        auto water = saturate(density + erosion * saturate(9. * density));
        if (water > 0.001) {
            auto tau = 0.;
            for (auto k = 0; k < 4; k++) {
                tau += weather(p + sun * (0.09 + 0.19 * float(k)));
            }
            auto opacity = 1. - exp(-water * step * 4.6);
            auto edge = pow(saturate(dot(ray, sun)), 8.);
            auto light =
                float3(0.32, 0.39, 0.51) + maps.flight.key.rgb * (0.82 + 1.5 * edge) * exp(-tau * 0.85);
            result += trans * opacity * light;
            trans *= 1. - opacity;
        }
    }
    return mix(clear, clear * trans + result, smoothstep(0.042, 0.22, ray.z));
}

// These inputs are visible only to the six cube-face bakes. Flight,
// probe captures and water sample the resolved scene-linear cubemap.
inline float2 solar_chart(thread const Maps &maps, float3 ray) {
    auto source = maps.flight.skylight[3];
    auto heading = ray.xy / max(length(ray.xy), 0.000001);
    auto front = dot(heading, source.xy);
    auto right = dot(heading, float2(source.y, -source.x));
    auto azimuth = atan2(right, front + 0.000001);

    // Monotone latitude retargeting. Match the solar centre and preserve
    // both poles of the photographed hemisphere without tilting the sea.
    auto z = saturate(ray.z);
    auto solar = clamp(abs(maps.flight.solar.z), 0.001, 0.999999);
    auto delta = z - solar;
    auto limit = choose(float2(source.z, solar), float2(1. - source.z, 1. - solar), delta >= 0.);
    auto slope = mix(source.w, limit.x / limit.y, abs(delta) / limit.y);
    auto warped = source.z + delta * slope;
    auto facing = max(0., front);
    auto t = mix(z, warped, facing * facing);
    return float2(0.5 + 0.5 / 4096. + azimuth * 0.15915494, 1. - asin(saturate(t)) * 0.63661977);
}

inline float2 continuous(float2 d) {
    // atan2 jumps by one texture width behind the sun. The seam needs
    // the local filter footprint on both sides, even at grazing incidence.
    return float2(d.x - round(d.x), d.y);
}

// A fixed stereographic chart keeps stars stationary through roll and
// seamless at the cube edges. Resolve them with the sky, once per edit.
inline float3 night_sky(thread const Maps &maps, float3 ray, float3 mist, float overcast) {
    auto high = smoothstep(0., 0.52, ray.z);
    auto st = ray.xy * (176. / (1. + ray.z));
    auto cell = floor(st);
    auto seed = hash(cell);
    auto offset = float2(hash(cell + 21.), hash(cell - 53.)) * 0.6 + 0.2;
    auto delta = fract(st) - offset;
    auto stars = smoothstep(0.986, 1., seed) * exp(-dot(delta, delta) * 67.);
    auto veil = saturate(overcast);
    auto sky = mix(mist, float3(0.007, 0.016, 0.045), high);
    auto angle2 = max(0., 2. - 2. * dot(ray, maps.flight.sun.xyz));
    auto halo = 0.081 / (1. + 31. * angle2) + 0.30 / (1. + 1670. * angle2);
    return sky + float3(0.048, 0.065, 0.10) * (high * veil) +
           float3(0.63, 0.79, 1.) * (halo + high * stars * (1. - veil) * 0.39);
}

inline float4 atmosphere(thread const Maps &maps, Background i) {
    auto ray = normalize(i.ray);
    auto mist = airlight(maps, ray);
    if (regional_scene(maps)) {
        auto uv = solar_chart(maps, ray);
        auto dx = continuous(dfdx(uv));
        auto dy = continuous(dfdy(uv));
        if (ray.z <= 0.) {
            return float4(mist, 1.);
        }
        auto pixel = maps.panorama.sample(longitude, uv, gradient2d(dx, dy));
        auto captured = (exp2(6. * pixel.rgb) - 1.) / 7.;
        auto clear = scattered(ray, float3(maps.flight.solar.xy, abs(maps.flight.solar.z)));
        // Preserve the cloud contour beside a hot sun. The first lobe is
        // close forward scatter from aerosols. The second is the wider veil.
        auto angle2 = max(0., 2. - 2. * dot(ray, maps.flight.solar.xyz));
        auto aureole = 10. / (1. + 4200. * angle2) + 0.43 / (1. + 112. * angle2);
        auto beam = mix(float3(1., 0.94, 0.86), maps.flight.key.rgb, 0.55);
        auto transmission = mix(0.68, 0.89, smoothstep(0., 0.29, ray.z));
        auto cloud = (clear * 0.095 + captured * transmission) * maps.flight.ambient.rgb;
        auto veil = smoothstep(0.18, 1.05, captured.r) * 0.52;
        auto open = mix(mist, cloud, smoothstep(0., 0.112, ray.z));
        auto day = open + beam * (aureole * smoothstep(0., 0.032, ray.z) *
                                  smoothstep(-0.02, 0.06, maps.flight.solar.z));
        return float4(mix(day, night_sky(maps, ray, mist, veil), maps.flight.solar.w), 1.);
    }
    if (ray.z <= 0.) {
        return float4(mist, 1.);
    }
    auto sky = cloud_layer(maps, ray, scattered(ray, float3(maps.flight.solar.xy, abs(maps.flight.solar.z))));
    auto day = mix(mist, sky * maps.flight.ambient.rgb, smoothstep(0., 0.19, ray.z));
    auto veil = smoothstep(0.35, 1.3, sky.r);
    return float4(mix(day, night_sky(maps, ray, mist, veil), maps.flight.solar.w), 1.);
}

} // namespace scene
