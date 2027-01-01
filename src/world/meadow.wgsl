struct Planting {
    @location(0) bed:vec3f,
    @location(1) height:vec4f,
    @location(2) tint:vec4f,
    @location(3) bits:vec2u,
}

struct Sward {
    @builtin(position) clip:vec4f,
    @location(0) world:vec3f,
    @location(1) uv:vec2f,
    @location(2) colour:vec4f,
    @location(3) @interpolate(flat) layer:u32,
}

// Zero, one and two identify direct geometry. Higher values index masks.
const HUSK:u32=1u;
const RUSH:u32=2u;
const PEBBLE_VERTICES:u32=13u;
const STALK_BASE:u32=PEBBLE_VERTICES+32u*4u;
const REED_BASE:u32=STALK_BASE+32u*64u;

// Staggered sword leaves curl out from a common rhizome. The flower
// spike grows on the stiffest stem, sharing its wind phase all the way
// from the waterline to the tip of the velvety brown cylinder.
fn reed(i:Planting,v:u32)->Sward{
    let root=vec3f(i.bed.xy,i.height.x);
    let gap=root-flight.eye_showcase.xyz;
    let lens=vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y);
    let d2=dot(gap,gap)/max(0.012,dot(lens,lens)*select(1.,9.,flight.selected.y!=0u));
    let fade=1.-smoothstep(20.*20.,38.*38.,d2);
    let jet=rotor_jet(root);
    let wash=jet.z*(1.-smoothstep(0.13,0.82,length(jet.xy)))*jet.xy;
    let wind=breeze(root.xy)*0.66+wash;
    let axis=i.height.yzw;
    let h=length(axis);
    let leaf=v>>3u;
    let seed=unpack4x8unorm((i.bits.x+leaf*0x85ebca77u)*0x7feb352du);
    let yaw=seed.w*0.43+f32(leaf)*2.39996+f32(i.bits.x&255u)*0.02454;
    let radial=vec2f(cos(yaw),sin(yaw));
    var p=root;
    var dye=i.tint.rgb;
    var uv=vec2f(0.);
    if leaf<11u {
        let t=f32((v>>1u)&3u)/3.;
        let edge=f32(v&1u)*2.-1.;
        let age=f32(leaf)*0.1;
        let spread=(0.057+age*0.369)*(0.65+0.56*seed.y);
        let sweep=t*(0.39+0.61*t);
        let width=(0.011+0.014*seed.x)*(1.-0.93*t*t*t);
        let side=vec2f(-radial.y,radial.x)+radial*((seed.z-0.5)*t*2.7);
        let bend=radial*spread*(0.147+sweep)+wind*t*t;
        let droop=t*t*t*(0.45*age+0.12*seed.z);
        p+=axis*(t*(1.12-0.26*seed.y)-droop)+vec3f(bend*h+edge*width*side,-0.047);
        dye*=mix(vec3f(0.73,0.76,0.84),vec3f(1.19,1.15,0.97),t)*(0.79+0.34*seed.x);
        uv=vec2f(edge,t);
    }else{
        if (i.bits.y>>16u)==0u {return Sward(vec4f(0.,0.,-1.,1.),p,uv,vec4f(0.),RUSH);}
        let ring=(v-88u)/5u;
        let side=f32((v-88u)%5u)*1.256637;
        let z=array<f32,6>(-0.02,h+0.137,h+0.156,h+0.315,h+0.337,h+0.382)[ring];
        let r=array<f32,6>(0.009,0.006,0.023,0.019,0.004,0.001)[ring];
        let t=z/(h+0.382);
        p+=axis*(z/h)+vec3f(r*vec2f(cos(side),sin(side))+wind*t*t*0.32*h,0.);
        dye=mix(dye,vec3f(0.371,0.194,0.084),smoothstep(h+0.136,h+0.156,z));
        uv=vec2f(side,t);
    }
    return Sward(flight.vp*vec4f(p,1.),p,uv,vec4f(dye*dye,fade),RUSH);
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

// wheel_phase() stores a turn at the cell centre and its change per metre.
// The same 1.82 m axle and 38 cm tyre also cut the distant grain surface.
fn unpressed(i:Planting,offset:vec2f)->f32{
    let b=i.bits.x;
    let slope=(vec2f(vec2u(b>>8u,b>>14u)&vec2u(63u))-32.)*(1./448.);
    let u=f32(b&255u)*(1./255.)+dot(slope,(offset-0.5)*i.bed.z);
    let wheel=abs(abs(fract(u+0.5)-0.5)*15.86-0.91);
    return smoothstep(0.19,0.66,wheel);
}

