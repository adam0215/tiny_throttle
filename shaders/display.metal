constexpr sampler post_filter(filter::linear, address::clamp_to_edge);

inline float3 cross_filter(texture2d<half> image, float2 uv, float radius) {
    float2 d = radius / float2(image.get_width(), image.get_height());
    return float3(image.sample(post_filter,uv+d).rgb + image.sample(post_filter,uv-d).rgb +
                  image.sample(post_filter,uv+float2(d.x,-d.y)).rgb +
                  image.sample(post_filter,uv+float2(-d.x,d.y)).rgb)*0.25f;
}

fragment half4 extract_bloom(Screen i [[stage_in]], texture2d<half> image [[texture(0)]]) {
    float3 c = cross_filter(image,i.uv,1.0f);
    return half4(half3(c/(1+0.25f*max(c.x,max(c.y,c.z)))),1);
}

fragment half4 spread_bloom(Screen i [[stage_in]], texture2d<half> image [[texture(0)]]) {
    return half4(half3(cross_filter(image,i.uv,1.25f)),1);
}

// A bilinear tap one texel plus 5/12 from the centre accounts for the
// variance of the half-size reconstruction without another intermediate.
fragment half4 gather_bloom(Screen i [[stage_in]], texture2d<half> image [[texture(0)]]) {
    float3 local = float3(image.read(uint2(i.clip.xy)).rgb);
    return half4(half3(mix(local,cross_filter(image,i.uv,17.0f/12),0.42f)),1);
}

inline float3 neutral(float3 x) {
    float minimum = min(x.x,min(x.y,x.z));
    x -= minimum < 0.08f ? minimum-6.25f*minimum*minimum : 0.04f;
    float peak = max(x.x,max(x.y,x.z));
    if (peak < 0.76f) return x;
    float next = 1 - 0.0576f/(peak - 0.52f);
    return mix(x * (next/peak), float3(next), 1-1/(1+0.15f*(peak-next)));
}

inline float3 agx(float3 rgb) {
    const float3x3 inset = float3x3(float3(0.544815,0.140417,0.088810),
                                    float3(0.373787,0.754138,0.178872),
                                    float3(0.081398,0.105445,0.732318));
    const float3x3 outset = float3x3(float3(1.964887,-0.299313,-0.164353),
                                     float3(-0.855988,1.326398,-0.238184),
                                     float3(-0.108899,-0.027085,1.402537));
    float3 ev = clamp(log2(max(inset*rgb,1e-6f))+2.473931f,-10.0f,6.5f);
    float3 x = ev/16.5f;
    float3 k = select(float3(8.739079f),float3(6.147197f),x>0.0f);
    float3 curve = 0.489437f+2.4f*x*pow(1+k*abs(x)*sqrt(abs(x)),float3(-2.0f/3.0f));
    return saturate(outset*pow(max(curve,0.0f),float3(2.4f)));
}

inline float3 film(float3 rgb, float luminance, float day) {
    float3 balance = mix(float3(0.94,1,1.074),float3(1.043,1,0.947),luminance/(0.225f+luminance));
    float3 c = rgb*mix(float3(1),balance,day);
    float low = min(min(c.r,c.g),c.b);
    float3 color = c - (0.045f-0.004f*day)*low/(low+0.07f+0.019f*day);
    float peak = max(max(color.r,color.g),color.b);
    if (peak <= 0.60f) return color;
    float mapped = 1 - 0.16f/(peak-0.20f);
    return mix(color*(mapped/peak),float3(mapped),1-1/(1+0.18f*(peak-mapped)));
}

fragment float4 display(Screen i [[stage_in]], constant scene::Flight &c [[buffer(0)]],
                       texture2d<half> color [[texture(0)]], texture2d<half> halo [[texture(1)]],
                       texture3d<float> tony [[texture(2)]]) {
    float3 rgb = float3(color.read(uint2(i.clip.xy)).rgb);
    if (c.eye_showcase.w > 0 || c.switches.y > 0) return float4(saturate(rgb), 1);
    uint tone = scene::LIVE ? uint(c.air.w) : scene::TONE;
    const float3 luma = float3(0.2126,0.7152,0.0722);
    if (c.effects.x > 0) {
        float3 field = float3(halo.sample(post_filter,i.uv).rgb);
        float local = dot(field,luma);
        float scene = dot(rgb,luma)/(1+0.25f*max(rgb.x,max(rgb.y,rgb.z)));
        float contrast = (scene-local)/(0.14f+scene+local);
        float glow = smoothstep(0.30f,1.08f,max(field.x,max(field.y,field.z)));
        float3 tint = tone == 3 ? float3(0.133,0.117,0.098) : float3(0.12);
        rgb += c.effects.x*(rgb*(0.19f*contrast)+field*tint*glow);
    }
    if (tone == 3) {
        float2 p = i.uv - 0.5f;
        float r2 = dot(p,p);
        rgb *= 1 - 0.44f*r2*r2;
    }
    rgb = max(rgb*c.key.w,0.0f);
    float y = dot(rgb,luma), day = 1-c.solar.w;
    float3 graded = mix(rgb,float3(y),day*0.006f/(0.06f+y))*(1+day*0.20f*(y-0.18f)/(y+0.42f));
    float3 mapped;
    switch (tone) {
        case 1: mapped = agx(graded); break;
        case 2: mapped = tony.sample(post_filter,(graded/(graded+1))*(47.0f/48)+0.5f/48).rgb; break;
        case 3: mapped = film(graded,y,day); break;
        default: mapped = neutral(graded); break;
    }
    return float4(saturate(mapped), 1);
}
