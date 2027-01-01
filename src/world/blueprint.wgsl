// Palette values are display-referred. Convert once when writing an sRGB attachment.
struct Mooring {
    pivot:vec4f,
    tilt:vec4f,
}

struct Flight {
    vp: mat4x4f,
    rays: mat4x4f,
    body: mat4x4f,
    light: mat4x4f,
    shadow_scale: vec4f,
    receiver: vec4f,
    splash: array<vec4f,4>,
    rebound: array<vec4f,2>,
    eye_showcase: vec4f,
    sun: vec4f,
    phase: vec4f,
    rpm: vec4f,
    prop: vec4f,
    mirror: vec4f, // aircraft radius, cells/metre, offset and live flag
    key:vec4f,
    air:vec4f,
    switches:vec4u,
    finish:vec4f,
    texture:vec4f,
    selected:vec4u,
    probes:array<vec4f,6>,
    palette:array<vec4f,26>,
    lamps:array<vec4f,2>,
    effects:vec4f,
    location:vec4f,
    water:vec4f,
    scatter:vec4f,
    dust:vec4f,
    volume:vec4f,
    atmosphere:vec4f,
    skylight:array<vec4f,4>,
    wind:vec4f,
    ambient:vec4f, // diffuse colour and lamp power
    solar:vec4f,   // true sun direction and night weight
    wake:vec4f,
    immersion:vec4f,
    discs:array<vec4f,4>,
    moorings:array<Mooring,32>,
    lattice:array<vec4f,97>,
    traces:array<vec4f,3>,
}

@group(0) @binding(0) var<uniform> flight: Flight;
@group(0) @binding(1) var atlas: texture_depth_2d;
@group(0) @binding(2) var filtering: sampler_comparison;

fn choices()->vec4u {
    return select(PRESET,flight.switches,LIVE);
}

fn place_id()->f32{return select(PLACE,flight.location.x,LIVE);}
fn regional_scene()->bool{return place_id()>0.;}
fn wet_deck()->bool{return select(WET_DECK,flight.water.y>0. && flight.water.w> -90.,LIVE);}
fn softness()->f32{return select(flight.air.z,1.,UNIT_SOFTNESS);}

fn display(color: vec3f) -> vec4f {
    let c = saturate(color);
    return vec4f(select(c, linear_rgb(c), flight.sun.w > 0.5), 1.);
}

fn visibility(position: vec3f) -> f32 {
    return projected_visibility((flight.light * vec4f(position, 1.)).xyz);
}

fn projected_visibility(p:vec3f)->f32 {
    let uv = p.xy * vec2f(0.5,-0.5) + 0.5;
    let lit = textureSampleCompareLevel(atlas,filtering,uv,p.z - 0.00006);
    return mix(lit,1.,smoothstep(0.97,1.,max(abs(p.x),abs(p.y))));
}

struct Instance {
    @location(0) p: vec3f,
    @location(1) normal: vec3f,
    @location(2) x: vec4f,
    @location(3) y: vec4f,
    @location(4) z: vec4f,
    @location(5) color: vec4f,
    @location(6) bevel: vec4f,
    @location(7) id: u32,
    @location(8) stock: u32,
}

// The camera reorders just one index per visible instance. Keep the
// packed rows shared with the static vertex stream used by shadow maps.
struct Transform {
    x: vec4f,
    y: vec4f,
    z: vec4f,
    paint: vec2u,
    id: u32,
    stock: u32,
}
@group(1) @binding(0) var<storage, read> transforms: array<Transform>;

struct IndexedVertex {
    @location(0) p: vec3f,
    @location(1) normal: vec3f,
    @location(2) index: u32,
    @location(6) bevel: vec4f,
}

fn instance(v: IndexedVertex) -> Instance {
    let t = transforms[v.index];
    let color = vec4f(unpack2x16unorm(t.paint.x), unpack2x16unorm(t.paint.y));
    return Instance(v.p, v.normal, t.x, t.y, t.z, color, v.bevel, t.id, t.stock);
}

// Shortest rotation from the vertical to the fitted waterplane normal.
// Using the surveyed centre as pivot keeps disjoint swatches watertight.
fn float_rotation(m:Mooring)->mat3x3f{
    let n=normalize(vec3f(-m.tilt.xy,1.));
    let a=n.xy/(1.+n.z);
    return mat3x3f(vec3f(vec2f(1.,0.)-a*n.x,-n.x),vec3f(vec2f(0.,1.)-a*n.y,-n.y),n);
}

fn float_point(m:Mooring,r:mat3x3f,p:vec3f)->vec3f{
    return m.pivot.xyz+r*(p-vec3f(m.pivot.xy,0.));
}

fn finish_tag(i:Instance)->f32 {return round(i.color.w*65535.);}

fn transform(i: Instance) -> mat4x3f {
    let model=transpose(mat3x4f(i.x,i.y,i.z));
    let slot=(i.id>>24u)&31u;
    if place_id()!=3. || slot==0u {return model;}
    let m=flight.moorings[slot];
    if m.pivot.w==0. {return model;}
    let r=float_rotation(m);
    if (i.id&0x20000000u)!=0u {
        let stem=model[3]-0.5*model[2];
        let d=float_point(m,r,stem)-stem;
        return mat4x3f(model[0],model[1],model[2]-d,model[3]+0.5*d);
    }
    return mat4x3f(r*model[0],r*model[1],r*model[2],float_point(m,r,model[3]));
}

fn edge_width(size:vec3f, tag:f32) -> f32 {
    // Soft boots, rolled lips, powder coat and sawn metal have distinct radii.
    let metal = tag==3. || tag==5. || tag==10.;
    let soft = tag==7. || tag==16.;
    let radius = select(select(0.012,0.004,metal),0.022,soft || tag==6.);
    let fraction = select(0.16,0.30,soft);
    return min(radius,min(size.x,min(size.y,size.z))*fraction);
}

