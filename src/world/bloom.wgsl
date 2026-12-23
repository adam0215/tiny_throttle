// Quarter resolution bright pass, then two scales of separable bilinear blur.
// Tone mapping runs once on the resolved linear image, before Rune and HUD.
@group(0) @binding(24) var tony:texture_3d<f32>;
@group(0) @binding(22) var hdr_image:texture_2d<f32>;
@group(0) @binding(23) var halo:texture_2d<f32>;

fn bloom_uv(i:Mip)->vec2f {
    return i.uv*vec2f(0.5,-0.5)+0.5;
}
fn cross_filter(uv:vec2f,scale:f32)->vec3f {
    let d=scale/vec2f(textureDimensions(hdr_image));
    return (textureSampleLevel(hdr_image,linear_filter,uv+d,0.).rgb+
            textureSampleLevel(hdr_image,linear_filter,uv-d,0.).rgb+
            textureSampleLevel(hdr_image,linear_filter,uv+vec2f(d.x,-d.y),0.).rgb+
            textureSampleLevel(hdr_image,linear_filter,uv+vec2f(-d.x,d.y),0.).rgb)*0.25;
}
@fragment
fn extract(i:Mip)->@location(0) vec4f {
    let c=cross_filter(bloom_uv(i),1.);
    let peak=max(c.x,max(c.y,c.z));
    let ramp=smoothstep(0.86,1.58,peak);
    return vec4f(min(c,vec3f(9.))*ramp,1.);
}
@fragment
fn spread(i:Mip)->@location(0) vec4f {
    return vec4f(cross_filter(bloom_uv(i),1.25),1.);
}
// Merge the two lobes on the 1/8 grid. The wide lobe previously used
// +/-1.25 taps followed by a half-size reconstruction. A bilinear tap
// one texel plus f from centre has variance 1+3f. Choosing f=5/12
// preserves 1.75 + (2^2-1)/6, including the removed reconstruction.
@fragment
fn gather(i:Mip)->@location(0) vec4f {
    let near=textureLoad(hdr_image,vec2i(i.clip.xy),0).rgb;
    let wide=cross_filter(bloom_uv(i),17./12.);
    return vec4f(near*0.047+wide*0.034,1.);
}
@fragment
fn composite(i:Mip)->@location(0) vec4f {
    let uv=bloom_uv(i);
    var c=textureLoad(hdr_image,vec2i(i.clip.xy),0).rgb;
    if flight.eye_showcase.w>0. || choices().y!=0u {return vec4f(c,1.);}
    if flight.effects.x>0. {
        c+=flight.effects.x*textureSampleLevel(halo,linear_filter,uv,0.).rgb;
    }
    return tonemap(c);
}
