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

// Sample the light volume once per branch vertex. Leaves, needles and the
// wood beneath them now sit in the same shafts through a backlit grove.
fn canopy_air(ray:vec3f,d:f32)->vec4f{
    if regional_scene() {
        let clip=flight.vp*vec4f(ray,0.);
        let uv=clip.xy/max(0.0001,clip.w)*vec2f(0.5,-0.5)+0.5;
        return air_at(uv,d);
    }
    let fog=room_mist(ray,d);
    return vec4f(airlight(ray)*fog,1.-fog);
}

// Keep in step with Spread::ranges. A leaf covering 22.5 px at the
// first handoff spans 14.06 px at the second. 720 / 14.0625 = 51.2.
fn shoot_ranges(q:vec3f)->vec2f{
    let mid=max(min(q.x,q.y),min(max(q.x,q.y),q.z));
    let axis=vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y);
    let leaf=clamp(mid*(0.058*0.058),0.026*0.026,0.072*0.072);
    let blades=leaf*(51.2*51.2);
    let sprays=clamp(mid*16.,blades*(1.23*1.23),16.5*16.5);
    return vec2f(blades,sprays)*dot(axis,axis)*select(1.,9.,flight.selected.y!=0u);
}

fn clipped_frond()->Frond{
    return Frond(vec4f(0.,0.,-1.,1.),vec3f(0.),vec3f(0.),vec4f(0.),vec2f(0.),0u,0u,vec4f(0.),vec4f(0.));
}

// Use the same irradiance, tint and transmission for a compacted shoot
// and its parent. A handoff must not brighten a tree along a flight line.
// One palette shift per instance, shared across every LOD of its foliage.
fn cultivar(i:Instance)->vec3f {
    let seed=unpack4x8unorm(i.stock).x;
    return i.color.rgb*mix(vec3f(0.939,1.015,1.073),vec3f(1.054,0.972,0.961),seed);
}

fn new_growth(tip:f32)->vec3f{
    return mix(vec3f(0.824,0.891,0.969),vec3f(1.095,1.047,0.928),tip);
}

fn branch_irradiance(p:vec3f,n:vec3f,ray:vec3f,tip:f32)->vec4f{
    let sunward=saturate(dot(ray,flight.sun.xyz));
    return vec4f(bounce(p+n*0.12,n),(0.52+0.64*tip)*sunward*sunward*sunward);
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
        tile=u32(finish_tag(i))+select(0u,8u,elevated)+u32(round(turn*f32(steps)))%steps;
        span=vec2f(length(size));
        normal=normalize(view+vec3f(0.,0.,0.35));
        tint=vec3f(1.);
    }
    let p=m[3]+right*(span.x*i.p.x)+up*(span.y*i.p.y);
    let air=canopy_air(-view,length(delta));
    let ambient=vec4f(bounce(m[3]+normal*0.12,normal),0.);
    return Frond(flight.vp*vec4f(p,1.),p,normal,vec4f(tint,1.),i.bevel.xy,16u+tile,1u,ambient,air);
}

