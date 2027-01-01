// Matches bake_data/volume.rs. Coordinates are metres in all maps.
fn field_span() -> vec3f {
    if place_id()==4. {return vec3f(-12.,-12.,24.);}
    let coast=select(vec3f(-208.,-208.,416.),vec3f(-400.,-400.,800.),place_id()==2.);
    return select(coast,vec3f(-80.,-96.,192.),!regional_scene());
}

fn field_height() -> f32 {
    if place_id()==4. {return 8.;}
    return select(select(80.,96.,place_id()==2.),48.,!regional_scene());
}

fn brick_count() -> vec3u {
    let edge=u32(field_span().z)/4u;
    return vec3u(edge,edge,u32(field_height())/4u);
}

@group(0) @binding(16) var fine_light:texture_3d<f32>;
@group(0) @binding(17) var charts:texture_2d<f32>;

// Six packed chart descriptors per receiver, then one brick and one
// electric light table. Both tables address 4 m cells in the same order.
struct LightIndex {
    bricks:u32,
    lamps:u32,
    entries:array<u32>,
}
@group(0) @binding(26) var<storage,read> addresses:LightIndex;

fn hemisphere_light(n:vec3f)->vec3f {
    let basis=vec4f(1.,n);
    return max(vec3f(0.025),vec3f(dot(flight.skylight[0],basis),dot(flight.skylight[1],basis),dot(flight.skylight[2],basis)));
}

fn transport_light(gi:vec4f,b:vec4f,n:vec3f,weight:f32)->vec3f {
    let hemisphere=hemisphere_light(n);
    // Occluded corners lose more skylight than bounced light. Preserve
    // the colour of the nearby wall instead of darkening both equally.
    let sky=(0.18+0.82*gi.a)*(0.82+0.23*dot(n,b.rgb*2.-1.));
    let open=b.a*(0.56+0.44*b.a);
    let fill=hemisphere*(sky*open)+gi.rgb*(1.73*b.a);
    return flight.ambient.rgb*mix(hemisphere,fill,weight*flight.air.y);
}

fn bounce(p:vec3f,n:vec3f)->vec3f {
    return diffuse_volume(p,n,false);
}

fn diffuse_volume(p:vec3f,n:vec3f,canopy:bool)->vec3f {
    let coord=vec3f(field_uv(p.xy),sqrt(max(0.,p.z)/field_height()));
    let weight=field_weight(coord.xy)*(1.-smoothstep(0.90,1.,coord.z));
    if weight==0. || flight.air.y==0. {return flight.ambient.rgb*hemisphere_light(n);}
    let gi=textureSampleLevel(irradiance,linear_filter,coord,0.);
    let b=textureSampleLevel(bent,linear_filter,coord,0.);
    if canopy {
        // The two sides of a translucent spray share diffuse light. Fine
        // contact occlusion against a solid wall would blacken floating
        // tips and requires a dependent brick lookup for every leaf.
        // Keep the full bent hemisphere, transferring some sky to the back.
        let sky=gi.a+(1.-gi.a)*(0.145-0.108*n.z);
        return transport_light(vec4f(gi.rgb,sky),vec4f(b.rgb,0.64+0.36*b.a),n,weight);
    }
    let dims=brick_count();
    let cell=vec3f(coord.xy*vec2f(dims.xy),max(p.z,0.)*0.25);
    let at=vec3u(clamp(cell,vec3f(0.),vec3f(dims)-1.));
    let brick=addresses.entries[addresses.bricks+at.x+dims.x*(at.y+dims.y*at.z)];
    var local=vec4f(0.);
    if brick!=0u {
        let base=(vec3u(brick)>>vec3u(0,8,16))&vec3u(255,255,4095);
        let uvw=vec3f(base)+fract(cell)*f32(brick>>28u)+0.5;
        local=textureSampleLevel(fine_light,linear_filter,uvw/vec3f(textureDimensions(fine_light)),0.);
    }
    let occlusion=(0.42+0.58*b.a)*(1.-local.a);
    return transport_light(vec4f(gi.rgb+local.rgb*0.5,gi.a),vec4f(b.rgb,occlusion),n,weight);
}

fn receiver_id(s:Surface)->u32 {return s.id&0x00ffffffu;}

