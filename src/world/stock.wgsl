// Generated in surfaces/finish.rs. XY are signed OpenGL slopes. Subtract
// resolved slope energy from the filtered second moment to widen the lobe
// only where the individual facets disappear into one pixel.
fn detail_lod(x:vec2f,y:vec2f)->f32 {
    // Cap the eccentricity of the facet footprint. Keep broad scans
    // anisotropic, but integrate fine scratches and grit with one mip
    // lookup. Both area and trace are invariant under a camera roll.
    let area=max(abs(x.x*y.y-x.y*y.x),0.4*(dot(x,x)+dot(y,y)));
    return 0.5*log2(max(1.,65536.*area));
}
fn microstructure(layer:u32,st:vec2f,x:vec2f,y:vec2f)->vec4f {
    let a=textureSampleLevel(grain_maps,detail_filter,st,layer,detail_lod(x,y));
    let slope=a.xy*2.-1.;
    return vec4f(slope,a.z-0.18*dot(slope,slope),a.w);
}

// Micro-relief is filtered out once its footprint reaches a few
// millimetres. Use the same threshold for the indoor and outdoor cuts.
fn micro_weight(span:f32)->f32{
    return 1.-smoothstep(0.00052,0.0027,span);
}
fn pores(uv:vec2f,x:vec2f,y:vec2f)->vec4f {
    let rate=vec2f(1./0.172,1./0.054);
    return microstructure(VESSELS,uv*rate,x*rate,y*rate);
}

// Tricubic weight on a trilinear lattice. The next Z slice is in the
// second channel at the same XY. A single bilinear fetch yields two
// independent, continuous fields, also through cut faces and negative Z.
fn solid_field(p:vec3f)->vec2f {
    let i=floor(p);
    let t=smoothstep(vec3f(0.),vec3f(1.),p-i);
    let uv=(i.xy+i.z*vec2f(37.,17.)+t.xy+0.5)/256.;
    let v=textureSampleLevel(grain_maps,detail_filter,uv,14,0.);
    return mix(v.rb,v.ga,t.z);
}

// Gradient of a recess in metres, in the same UV frame as from_slope.
// This differentiates the cut actually visible in the pigment, without
// a neighbouring noise or height lookup. Cap the slope at a broken edge.
fn cut_slope(depth:f32,x:vec2f,y:vec2f)->vec2f {
    let det=x.x*y.y-x.y*y.x;
    let d=y.yx*dpdx(depth)-x.yx*dpdy(depth);
    return clamp(d*(sign(det)/max(1.e-14,abs(det))),vec2f(-0.74),vec2f(0.74));
}

// Growth direction belongs to the piece. Even the sawn end is sampled in
// this frame. V follows distance to a tapering, off-centre pith in metres.
fn log_frame(local:vec3f,size:vec3f,seed:f32)->vec2f {
    let q=select(select(local,local.yzx,size.y>size.x),local.zxy,size.z>max(size.x,size.y));
    let core=vec2f(0.11*seed-0.055,0.048+0.069*seed);
    let radial=length(q.yz+core+q.x*vec2f(0.015*seed-0.009,-0.004));
    return vec2f(q.x*0.89,radial*6.37)+seed;
}

// Traffic occupies the final square below the wake and foam rows.
fn traffic_uv(q:vec2f)->vec2f {
    let size=vec2f(textureDimensions(ground_light));
    return vec2f(q.x+0.5,1.+(q.y-0.5)*(size.x/size.y));
}

fn traffic(p:vec2f,neutral:vec4f)->vec4f {
    let projection=select(YARD_MAP,FARM_MAP,place_id()==2.);
    let q=p*projection.xy+projection.zw;
    let fade=1.-smoothstep(0.46,0.498,max(abs(q.x),abs(q.y)));
    if fade==0. {return neutral;}
    let uv=traffic_uv(q);
    return mix(neutral,textureSampleLevel(ground_light,linear_filter,uv,0.),fade);
}

fn cleared(p:vec3f,t:vec4f)->f32 {
    let q=(p-t.xyz)*flight.wind.z*vec3f(1.,1.,4.);
    return t.w*(1.-smoothstep(0.009,0.203,dot(q,q)));
}

// The early exit is uniform. At altitude there is no material history to
// evaluate. Rewinding, landing and re-arming use the same clock as drift.
fn downwash(p:vec3f)->f32 {
    let a=flight.traces[0];
    let b=flight.traces[1];
    let c=flight.traces[2];
    if choices().x!=0u || a.w+b.w+c.w==0. {return 0.;}
    return max(cleared(p,a),max(cleared(p,b),cleared(p,c)));
}

// A pair of steep joints and a shallower sheet run through the whole
// rock mass. Retain the area of a fissure as it shrinks below one pixel.
fn rock_joint(section:f32,spacing:f32,width:f32,footprint:f32)->vec2f {
    let x=section-spacing*round(section/spacing);
    let band=width+0.61*footprint;
    let groove=1.-smoothstep(0.,band,abs(x));
    let lip=-sign(x)*4.*groove*(1.-groove);
    return vec2f(groove,lip)*(width/band);
}

