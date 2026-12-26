struct Planting {
    @location(0) bed:vec3f,
    @location(1) height:vec4f,
    @location(2) tint:vec4f,
    @location(3) bits:vec2u,
}

struct Sward {
    @builtin(position) clip:vec4f,
    @location(0) receiver:vec3f,
    @location(1) uv:vec2f,
    @location(2) colour:vec3f,
    @location(3) @interpolate(flat) layer:u32,
}

// Identical diagonal to HeightField::sample and Land::patch.
fn planted(i:Planting,uv:vec2f)->vec3f {
    let h=i.height;
    let rise=select(vec2f(h.w-h.z,h.z-h.x),vec2f(h.y-h.x,h.w-h.y),uv.x>=uv.y);
    return vec3f(i.bed.xy+uv*i.bed.z,h.x+dot(uv,rise));
}

// Fixed in metres, so the two neighbours on a field margin converge on the
// same height and species mix. Preserve a narrow worn groove down the centre.
fn crop(i:Planting,uv:vec2f)->f32{
    let g=vec4f((vec4u(i.bits.y)>>vec4u(16u,20u,24u,28u))&vec4u(15u))*(1./15.);
    let edge=mix(mix(g.x,g.y,uv.x),mix(g.z,g.w,uv.x),uv.y);
    let d=abs(2.*uv-1.);
    return mix(edge,i.tint.a,1.-max(d.x,d.y));
}

@vertex
fn meadow(i:Planting,@builtin(vertex_index) v:u32)->Sward{
    let empty=Sward(vec4f(0.,0.,-1.,1.),vec3f(0.),vec2f(0.),vec3f(0.),0u);
    let authored=i.bed.z<0.;
    let pebble=v<8u;
    // If neither the centre nor any corner supports a shoot, skip
    // interpolation, wind and rotor work for the whole bed.
    if !pebble && i.tint.a<0.082 && (i.bits.y>>16u)==0u {return empty;}
    let group=select((max(v,8u)-8u)>>2u,8u,pebble);
    let fine=group>=8u;
    let slot=(group*13u+(i.bits.x>>24u))&15u;
    if (i.bits.y&(1u<<slot))==0u {return empty;}
    var h=i.bits.x^(slot*0x85ebca77u)^((group>>4u)*0x9e3779b9u);
    h=(h^(h>>16u))*0x7feb352du;
    h=(h^(h>>15u))*0x846ca68bu;
    let r=unpack4x8unorm(h^(h>>16u));
    let age=unpack4x8unorm(h*0x45d9f3bu);
    let offset=(vec2f(vec2u(slot&3u,slot>>2u))+0.047+r.xy*0.906)*0.25;
    let cover=crop(i,offset);
    if !authored && !pebble && (cover<=0.082 || r.w>smoothstep(0.082,0.769,cover)) {return empty;}
    if pebble && r.x>0.827-0.61*cover {return empty;}
    let root=select(planted(i,offset),vec3f(i.bed.xy,i.height.x),authored);
    if (i.bits.x&0x80000000u)!=0u && root.z<mean_level()+0.055 {return empty;}
    let here=root-flight.eye_showcase.xyz;
    let y=vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y);
    let projected=dot(here,here)/max(dot(y,y),0.012);
    let extent=select(39.,select(15.6,12.7,group>=16u),fine)*(0.778+0.222*r.z);
    let fade=1.-smoothstep(extent*extent*0.373,extent*extent,projected);
    if fade==0. {return empty;}

    if pebble {
        let corners=array<vec2f,5>(vec2f(-0.88,-1.),vec2f(1.,-0.73),vec2f(0.73,1.),vec2f(-1.,0.74),vec2f(-0.19,0.158));
        let radius=vec2f(0.023+0.061*r.y,0.018+0.053*r.z)*fade;
        let footprint=corners[v]*radius;
        var p=planted(i,offset+footprint/i.bed.z);
        let height=(0.38+0.49*r.w)*min(radius.x,radius.y);
        p.z+=select(-0.004,height,v==4u);
        let rock=mix(vec3f(0.098,0.079,0.068),vec3f(0.293,0.271,0.218),age.x);
        return Sward(flight.vp*vec4f(p,1.),p,corners[v],rock,0u);
    }

    let uv=vec2f(f32(((v+1u)>>1u)&1u),f32((v>>1u)&1u));
    let panicle=age.x<cover*mix(0.15,0.55,smoothstep(0.02,0.146,i.tint.r-i.tint.g));
    let herb=age.x>0.817+0.047*cover;
    let layer=select(select(7u,12u,panicle),13u,herb);
    let direction=age.y*6.283185;
    let side=vec2f(cos(direction),sin(direction));
    let density=cover*(0.62+0.38*cover);
    let pitch=clamp(i.bed.z*0.5,0.631,1.);
    let spread=select(pitch*(0.26+0.39*cover+0.237*r.z),-i.bed.z,authored);
    let tuft=0.971+0.224*sin(dot(root.xy,vec2f(0.722,0.983))+sin(root.y*1.871-root.x*1.172));
    let stature=select(select(1.,1.387,panicle),0.652,herb);
    let height=min(0.693,(0.078+0.373*density)*(0.57+age.z*0.719)*stature*tuft);
    let growth=select(vec3f(side.yx*vec2f(-1.,1.)*(r.w-0.5)*height,height),i.height.yzw,authored);
    // The lower two corners are anchored. Only the free end needs
    // wind, disc intersection or bending work.
    var sway=vec3f(0.);
    if uv.y>0. {
        sway=growth+vec3f(breeze(root.xy)*growth.z,0.);
        let jet=rotor_jet(root);
        if jet.z>0. {
            let r=length(jet.xy);
            let load=jet.z*(1.-smoothstep(0.13,0.71,r));
            let bend=vec3f(jet.xy/max(0.14,r),-0.37);
            let flex=sway+growth.z*load*bend;
            sway=flex*sqrt(dot(sway,sway)/max(1.e-8,dot(flex,flex)));
        }
    }
    let flare=mix(0.748,1.181,uv.y);
    let tilt=(uv.x-0.5)*(r.x-0.5)*height*uv.y*0.977;
    // Seat both ends of each clump on the heightfield. A horizontal lower
    // edge can float well above a bank even when the centre is grounded.
    let reach=side*spread*(uv.x-0.5)*fade;
    var seat=root;
    if !authored {
        seat.z=planted(i,offset+reach*(0.748/i.bed.z)).z;
    }
    let p=seat+vec3f(reach*flare,tilt*fade)+sway*fade-vec3f(0.,0.,0.023);
    let wheat=vec3f(0.756,0.642,0.329);
    let green=i.tint.rgb*select(vec3f(1.),vec3f(0.719,0.912,0.758),herb);
    let tint=mix(green,wheat,select(age.w*0.151,0.16+0.49*uv.y,panicle));
    // A cooler, waxy green in the lower blade and a drier, translucent
    // tip. Tint each rooted plant once, before the coverage test.
    let wax=mix(vec3f(0.78,0.95,1.18),vec3f(1.08,0.96,0.88),age.z);
    let colour=tint*tint*wax*vec3f(0.89,0.89,1.24)*(0.296+0.966*uv.y)*(0.84+0.237*age.z);
    let leaf=vec2f(select(uv.x,1.-uv.x,r.x>0.5),uv.y);
    // The shadow transform is affine. Interpolate it directly across
    // translucent blades in daylight, in the same lane used for world
    // coordinates when the lamps need a volume lookup. Pebbles still
    // carry world positions for their geometric normals.
    var receiver=p;
    if flight.ambient.w<=0. {
        receiver=(flight.light*vec4f(p+vec3f(0.,0.,0.046),1.)).xyz;
    }
    return Sward(flight.vp*vec4f(p,1.),receiver,leaf,colour,layer);
}

