// Quarter resolution radiance, then two scales of separable bilinear blur.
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
    // Keep midtones for local adaptation. Compress glints before the
    // blur so a single subpixel reflection cannot light a whole tile.
    return vec4f(c/(1.+peak*0.25),1.);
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
    return vec4f(mix(near,wide,0.42),1.);
}
@fragment
fn composite(i:Mip)->@location(0) vec4f {
    let uv=bloom_uv(i);
    var c=textureLoad(hdr_image,vec2i(i.clip.xy),0).rgb;
    if flight.eye_showcase.w>0. || choices().y!=0u {return vec4f(c,1.);}
    if flight.effects.x>0. {
        let field=textureSampleLevel(halo,linear_filter,uv,0.).rgb;
        let luma=vec3f(0.2126,0.7152,0.0722);
        // Compare in the same compressed space. Bound both sides of the
        // gain and fade it near black. No exposure history during rolls.
        let local=dot(field,luma);
        let y=dot(c,luma)/(1.+0.25*max(c.x,max(c.y,c.z)));
        let contrast=(y-local)/(0.14+y+local);
        let glow=smoothstep(0.30,1.08,max(field.x,max(field.y,field.z)));
        // The soft, slightly warmer fringe reuses both bloom scales. Keep
        // all colour channels registered on the sharp obstacle silhouette.
        let tint=select(vec3f(0.12),vec3f(0.133,0.117,0.098),select(TONE,flight.air.w,LIVE)==3.);
        c+=flight.effects.x*(c*(0.19*contrast)+field*tint*glow);
    }
    if select(TONE,flight.air.w,LIVE)==3. {
        let r2=dot(uv-0.5,uv-0.5);
        c*=1.-0.44*r2*r2;
    }
    return tonemap(c);
}