// A 64-vertex stalk is only submitted in the nearest grain patches. Use
// the same flexed centre line for the stem, the flag leaves and the husks.
fn culm(t:f32,sway:vec3f)->vec3f{
    let a=min(2.,floor(t*3.));
    let arc=mix(a*a,(a+1.)*(a+1.),t*3.-a)/9.;
    return vec3f(sway.xy*mix(t,arc,0.64),sway.z*t);
}
fn stalk(v:u32,root:vec3f,sway:vec3f,side:vec2f,age:vec4f,fade:f32)->Sward{
    let edge=f32(v&1u)*2.-1.;
    let tangent=vec2f(-side.y,side.x);
    var u=side;
    var span=0.;
    var h=0.;
    var tip=vec3f(0.);
    var pigment=vec3f(0.18,0.128,0.034);
    if v<8u {
        h=f32(v>>1u)/3.;
        span=0.0032-h*0.0021;
        u=side+tangent*(h-0.5);
        pigment*=0.33+1.39*h;
    }else if v<16u {
        // Opposed leaves turn from a narrow sheath into an arched blade.
        let upper=v>=12u;
        h=select(1./3.,2./3.,upper);
        let length=select(0.22,0.149,upper)*(0.58+0.38*age.w);
        let across=tangent*select(-1.,1.,upper);
        let k=v&3u;
        if k!=0u {
            let end=k==3u;
            tip=length*vec3f(across*select(0.37,1.,end),select(0.68,0.54,end));
            span=select(0.011,0.,end);
        }
        pigment=mix(vec3f(0.087,0.097,0.015),vec3f(0.263,0.196,0.04),age.z);
    }else{
        let spike=(v-16u)/6u;
        let k=(v-16u)%6u;
        let turn=fract(age.x*0.714+f32(spike)*0.382);
        let angle=6.283185*turn;
        let out=vec2f(cos(angle),sin(angle));
        u=vec2f(-out.y,out.x)+0.41*out;
        let tier=f32(spike)/7.;
        h=0.728+0.263*tier;
        let arm=(0.039-0.024*tier)*(0.67+turn*0.67);
        let neck=vec3f(out*(arm*0.83),arm*0.86);
        let end=neck+vec3f(out*(0.012+0.009*turn),-0.026);
        if k==1u || k==2u {
            tip=neck;
            span=0.00155;
        }else if k>2u {
            tip=mix(neck,end,select(0.45,1.,k==5u));
            span=select(0.0056,0.,k==5u);
        }
        pigment=vec3f(0.452,0.324,0.096)*(0.70+0.36*turn+0.088*edge);
    }
    let p=root+culm(h,sway)+tip+vec3f(u*span*edge,0.);
    let value=pigment*(0.816+0.27*age.w);
    return Sward(flight.vp*vec4f(p,1.),p,vec2f(edge,h),vec4f(value,fade),HUSK);
}