@fragment
fn grass(s:Sward)->@location(0) vec4f{
    let dx=dpdx(s.uv);
    let dy=dpdy(s.uv);
    var n=vec3f(0.,0.,1.);
    var alpha=1.;
    var tint=s.colour;
    if s.layer==0u {
        let flat=cross(dpdy(s.receiver),dpdx(s.receiver));
        let face=normalize(flat*select(-1.,1.,flat.z>=0.));
        let rim=dot(s.uv,s.uv);
        // Rolled shingle is rounded above the soil and darker at its
        // embedded foot. Shade the existing four faces as one pebble.
        n=normalize(vec3f(s.uv,0.87)+face*0.26);
        tint*=1.-0.57*smoothstep(0.052,1.08,rim);
        let size=pixel_span(dpdx(s.receiver),dpdy(s.receiver));
        let close=1.-smoothstep(0.0025,0.012,size);
        if close>0. {
            let mineral=crystals(s.receiver.xy,dpdx(s.receiver.xy),dpdy(s.receiver.xy));
            tint*=1.+close*(mineral.w-0.5)*1.48;
            n=normalize(n+vec3f(mineral.x,-mineral.y,0.)*(0.62*close));
        }
    }else{
        let cut=textureSampleGrad(grain_maps,linear_filter,s.uv,s.layer,dx,dy);
        if cut.a<0.019 {return vec4f(0.);}
        alpha=saturate(cut.a*1.32);
        n=normalize(vec3f(cut.xy*2.-cut.a,0.817*cut.a));
        tint*=cut.z*(1.664/cut.a);
    }
    var sky=flight.ambient.rgb*vec3f(0.363,0.434,0.478);
    var sun=0.;
    if flight.ambient.w>0. || s.layer==0u {
        sky+=electric(s.receiver);
        sun=visibility(s.receiver+vec3f(0.,0.,0.046));
    }else{
        sun=projected_visibility(s.receiver);
    }
    let light=saturate(dot(n,flight.sun.xyz)*0.798 + 0.175);
    let lit=tint*(sky+flight.key.rgb*(sun*1.983*light));
    return vec4f(lit,alpha);
}