fn position(i:Instance, size:vec3f) -> vec3f {
    // Imported models and foliage use this lane for exposure and UVs.
    let displacement=select(i.bevel.xyz,vec3f(0.),abs(i.bevel.w)>=2.);
    return i.p + displacement * edge_width(size,finish_tag(i)) / size;
}

@vertex
fn shadow(i: Instance) -> @builtin(position) vec4f {
    let m = transform(i);
    let size = vec3f(length(m[0]),length(m[1]),length(m[2]));
    // Architectural glass filters skylight. Opaque frame members retain
    // their shadows. Panes still have physical collision surfaces.
    if finish_tag(i)==29. || (regional_scene() && finish_tag(i)==15.) {return vec4f(0.,0.,2.,1.);}
    return flight.light * vec4f(m*vec4f(position(i,size),1.), 1.);
}

struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) point: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
    @location(3) local: vec3f,
    @location(4) @interpolate(flat) size: vec3f,
    @location(5) @interpolate(flat) id: u32,
    @location(6) ambient: vec3f,
    @location(7) @interpolate(flat) stock: u32,
}

// Keep the rasterizer's four samples on thin bevels shared by two
// triangles. Depth still comes from the hardware at each sample.
struct CoveredPixel {
    @location(0) color: vec4f,
    @builtin(sample_mask) coverage: u32,
}

// CHARTS (bit 30) is consumed by lit_mesh on the instance, while
// receiver_id() masks both high bits. Reuse it for a flat LOD flag from
// here on. This keeps local coordinates continuous across LOD switches.
const REDUCED=0x40000000u;
// A reduced quad has a single chart for all four vertices. Its descriptor
// can travel flat in the ID word. The third ambient component is normally
// a nonnegative light value or the positive stride of a deck chart.
fn quad_chart(s:Surface)->bool {return s.ambient.z< -0.5;}
fn reduced_profile(s:Surface)->bool {return (s.id&REDUCED)!=0u || quad_chart(s);}

// For reduced profiles reconstruct a fillet from the local distance to the
// two free edges. Screen derivatives map the slope back into world space,
// including on arbitrarily rotated parts, without a tangent stream.
fn distant_normal(s:Surface) -> vec3f {
    let n=normalize(s.normal);
    if !reduced_profile(s) {return n;}
    let d=max((0.5-abs(s.local))*s.size,vec3f(0.));
    let r=edge_width(s.size,round(s.color.w));
    let inset=max(vec3f(r)-d,vec3f(0.));
    // Keep this face's radius and dimensions at both ends of a derivative.
    // Helper pixels across a silhouette may belong to a different finish.
    let side = 1. - 2. * vec2f(vec2u(s.clip.xy) & vec2u(1u));
    let x = s.local + side.x * dpdx(s.local);
    let y = s.local + side.y * dpdy(s.local);
    let a = clamp((abs(x) - 0.5) * s.size + r, vec3f(0.), vec3f(r));
    let b = clamp((abs(y) - 0.5) * s.size + r, vec3f(0.), vec3f(r));
    let p = dpdx(s.point);
    let q = dpdy(s.point);
    let slope = side * (vec2f(dot(a,a), dot(b,b)) - dot(inset,inset)) / (2. * max(r, 0.00001));
    let du=cross(q,n);
    let dv=cross(n,p);
    let det=dot(p,du);
    let gradient=du*slope.x+dv*slope.y;
    let k=select(-1.,1.,det>=0.)/max(abs(det),0.0000001);
    return normalize(n+gradient*k);
}

fn assemble(i: Instance) -> Surface {
    let m = transform(i);

    let size = vec3f(length(m[0]),length(m[1]),length(m[2]));
    let local = position(i,size);
    var p = m * vec4f(local,1.);
    // PLACE is constant in flight. Only the kitchen keeps the imported
    // stem path. The pot, vase and roots never carry the flex tag.
    if place_id()==4. && i.bevel.z==12. {
        let jet=rotor_jet(p);
        if jet.z>0. {
            let load=jet.z*(1.-smoothstep(0.13,0.71,length(jet.xy)));
            let flutter=0.9+0.1*sin(27.*flight.location.y+dot(p,vec3f(13.,-23.,17.)));
            p+=i.bevel.x*flutter*load*vec3f(jet.xy*1.7,-0.73);
        }
    }
    var n = m * vec4f(i.normal / select(size*size,size,i.bevel.w>0.5 && i.bevel.w<1.5),0.);
    if place_id()==2. && i.bevel.z==14. {
        let across=m[1]/size.y;
        let cloth=linen(p,m[0]/size.x,across,i.bevel.xy);
        p+=cloth[0];
        n-=cloth[1]*dot(n,across);
    }
    let clip = flight.vp * vec4f(p,1.);
    // Imported proxies already carry transferred normals. Rounding the edges
    // of their bounding box would put false moving highlights on the mesh.
    // Retain the full LOD mask when the inspector displays that mask.
    let proxy=i.bevel.w> -2. && i.bevel.z!=11.;
    let reduced=i.bevel.w<0. && (proxy || choices().y==8u);
    let id=(i.id&~REDUCED)|select(0u,REDUCED,reduced);
    var chart=local;
    if i.bevel.z==11. {
        // A whole number of repeats winds around each bough. The duplicate
        // seam vertices are coincident and differ by exactly that count.
        let wraps=max(1.,round(size.x*3.47));
        let phase=fract(dot(m[3],vec3f(0.107,0.313,0.279)));
        chart=vec3f(i.bevel.xy*vec2f(wraps,size.z*0.888)+phase,select(-2.,-4.,i.bevel.w<0.));
    }else if i.bevel.z==14. {
        chart=vec3f(i.bevel.xy,select(-2.,-4.,i.bevel.w<0.));
    }else if i.bevel.z==13. {
        // The coiled straw and the cut ends share a physical cylinder
        // axis even when a group of loose stems has a different centre.
        chart=vec3f(i.bevel.xy,local.z*size.z-select(2.,4.,i.bevel.w<0.));
    }
    let exposure=select(1.,abs(i.bevel.w)-2.,abs(i.bevel.w)>=2.);
    // The integer finish is flat over an instance. Carry the imported
    // vertex cavity in its fractional part without an extra interpolant.
    let finish=finish_tag(i)+0.25*(1.-exposure);
    return Surface(clip,p,normalize(n),vec4f(i.color.rgb * exposure,finish),chart,size,id,vec3f(0.),i.stock);
}

