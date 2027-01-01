// The 16×16 projected cell table stores one-based indices in a 3×3 atlas.
// A zero entry samples the global atlas alone.
@group(0) @binding(19) var detail_shadow:texture_depth_2d;
@group(0) @binding(21) var<uniform> shadow_cells:array<vec4u,64>;

fn penumbra_filter(depth:texture_depth_2d,uv:vec2f,z:f32,softness:f32,scale:f32,min_width:f32)->f32{
    if softness<=0. {return textureSampleCompareLevel(depth,filtering,uv,z);}
    let dim=textureDimensions(depth);
    let blocker=textureLoad(depth,vec2i(uv*vec2f(dim)),0);
    let radius=clamp((z-blocker)*flight.shadow_scale.z*0.00465,min_width,0.24)*softness;
    // Four bilinear taps on a rotated cross. Moving the old central
    // weight onto the arms shortens them by sqrt(2/3) at equal variance.
    var w=flight.shadow_scale.xy*(radius*scale);
    // The global shipyard atlas projects to different widths along the
    // hull and up the gunwale. Filter both axes at contact as well.
    if place_id()==1. {w=max(w,vec2f(0.843*softness)/vec2f(dim));}
    let a=vec2f(0.743,0.310)*w;
    let b=vec2f(-0.310,0.743)*w;
    return 0.25*(textureSampleCompareLevel(depth,filtering,uv+a,z)
                +textureSampleCompareLevel(depth,filtering,uv-a,z)
                +textureSampleCompareLevel(depth,filtering,uv+b,z)
                +textureSampleCompareLevel(depth,filtering,uv-b,z));
}

fn penumbra_visibility(uv:vec2f,z:f32,softness:f32,n:vec3f)->f32 {
    // The global indoor atlas already resolves a 4 mm joint. The denser
    // crops still benefit small objects under a low shaft of sunlight.
    let indoor=place_id()==4.;
    let floor_radius=select(0.044,0.0025,indoor);
    let detail_radius=select(0.015,0.001,indoor);
    // A vertical batten and its backing board can lie in the same
    // shadow texel. Keep the receiver clear of the projected tap radius
    // there, leaving foot contacts and the finer indoor atlas alone.
    let vertical=1.-abs(n.z);
    let margin=select(0.8*saturate(softness)*vertical*vertical/flight.shadow_scale.z,0.,indoor);
    let coarse_z=z-select(0.000055,0.000023,indoor)-floor_radius*margin;
    let fine_z=z-select(0.000018,0.000009,indoor)-detail_radius*margin;
    let cell=min(vec2u(uv*16.),vec2u(15u));
    let index=cell.x+16u*cell.y;
    let address=shadow_cells[index>>2u][index&3u];
    if address==0u {
        return penumbra_filter(atlas,uv,coarse_z,softness,1.,floor_radius);
    }
    let slot=address-1u;
    let lane=vec2f(vec2u(slot%3u,slot/3u));
    let local=fract(uv*16.)-0.5;
    let coord=(lane+0.5+local*0.88)/3.;
    let detail=penumbra_filter(detail_shadow,coord,fine_z,min(softness,2.),16.*0.88/3.,detail_radius);
    let edge=max(abs(local.x),abs(local.y));
    if edge<=0.465 {return detail;}
    let coarse=penumbra_filter(atlas,uv,coarse_z,softness,1.,floor_radius);
    return mix(detail,coarse,smoothstep(0.465,0.5,edge));
}