@vertex
fn meadow(i:Planting,@builtin(vertex_index) v:u32)->Sward{
    if v>=REED_BASE {return reed(i,v-REED_BASE);}
    let empty=Sward(vec4f(0.,0.,-1.,1.),vec3f(0.),vec2f(0.),vec4f(0.),0u);
    let authored=i.bed.z<0.;
    let pebble=v<PEBBLE_VERTICES;
    // If neither the centre nor any corner supports a shoot, skip
    // interpolation, wind and rotor work for the whole bed.
    if !pebble && i.tint.a<0.082 && (i.bits.y>>16u)==0u {return empty;}
    let individual=v>=STALK_BASE;
    let stalk_vertex=max(v,STALK_BASE)-STALK_BASE;
    let group=select(select((max(v,PEBBLE_VERTICES)-PEBBLE_VERTICES)>>2u,8u,pebble),32u+(stalk_vertex>>6u),individual);
    let fine=group>=8u;
    let slot=(group*13u+(i.bits.x>>24u))&15u;
    if (i.bits.y&(1u<<slot))==0u {return empty;}
    var h=i.bits.x^(slot*0x85ebca77u)^((group>>4u)*0x9e3779b9u);
    h=(h^(h>>16u))*0x7feb352du;
    h=(h^(h>>15u))*0x846ca68bu;
    let r=unpack4x8unorm(h^(h>>16u));
    let age=unpack4x8unorm(h*0x45d9f3bu);
    let offset=(vec2f(vec2u(slot&3u,slot>>2u))+0.047+r.xy*0.906)*0.25;
    let stage=select(0u,(i.bits.x>>20u)&15u,!authored && place_id()==2.);
    let forest=stage==8u;
    let crop_bed=stage>0u && !forest;
    if individual && !crop_bed {return empty;}
    let standing=select(1.,unpressed(i,offset),crop_bed);
    let cover=crop(i,offset)*(0.31+0.69*standing);
    if !authored && !pebble && (cover<=0.082 || r.w>smoothstep(0.082,0.769,cover)) {return empty;}
    if pebble && r.x>0.827-0.61*cover {return empty;}
    let root=select(planted(i,offset),vec3f(i.bed.xy,i.height.x),authored);
    if (i.bits.x&0x80000000u)!=0u && root.z<mean_level()+0.055 {return empty;}
    let here=root-flight.eye_showcase.xyz;
    let y=vec3f(flight.vp[0].y,flight.vp[1].y,flight.vp[2].y);
    let projected=dot(here,here)/max(dot(y,y)*select(1.,9.,flight.selected.y!=0u),0.012);
    let reach_m=select(39.,79.,crop_bed);
    let limit=select(reach_m,select(15.6,12.7,group>=16u),fine);
    let extent=select(limit,4.52,individual)*(0.778+0.222*r.z);
    let fade=1.-smoothstep(extent*extent*0.373,extent*extent,projected);
    if fade==0. {return empty;}

    if pebble {
        // Two irregular hexagons and an offset cap. Seat each vertex on the
        // actual triangle beneath it, including across a cell diagonal.
        let side=v%6u;
        let angle=6.283185*age.y+1.047198*f32(side);
        let radial=vec2f(cos(angle),sin(angle));
        let crown=(age.zw-0.5)*0.31;
        let base=radial*(0.86+0.13*cos(angle*3.+age.z));
        let ring=select(base,0.73*base+0.66*crown,v>=6u);
        let uv=select(ring,crown,v==12u);
        let width=(0.023+0.054*r.y)*fade;
        let footprint=uv*vec2f(width,width*(0.56+0.49*r.z));
        var p=planted(i,offset+footprint/i.bed.z);
        let height=width*(0.43+0.45*r.w);
        p.z+=select(-0.009,height*select(0.71,1.,v==12u),v>=6u);
        let rock=mix(vec3f(0.085,0.073,0.066),vec3f(0.317,0.292,0.246),age.x);
        return Sward(flight.vp*vec4f(p,1.),p,uv,vec4f(rock,1.),0u);
    }

    let uv=vec2f(f32(((v+1u)>>1u)&1u),f32((v>>1u)&1u));
    let grain=select(f32(stage)*(1./7.)*standing,0.,forest);
    let oats=grain>0. && age.w<0.39+0.586*grain;
    if individual && (!oats || grain<0.26) {return empty;}
    let panicle=!forest && age.x<cover*mix(0.15,0.55,smoothstep(0.02,0.146,i.tint.r-i.tint.g));
    let herb=age.x>0.817+0.047*cover;
    let fern=forest && r.z<0.366;
    // Flowering patches follow the moist field edges, away from stubble
    // and the heavily shaded forest interior. Reuse an existing tuft.
    let tuft=0.971+0.224*sin(dot(root.xy,vec2f(0.722,0.983))+sin(root.y*1.871-root.x*1.172));
    let stand=sin(dot(root.xy,vec2f(0.486,-0.294))+0.82*tuft);
    let flower=place_id()==2. && stage==0u && !authored && cover>0.40
        && stand>0.29 && age.z+0.144*stand>0.975;
    var layer=select(7u,12u,panicle);
    if herb {layer=13u;}
    if oats {layer=20u;}
    if fern {layer=21u;}
    if flower {layer=22u;}
    let direction=age.y*6.283185;
    let side=vec2f(cos(direction),sin(direction));
    let density=cover*(0.62+0.38*cover);
    let pitch=clamp(i.bed.z*0.5,0.631,1.);
    let spread=select(pitch*(0.321+0.389*cover+0.214*r.z+0.123*grain),-i.bed.z,authored);
    let stature=select(select(1.,1.387,panicle),0.652,herb);
    let blades=min(0.693,(0.078+0.373*density)*(0.57+age.z*0.719)*stature*tuft);
    let oat_height=(0.504+0.168*age.z+0.178*tuft+0.136*stand)*grain;
    var height=max(blades,oat_height);
    let coast=place_id()==1. || place_id()==3.;
    if coast && !authored {height*=0.68+0.19*cover;}
    if fern {height=0.411+0.264*age.w;}
    if flower {height=0.414+0.317*age.w;}
    let lean=select(1.,0.43,flower || oats);
    let growth=select(vec3f(side.yx*vec2f(-1.,1.)*(r.w-0.5)*(height*lean),height),i.height.yzw,authored);
    let air=breeze(root.xy);
    let wind=air*growth.z*(1.+0.46*grain);
    var sway=growth+vec3f(wind,0.);
    let jet=rotor_jet(root);
    if jet.z>0. {
        let r=length(jet.xy);
        let load=jet.z*(1.-smoothstep(0.13,0.71,r));
        // Bend the blade around its root without stretching it.
        let bend=vec3f(jet.xy/max(0.14,r),-0.37);
        let flex=sway+growth.z*load*bend;
        sway=flex*sqrt(dot(sway,sway)/max(1.e-8,dot(flex,flex)));
    }
    if individual {
        return stalk(stalk_vertex&63u,root,sway*(1.025+age.x*0.107),side,age,fade);
    }
    let flare=mix(0.748,1.181,uv.y);
    let tilt=(uv.x-0.5)*(r.x-0.5)*height*uv.y*(0.977-0.59*grain);
    // Seat both ends of each clump on the heightfield. A horizontal lower
    // edge can float well above a bank even when the centre is grounded.
    // Thin the population, not the height of every plant. Retain the
    // silhouette and the parallax of seed heads until the final sample.
    let widen=select(0.18,0.,fine)*smoothstep(42.,221.,projected);
    let width=select(fade,(0.84+0.16*fade)*(1.+widen),crop_bed);
    let reach=side*spread*(uv.x-0.5)*width;
    var seat=root;
    if !authored {
        seat.z=planted(i,offset+reach*(0.748/i.bed.z)).z;
    }
    let scale=select(fade,1.,crop_bed);
    let p=seat+vec3f(reach*flare,tilt*scale)+sway*(scale*uv.y)-vec3f(0.,0.,0.023);
    let wheat=vec3f(0.756,0.642,0.329);
    let green=i.tint.rgb*select(vec3f(1.),vec3f(0.719,0.912,0.758),herb);
    // Ripe seed heads form patches with the underlying turf. Shade the
    // blade bases towards the soil instead of cutting green cards into it.
    let ripe=saturate(0.39+0.81*(tuft-0.8)+0.39*(age.w-0.5));
    let sheath=mix(green*vec3f(0.994,0.875,0.824),green,uv.y);
    var tint=mix(sheath,wheat,select(age.w*0.055+ripe*uv.y*0.22,0.14+ripe*0.8*uv.y,panicle));
    if coast {
        // Salt wind dries the tips first. Keep basal leaves green in deep soil.
        let dry=smoothstep(0.17,0.91,0.41+0.33*stand+0.39*(1.-cover)+i.tint.r-i.tint.g);
        tint=mix(tint,vec3f(0.824,0.712,0.458),dry*uv.y*(0.43+0.52*age.w));
    }
    // Broad bands of bent stems catch the sun together. Smaller variations
    // stay attached to each tuft even through a bank or a rewind.
    let amber=mix(vec3f(0.548,0.504,0.227),vec3f(0.776,0.621,0.312),0.5+0.43*stand);
    let ears=mix(vec3f(0.311,0.259,0.128),amber,uv.y);
    let plant=select(mix(tint,ears,grain),vec3f(0.347,0.487,0.164),fern);
    let foliage=select(plant,vec3f(0.445,0.531,0.223),flower);
    let sheen=1.+uv.y*dot(air,flight.sun.xy)*(0.492+0.667*grain);
    let light=mix(0.26+0.823*uv.y,0.119+0.75*uv.y,grain)*(1.+0.038*grain*smoothstep(43.,156.,projected));
    let wax=mix(vec3f(0.78,0.95,1.18),vec3f(1.08,0.96,0.88),age.z);
    let colour=foliage*foliage*light*(0.697+0.364*age.z)*sheen*mix(wax,vec3f(1.),grain);
    let leaf=vec2f(select(uv.x,1.-uv.x,r.x>0.5),uv.y);
    return Sward(flight.vp*vec4f(p,1.),p,leaf,vec4f(colour,select(1.,fade,crop_bed)),layer);
}