// Shared 16th material slot. Explicit levels keep the footprint inside
// each guarded tile. The final layers always follow the optional room scans.
fn distance_map(tile:u32, uv:vec2f, lod:f32)->vec4f {
    let compressed=textureDimensions(decal_map).x==1024u;
    let width=select(2u,16u,compressed);
    let count=width*width;
    let layer=textureNumLayers(decal_map)-512u/count+tile/count;
    let cell=vec2f(f32(tile%width),f32((tile/width)%width));
    let gutter=select(2.,4.,!compressed && lod>1.);
    let pixel=clamp(2.+60.*uv,vec2f(gutter),vec2f(64.-gutter));
    let st=(cell+pixel/64.)/f32(width);
    return textureSampleLevel(decal_map,linear_filter,st,layer,lod);
}

// Filter the high-resolution normals, AO and orthographic depth at the
// reduced vertices. Reject the reverse wall and hidden interior surfaces.
// This adds no interpolator or per-fragment material lookup.
fn transfer(i:Instance, surface:Surface)->Surface {
    var s=surface;
    let code=i.bevel.z-32.;
    let tile=u32(code*0.5);
    let depth=code-2.*f32(tile);
    let texel=distance_map(tile,i.bevel.xy,0.);
    let xy=texel.xy*2.-1.;
    let z=sqrt(max(0.,1.-dot(xy,xy)))*select(1.,-1.,(tile&1u)!=0u);
    let axis=(tile%6u)/2u;
    var n=vec3f(xy,z);
    if axis==0u {n=n.zxy;}
    if axis==1u {n=n.yzx;}
    let mapped=normalize(transform(i)*vec4f(n/s.size,0.));
    let agree=smoothstep(0.35,0.85,dot(mapped,s.normal));
    let residual=texel.a-depth;
    let match_depth=1.-smoothstep(0.025,0.095,abs(residual));
    let weight=agree*match_depth*smoothstep(0.38,0.65,texel.b);
    s.normal=normalize(mix(s.normal,mapped,weight*0.63));
    let occlusion=max(0.59,abs(i.bevel.w)-2.);
    let cavity=1.-0.09*smoothstep(0.005,0.06,residual);
    let brightness=mix(1.,clamp(texel.b/occlusion,0.75,1.18)*cavity,weight*0.75);
    s.color=vec4f(s.color.rgb*brightness,s.color.a);
    return s;
}

// Probe captures and transparent sheets have their own lighting model.
@vertex
fn mesh(i:Instance)->Surface {
    return assemble(i);
}

@vertex
fn pane_mesh(v: IndexedVertex) -> Surface {
    return assemble(instance(v));
}

@vertex
fn lit_mesh(v: IndexedVertex) -> Surface {
    let i = instance(v);
    var s=assemble(i);
    if regional_scene() && i.bevel.w<= -2. && i.bevel.z>=32. {
        s=transfer(i,s);
    }
    // mesh::Instance classifies the actual chart records at each rebake.
    // Collision inspection deliberately bypasses the lightmaps.
    if regional_scene() && choices().x!=1u {
        // Only a reduced box has a distinct quad per chart. Vertices on
        // rounded edges are shared by several faces, so leave those on
        // the general path. Bake order is -X,+X,-Y,+Y,-Z,+Z.
        if i.bevel.w< -1. && i.bevel.w> -2. && (i.id&0x80000000u)==0u {
            let face=u32(-8.*i.bevel.w-9.);
            let desc=chart_descriptor(s,face);
            if desc!=0u {
                s.id=desc;
                s.ambient=vec3f(face_uv(s.local,face/2u),-1.);
                return s;
            }
            s.id|=0x80000000u;
        }
        if (s.id&0x80000000u)!=0u || (i.id&0x40000000u)==0u || choices().y==7u {
            s.ambient=bounce(s.point+0.12*s.normal,s.normal);
            if place_id()==1. && i.bevel.z==15. {
                s.ambient+=i.bevel.x*vec3f(1.,0.649,0.372);
            }
        }
    }
    return s;
}

// Level tops use the same +Z chart across both triangles. Its coordinates
// are affine in local XY, so interpolation avoids a dependent address read
// per pixel. A missing chart still uses the normal volume-lighting path.
@vertex
fn level_mesh(v: IndexedVertex) -> Surface {
    let i = instance(v);
    var s=assemble(i);
    let desc=chart_descriptor(s,5u);
    if desc==0u {
        s.id|=0x80000000u;
        s.ambient=bounce(s.point+0.12*s.normal,s.normal);
    }else{
        s.ambient=chart_coordinates(desc,s.local.xy);
    }
    return s;
}

// Compact stencil numerals for the four tower faces.
fn digit(p: vec2f, number: u32) -> f32 {
    let bits = array<u32,10>(63u,6u,91u,79u,102u,109u,125u,7u,127u,111u)[number];
    let horizontal = abs(p.x) < 0.27;
    let band = select(select(6u,0u,p.y>0.35),3u,p.y < -0.35);
    let vertical = select(select(4u,5u,p.y>0.),select(2u,1u,p.y>0.),p.x>0.);
    let h = abs(abs(p.y) - select(0.,0.7,abs(p.y)>0.35));
    let painted = select(abs(abs(p.x)-0.345)<0.075 && abs(p.y)<0.775, h<0.075, horizontal);
    return select(0.,1.,painted && (bits & (1u << select(vertical,band,horizontal))) != 0u);
}