fn chart_descriptor(s:Surface,face:u32)->u32 {
    // Collision proxies have their own instance order and no charts.
    if choices().y==7u {return 0u;}
    return addresses.entries[receiver_id(s)*6u+face];
}

// Direction and intensity share the same row in adjacent charts.
fn chart_coordinates(desc:u32,local:vec2f)->vec3f {
    let pixel=vec2f(vec2u(desc,desc>>11u)&vec2u(2047u));
    let span=vec2f(vec2u(desc>>22u,desc>>27u)&vec2u(31u));
    let texel=pixel+0.5+saturate(local+0.5)*span;
    let step=1./vec2f(textureDimensions(charts));
    return vec3f(texel*step,(span.x+1.)*step.x);
}

fn face_uv(local:vec3f,axis:u32)->vec2f {
    return select(select(local.xy,local.xz,axis==1u),local.yz,axis==0u);
}

fn chart_light(st:vec3f,n:vec3f)->vec3f {
    let gi=textureSampleLevel(charts,linear_filter,st.xy,0.);
    let dir=textureSampleLevel(charts,linear_filter,st.xy+vec2f(st.z,0.),0.);
    return transport_light(gi,dir,n,1.);
}

fn static_bounce(s:Surface,face_n:vec3f,n:vec3f)->vec3f {
    return surface_bounce(s,face_n,n,false);
}

fn surface_bounce(s:Surface,face_n:vec3f,n:vec3f,deck:bool)->vec3f {
    // The pixel centre can be outside a triangle at an MSAA edge.
    // Clamp to the chart *after* interpolating the local coordinates.
    if !deck && regional_scene() && quad_chart(s) {
        return chart_light(chart_coordinates(s.id,s.ambient.xy),n);
    }
    if regional_scene() && (s.id&0x80000000u)!=0u {return s.ambient;}
    if deck {return chart_light(s.ambient,n);}
    // The distant proxy retains the same chart and local coordinates.
    let local=s.local;
    let a=abs(local);
    let axis=select(select(2u,1u,a.y>a.z),0u,a.x>max(a.y,a.z));
    let desc=chart_descriptor(s,axis*2u+u32(local[axis]>0.));
    if desc==0u {
        // Small fittings and curved parts interpolate the probe field.
        // Blueprint's relief normal participates in its per-pixel lookup.
        if regional_scene() {return s.ambient;}
        return bounce(s.point+face_n*0.12,n);
    }
    return chart_light(chart_coordinates(desc,face_uv(local,axis)),n);
}

// Workshop fittings stay on through the afternoon shift. Varvet's
// separate electric field is also available with an explicit Studio sun.
fn working_lights(p:vec3f)->f32{
    let off=abs(p-vec3f(8.,20.,17.))-vec3f(45.,17.,10.);
    return 1.-smoothstep(0.,3.4,max(off.x,max(off.y,off.z)));
}
fn lamp_output(p:vec3f)->f32{
    var power=abs(flight.ambient.w);
    if place_id()==1. {power=max(power,1.9*working_lights(p));}
    return power;
}
fn electric(p:vec3f)->vec3f {
    var power=flight.ambient.w;
    if place_id()==1. && power>=0. {power=max(power,0.37*working_lights(p));}
    if power<=0. {return vec3f(0.);}
    let point=p-vec3f(field_span().xy,0.);
    let dims=brick_count();
    if any(point<vec3f(0.)) || any(point>=4.*vec3f(dims)) {return vec3f(0.);}
    let c=vec3u(point*0.25);
    let base=addresses.entries[addresses.lamps+c.x+dims.x*(c.y+dims.y*c.z)];
    if base==0u {return vec3f(0.);}
    let tile=(vec3u(base)>>vec3u(0,8,16))&vec3u(255,255,65535);
    let uvw=vec3f(tile)+(point-vec3f(c)*4.)+0.5;
    let amplitude=textureSampleLevel(fine_light,linear_filter,uvw/vec3f(textureDimensions(fine_light)),0.).rgb;
    // The kitchen pendants and task lights already illuminate their own
    // surfaces in room_light. Only add the diffuse spill from this field,
    // both in the room and in the local reflection captures.
    let spill=select(1.,0.068,place_id()==4.);
    return amplitude*amplitude*(2.*power*spill);
}
