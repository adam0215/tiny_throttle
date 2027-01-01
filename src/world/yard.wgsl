// The weather lattice keeps three mip-filtered fields alongside its hash.
// One sample picks up mineral deposits, vertical runoff and fine cracks.
fn yard_weather(st:vec2f,span:f32)->vec3f {
    let uv=st*(1./5.7);
    let lod=log2(max(1.,span*(256./5.7)));
    return textureSampleLevel(grain_maps,detail_filter,uv,14,lod).yzw;
}

// Keep runoff vertical even on the skewed UVs of the rusty sheet scan.
// The roof and the hollow web of a girder collect water on their upper lip.
fn yard_runoff(p:vec3f,face:vec3f,span:f32)->vec3f {
    let vertical=vec2f(dot(p.xy,vec2f(0.797,1.173)),p.z);
    return yard_weather(select(vertical,p.xy,abs(face.z)>0.72),span);
}

struct Coating {
    tint:vec3f,
    metal:f32,
    rough:f32,
}

// Dark iron oxide sits between the old finish and the bright cut edge.
// Most of the visible surface is still opaque paint, including on the crane.
fn ship_paint(color:vec3f,a:Sampled,deposit:vec3f,patina:f32,edge:f32,span:f32,wear:f32)->Coating {
    let chip=1.-smoothstep(0.,0.015+span,edge+0.32*span);
    let damp=smoothstep(0.56,0.93,deposit.y+0.26*(patina-0.5));
    let oxide=saturate(0.62*(a.tint.r-a.tint.b)+0.26*(1.-a.ao));
    let score=oxide+deposit.x*0.49+damp*0.16+chip*0.24+patina*0.33+wear*0.42;
    let worn=smoothstep(1.11,1.38,score);
    let crust=mix(vec3f(0.23,0.125,0.093),vec3f(0.62,0.322,0.153),
                      saturate(a.height*0.78+deposit.x*0.71-0.25));
    let scale=0.76+0.21*patina+0.24*deposit.x-0.16*damp;
    let film=color*scale*mix(vec3f(1.),a.tint,0.21);
    let fleck=chip*smoothstep(0.56,0.79,a.height+0.19*deposit.x)*(1.-worn);
    let tint=mix(mix(film,crust,worn),vec3f(0.46,0.435,0.391),fleck*0.68);
    let metal=0.085*(1.-worn)+0.67*fleck;
    let rough=mix(0.49+0.19*a.rough+0.14*(deposit.x-0.5),0.84,worn)-0.25*fleck;
    return Coating(tint,metal,rough);
}

// The lime in the scan is lighter and less chromatic than the fired clay.
// Use its own reflectance. Under sills, damp soot darkens the recessed joints.
fn yard_brick(color:vec3f,a:Sampled,deposit:vec3f,patina:f32,top:f32)->vec3f {
    let mineral=0.56*a.tint.g+0.44*a.tint.b+0.28*(0.5-a.height);
    let mortar=smoothstep(1.075,1.29,mineral);
    let clay=color*vec3f(0.88,1.025,1.06)*clamp(0.48+0.52*a.tint.r,0.57,1.18);
    let lime=mix(vec3f(0.445,0.404,0.348),vec3f(0.69,0.644,0.559),a.height);
    let run=smoothstep(0.55,0.97,deposit.y+0.18*patina);
    let lip=1.-smoothstep(0.,0.17+run*0.68,top);
    let stain=1.-0.21*lip-0.12*run-0.19*deposit.z;
    return mix(clay,lime,mortar)*stain*(0.79+0.24*patina+0.21*deposit.x);
}

// Last 1024 rows of the chart atlas. Bilinear interpolation of signed
// distances preserves the location of a thin contact through a bank.
fn apron_field(p:vec2f)->vec4f {
    let xy=(p+vec2f(136.,76.))*8.;
    let dims=vec2f(textureDimensions(charts));
    let st=(xy+vec2f(0.,dims.y-1024.))/dims;
    let field=textureSampleLevel(charts,linear_filter,st,0.);
    let edge=min(xy,vec2f(2048.,1024.)-xy);
    let coverage=smoothstep(0.5,12.,min(edge.x,edge.y));
    return mix(vec4f(1.,0.,0.,0.),field,coverage);
}