fn line(d: f32, radius: f32, aa: f32) -> f32 {
    return 1. - smoothstep(max(0.,radius-aa),radius+aa,abs(d));
}

// Opposite sides of a pixel quad can round the two equal components
// of a 45 degree chamfer in opposite directions. Break that tie before
// choosing both the material coordinates and their physical extent.
fn stock_plane(local:vec3f)->vec3f {
    return cross(dpdx(local),dpdy(local))*vec3f(1.007,1.,0.993);
}

fn painted_surface(p:vec3f,n:vec3f)->vec2f {
    let a=abs(n);
    return select(select(p.xy,p.xz,a.y>a.z),p.yz,a.x>max(a.y,a.z));
}

fn room_mist(ray:vec3f,d:f32)->f32{
    // Approximate the mean density along the ray through an exponential
    // height layer. Integrating from the lower endpoint keeps the far shore
    // in the salt haze even when the camera climbs well above it.
    let a=max(0.,flight.eye_showcase.z);
    let b=max(0.,flight.eye_showcase.z+ray.z*d);
    let span=abs(a-b);
    let low=exp(-0.09*min(a,b))/(1.+0.045*span*(1.+0.012*span));
    let sea=select(0.0031,0.0043,place_id()==3.);
    let density=0.00106+select(sea,0.0014,place_id()==4.)*low;
    let path=d*(0.22+0.78*smoothstep(3.,68.,d));
    return 1.-exp(-(path*density+0.000009*d*d)*flight.air.x);
}

fn airlight(ray:vec3f)->vec3f{
    let cosine=saturate(dot(ray,flight.solar.xyz));
    let facing=cosine*cosine;
    let gold=(1.-smoothstep(0.08,0.58,flight.solar.z))*(1.-flight.solar.w);
    let veil=mix(vec3f(0.405,0.603,0.84),vec3f(1.14,0.77,0.48),gold*(0.09+0.91*facing));
    // Broad skylight plus a narrow forward lobe shared with water and sky.
    let scatter=0.195*facing*facing+0.19/(1.+31.*(1.-cosine));
    return flight.ambient.rgb*veil+flight.key.rgb*scatter;
}

// The three open decks are the only places where the camera can fly
// through alternating sunlight and shade. Reuse the static sun atlas there.
fn mist(color:vec3f,ray:vec3f,d:f32,pixel:vec2f)->vec3f{
    if regional_scene() {
        // Studio material swatches have no scene-light volume.
        if choices().x==1u {return color;}
        if flight.immersion.x>0. {return water_path_light(color,ray,d);}
        var radiance=color;
        if place_id()==4. {radiance*=garden_exposure(flight.eye_showcase.xyz+ray*d);}
        let layer=air_at(pixel*flight.atmosphere.xy,d);
        return radiance*layer.w+layer.rgb;
    }
    var haze=airlight(ray);
    let eye=flight.eye_showcase.xyz;
    let id=select(select(2u,3u,eye.x>15.),1u,eye.y>0.);
    let offset=eye-flight.probes[id].xyz;
    let box=abs(offset)/vec3f(16.,13.,13.);
    let inside=1.-smoothstep(0.65,1.,max(box.x,max(box.y,box.z)));
    let facing=smoothstep(0.3,1.,dot(ray,flight.sun.xyz));
    if inside*facing>0. {
        let span=min(d,14.);
        let step=ray*(span*0.25);
        var sun=0.;
        for(var i=0;i<4;i++){sun+=visibility(eye+step*(f32(i)+0.5));}
        haze+=flight.key.rgb*(inside*facing*sun*0.35*span/max(d,0.01));
    }
    return mix(color,haze,room_mist(ray,d));
}

// Machined insert in the training floor. Radii come from runway_lights.
// XY is a slope, Z adjusts roughness, W modulates the face colour.
fn insert_finish(q:vec2f,id:u32,span:f32)->vec4f {
    let r=length(q);
    let axis=q/max(0.0001,r);
    let near=1.-smoothstep(0.00037,0.0026,span);
    let aa=0.000076+0.6*span;
    if id==2u {
        // A moulded optic over the light, with softly diffusing cells.
        let cell=q*137.;
        let local=cell-round(cell);
        let edge=1.-smoothstep(0.024,0.068,r);
        let dome=1.-smoothstep(0.26,0.51,length(local));
        let lens=0.57+0.34*edge+0.18*dome;
        return vec4f(local*(0.39*dome)+axis*0.16,-0.025,lens-1.)*near;
    }
    if id==5u {
        // Fold an octant onto one of the eight recessed slotted screws.
        let p=abs(q);
        let side=vec2f(max(p.x,p.y),min(p.x,p.y));
        let diag=side.y>0.41421356*side.x;
        let screw=select(side,vec2f(side.x+side.y,side.x-side.y)*0.70710678,diag)-vec2f(0.098,0.);
        let radius=length(screw);
        let seat=1.-smoothstep(0.005-aa,0.005+aa,radius);
        let head=1.-smoothstep(0.004-aa,0.004+aa,radius);
        let slot=1.-smoothstep(0.00049-aa,0.00049+aa,max(abs(screw.x)-0.0026,screw.y));
        let lathe=(fract(r*620.)-0.5)*(1.-smoothstep(0.00028,0.00091,span));
        let cut=0.00092*seat-0.00077*head+slot*0.0011;
        let groove=cut_slope(cut,dpdx(q),dpdy(q));
        let turn=axis*lathe*(1.-head)*0.23;
        return vec4f(turn+groove*vec2f(1.,-1.),0.12*seat-0.087*head,
                     0.26*lathe-0.74*seat+0.58*head-0.61*slot)*near;
    }
    // A gasket and a rounded edge on the smoked glass cover.
    let radius=select(0.117,0.085,id==11u);
    let d=r-radius;
    let groove=1.-smoothstep(0.00021,0.00089+aa,abs(d));
    return vec4f(-axis*sign(d)*groove*0.67,0.083*groove,-0.43*groove)*near;
}

