struct Airframe {
    packed_float3 p, n;
    packed_float4 swatch;
    packed_float3 rotor;
};

inline float strip_light(float3 r, float3 direction, float blur) {
    float3 v = normalize(cross(direction,float3(0,0,1)));
    float3 u = cross(direction,v);
    float2 d = max(abs(float2(dot(r,u),dot(r,v))) - float2(0.09,0.61),0.0f);
    return exp(-dot(d,d)/blur)*smoothstep(0.45f,0.82f,dot(direction,r));
}

inline float stamp(float2 p, uint digit, float aa) {
    float2 d = abs(p);
    constexpr uint glyphs[] = {63,6,91,79,102,109,125,7,127,111};
    uint bits = glyphs[digit];
    uint h = p.y < -0.283f ? 3 : p.y > 0.283f ? 0 : 6;
    uint v = p.x > 0 ? (p.y > 0 ? 1 : 2) : (p.y > 0 ? 5 : 4);
    float x = abs(d.x - 0.31f);
    float y = abs(d.y - (d.y > 0.283f ? 0.57f : 0));
    float horizontal = length(float2(max(0.0f,d.x-0.28f),y));
    float vertical = length(float2(x,max(0.0f,abs(d.y-0.285f)-0.25f)));
    float distance = min((bits & (1u<<h)) ? horizontal : 1, (bits & (1u<<v)) ? vertical : 1);
    if (digit == 0) {
        float2 q=d-float2(0.13,0.39);
        distance = abs(length(max(q,0.0f))+min(max(q.x,q.y),0.0f)-0.18f);
    }
    return 1-smoothstep(0.077f-aa,0.077f+aa,distance);
}

inline float3 print_marks(float tag, float3 local, float3 face, float3 base, float4 prop, float aa, float fade) {
    constexpr uint divisor[] = {10000u,1000u,100u,10u,1u};
    if (tag == 9) {
        float angle = atan2(local.y,local.x);
        if (prop.y < 20) {
            bool lower = local.z < -6.63f;
            float size = lower ? 0.89f : 1.21f;
            float x = (fract(3*angle/6.283185f+0.5f)-0.5f)*9.35f/size;
            float col = x + (lower ? 2.5f : 2);
            float y = (local.z + (lower ? 7.39f : 5.63f))/size;
            if (col >= 0 && col < (lower ? 5 : 4) && abs(y)<0.82f) {
                uint value = (lower ? 30000u : 702u)/divisor[uint(col)+(lower ? 0 : 1)]%10u;
                base += 0.59f*stamp(float2(fract(col)-0.5f,y),value,aa/size)*fade;
            }
        } else {
            float ring = abs(local.z+10.2f);
            float tick = fract(16*angle/3.141593f+0.07f*local.z);
            float mark = smoothstep(0.5f,0.6f,tick)*(1-smoothstep(0.8f,1.0f,ring));
            base *= 0.96f + 0.04f*sin(25*local.z)*fade;
            base += float3(0.5,0.51,0.54)*mark*fade;
        }
    }
    if (tag == -3) {
        bool side = abs(face.y)>abs(face.z);
        float2 xy = side ? float2(-local.x*sign(face.y),local.z+12.34f) : float2(-local.x,local.y);
        float offset = abs(xy.x)-15;
        float h = side ? 1.43f : 2.84f;
        if (abs(offset)<3*h && abs(xy.y)<h) {
            float2 d = float2(offset*sign(xy.x)+0.13f*xy.y,xy.y)/h;
            if (abs(d.x)<1.5f) {
                uint digit = uint(prop.w)/divisor[2+uint(d.x+1.5f)]%10u;
                float ink = stamp(float2(fract(d.x+1.5f)-0.5f,d.y),digit,aa/h);
                base = mix(base,float3(0.956,0.93,0.852),ink*fade);
            } else if (abs(d.x+2.01f)<0.15f || abs(d.x+2.54f)<0.25f) base = float3(0.96,0.28,0.066);
        }
    }
    if (tag == 8 && abs(face.z)>0.8f) {
        float2 xy = float2(local.y,-local.x-25);
        if (abs(xy.x)<14 && abs(xy.y)<13) {
            base = float3(0.065,0.074,0.085);
            float2 d = xy-float2(0,1);
            uint index = uint(clamp(floor(2+d.x/6),0.0f,3.0f));
            uint value = uint(prop.w)/divisor[index+1]%10u;
            float2 unit = float2((d.x-6*(float(index)-1.5f))/5.3f,d.y/5.5f);
            if (abs(unit.y)<0.85f && abs(unit.x)<0.5f) base += 0.86f*stamp(unit,value,aa/5.3f);
            if (xy.y>7 && xy.y<10 && abs(xy.x)<11) base = float3(0.77,0.06,0.1);
            if (xy.y<-6 && xy.y>-9 && abs(xy.x)<11) base += 0.49f*step(0.12f,fract((xy.x+11)*prop.z/22));
        }
    }
    return base;
}
