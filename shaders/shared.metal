struct Screen {
    float4 clip [[position]];
    float2 uv;
};

vertex Screen fullscreen(uint i [[vertex_id]]) {
    float2 p = float2((i << 1u) & 2u, i & 2u);
    return { float4(p * 2 - 1, 0, 1), float2(p.x, 1 - p.y) };
}

inline float3 linear_rgb(float3 c) {
    return select(pow((max(c,0.0f)+0.055f)/1.055f,float3(2.4f)), c/12.92f, c<=0.04045f);
}

inline float hash(float2 p) {
    float3 x = fract(p.xyx * float3(0.1031f, 0.11369f, 0.13787f));
    x += dot(x, x.yzx + 33.33f);
    return fract((x.x + x.y) * x.z);
}

inline float noise(float2 p) {
    float2 a = floor(p);
    float2 f = fract(p);
    f = f * f * (3 - 2 * f);
    return mix(mix(hash(a), hash(a + float2(1,0)), f.x),
               mix(hash(a + float2(0,1)), hash(a + 1), f.x), f.y);
}