// Tags 11–14 are numbered towers, 15 and 16 carry the optical finishes.
fn finish_id(tag:f32)->u32 {
    return select(select(u32(tag),0u,tag>10.),u32(max(0.,tag-4.)),tag>=15.);
}

// Most garden foliage has a dedicated pipeline. Leaves on plain solids
// still use the outdoor response, with a constant finish for the compiler.
@fragment
fn furnishings(s:Surface)->@location(0) vec4f {
    let n=distant_normal(s);
    let id=finish_id(round(s.color.w));
    if id==18u {return regional(s,n,18u,false,false,SHORE);}
    return interior(s,n,min(id,25u),false);
}

@fragment
fn paint(s:Surface)->@location(0) vec4f{
    let face_n=distant_normal(s);
    let tag=round(s.color.w);
    let sample_mode=choices().x==1u;
    let id=select(finish_id(tag),flight.selected.x,sample_mode);
    let edit=flight.finish.w>=0. && id==flight.selected.x;
    if (sample_mode && id>=13u) || (!sample_mode && regional_scene()) {
        return regional(s,face_n,min(id,25u),edit,sample_mode,SHORE);
    }
    let view=s.point-flight.eye_showcase.xyz;
    let dist=length(view);
    let ray=normalize(view);
    let params=flight.palette[min(id,12u)];
    let glass=id==11u;
    let surface=painted_surface(s.point,face_n);
    let stock=unpack4x8unorm(s.stock);
    let coat_scale=select(1.38,4.7,id==5u || id==3u);
    let uv=surface*select(coat_scale,flight.texture.z,edit)+stock.x;
    let brush=u32(id==5u || id==3u);
    let layer=select(select(3u,1u,brush!=0u),2u,id==6u);
    let dx=dpdx(uv);
    let dy=dpdy(uv);
    let curvature=length(fwidth(face_n));
    let sx=dpdx(surface);
    let sy=dpdy(surface);
    let aa=max(abs(sx)+abs(sy),vec2f(0.001));
    // Clamp a single trim row to the narrow side of each panel, with a
    // four-texel guard before the next row. Align it to the part, not the lab.
    let local=s.local;
    let plane=painted_surface(local,face_n);
    let extent=painted_surface(s.size,face_n);
    let across=extent.x<extent.y;
    let size=select(extent,extent.yx,across);
    let section=select(plane,plane.yx,across);
    let strip=select(select(0.,1.,id==3u),select(2.,3.,id==10u),id==5u || id==10u);
    let u=section.x*size.x/max(4.*size.y,0.12);
    let band=vec2f(u,(strip+0.5+section.y*0.875)*0.25);
    let du=dpdx(band);
    let dv=dpdy(band);
    let footprint=max(length(du),length(dv))*256.;
    var insert=vec4f(0.);
    if (s.stock>>24u)==INSET_LAMP && face_n.z>0.98 && max(aa.x,aa.y)<0.004 {
        insert=insert_finish(local.xy*s.size.xy,id,max(length(sx),length(sy)));
        // A screw slot cannot extend below zero albedo.
        insert.w=max(-0.93,insert.w);
    }
    var detail=vec4f(0.5);
    var trim=vec4f(0.5,0.5,0.5,1.);
    if dist<48. {
        let a=microstructure(layer,uv,dx,dy);
        detail=vec4f(a.xy*0.5+0.5,a.zw);
        let micro=micro_weight(max(length(sx),length(sy)));
        if micro>0. && id==6u {
            let stone=crystals(surface,sx,sy);
            detail+=vec4f(stone.xy*0.38,0.5*(stone.z-0.67),stone.w-0.5)*micro;
        }
        if (brush!=0u || id==10u || id==4u) && size.x>0.3 && size.y<0.7 && footprint<9. {
            let map=textureSampleGrad(grain_maps,detail_filter,band,4,du,dv);
            trim=mix(vec4f(select(map.xy,map.yx,across),map.zw),trim,smoothstep(4.,9.,footprint));
        }
    }
    let wear=select(0.285+0.29*stock.z,flight.texture.w,edit);
    var color=select(s.color.rgb,flight.finish.rgb,edit)*(1.+insert.w);
    var rough=select(params.x,flight.finish.w,edit)+insert.z;
    let metal=select(params.y,flight.texture.x,edit);
    let a=abs(face_n);
    let micro=insert.xy+(detail.xy-0.5)*vec2f(1.,-1.)*select(0.33,0.73,id==6u)+(trim.xy-0.5)*0.45;
    let perturb=select(select(vec3f(micro,0.),vec3f(micro.x,0.,micro.y),a.y>a.z),vec3f(0.,micro),a.x>max(a.y,a.z));
    let n=normalize(face_n+perturb*select(1.,flight.texture.y,edit));
    let variance=curvature+min(0.35,length(fwidth(n-face_n))*2.5);
    let face=vec2f(select(s.local.y*n.x,-s.local.x*n.y,a.y>0.5),s.local.z);
    let scale=vec2f(select(s.size.y,s.size.x,a.y>0.5),s.size.z);
    let edge=(0.5-abs(face))*scale;
    let border=max(0.,min(edge.x,edge.y));
    let ink=1.-smoothstep(0.001,0.009+aa.y,border);
    if tag>=11. && tag<15. && a.z<0.5 && !sample_mode {
        let q=(face+vec2f(0.,-0.5))*scale+vec2f(0.,5.8);
        let letter=digit(q*0.29+vec2f(0.5,0.),0u)+digit(q*0.29-vec2f(0.5,0.),u32(tag)-10u);
        let seams=grid(surface,aa,2.0,0.013);
        color=mix(color*(1.-0.49*seams),vec3f(0.96,0.98,1.),letter);
        rough+=0.12*letter;
    }
    // Keep numbers, luminaires and gate colours clear. Freshly rounded
    // edges on powder coat reveal a narrower polished layer underneath.
    let flake=detail.w-0.5;
    if id==6u || id==10u {
        color*=1.+wear*(0.32*(weather_noise(surface*0.73)-0.5)+0.68*flake);
    }
    if (id==4u || id==10u || brush!=0u) && !sample_mode {
        let rim=(0.5-abs(local))*s.size;
        let edge=1.-smoothstep(0.003,0.024+aa.y,edge_distance(rim)+0.55*aa.y);
        let rub=saturate(0.36*edge+0.32*(1.-detail.w)+0.31*(1.-trim.w));
        let lost=smoothstep(0.4,0.85,rub+wear*0.24);
        color=mix(color,vec3f(0.62,0.646,0.661),lost*0.59);
        rough-=0.146*lost;
    }
    let coat=select(0.,1.,id==1u || id==4u || glass);
    rough=clamp(rough+(detail.z-0.5)*0.18+(trim.z-0.5)+0.3*variance-0.07*ink,0.095,0.96);
    let base=pigment(clamp(color,vec3f(0.),vec3f(1.)))*(1.+wear*flake*0.65)*trim.w;
    var sun=1.;
    var indirect=vec3f(0.4,0.52,0.67)+n.z*0.18;
    if !sample_mode {
        sun=direct_shadow(s.point,face_n);
        indirect=static_bounce(s,face_n,n)+electric(s.point+face_n*0.12);
        indirect*=0.68+0.32*smoothstep(0.,0.36,s.point.z);
    }
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(s.point,base,n,rough,indirect,sun,reduced_profile(s));
    }
    var lit=shade_layer(s.point,n,-ray,base,rough,metal,coat,0.74*f32(brush),indirect,sun,1.,metal>0.1 || rough<0.155);
    if id==2u {
        let edge_light=smoothstep(0.,0.018,border);
        lit=mix(lit,base*(1.55+0.75*edge_light)+lit*0.13,abs(flight.ambient.w));
    }
    if glass {
        // Thin tinted cover over an opaque fixture. Use transmitted probe
        // radiance without a second scene pass or screen-space disocclusions.
        let through=refract(ray,n,0.658);
        let transmit=1.-fresnel(dot(-ray,n),vec3f(0.043)).x;
        lit+=transmit*radiance(s.point,through,rough)*(0.13+0.61*base);
    }
    if id==12u {
        let thickness=smoothstep(0.,0.028,border);
        lit=mix(lit,lit*0.21+base*(0.81+1.06*thickness+0.33*saturate(dot(n,-ray))),abs(flight.ambient.w));
    }
    if id==9u {lit+=base*flight.key.rgb*(sun*beads(-ray)*1.45);}
    return output_light(mist(lit,ray,dist,s.clip.xy));
}

