// Matches bake_data/volume.rs. Coordinates are metres in all maps.
fn field_span() -> vec3f {
    let coast=select(vec3f(-208.,-208.,416.),vec3f(-400.,-400.,800.),flight.location.x==2.);
    return select(coast,vec3f(-80.,-96.,192.),flight.location.x==0.);
}

fn field_height() -> f32 {
    return select(select(80.,96.,flight.location.x==2.),48.,flight.location.x==0.);
}

fn brick_count() -> vec3u {
    let edge=u32(field_span().z)/4u;
    return vec3u(edge,edge,u32(field_height())/4u);
}

@group(0) @binding(16) var fine_light:texture_3d<f32>;
@group(0) @binding(17) var charts:texture_2d<f32>;

// Fixed prefix of the 2D lightmap stores one address per 4 m cell,
// followed by six face descriptors per instance in authoring order.
fn transport_address(index:u32)->vec4f {
    let edge=textureDimensions(charts).x;
    // Both chart widths are powers of two. Keep this integer lookup exact
    // without integer division on every shaded vertex and charted pixel.
    let pixel=vec2u(index&(edge-1u),index>>firstTrailingBit(edge));
    return textureLoad(charts,vec2i(pixel),0);
}

fn transport_light(gi:vec4f,b:vec4f,n:vec3f,weight:f32)->vec3f {
    let basis=vec4f(1.,n);
    let hemisphere=max(vec3f(0.025),vec3f(dot(flight.skylight[0],basis),dot(flight.skylight[1],basis),dot(flight.skylight[2],basis)));
    let sky=(0.22+0.78*gi.a)*(0.91+0.14*dot(n,b.rgb*2.-1.));
    return mix(hemisphere,(hemisphere*sky+gi.rgb*1.65)*b.a,weight*flight.air.y);
}

fn bounce(p:vec3f,n:vec3f)->vec3f {
    let coord=vec3f(field_uv(p.xy),sqrt(max(0.,p.z)/field_height()));
    let gi=textureSampleLevel(irradiance,linear_filter,coord,0.);
    let b=textureSampleLevel(bent,linear_filter,coord,0.);
    let weight=field_weight(coord.xy)*(1.-smoothstep(0.90,1.,coord.z));
    let dims=brick_count();
    let cell=vec3f(coord.xy*vec2f(dims.xy),max(p.z,0.)*0.25);
    let at=vec3u(clamp(cell,vec3f(0.),vec3f(dims)-1.));
    let brick=round(transport_address(at.x+dims.x*(at.y+dims.y*at.z))*255.);
    var local=vec4f(0.);
    if brick.w>0. {
        let uvw=brick.xyz*(brick.w+1.)+fract(cell)*brick.w+0.5;
        local=textureSampleLevel(fine_light,linear_filter,uvw/vec3f(textureDimensions(fine_light)),0.);
    }
    let occlusion=(0.42+0.58*b.a)*(1.-local.a);
    return transport_light(vec4f(gi.rgb+local.rgb*0.5,gi.a),vec4f(b.rgb,occlusion),n,weight);
}

fn receiver_id(s:Surface)->u32 {return s.id&0x3fffffffu;}

fn static_bounce(s:Surface,face_n:vec3f,n:vec3f)->vec3f {
    if regional_scene() && (s.id&0x80000000u)!=0u {return s.ambient;}
    // The distant proxy retains the same chart. Its z lane includes an LOD flag.
    let local=s.local-vec3f(0.,0.,select(0.,2.,s.local.z>1.));
    let a=abs(local);
    let axis=select(select(2u,1u,a.y>a.z),0u,a.x>max(a.y,a.z));
    let dims=brick_count();
    let key=dims.x*dims.y*dims.z+receiver_id(s)*6u+axis*2u+u32(local[axis]>0.);
    let desc=pack4x8unorm(transport_address(key));
    if desc==0u || choices().y==7u {
        // Small fittings and curved parts interpolate the probe field.
        // Blueprint's relief normal participates in its per-pixel lookup.
        if regional_scene() {return s.ambient;}
        return bounce(s.point+face_n*0.12,n);
    }
    let pixel=vec2f(vec2u(desc,desc>>11u)&vec2u(2047u));
    let span=vec2f(vec2u(desc>>22u,desc>>27u)&vec2u(31u));
    let uv=select(select(local.xy,local.xz,axis==1u),local.yz,axis==0u);
    let texel=pixel+0.5+saturate(uv+0.5)*span;
    let dim=vec2f(textureDimensions(charts));
    let gi=textureSampleLevel(charts,linear_filter,texel/dim,0.);
    let dir=textureSampleLevel(charts,linear_filter,(texel+vec2f(span.x+1.,0.))/dim,0.);
    return transport_light(gi,dir,n,1.);
}
