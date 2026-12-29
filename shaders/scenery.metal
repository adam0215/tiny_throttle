struct Surface {
    float4 clip [[position]];
    float3 point, normal;
    float4 tint [[flat]];
    float3 local;
    float4 data;
    uint stock [[flat]];
};

inline float2 planar(float3 p, float3 n) {
    float3 a = abs(n);
    return a.x > max(a.y,a.z) ? p.yz : a.y > a.z ? p.xz : p.xy;
}