@vertex
fn branch(vertex: IndexedVertex) -> Frond {
    let i = instance(vertex);
    let m=transform(i);
    if i.bevel.z>=450. {return card(i,m);}
    var p=m*vec4f(i.p,1.);
    let q=vec3f(dot(m[0],m[0]),dot(m[1],m[1]),dot(m[2],m[2]));
    let tag=u32(i.bevel.z);
    let span=f32(tag>>3u);
    // Clip only whole crowns. Pulling individual hidden vertices behind
    // the near plane stretches the triangle right across the screen.
    let c=m[3]-flight.eye_showcase.xyz;
    let edge=shoot_ranges(q).y;
    let hidden=0.585*sqrt(edge)-0.66*sqrt(max(q.x,max(q.y,q.z)));
    if hidden>0. && dot(c,c)<hidden*hidden {return clipped_frond();}
    var coverage=1.;
    if span>0. {
        // The CPU retains the detailed profile up to the nearest point of
        // the AABB. Finish this fade at the centre, before that handoff.
        let axis=vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y);
        let middle=max(min(q.x,q.y),min(max(q.x,q.y),q.z));
        let limit=middle*span*span*dot(axis,axis);
        coverage=1.-smoothstep(limit*0.419,limit*0.981,dot(c,c));
        if coverage==0. {
            return clipped_frond();
        }
    }
    let layer=tag&7u;
    let anchored=p-flight.eye_showcase.xyz;
    coverage*=smoothstep(0.343*edge,0.753*edge,dot(anchored,anchored));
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
    // A shoot shares its colour with the crown, with fresher growth at
    // its exposed ends. Measure in the unbent profile so this stays put
    // when the tips bend through sun and shade.
    let tip=saturate(i.p.z+0.5)*select(0.4,0.64+0.36*i.bevel.y,layer!=0u);
    let tint=select(cultivar(i)*new_growth(tip),flight.finish.rgb,edit)*(abs(i.bevel.w)-2.);
    // Irradiance and atmospheric scattering vary across a bough, far more
    // slowly than the individual leaves or the sunlit gaps between them.
    let delta=p-flight.eye_showcase.xyz;
    let ray=normalize(delta);
    let ambient=branch_irradiance(p,n,ray,tip);
    let air=canopy_air(ray,length(delta));
    return Frond(flight.vp*vec4f(p,1.),p,n,vec4f(pigment(tint),coverage),i.bevel.xy,layer,u32(i.bevel.w<0.),ambient,air);
}

fn shade_branch(s:Frond,n:vec3f,base:vec3f,coverage:f32)->vec4f{
    let p=s.point;
    let sun=visibility(p+n*0.058);
    // Thin leaves also receive the sky on their reverse side. A small
    // diffuse floor keeps branches readable inside a backlit crown.
    let gi=s.ambient.rgb+flight.ambient.rgb*vec3f(0.047,0.072,0.092);
    let light=dot(n,flight.sun.xyz);
    let wrap=saturate(light*0.65+0.41);
    let scatter=vec3f(1.41,1.16,0.57)*s.ambient.w*saturate(0.29-light)+0.104;
    let lit=base*(gi+flight.key.rgb*(sun*(1.71*wrap+scatter)));
    if choices().y!=0u {
        return vec4f(inspect_surface(p,base,n,0.79,gi,sun,s.coarse!=0u).rgb,coverage);
    }
    return vec4f(lit*s.air.w+s.air.rgb,coverage);
}