struct Background {
    @builtin(position) clip: vec4f,
    @location(0) ray: vec3f,
}

@vertex
fn screen(@builtin(vertex_index) i: u32) -> Background {
    let ndc = vec2f(f32(i&1u),f32(i>>1u))*4.-1.;
    return Background(vec4f(ndc,0.,1.),(flight.rays*vec4f(ndc,0.5,1.)).xyz);
}

fn hash(p: vec2f) -> f32 {
    var a = fract(p.xyx * vec3f(0.1031,0.103,0.0973));
    a += dot(a,a.yzx+33.33);
    return fract((a.x+a.y)*a.z);
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = smoothstep(vec2f(0.),vec2f(1.),fract(p));
    return mix(mix(hash(i),hash(i+vec2f(1.,0.)),f.x),
               mix(hash(i+vec2f(0.,1.)),hash(i+1.),f.x),f.y);
}

fn grid(p:vec2f, aa:vec2f, spacing:f32, width:f32) -> f32 {
    let footprint=aa/spacing;
    let w=width/spacing;
    let draw=clamp(footprint,vec2f(w),vec2f(0.5));
    let d=abs(fract(p/spacing+0.5)-0.5)*2.;
    let spread=1.5*footprint;
    let coverage=(1.-smoothstep(draw-spread,draw+spread,d))*w/draw;
    let lines=mix(coverage,vec2f(w),saturate(footprint*2.-1.));
    return max(lines.x,lines.y);
}

// Only the two neighbouring pairs can reach a tile within the 2.8 m cutoff.
// Resolve the light list just once in floor space. A stationary sample gives
// stable sub-tile illumination even during a fast roll without frame history.
const RUNWAY_SPAN=vec2f(32.,9.);
const RUNWAY_ORIGIN=vec2f(0.,-4.5);

@fragment
fn tile_lights(s:Mip)->@location(0) vec4f{
    let p=RUNWAY_ORIGIN+(s.uv*vec2f(0.5,-0.5)+0.5)*RUNWAY_SPAN;
    let i=u32(clamp(select(p.x/3.-1.,p.x/4.,p.x>=12.),0.,6.));
    let j=i+1u;
    let x=vec4f(flight.lamps[i/4u][i%4u],flight.lamps[j/4u][j%4u],
                flight.lamps[i/4u][i%4u],flight.lamps[j/4u][j%4u]);
    let y=vec4f(1.4,1.4,-1.4,-1.4);
    let dx=p.x-x;
    let dy=p.y-y;
    let r2=dx*dx+dy*dy;
    let window=saturate(1.-r2/7.84);
    let w=window*window/(r2+0.035);
    // Keep positive probability at the cutoff and bound inverse PDF in f16.
    let q=w+vec4f(0.001);
    let total=dot(q,vec4f(1.));
    let sample=hash(s.clip.xy)*total;
    let k=u32(sample>=q.x)+u32(sample>=q.x+q.y)+u32(sample>=q.x+q.y+q.z);
    return vec4f(x[k],y[k],total/q[k],dot(w,vec4f(1.)));
}

