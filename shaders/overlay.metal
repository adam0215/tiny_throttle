struct Sprite {
    float4 rect, uv, color, shape;
};

struct Ink {
    float4 clip [[position]];
    float2 uv, local;
    float4 color, shape;
};

vertex Ink sprite(uint i [[vertex_id]], uint instance [[instance_id]], device const Sprite *data [[buffer(0)]]) {
    const Sprite s = data[instance];
    float2 p = float2(i & 1u, i >> 1u);
    return {float4(s.rect.xy + p*s.rect.zw, 0, 1), s.uv.xy + p*s.uv.zw,
            (p - 0.5f)*s.shape.xy, s.color, s.shape};
}

inline float signal_hash(float2 p) {
    float3 v = fract(p.xyx * float3(0.1031f, 0.103f, 0.0973f));
    v += dot(v, v.yzx + 33.33f);
    return fract((v.x + v.y) * v.z);
}

// Hold overall brightness steady while two bands of interference travel down the frame.
inline float4 interference(Ink i) {
    float t = i.color.r, seed = floor(t*30);
    float2 p = (i.local / i.shape.xy + 0.5f)*float2(1280,720);
    float y = floor(p.y);
    float sweep = abs(fract(y/360 - t*0.68f + 0.13f) - 0.5f);
    float burst = exp(-8*t);
    float line = signal_hash(float2(y,seed));
    float band = 1 - smoothstep(0.005f,0.075f,sweep);
    float grain = signal_hash(float2(floor(p.x*0.65f)+seed*31,y));
    float specks = smoothstep(0.82f,1.0f,grain)*(0.08f + 0.47f*band + 0.36f*burst);
    float dropout = step(0.95f,line)*smoothstep(0.4f,0.7f,signal_hash(float2(floor(p.x/42),y+seed)));
    float value = specks + dropout*(0.07f + 0.23f*band) + 0.016f*line;
    return float4(float3(0.003,0.006,0.011) + value*float3(0.68,0.84,1),0.68f + 0.12f*burst);
}

inline float ink_stroke(float2 p, float2 a, float2 b) {
    float2 d = b - a;
    return length(p - a - d*saturate(dot(p-a,d)/dot(d,d)));
}

fragment float4 paint(Ink i [[stage_in]], texture2d<half> sheet [[texture(0)]]) {
    float2 extent = i.shape.xy;
    float radius = i.shape.z;
    if (radius < -3.5f) {
        float2 p = i.local / extent, joint = float2(-0.1, 0.26);
        float d = min(ink_stroke(p, float2(-0.38, -0.01), joint), ink_stroke(p, joint, float2(0.38, -0.28)));
        return float4(i.color.rgb, i.color.a * saturate(0.5f + (0.063f - d)*extent.y*i.shape.w));
    }
    if (radius < -2.5f) return interference(i);
    float alpha;
    if (radius < -1.5f) {
        float left = i.color.a > 0.85f ? 0.38f : 0.08f;
        alpha = 1 - smoothstep(left,0.72f,i.local.x / extent.x + 0.5f);
    } else if (radius < 0) {
        constexpr sampler tap(coord::pixel, filter::linear, address::clamp_to_edge);
        alpha = float(sheet.sample(tap,i.uv).r);
    } else {
        float2 q = abs(i.local) - extent*0.5f + radius;
        float d = length(max(q,0.0f)) + min(max(q.x,q.y),0.0f) - radius;
        alpha = saturate(0.5f - d*i.shape.w);
    }
    return float4(i.color.rgb, i.color.a*alpha);
}