struct Pavement {
    pigment:vec3f,
    rough:f32,
    slope:vec2f,
    damp:f32,
    wet:f32,
    ambient:f32,
}

// Traffic smooths exposed aggregate. Channels beside the inlaid rails
// hold rusty water even as the wheel paths start drying out.
fn apron_finish(p:vec2f,color:vec3f,a:Sampled,concrete:bool,patina:f32,span:f32)->Pavement {
    let field=apron_field(p);
    // A cable and a column can have identical surface clearance.
    // The projected obstruction controls the width of the contact shadow.
    let support=saturate(1.94*field.g);
    let near=1.-smoothstep(0.177,0.274+0.119*support,field.r);
    let ambient=(1.-0.76*field.g)*(1.-near*(0.21+0.37*support));
    let dust=yard_weather(p+vec2f(0.23,0.35)*patina,span);
    let grime=field.b*saturate(0.4+0.78*dust.x+0.53*(a.height-0.5));
    let track=abs(abs(p.y-20.)-5.);
    let lip=1.-smoothstep(0.08,0.49+0.44*dust.x,track);
    let rust=lip*(1.-smoothstep(66.,68.,abs(p.x-8.)));
    let edge=1.-smoothstep(0.2,0.69,field.r);
    let spill=saturate(0.53*edge*(0.43+0.57*support)+rust+0.14*field.g)*(0.41+dust.x);
    // Trowel-polished patches reflect the high windows at a grazing angle.
    // The recesses retain a darker, unsmoothed grit.
    let tooth=smoothstep(0.342,0.751,a.height*0.52+dust.x*0.31+patina*0.17);
    let aged=0.903+0.173*patina+0.184*(dust.x-0.5)+0.085*(tooth-0.41);
    let albedo=mix(vec3f(1.),a.tint,select(0.62,0.571,concrete));
    let fade=(1.-0.49*grime)*(1.-dust.z*(0.33+0.5*patina));
    let tint=color*albedo*(fade*aged)*(1.-spill*vec3f(0.169,0.298,0.38));
    let rain=weather_noise(p*vec2f(0.33,0.72));
    let pool=0.445*patina+0.307*rain+0.14*(1.-a.height)+0.108*dust.x
          +0.049*spill-0.068*field.a;
    let damp=smoothstep(0.391,0.637,pool);
    let wet=smoothstep(0.593,0.684,pool)*smoothstep(0.23,0.64,field.r);
    let burnish=0.38*field.a+0.64*grime;
    let rough=select(0.809,0.669,concrete)-0.115*tooth+0.17*dust.z+0.196*(a.rough-0.6)
          -0.251*burnish-0.109*spill;
    let slope=a.slope*select(0.75,0.491,concrete)*(1.-0.59*burnish);
    return Pavement(tint,rough,slope,damp,wet,ambient);
}

// Finishes 11..14 select the rows of the plate sheet. Mirroring the back
// keeps the enamel legible on either face of a free-standing sign.
fn plate_print(s:Surface,tag:f32,local:vec3f,rain:vec3f,span:f32,color:vec3f)->vec3f {
    let uv=vec2f(0.5+select(local.x,-local.x,local.y>0.),0.5-local.z);
    var size=vec2f(256.,64.);
    var origin=vec2f(0.,(tag-11.)*64.);
    if tag==13. {
        size.x=84.;
        origin.x=84.*(step(0.,s.point.x)+step(26.,s.point.x));
    }
    if tag==14. {size.x=64.;}
    let density=size/s.size.xz;
    let lod=log2(max(1.,span*max(density.x,density.y)));
    let st=(origin+2.+uv*(size-4.))/256.;
    let ink=textureSampleLevel(grain_maps,detail_filter,st,15,min(2.5,lod));
    let ivory=vec3f(0.896,0.876,0.774);
    let dark=vec3f(0.081,0.091,0.078);
    let lettering=select(ivory,dark,tag==12. || tag==14.);
    let accent=select(dark,vec3f(0.982,0.668,0.115),tag==14.);
    let faded=1.-0.29*rain.z-0.18*rain.y;
    let strength=faded*(1.-smoothstep(3.,5.5,lod));
    let sign=mix(color,accent,ink.y*strength);
    let printed=mix(sign,lettering,max(ink.x,0.84*ink.z)*strength);
    return mix(printed,vec3f(0.395,0.299,0.225),ink.w)*(0.862+0.19*rain.x);
}

