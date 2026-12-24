// The woody core and attachment points stay at their baked positions.
// Only the soft ends move in the flight and Studio views.
struct Frond {
    @builtin(position) clip:vec4f,
    @location(0) point:vec3f,
    @location(1) normal:vec3f,
    @location(2) tint:vec4f,
    @location(3) uv:vec2f,
    @location(4) @interpolate(flat) layer:u32,
    @location(5) @interpolate(flat) coarse:u32,
    @location(6) ambient:vec4f,
    @location(7) air:vec4f,
}

// Only the distant level uses camera-facing quads. Quantise the building
// photograph in model space, but face the eye continuously through a roll.
fn card(i:Instance, m:mat4x3f)->Frond {
    let size=vec3f(length(m[0]),length(m[1]),length(m[2]));
    let delta=flight.eye_showcase.xyz-m[3];
    let view=normalize(delta);
    let pole=dot(view.xy,view.xy)<0.00001;
    let right=normalize(select(vec3f(-view.y,view.x,0.),vec3f(1.,0.,0.),pole));
    let up=cross(view,right);
    var tile=u32(i.bevel.z);
    var span=vec2f(length((right*m).xyz),length((up*m).xyz));
    var normal=normalize(view+right*i.p.x+up*i.p.y);
    var tint=linear_rgb(i.color.rgb);
    if tile<510u {
        let look=(view*m).xyz/size;
        let elevated=look.z>0.5;
        let steps=select(8u,4u,elevated);
        let turn=atan2(look.y,select(look.x,1.,dot(look.xy,look.xy)<0.00001))/6.2831853+1.;
        tile=u32(i.color.a)+select(0u,8u,elevated)+u32(round(turn*f32(steps)))%steps;
        span=vec2f(length(size));
        normal=normalize(view+vec3f(0.,0.,0.35));
        tint=vec3f(1.);
    }
    let p=m[3]+right*(span.x*i.p.x)+up*(span.y*i.p.y);
    let fog=room_mist(-view,length(delta));
    let air=vec4f(airlight(-view)*fog,1.-fog);
    let ambient=vec4f(bounce(m[3]+normal*0.12,normal),0.);
    return Frond(flight.vp*vec4f(p,1.),p,normal,vec4f(tint,1.),i.bevel.xy,16u+tile,1u,ambient,air);
}

@vertex
fn branch(i:Instance)->Frond{
    let m=transform(i);
    if i.bevel.z>=450. {return card(i,m);}
    var p=m*vec4f(i.p,1.);
    let q=vec3f(dot(m[0],m[0]),dot(m[1],m[1]),dot(m[2],m[2]));
    let tag=u32(i.bevel.z);
    let span=f32(tag>>3u);
    var coverage=1.;
    if span>0. {
        // The CPU retains the detailed profile up to the nearest point of
        // the AABB. Finish this fade at the centre, before that handoff.
        let axis=vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y);
        let middle=max(min(q.x,q.y),min(max(q.x,q.y),q.z));
        let limit=middle*span*span*dot(axis,axis);
        let c=m[3]-flight.eye_showcase.xyz;
        coverage=1.-smoothstep(limit*0.419,limit*0.981,dot(c,c));
        if coverage==0. {
            return Frond(vec4f(0.,0.,-1.,1.),vec3f(0.),vec3f(0.),vec4f(0.),vec2f(0.),0u,0u,vec4f(0.),vec4f(0.));
        }
    }
    let layer=tag&7u;
    let anchored=p-flight.eye_showcase.xyz;
    let weight=i.bevel.y*(1.-smoothstep(196.,1936.,dot(anchored,anchored)));
    if layer!=0u && weight>0. {
        let air=breeze(p.xy+p.z*vec2f(0.16,0.07));
        let span_m=min(1.,sqrt(min(q.x,q.y))*0.37);
        let flex=weight*span_m*select(0.29,0.17,layer==6u);
        p+=flex*vec3f(air-vec2f(0.,0.09),-0.29*air.x);
        let jet=rotor_jet(p);
        if jet.z>0. {
            let load=jet.z*(1.-smoothstep(0.13,0.71,length(jet.xy)));
            p+=flex*load*vec3f(jet.xy*1.7,-0.73);
        }
    }
    let n=normalize(m*vec4f(i.normal/q,0.));
    let edit=flight.finish.w>=0. && flight.selected.x==18u;
    let tint=select(i.color.rgb,flight.finish.rgb,edit)*(abs(i.bevel.w)-2.);
    // Irradiance and atmospheric scattering vary across a bough, far more
    // slowly than the individual leaves or the sunlit gaps between them.
    let delta=p-flight.eye_showcase.xyz;
    let ray=normalize(delta);
    let haze=room_mist(ray,length(delta));
    let sunward=saturate(dot(ray,flight.sun.xyz));
    let ambient=vec4f(bounce(p+n*0.12,n),0.76*sunward*sunward*sunward);
    let air=vec4f(airlight(ray)*haze,1.-haze);
    return Frond(flight.vp*vec4f(p,1.),p,n,vec4f(linear_rgb(tint),coverage),i.bevel.xy,layer,u32(i.bevel.w<0.),ambient,air);
}

@fragment
fn foliage(s:Frond)->@location(0) vec4f{
    let p=s.point;
    let dx=dpdx(s.uv);
    let dy=dpdy(s.uv);
    var n=normalize(s.normal);
    var base=s.tint.rgb;
    var coverage=1.;
    if s.layer>=16u {
        let footprint=max(dot(dx,dx),dot(dy,dy));
        let scale=select(32.,64.,textureDimensions(decal_map).x==1024u);
        let level=clamp(0.5*log2(max(1.,footprint*scale*scale)),0.,2.);
        let texel=distance_map(s.layer-16u,s.uv,level);
        if texel.a<0.035 {return vec4f(0.);}
        let rgb=saturate(texel.rgb/texel.a);
        base*=select(linear_rgb(rgb),rgb,s.layer>=526u);
        coverage=texel.a;
    }else if s.layer!=0u {
        // Premultiplied slope and exposure integrate to the mean of the
        // leaves inside this footprint. Alpha-to-coverage preserves depth
        // and subpixel openings without sorting overlapping branches.
        let sample=textureSampleGrad(grain_maps,linear_filter,s.uv,s.layer,dx,dy);
        if sample.a<0.019 {return vec4f(0.);}
        let detail=sample.rgb/sample.a;
        let slope=detail.xy*2.-1.;
        n=normalize(n+vec3f(slope,slope.y-slope.x)*0.82);
        base*=detail.z*1.72;
        coverage=saturate(sample.a*1.21)*s.tint.a;
    }
    let sun=visibility(p+n*0.058);
    // Thin leaves also receive the sky on their reverse side. A small
    // diffuse floor keeps branches readable inside a backlit crown.
    let gi=s.ambient.rgb+flight.ambient.rgb*vec3f(0.047,0.072,0.092);
    let light=dot(n,flight.sun.xyz);
    let wrap=saturate(light*0.65+0.41);
    let scatter=vec3f(1.38,1.12,0.62)*s.ambient.w*saturate(-light)+0.12;
    let lit=base*(gi+flight.key.rgb*(sun*(1.71*wrap+scatter)));
    if choices().y!=0u {
        return vec4f(inspect_surface(p,base,n,0.79,gi,sun,s.coarse!=0u).rgb,coverage);
    }
    return vec4f(lit*s.air.w+s.air.rgb,coverage);
}
