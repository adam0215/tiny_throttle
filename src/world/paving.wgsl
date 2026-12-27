// quarry.rs stores the signed distance to the edge of a sett in metres
// after scaling by the width of ten texels. Resolve the visible vertical
// cut between the tread and the sand independently of the scan resolution.
const COURSE=0.96;
const RIM_M=10.*COURSE/256.;

fn course_at(uv:vec2f,lod:f32)->vec4f {
    let q=textureSampleLevel(grain_maps,detail_filter,uv/COURSE,SETTS,lod);
    return vec4f((q.x-0.5)*RIM_M,q.y,q.zw*2.-1.);
}

fn crystals(uv:vec2f,x:vec2f,y:vec2f)->vec4f {
    let rate=1./0.084;
    return microstructure(CRYSTALS,uv*rate,x*rate,y*rate);
}

// Sub-texel fracture. RG are signed distances, BA describe how much
// of the two channels has opened. Filter the coverage in projected metres
// rather than spreading a dark pixel over the width of the entire scan.
fn fracture(uv:vec2f,x:vec2f,y:vec2f,span:f32,chip:f32)->vec2f {
    let f=textureSampleLevel(grain_maps,detail_filter,uv,FRACTURE,detail_lod(x,y));
    let d=abs((f.xy-0.5)*(16./256.)+chip*0.00156);
    let widths=f.zw*vec2f(0.00168,0.00117);
    let aa=0.00012+span*0.82;
    let seam=(1.-smoothstep(widths-aa,widths+aa,d))*saturate(widths/aa);
    let shoulder=(1.-smoothstep(widths,widths+aa+0.004,d))*f.zw;
    return vec2f(max(seam.x,seam.y),max(shoulder.x,shoulder.y));
}

fn cobbles(uv:vec2f,x:vec2f,y:vec2f,span:f32,view:vec3f,sun:vec3f,field:vec2f,
           margin:f32,occlusion:ptr<function,f32>)->Sampled{
    // The seams need the same 4:1 footprint as the large relief maps.
    let area=max(abs(x.x*y.y-x.y*y.x),(4./17.)*(dot(x,x)+dot(y,y)));
    let texels=256./COURSE;
    let lod=0.5*log2(max(1.,area*texels*texels));
    let tile=course_at(uv,lod);
    let close=1.-smoothstep(0.002,0.012,span);
    let fine=micro_weight(span);
    var grit=vec4f(0.,0.,0.74,0.5);
    var grain=vec4f(0.,0.,0.67,0.5);
    if close>0. {
        grit=microstructure(GRAVEL,uv*3.3,x*3.3,y*3.3);
        if fine>0. {grain=crystals(uv+0.006*tile.y,x,y);}
    }
    let chip=0.00235*(grit.w-0.5)*close+0.00094*(grain.w-0.5)*fine;
    let d=tile.x+chip;
    let aa=min(0.008,0.000108+0.56*span);
    let top=smoothstep(-aa,aa,d);
    let eroded=0.0059+0.0067*field.y+0.0031*(tile.y-grit.w);
    var wall=0.;
    var below=tile;
    var sand=grain;
    var contact=d;
    if top<1. && close>0. {
        // Follow the view ray down to the actual substrate. A second
        // positive distance means the ray intersects the stone's flank.
        let shift=view.xy*(eroded*close/max(0.37,view.z));
        let q=uv-shift;
        below=course_at(q,lod);
        // The loose fill is crushed stone. Follow the individual chips
        // down to the bed so the aggregate does not slide over a joint.
        if fine>0. {
            let rate=1./0.058;
            sand=microstructure(GRAVEL,q*rate,x*rate,y*rate);
        }
        contact=below.x+(sand.w-0.5)*0.0017*fine;
        wall=smoothstep(-aa,aa,contact)*(1.-top);
        if sun.z>0. {
            // Trace back towards the light from the bottom of the gap.
            // Shorten the path on a visible wall above the sand.
            let fraction=saturate(-d/max(0.0001,contact-d));
            let hit=mix(1.,fraction,wall);
            let origin=uv-shift*hit;
            let blocker=course_at(origin+sun.xy*(eroded*close*hit/max(0.27,sun.z)),lod);
            *occlusion=0.77*close*(1.-top)*smoothstep(-0.002-aa,aa,blocker.x);
        }
    }
    let joint=1.-top-wall;
    let face=tile.y-0.5;
    let crystal=(grain.w-0.5)*fine;
    let fleck=(grit.w-0.5)*close;
    let polish=smoothstep(0.003,0.025,d)*(1.-field.x*0.52);
    // Warm feldspar, cool quartz and darker inclusions in the granite.
    // Avoid neutral black in the gap. It is filled with ochre sand and
    // isolated moss along the kerbstones, shaded by the adjacent blocks.
    let quartz=vec3f(0.983,0.972,0.968)+face*vec3f(0.693,0.617,0.553);
    let feldspar=fine*(0.67-grain.z);
    let mica=smoothstep(0.18,0.41,-crystal+0.41*feldspar);
    var granite=quartz*(1.+0.241*fleck+0.598*crystal-0.134*mica)
        +vec3f(0.18,0.048,-0.13)*(feldspar+0.45*fleck+0.68*(field.x-0.5));
    if fine>0. && top>0. {
        let crack=fracture(uv,x,y,span,crystal);
        let damage=smoothstep(0.23,0.69,field.y-0.49*face);
        granite*=1.-fine*damage*dot(crack,vec2f(0.47,0.13));
    }
    // When the facets shrink below a pixel, keep mineral variation
    // inside each block. Sample plain rock to avoid a second set of joints.
    let broad=smoothstep(0.00072,0.0058,span)*(1.-smoothstep(0.067,0.184,span));
    var coarse=vec2f(0.);
    if broad>0. {
        let scale=1.46;
        let rock=textureSampleGrad(grain_maps,detail_filter,uv*scale,GRAVEL,x*scale,y*scale);
        granite*=1.+broad*(vec3f(0.854,0.784,0.734)*(rock.w-0.493)+0.029);
        coarse=(rock.xy*2.-1.)*(0.16*broad);
    }
    let side=vec3f(0.819,0.812,0.801)*(0.91+0.22*below.y+0.57*fleck+0.52*crystal);
    let shelter=1.-smoothstep(0.,0.14+field.x*0.42,margin);
    let moss=smoothstep(0.44,0.75,field.y+0.21*(0.5-face)+0.49*fleck)*shelter;
    let fill=mix(vec3f(0.948,0.854,0.713),vec3f(0.47,0.568,0.302),moss);
    let gravel=0.42*fleck+fine*(1.06*(sand.w-0.5)+0.31*(0.78-sand.z));
    let chips=fill*(1.+gravel)+vec3f(0.154,0.192,0.23)*smoothstep(0.08,0.41,gravel);
    let lip=(1.-smoothstep(-0.001,0.010+aa,d))*top;
    let rim=tile.zw*(0.49*lip)+below.zw*(2.44*wall);
    let broken=grit.xy*close*(0.136+0.42*joint+0.61*wall);
    let facet=mix(grain.xy,sand.xy,joint)*fine*(0.72+0.69*joint);
    let dark=joint*(0.076+0.254*smoothstep(-0.009,0.,contact)+0.084*broad)+0.225*wall+0.125*lip;
    let tint=granite*top+side*wall+chips*joint;
    let rough=0.82-0.18*polish+0.086*joint-0.45*feldspar;
    return Sampled(tint,1.-dark,rim+broken+facet+coarse,rough,0.3+0.39*top+0.12*wall);
}