// Project the scan and the striations in world space so that the same
// vein crosses a sloping crown, a broken face and the blocks at its foot.
fn outcrop(source:Sampled,p:vec3f,n:vec3f,field:vec2f,
           px:vec3f,py:vec3f,span:f32,gradient:ptr<function,vec3f>)->Sampled {
    var a=source;
    let yard=place_id()==1.;
    let granite=place_id()==3.;
    let sea=yard||granite;
    let grit=1.-smoothstep(0.013,0.049,span);
    let worn=smoothstep(0.09,0.86,n.z)*select(0.,1.,sea);
    var mineral=vec2f(0.5);
    var grain=vec2f(0.68,0.51);
    (*gradient)*=0.56-0.27*worn;
    if grit > 0. {
        mineral=solid_field(p*4.79);
        // Flat surfaces keep the ice direction. Side cuts expose grains
        // in section. A single projection would stretch into long lines.
        var w=max(n*n*n*n-0.004,vec3f(0.));
        w/=w.x+w.y+w.z;
        grain=vec2f(0.);
        var relief=vec3f(0.);
        if w.z > 0. {
            let ice=mat2x2f(-0.80,0.60,-0.60,-0.80);
            let top=microstructure(STRIAE,ice*p.xy,ice*px.xy,ice*py.xy);
            grain+=w.z*top.zw;
            relief+=vec3f(vec2f(top.x,-top.y)*ice,0.)*w.z;
        }
        if w.x > 0. {
            let side=microstructure(STRIAE,p.yz,px.yz,py.yz);
            grain+=w.x*side.zw;
            relief+=vec3f(0.,side.x,-side.y)*w.x;
        }
        if w.y > 0. {
            let face=microstructure(STRIAE,p.xz,px.xz,py.xz);
            grain+=w.y*face.zw;
            relief+=vec3f(face.x,0.,-face.y)*w.y;
        }
        (*gradient)+=relief*grit*(0.33+0.58*worn);
    }
    let dust=(grain.y-0.51)*grit;
    let chip=(a.height-0.5)*0.039+(mineral.x-0.5)*0.073*grit;
    var rough=mix(a.rough,grain.x,0.41+0.29*worn);
    var tint=mix(vec3f(1.),a.tint,0.53-0.24*worn);
    tint*=1.+0.88*dust+0.14*(mineral.y-0.5)*grit;

    // Gneiss has inclined bands of mica and quartz. Fewer pale dikes cut
    // across the warmer, coarser granite. Keep both out of the mine joints.
    if sea {
        let strike=select(vec2f(0.8660254,-0.5),vec2f(0.96,-0.28),yard);
        let steep=vec3f(strike,0.17);
        let sheet=vec3f(-0.091,0.142,0.977);
        let crosscut=vec3f(-strike.y,strike.x,-0.109);
        let warp=(field-0.5)*0.27+(solid_field(p*0.17)-0.5)*1.65;
        var cut=rock_joint(dot(p,steep)+warp.x+chip,3.47,0.029,span);
        var cleft=rock_joint(dot(p,crosscut)-warp.y-chip,5.83,0.054,span);
        var bed=rock_joint(dot(p,sheet)+warp.y+chip,1.93,0.023,span);
        cut*=smoothstep(0.37,0.79,field.y+0.13*n.z);
        cleft*=smoothstep(0.42,0.77,field.x-0.09*n.z);
        bed*=smoothstep(0.22,0.68,field.y-0.32*n.z);
        let shadow=saturate(cut.x+cleft.x+bed.x);
        (*gradient)+=0.72*(steep*cut.y+crosscut*cleft.y+sheet*bed.y);

        let fold=dot(p,vec3f(0.265,-0.485,0.829))+0.56*warp.x+0.27*warp.y+chip;
        let vein=rock_joint(fold,select(4.93,1.87,yard),0.047,span);
        let spar=vein.x*smoothstep(0.12,0.56,field.y+0.19*a.height);
        tint+=vec3f(0.335,0.34,0.32)*spar;
        if yard {
            // Dark mica lenses taper within a pale quartz and feldspar layer.
            // Filter each thickness in metres as the camera moves away.
            let lens=smoothstep(0.33,0.87,field.x-0.24*warp.y+0.091*mineral.y);
            let lamina=fold+0.213*warp.y+0.195*field.y+1.14*chip;
            let core=rock_joint(lamina,0.791,0.032+0.129*lens,span);
            let rim=rock_joint(lamina-0.163*lens-0.047,0.791,0.028+0.113*lens,span);
            let mica=rock_joint(lamina+0.147*field.x-0.053*warp.x,0.129,0.017,span);
            let dark=core.x*(0.099+0.168*lens)+mica.x*(0.202*lens);
            tint*=1.-vec3f(1.05,0.967,0.854)*dark;
            tint+=vec3f(0.263,0.218,0.162)*(rim.x*(0.37+0.63*lens));
            rough+=0.18*dark-0.047*rim.x;
        }
        tint*=1.-0.49*shadow;
        a.ao*=1.-0.43*shadow;
        rough+=0.177*shadow-0.13*spar;

        // A black maritime lichen belt above the wave film. Dry crowns
        // weather pale grey, with isolated ochre patches on rough stone.
        let z=p.z-mean_level()+0.29*(field.x-0.5)+2.7*chip;
        let black=1.-smoothstep(0.14-span,0.35+span,z);
        let crust=smoothstep(0.41,0.91,z)*smoothstep(0.46,0.82,
            field.y*0.55+mineral.y*0.34+n.z*0.27+dust*0.61);
        let ochre=smoothstep(0.76,0.97,mineral.x-0.41*dust+0.16*warp.y)*crust;
        tint*=mix(vec3f(1.),vec3f(0.86,0.96,1.045),crust);
        tint*=mix(vec3f(1.),vec3f(1.11,0.94,0.56),ochre);
        tint*=mix(vec3f(1.),vec3f(0.53,0.57,0.58),black);
        rough+=0.14*crust+0.06*black;
    }
    a.tint=tint;
    a.rough=clamp(rough,0.29,0.94);
    a.slope=vec2f(0.);
    return a;
}