@fragment
fn grass(s:Sward)->@location(0) vec4f{
    let dx=dpdx(s.uv);
    let dy=dpdy(s.uv);
    let flat=cross(dpdy(s.world),dpdx(s.world));
    var n=vec3f(0.,0.,1.);
    var alpha=1.;
    var tint=s.colour.rgb;
    var rock_rough=0.73;
    if s.layer==HUSK || s.layer==RUSH {
        let up=flat*select(-1.,1.,flat.z>=0.);
        n=normalize(up+vec3f(0.,0.,length(up)*0.54));
    }else if s.layer==0u {
        let face=normalize(flat*select(-1.,1.,flat.z>=0.));
        let rim=dot(s.uv,s.uv);
        // Rolled shingle is rounded above the soil and darker at its
        // embedded foot. Blend the facets into the rounded crown.
        n=normalize(vec3f(s.uv,0.82-rim*0.59)+face*0.38);
        tint*=1.-0.57*smoothstep(0.052,1.08,rim);
        let size=pixel_span(dpdx(s.world),dpdy(s.world));
        let close=1.-smoothstep(0.0025,0.012,size);
        if close>0. {
            let mineral=crystals(s.world.xy,dpdx(s.world.xy),dpdy(s.world.xy));
            rock_rough=mix(rock_rough,mineral.z,close);
            tint*=1.+close*(mineral.w-0.5)*1.48;
            n=normalize(n+vec3f(mineral.x,-mineral.y,0.)*(0.62*close));
        }
    }else{
        // Cover the diagonal of the projected pixel. A stalk frequently
        // spans a single sample while the drone banks over a field.
        let cut=textureSampleGrad(grain_maps,linear_filter,s.uv,s.layer,dx*1.414,dy*1.414);
        if cut.a<0.019 {return vec4f(0.);}
        let leaf=cut.rgb/cut.a;
        // Hide the straight bottom and cropped sides of each tuft. The
        // coverage resolve blends the roots into the scanned turf.
        let margin=min(s.uv.x,1.-s.uv.x);
        let root=smoothstep(0.,0.24,s.uv.y);
        alpha=saturate(cut.a*1.49)*smoothstep(0.,0.12,margin)*(0.14+0.86*root);
        if s.layer==20u {
            // Inside a stand, the real culms pass on either side of the
            // lens. Thin only the supporting clump at arm's length so its
            // enlarged texels cannot hide an entire row on a low pass.
            let gap=s.world-flight.eye_showcase.xyz;
            alpha*=smoothstep(0.033,0.327,dot(gap,gap));
        }
        n=normalize(vec3f(leaf.xy*2.-1.,0.817));
        tint*=leaf.z*1.664;
        if s.layer==22u {
            let petals=smoothstep(0.62,0.826,leaf.z);
            tint=mix(tint,vec3f(0.694,0.663,0.482)*leaf.z,petals);
        }
    }
    let sky=flight.ambient.rgb*vec3f(0.363,0.434,0.478)+electric(s.world);
    let sun=visibility(s.world+vec3f(0.,0.,0.046));
    let light=saturate(dot(n,flight.sun.xyz)*0.798 + 0.175);
    // Backlit grass transmits more light near the thin blade tips.
    let delta=s.world-flight.eye_showcase.xyz;
    let span=length(delta);
    let ray=delta/max(span,1e-8);
    let forward=saturate(dot(ray,flight.sun.xyz));
    let scatter=select(forward*forward*s.uv.y,0.,s.layer==0u);
    var lit=tint*(sky+flight.key.rgb*sun*(1.84*light+vec3f(0.86,0.69,0.33)*scatter));
    if s.layer==0u {
        // The glint on wet shingle shares the same GGX term as the rock.
        let wet=1.-smoothstep(0.027,0.27,s.world.z-mean_level());
        let rough=mix(clamp(rock_rough,0.49,0.91),0.25,wet);
        let l=flight.sun.xyz;
        let h=normalize(l-ray);
        let nl=saturate(dot(n,l));
        let gloss=specular(n,h,saturate(dot(n,h)),max(0.025,-dot(n,ray)),nl,rough*rough,0.);
        let f=fresnel(-dot(ray,h),vec3f(0.04));
        lit=lit*(1.-wet*0.32)+flight.key.rgb*(sun*nl*1.72*gloss)*f;
    }
    // Let the same light shafts cross grass, trunks and the ground.
    let air=air_at(s.clip.xy*flight.atmosphere.xy,span);
    return vec4f(lit*air.a+air.rgb,alpha*s.colour.a);
}
