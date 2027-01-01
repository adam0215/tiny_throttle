// The 16×16 projected cell table stores one-based indices in a 3×3 atlas.
// A zero entry samples the global atlas alone.
@group(0) @binding(19) var detail_shadow:texture_depth_2d;
@group(0) @binding(21) var<uniform> shadow_cells:array<vec4u,64>;

fn penumbra_filter(depth:texture_depth_2d,uv:vec2f,z:f32,softness:f32,scale:f32,min_width:f32)->f32{
    var visible=textureSampleCompareLevel(depth,filtering,uv,z);
    if softness>0. {
        let dim=textureDimensions(depth);
        let blocker=textureLoad(depth,vec2i(uv*vec2f(dim)),0);
        let radius=clamp((z-blocker)*flight.shadow_scale.z*0.00465,min_width,0.24);
        // Keep the same five hardware comparisons. The full Varvet atlas
        // covers 490 by 284 m. Its texels project to unequal lengths on a
        // hull, so cover a fraction of a texel on both axes at contact.
        var w=flight.shadow_scale.xy*(radius*softness*scale);
        if place_id()==1. {w=max(w,vec2f(0.843*softness)/vec2f(dim));}
        let a=vec2f(0.91,0.38)*w;
        let b=vec2f(-0.38,0.91)*w;
        visible=(visible*2.+textureSampleCompareLevel(depth,filtering,uv+a,z)
            +textureSampleCompareLevel(depth,filtering,uv-a,z)
            +textureSampleCompareLevel(depth,filtering,uv+b,z)
            +textureSampleCompareLevel(depth,filtering,uv-b,z))/6.;
    }
    return visible;
}

fn penumbra_visibility(uv:vec2f,z:f32,softness:f32)->f32 {
    // The global indoor atlas already resolves a 4 mm joint. The denser
    // crops still benefit small objects under a low shaft of sunlight.
    let indoor=place_id()==4.;
    let floor_radius=select(0.044,0.0025,indoor);
    let detail_radius=select(0.015,0.001,indoor);
    let coarse_z=z-select(0.000055,0.000023,indoor);
    let fine_z=z-select(0.000018,0.000009,indoor);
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
