#include <metal_stdlib>
using namespace metal;

// The world render uses the exact left-hand pixel dimensions. A texel read
// preserves the flight image even on displays with fractional scaling.
vertex float4 studio_screen(uint id [[vertex_id]]) {
    return float4(float2((id << 1) & 2, id & 2) * 2.0f - 1.0f, 0.0f, 1.0f);
}

fragment half4 studio_present(float4 pixel [[position]], texture2d<half, access::read> image [[texture(0)]]) {
    uint2 at = uint2(pixel.xy);
    if (at.x >= image.get_width()) return half4(0.005h, 0.009h, 0.015h, 1);
    return image.read(at);
}

struct Guide {
    float4 position [[position]];
    float accent;
};

vertex Guide studio_guide(uint id [[vertex_id]], constant float *words [[buffer(0)]]) {
    constant float *p = words + id * 5;
    return { float4(p[0], p[1], p[2], p[3]), p[4] };
}

fragment float4 studio_highlight(Guide v [[stage_in]]) {
    if (v.accent == 0) return float4(0.85, 0.96, 1, 1);
    return float4(1, 0.46, 0.055, v.accent);
}