// A thin film on a touched surface broadens its specular lobe. Suppress
// whole impressions between contacts. The continuous wipe remains visible.
fn handling(uv:vec2f,x:vec2f,y:vec2f,seed:f32)->f32{
    let pitch=1./0.076;
    let q=uv*pitch+seed;
    let a=textureSampleLevel(grain_maps,detail_filter,q,SEBUM,detail_lod(x*pitch,y*pitch));
    let touch=hash(floor(q));
    let contacts=smoothstep(vec3f(0.38,0.62,0.81),vec3f(0.62,0.79,1.),vec3f(touch));
    return dot(a.xyz,contacts)+abs(a.w-0.5)*0.74;
}

// A physical distance to the nearest actual edge, excluding the current
// face. Works also on bevels where two distances are small but non-zero.
fn edge_distance(rim:vec3f)->f32 {
    return max(0.,min(max(rim.x,rim.y),min(max(rim.x,rim.z),max(rim.y,rim.z))));
}

// Head, oxidised collar and tangent slope. Resolve only where the diameter
// spans a few pixels. A wider footprint already contains the filtered
// imprint and runoff in the boards and flashing layers.
struct Fastener {
    head:f32,
    oxide:f32,
    slope:vec2f,
}

fn nail(st:f32,slot:f32,rate:f32,span:f32,seed:f32,stain:f32)->Fastener {
    // Each pair is centred on the same cross-bearer as finish::boards.
    let x=fract(st*4.+0.5)-0.5;
    let q=vec2f(0.48*x+0.003*(stain-0.55),abs(slot)-9.3/(32.*rate));
    let dist=length(q);
    let radius=0.00335+0.00055*seed;
    let aa=0.000082+0.58*span;
    let weight=1.-smoothstep(0.0014,0.005,span);
    let head=1.-smoothstep(radius-aa,radius+aa,dist);
    let ring=1.-smoothstep(0.,0.00141+aa,abs(dist-radius));
    let normal=q*vec2f(1.,-sign(slot))*(244.*ring);
    return Fastener(head*weight,ring*weight,normal*weight);
}

fn bolt(st:vec2f,pitch:vec2f,span:f32)->Fastener {
    // Hexagonal crown and round washer above the stain in flashing().
    // The fold repeats twice. Z in the bake runs towards the upper edge.
    let at=(st-vec2f(6.,-9.)/256.)*vec2f(2.,1.);
    let p=(at-round(at))*vec2f(0.5,1.)/pitch;
    if max(abs(p.x),abs(p.y))>0.023 {return Fastener();}
    let aa=0.00014+0.54*span;
    let scale=1.-smoothstep(0.002,0.009,span);
    let n=vec2f(0.8660254,0.5);
    let along=dot(abs(p),n);
    let hex=max(along,abs(p.y));
    let bevel=select(vec2f(0.,1.),n,along>abs(p.y))*sign(p);
    let ring=length(p);
    let rim=1.-smoothstep(0.00031,0.00136+aa,abs(hex-0.008));
    let washer=1.-smoothstep(0.,0.00181+aa,abs(ring-0.013));
    let seat=1.-smoothstep(0.0125-aa,0.013+aa,ring);
    let cap=1.-smoothstep(0.0076-aa,0.008+aa,hex);
    let slope=1.31*rim*bevel+69.*washer*p;
    return Fastener((0.57*seat+0.43*cap)*scale,(washer+rim*0.68)*scale,
                    slope*vec2f(1.,-1.)*scale);
}