fn runway(p:vec2f,v:vec3f)->vec3f{
    let uv=(p-RUNWAY_ORIGIN)/RUNWAY_SPAN;
    if any(abs(uv-0.5)>=vec2f(0.5)) {return vec3f(0.);}
    var amount=0.;
    if choices().w==0u {
        amount=textureSampleLevel(plane_light,linear_filter,uv,0.).w;
    } else {
        let tile=textureLoad(plane_light,vec2i(uv*vec2f(textureDimensions(plane_light))),0);
        let delta=p-tile.xy;
        let r2=dot(delta,delta);
        let window=saturate(1.-r2/7.84);
        amount=window*window*tile.z/(r2+0.035);
    }
    let grazing=1.-saturate(v.z);
    return vec3f(0.002,0.008,0.013)*amount*(0.46+0.54*grazing*grazing);
}

fn ground(p:vec2f,aa:vec2f,ray:vec3f,distance:f32,dx:vec2f,dy:vec2f) -> vec3f {
    let width=max(aa.x,aa.y)*0.5;
    let regular=grid(p,aa,1.,0.011);
    let major=grid(p,aa,5.,0.040);
    let thin=grid(p,aa,0.2,0.0025);
    let d=abs(fract(p/5.+0.5)-0.5)*5.;
    let ticks=1.-smoothstep(0.07,0.12,max(d.x,d.y));
    let tile_value = hash(floor((p-0.050)/5.));
    let edit=flight.selected.x==8u && flight.finish.w>=0.;
    let scale=select(1.,flight.texture.z,edit);
    var grain=vec4f(0.5);
    var bead=0.;
    let micro=micro_weight(width*1.41);
    if distance<45. {
        let a=microstructure(3u,p*scale,dx*scale,dy*scale);
        let sample=vec4f(a.xy*0.5+0.5,a.zw);
        grain=mix(sample,grain,smoothstep(28.,45.,distance));
        if micro>0. {
            // Fine filler sealed under the resin. The same grains lift
            // the lip of the top coat and catch the runway light.
            let grit=crystals(p,dx,dy);
            bead=(grit.w-0.5)*micro;
            grain+=vec4f(grit.xy*0.31,0.55*(grit.z-0.67),0.63*(grit.w-0.5))*micro;
        }
    }
    let b=microstructure(2u,p*0.071,dx*0.071,dy*0.071);
    let broad=vec4f(b.xy*0.5+0.5,b.zw);
    let wear=select(0.25,flight.texture.w,edit);
    let epoxy=select(vec3f(0.118,0.35,0.605),flight.finish.rgb,edit);
    let joint=grid(p-vec2f(0.050),aa,5.,0.018);
    let ink=saturate(0.085*thin+0.23*regular+0.58*major+0.52*ticks);
    var floor_color=mix(epoxy,vec3f(0.57,0.8,0.93),ink);
    let spray=bead*0.00189;
    let axis=abs(p.y+spray);
    var paint=0.;
    if width<0.9 && axis<3.25 && p.x> -3. && p.x<64. {
        if p.x<3. {
            let radius=length(p)+spray;
            paint=line(radius-1.6,0.045,width)+line(radius-1.8,0.012,width);
        }
        if p.x>1.8 {
            let lane=line(axis-1.4,0.022,aa.y)*smoothstep(0.4,0.43,fract(p.x*0.5));
            let chevron=line(fract((p.x+axis*0.7)/5.)-0.5,0.035,aa.x/5.)*(1.-smoothstep(0.32,0.38,axis));
            paint=max(paint,max(lane,chevron));
        }
        paint=saturate(paint)*(1.-smoothstep(0.12,0.9,width));
        let pore=smoothstep(0.231,0.449,0.53-grain.w-0.28*bead);
        let fresh=1.-saturate(wear*2.9)*micro*pore;
        paint*=fresh;
        floor_color=mix(floor_color,vec3f(0.919,0.967,0.997)*(1.+bead*0.27),paint);
    }
    let uv=field_uv(p);
    let light=textureSampleLevel(ground_light,linear_filter,uv,0.);
    let gi=mix(vec4f(0.,0.,0.,1.),light,field_weight(uv)*flight.air.y);
    let gap=flight.body[3].xyz-vec3f(p,0.);
    let contact=select(0.,0.48*saturate(1.-dot(gap,gap)*24.),choices().x==0u);
    let point=vec3f(p,0.);
    let indirect=(flight.ambient.rgb*(vec3f(0.39,0.54,0.76)*(0.29+0.71*gi.a)+gi.rgb*1.36)+electric(point))*(1.-contact);
    let sun=floor_shadow(point,uv);
    let decal=floor_decal(p,dx,dy);
    // The survey lines are paint. Only the offset expansion joints
    // interrupt the clear epoxy. Filter their rolled shoulders in metres.
    let seam=(fract((p-0.05)/5.+0.5)-0.5)*5.;
    let gap_aa=max(aa,vec2f(0.001));
    let lip=abs(seam)-0.021;
    let bevel=saturate((0.012-abs(lip))/gap_aa+0.5)*min(vec2f(1.),0.024/gap_aa);
    let edge=max(bevel.x,bevel.y);
    let bump=decal.xy+((grain.xy-0.5)*(0.22+micro*0.27)+(broad.xy-0.5)*0.027)*vec2f(1.,-1.)-sign(seam)*bevel*0.091;
    let n=normalize(vec3f(bump*select(1.,flight.texture.y,edit),1.));
    let variation=0.928+0.144*tile_value+wear*((grain.w-0.5)*(1.12+0.97*micro)+(broad.w-0.5)*0.54);
    let base=pigment(floor_color)*decal.w*variation*(1.-joint*0.64)*(1.+edge*0.052);
    // A maintained strip along the runway still takes a reflection.
    // Keep the lane paint, rubber seals and scuffs substantially duller.
    let apron=1.-smoothstep(2.2,5.1,axis);
    let lane=apron*(1.-smoothstep(28.,38.,abs(p.x-28.)));
    let polish=(1.-paint)*(1.-joint)*lane;
    let rough=clamp(select(0.504-0.248*polish,flight.finish.w,edit)+0.085*ink+paint*0.19
        +(grain.z-0.5)*0.32+(broad.z-0.5)*0.19+0.12*joint+decal.z,0.17,0.92);
    if choices().y!=0u && choices().y!=7u {
        return inspect_surface(point,base,n,rough,indirect,sun,distance>45.).rgb;
    }
    let metal=select(0.,flight.texture.x,edit);
    let lit=shade_layer(point,n,-ray,base,rough,metal,0.102*polish,0.,indirect,sun,1.,rough<0.35)+abs(flight.ambient.w)*runway(p,-ray)
        +flight.key.rgb*(paint*sun*beads(-ray));
    return mist(lit,ray,distance,vec2f(0.));
}