@fragment
fn foliage(s:Frond)->@location(0) vec4f{
    let dx=dpdx(s.uv);
    let dy=dpdy(s.uv);
    if s.tint.a<0.005 {return vec4f(0.);}
    var n=normalize(s.normal);
    var base=s.tint.rgb;
    var coverage=s.tint.a;
    if s.layer>=16u {
        let footprint=max(abs(dx.x*dy.y-dx.y*dy.x),0.4*(dot(dx,dx)+dot(dy,dy)));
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
    return shade_branch(s,n,base,coverage);
}

// Individual terminal twigs and folded leaves. Distance is evaluated at
// each petiole so the near edge of a large tree opens before the far edge.
@vertex
fn sprig(vertex: IndexedVertex) -> Frond {
    let i = instance(vertex);
    let m=transform(i);
    let anchor=m*vec4f(i.p,1.);
    let delta=anchor-flight.eye_showcase.xyz;
    let q=vec3f(dot(m[0],m[0]),dot(m[1],m[1]),dot(m[2],m[2]));
    let range2=dot(delta,delta)/shoot_ranges(q);
    let distance2=range2.x;
    let code=u32(i.bevel.w);
    let joint=fract(i.bevel.w)*256.;
    let phase=floor(joint)/256.;
    let kind=code&15u;
    let cluster=code>=32u;
    let needle=kind==7u || kind==8u;
    let flower=kind==9u;
    var coverage=1.-smoothstep(0.317+phase*0.318,0.642+phase*0.314,distance2);
    if cluster {
        let open=smoothstep(0.258+phase*0.214,0.613+phase*0.211,range2.x);
        coverage=open*(1.-smoothstep(0.385+phase*0.169,0.754+phase*0.219,range2.y));
    }
    // Endpoints differ along a twig. Only a whole leaf or a whole
    // integrated spray can safely collapse to a degenerate triangle.
    if kind!=0u && coverage==0. {return clipped_frond();}

    // One in three blades survives in the shorter index range. Trade
    // projected area between siblings before dropping the extra indices.
    let thin=smoothstep(0.091+phase*0.086,0.252+phase*0.112,distance2);
    let secondary=code>=16u && !cluster;
    if secondary && thin==1. {return clipped_frond();}
    let expand=select(1.+thin*select(1.22,0.48,flower),1.-thin,secondary);
    let scale=select(1.,sqrt(expand),kind!=0u && !cluster);
    let offset=m*vec4f(i.normal*scale,0.);
    // One travelling gust per crown. Bend weights are interpolated on
    // the parent segment in the mesh builder. Rotor wash and flutter act
    // only on the flexible blade beyond that shared, moving attachment.
    let bend=fract(joint);
    let air=breeze(m[3].xy+m[3].z*vec2f(0.16,0.07))-vec2f(0.,0.09);
    let flex=min(0.231,sqrt(min(q.x,q.y))*0.094)*bend;
    var p=anchor+offset+flex*vec3f(air,-0.29*air.x);
    let local=unpack4x8unorm(u32(i.bevel.z)).xyz*2.-1.;
    var n=normalize(m*vec4f(local/q,0.));
    if kind!=0u && !cluster {
        let jet=rotor_jet(anchor);
        let load=jet.z*(1.-smoothstep(0.13,0.71,length(jet.xy)));
        let twist=sin(dot(anchor,vec3f(1.283,2.073,-1.11))+phase*6.28+flight.location.y*4.31);
        let flutter=n*(twist*(0.059+length(air)*0.229+load*0.39));
        p+=length(offset)*(flutter+load*vec3f(jet.xy*1.44,-0.612));
    }

    var uv=i.bevel.xy;
    var layer=11u;
    if cluster {
        // Four twig sections in one atlas, including two ages of broadleaf.
        let broad=select(0u,3u,phase>0.5);
        let tile=select(select(broad,1u,kind==5u),2u,needle);
        let shift=vec2f(f32(tile&1u),f32(tile>>1u));
        uv=(uv*vec2f(0.5,1.)+vec2f(0.5,0.)+shift)*0.5;
        layer=23u;
    }else if flower {
        layer=0u;
    }else if kind!=0u {
        // The narrow leaf maps are stored in pairs with a margin for
        // filtration. The serrated edge sits inside the folded geometry.
        let second=kind==4u || needle;
        let x=select(0.25,0.75,second);
        let sign=select(-1.,1.,phase>0.5);
        uv=vec2f(x,5./256.)+uv*vec2f(sign*49./256.,246./256.);
        layer=select(24u,25u,kind==3u || needle);
    }

    let shoot=saturate(0.48+i.p.z);
    let edit=flight.finish.w>=0. && flight.selected.x==18u;
    let paint=select(cultivar(i),flight.finish.rgb,edit);
    let bark=vec3f(0.441,0.349,0.246)*(0.831+0.387*bend);
    let age=mix(vec3f(0.946,0.867,0.731),vec3f(1.048,1.107,1.04),phase);
    let exposure=0.799+0.274*bend;
    let growth=select(new_growth(shoot)*age*exposure,vec3f(0.897+0.168*phase),flower);
    let tint=select(bark,paint*growth,kind!=0u);
    let outward=anchor-m[3];
    var ambient:vec4f;
    var haze=vec4f(0.,0.,0.,1.);
    if cluster {
        // A whole shoot follows the crown's light field. Facing all
        // its blades toward the eye would flip the key light on a roll.
        n=normalize(n*0.49+normalize(outward+offset+vec3f(0.,0.,0.008)));
        let eye=p-flight.eye_showcase.xyz;
        let ray=normalize(eye);
        ambient=branch_irradiance(p,n,ray,shoot);
        haze=canopy_air(ray,length(eye));
    }else{
        let sky=normalize(n*0.52+vec3f(0.,0.,0.63)+outward*0.38);
        let open=saturate(0.35+0.541*bend+0.293*shoot);
        ambient=vec4f(flight.ambient.rgb*(hemisphere_light(sky)*open+vec3f(0.112,0.137,0.144)),open);
    }
    return Frond(flight.vp*vec4f(p,1.),p,n,vec4f(pigment(tint),coverage),uv,layer,u32(thin>0.5),ambient,haze);
}

@fragment
fn leaf(s:Frond)->@location(0) vec4f{
    let p=s.point;
    let dx=dpdx(s.uv);
    let dy=dpdy(s.uv);
    if s.tint.a<0.005 {return vec4f(0.);}
    var sample=vec4f(0.5,0.5,0.65,1.);
    if s.layer!=0u {
        sample=textureSampleGrad(grain_maps,linear_filter,s.uv,s.layer,dx,dy);
    }
    let wood=s.layer==11u;
    let coverage=s.tint.a*select(saturate(sample.a*1.184),1.,wood);
    if coverage<0.035 {return vec4f(0.);}
    let detail=sample.rgb/select(max(sample.a,0.015),1.,wood);

    var n=normalize(s.normal);
    let slope=detail.xy*2.-1.;
    if s.layer==23u {
        n=normalize(n+vec3f(slope,slope.y-slope.x)*0.82);
        return shade_branch(s,n,s.tint.rgb*(detail.z*1.72),coverage);
    }
    let view=normalize(flight.eye_showcase.xyz-p);
    n=select(-n,n,dot(n,view)>0.);
    n=normalize(n+vec3f(slope,slope.y-slope.x)*0.594);
    let exposure=select(1.52,1.263,wood);
    var base=s.tint.rgb*(detail.z*exposure);
    if s.layer==0u {
        let vein=1.-smoothstep(0.008,0.094,abs(s.uv.x));
        let petal=base*(0.804+s.uv.y*0.277+vein*0.166);
        base=mix(vec3f(0.941,0.553,0.104),petal,smoothstep(0.026,0.259,s.uv.y));
    }
    let sun=visibility(p+n*0.037);
    let light=dot(n,flight.sun.xyz);
    var direct=base*(1.72*saturate(light*0.71+0.286)*sun);
    if !wood {
        let forward=saturate(-dot(view,flight.sun.xyz));
        let through=saturate(0.41-light*0.78)*(0.219+1.013*forward*forward*forward);
        let wrap=saturate(light*0.697+0.383);
        let wax=saturate(dot(n,normalize(view+flight.sun.xyz)));
        let gloss=0.034*pow(wax,23.)*sun;
        let rim=1.-saturate(dot(view,n));
        let thin=s.ambient.w*(0.053+0.193*rim*rim);
        // Diffuse transmission remains visible under the opaque shadow
        // caster. The warmer direct component follows the resolved sun.
        let light=vec3f(1.638*wrap+0.104)+vec3f(1.284,1.119,0.543)*through;
        direct=base*(light*sun+vec3f(1.053,1.,0.417)*thin)+gloss;
    }
    let lit=base*s.ambient.rgb+flight.key.rgb*direct;
    if choices().y!=0u {
        return vec4f(inspect_surface(p,base,n,0.71,s.ambient.rgb,sun,s.coarse!=0u).rgb,coverage);
    }
    return vec4f(lit*s.air.w+s.air.rgb,coverage);
}