struct Glaze {
    n:vec3f,
    dirt:f32,
    age:f32,
}

// Rolled sheet glass bows gently between the glazing bars. Use the actual
// three rows and eight leaves of the factory sash (art/fanlight.py), so
// stains terminate at the sill even where a top light has swung out.
fn yard_glass(s:Surface,n:vec3f,local:vec3f,span:f32)->Glaze {
    var cell=vec2f(0.);
    var rim=vec2f(1.);
    if s.size.x>9. && s.size.z>4. && s.size.y<1. {
        let u=local.x*(11.67/1.425)+4.;
        let z=local.z*4.74;
        let row=step(-0.608,z)+step(1.103,z);
        let sill=select(select(-2.219,-0.527,row>0.),1.17,row>1.);
        cell=vec2f(floor(u),row);
        rim=vec2f((0.5-abs(fract(u)-0.5))*1.425,z-sill);
    }
    let age=hash(cell+vec2f(0.018,0.247)*f32(receiver_id(s)%1009u));
    let film=yard_runoff(s.point,n,span);
    let rain=smoothstep(0.55,0.91,film.y+0.12*age);
    let settle=1.-smoothstep(0.06,0.23+0.21*rain,min(rim.y,1.97*rim.x));
    let dirt=saturate(0.29*age+0.32*rain+0.39*settle+0.26*film.x);
    let bow=(film.x-0.5)*0.041+(age-0.5)*0.029;
    let normal=normalize(n+vec3f(n.y*bow,-n.x*bow,0.031*(film.y-0.5)));
    return Glaze(normal,dirt,age);
}

// Horizontal shutter lines and paired form ties in the poured retaining
// walls. The stain at the sill runs down, salt blooms at the footing.
fn cast_wall(p:vec3f,face:vec3f,local:vec3f,size:vec3f,span:f32,color:vec3f,a:Sampled,patina:f32)->vec3f {
    let st=painted_surface(p,face);
    let rain=yard_weather(st+patina*0.153,span);
    let band=(local.z+0.5)*size.z;
    let base=1.-smoothstep(0.08,0.26+0.36*rain.y,band);
    let head=1.-smoothstep(0.,0.19+0.48*rain.y,size.z-band);
    let streak=rain.y*(0.2+head);
    let wet=0.51*base+0.84*streak;
    let tint=color*(0.888+0.13*rain.x+0.114*patina)*mix(vec3f(1.),a.tint,0.34);
    let lime=mix(vec3f(1.),vec3f(0.87,0.85,0.77),rain.x);
    var mark=1.-0.42*rain.z;
    if max(size.x,size.y)>2. && size.z>=1.55 {
        let q=(st-vec2f(0.24,0.11))/vec2f(2.42,0.93);
        let edge=abs(fract(q+0.5)-0.5)*vec2f(2.42,0.93);
        let seam=min(edge.x,edge.y);
        let joint=(1.-smoothstep(0.,0.009+span,seam))*min(1.,0.014/max(0.001,span));
        let tie=length(edge-vec2f(0.385,0.213));
        let hole=(1.-smoothstep(0.009,0.023+span,tie))*min(1.,0.025/max(0.001,span));
        mark*=1.-0.19*joint-0.64*hole;
    }
    return tint*lime*mark*(1.-vec3f(0.32,0.308,0.293)*wet);
}

// Industrial enamel has a brittle top coat. Rubbing opens small blisters
// at chipped edges. Moisture creeps beneath the paint from there.
fn pitted(color:vec3f,a:Sampled,edge:f32,deposit:vec3f,span:f32,patina:f32)->vec3f {
    let outer=1.-smoothstep(0.,0.027+span,edge+0.44*span);
    let noise=0.49*deposit.x+0.345*a.height+0.21*(1.-deposit.y);
    let crack=outer*0.12+0.18*deposit.z+0.18*(patina-0.5);
    let rust=smoothstep(0.766,0.928,noise+crack);
    let streak=smoothstep(0.51,0.764,deposit.y+patina*0.245);
    let iron=mix(vec3f(0.161,0.118,0.084),vec3f(0.547,0.284,0.141),a.height);
    return mix(color*(1.-streak*vec3f(0.113,0.156,0.17)),iron,rust);
}