// A separate still backdrop for the hangar portrait. No work during flight.
fn dusk(ray: vec3f) -> vec3f {
    let uv = ray.yz / ray.x * vec2f(-1.,1.);
    let p = uv*vec2f(3.,7.);
    var cloud = 0.;
    var gain = 0.55;
    var q = p;
    for (var i=0; i<6; i++){
        cloud += gain*noise(q);
        q = mat2x2f(1.82,0.83,-0.83,1.82)*q+2.25;
        gain *= 0.53;
    }
    let glow=exp(-length((uv-vec2f(0.32,0.055))*vec2f(3.2,6.)));
    let sun=exp(-length(uv-vec2f(0.32,0.055))*24.);
    let base=mix(vec3f(0.03,0.095,0.16),vec3f(0.4,0.57,0.69),smoothstep(0.15,0.8,cloud));
    var c=base*(0.6+0.58*smoothstep(-0.3,0.1,-uv.y));
    c+=vec3f(1.06,0.60,0.27)*glow+vec3f(0.9,0.57,0.26)*sun;
    for (var layer=0; layer<4; layer++){
        let f=f32(layer);
        let x=uv.x*10.+f*246.;
        let crest=noise(vec2f(x,6.))*0.064+noise(vec2f(x*2.7,1.))*0.018+noise(vec2f(x*9.,0.))*0.007;
        let ridge=crest-0.086-f*0.041;
        let haze=exp(-f*0.62);
        let falloff=vec3f(0.035,0.065,0.105)+haze*(vec3f(0.18,0.26,0.33)+vec3f(0.77,0.34,0.1)*glow);
        c=mix(c,falloff,1.-smoothstep(ridge-0.004,ridge+0.004,uv.y));
    }
    return c;
}

// A sphere lit 28 degrees off-axis gives a waxing gibbous phase.
// Keep the limb analytic at flight resolution, independent of cube texels.
fn moon(ray:vec3f,sky:vec3f,delta:f32)->vec3f {
    let axis=flight.sun.xyz;
    let rise=smoothstep(0.01,0.10,axis.z);
    if delta>0.015 || rise==0. {return sky;}
    let east=normalize(cross(vec3f(0.,0.,1.),axis));
    let uv=vec2f(dot(ray,east),dot(ray,cross(axis,east)))/0.013;
    let z=sqrt(saturate(1.-dot(uv,uv)));
    let incidence=dot(vec3f(uv,z),vec3f(0.455,0.114,0.883));
    let maria=noise(uv*3.4+4.2)+noise(uv*9.1)*0.42+noise(uv*22.3)*0.18;
    let albedo=1.48-0.64*smoothstep(0.48,1.09,maria);
    let lit=albedo*smoothstep(-0.025,0.11,incidence)*(0.66+0.52*saturate(incidence));
    let disc=vec3f(0.017,0.028,0.05)+vec3f(0.87,0.92,1.)*lit;
    return mix(sky,disc,rise*(1.-smoothstep(0.0124,0.0136,delta)));
}

@fragment
fn landscape(i:Background) -> @location(0) vec4f {
    // The studio passes screen coordinates so the backdrop stays still while orbiting.
    if flight.eye_showcase.w == 2. {
        let uv = i.ray.xy;
        let glow = exp(-1.25*dot(uv, uv) + 0.48*uv.y);
        return display(mix(vec3f(0.095,0.129,0.166),vec3f(0.38,0.45,0.51),glow));
    }
    let ray = normalize(i.ray);
    if flight.eye_showcase.w > 0. {return display(dusk(ray));}
    let eye = flight.eye_showcase.xyz;
    let distance = max(eye.z,0.001) / max(-ray.z,0.00001);
    let p = eye.xy+ray.xy*distance;
    let dx=dpdx(p);
    let dy=dpdy(p);
    let aa=max(sqrt(dx*dx+dy*dy),vec2f(0.00001));
    if choices().x==1u {return display(mix(vec3f(0.16,0.19,0.23),vec3f(0.48,0.54,0.62),0.5+0.5*ray.z));}
    if flight.immersion.x>0. {return output_light(below_horizon(ray));}
    if ray.z>=0. {
        let sky=textureSampleLevel(dome,linear_filter,ray,0.).rgb;
        let delta=length(ray-flight.sun.xyz);
        if flight.solar.z<0. {return output_light(moon(ray,sky,delta));}
        if regional_scene() {
            // The halo is in the captured radiance. Keep only the 0.53°
            // solar disc analytic so it stays sharp through a camera roll.
            let disc=1.-smoothstep(0.0038,0.0055,delta);
            let gain=select(1.,1.+flight.ambient.r*2.7,place_id()==4.);
            return output_light(sky*gain+flight.key.rgb*(12.*disc));
        }
        return output_light(sky+flight.key.rgb*(10.*(1.-smoothstep(0.008,0.010,delta))+0.79*exp(-26.*delta)));
    }
    if flight.effects.y>0. {return vec4f(0.);}
    if regional_scene() {return output_light(airlight(ray));}
    if distance>800. { return output_light(airlight(ray)); }
    return output_light(ground(p,aa,ray,distance,dx,dy));
}
