// Palette values are display-referred. Convert once when writing an sRGB attachment.
struct Flight {
    vp: mat4x4f,
    rays: mat4x4f,
    body: mat4x4f,
    light: mat4x4f,
    eye_showcase: vec4f,
    sun: vec4f,
    phase: vec4f,
}

@group(0) @binding(0) var<uniform> flight: Flight;
@group(0) @binding(1) var atlas: texture_depth_2d;
@group(0) @binding(2) var filtering: sampler_comparison;

fn display(color: vec3f) -> vec4f {
    let c = saturate(color);
    return vec4f(select(c, c*c, flight.sun.w > 0.5), 1.);
}

fn visibility(position: vec3f) -> f32 {
    let p = (flight.light * vec4f(position, 1.)).xyz;
    let uv = p.xy * vec2f(0.5,-0.5) + 0.5;
    let lit = textureSampleCompareLevel(atlas,filtering,uv,p.z - 0.00006);
    return mix(lit,1.,smoothstep(0.97,1.,max(abs(p.x),abs(p.y))));
}

fn haze(ray: vec3f) -> vec3f {
    let glow = pow(saturate(dot(ray, flight.sun.xyz)), 5.);
    return mix(vec3f(0.64,0.82,0.96),vec3f(1.,0.8,0.59),glow);
}

fn fog(distance: f32) -> f32 {
    return 1. - exp(-0.0028 * distance - 0.000012 * distance * distance);
}

struct Instance {
    @location(0) p: vec3f,
    @location(1) normal: vec3f,
    @location(2) x: vec4f,
    @location(3) y: vec4f,
    @location(4) z: vec4f,
    @location(5) color: vec4f,
    @location(6) pivot: vec3f,
}

fn transform(i: Instance) -> mat4x3f {
    return transpose(mat3x4f(i.x,i.y,i.z));
}

@vertex
fn shadow(i: Instance) -> @builtin(position) vec4f {
    return flight.light * vec4f(transform(i)*vec4f(i.p,1.), 1.);
}

struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) point: vec3f,
    @location(1) normal: vec3f,
    @location(2) color: vec4f,
    @location(3) local: vec3f,
    @location(4) size: vec3f,
}

@vertex
fn mesh(i: Instance) -> Surface {
    let m = transform(i);
    var p = m * vec4f(i.p,1.);
    let size = vec3f(length(m[0]),length(m[1]),length(m[2]));
    var n = m * vec4f(i.normal / (size*size),0.);
    if i.color.w >= 3. && i.color.w < 8. {
        if i.color.w >= 4. {
            let index = u32(i.color.w) - 4u;
            let sign = select(-1.,1.,index == 0u || index == 3u);
            let phase = flight.phase[index] * sign;
            let a = vec2f(cos(phase),sin(phase));
            let spin = mat2x2f(a,vec2f(-a.y,a.x));
            p = vec3f(spin * (p.xy-i.pivot.xy) + i.pivot.xy, p.z);
            n = vec3f(spin * n.xy,n.z);
        }
        p = (flight.body * vec4f(p,1.)).xyz;
        n = (flight.body * vec4f(n,0.)).xyz;
    }
    var clip = flight.vp * vec4f(p,1.);
    if flight.eye_showcase.w > 0. && (i.color.w < 3. || i.color.w >= 8.) {
        clip = vec4f(0.,0.,-1.,1.);
    }
    return Surface(clip,p,normalize(n),i.color,i.p,size);
}

// Compact stencil numerals for the four tower faces.
fn digit(p: vec2f, number: u32) -> f32 {
    let bits = array<u32,5>(63u,6u,91u,79u,102u)[number];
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

@fragment
fn paint(s: Surface) -> @location(0) vec4f {
    let n = normalize(s.normal);
    let p = s.point;
    let view = p - flight.eye_showcase.xyz;
    let ray = normalize(view);
    let tag = s.color.w;
    let direct = saturate(dot(n,flight.sun.xyz));
    let lit = visibility(p + n*0.015);
    let face = vec2f(select(s.local.y*n.x,-s.local.x*n.y,abs(n.y)>0.5),s.local.z);
    let scale = vec2f(select(s.size.y,s.size.x,abs(n.y)>0.5),s.size.z);
    let edge = (0.5-abs(face))*scale;
    let aa = max(fwidth(p.z),0.002);
    var color = s.color.rgb;
    if tag >= 11. && abs(n.z)<0.5 {
        let q = (face + vec2f(0.,-0.5))*scale + vec2f(0.,5.8);
        let id = digit(q*0.29+vec2f(0.5,0.),0u)+digit(q*0.29-vec2f(0.5,0.),u32(tag)-10u);
        let seams = line(fract(p.z/3.)-0.5,0.006,aa/3.) + line(fract(q.x/2.)-0.5,0.009,aa/2.);
        color = mix(color - vec3f(seams*0.06),vec3f(0.99),id);
    }
    if tag < 1. && abs(n.z)<0.5 && min(scale.x,scale.y)>1. {
        color += 0.16 * line(min(edge.x,edge.y)-0.07,0.018,aa);
    }
    let bounce = vec3f(0.62,0.73,0.84) + vec3f(0.17,0.14,0.13)*n.z;
    let lighting = bounce + vec3f(0.64,0.43,0.24)*lit*direct;
    let rim = pow(1.-saturate(-dot(ray,n)),4.);
    color = color * lighting + rim * vec3f(0.14,0.16,0.17);
    color *= 0.73 + 0.27*smoothstep(0.,0.65,p.z);
    if tag == 1. { color = mix(color,s.color.rgb,0.5); }
    if tag == 2. { color = s.color.rgb; }
    if tag>=3. && tag<8. {
        color += (0.18 + 0.1*direct) * s.color.rgb;
        color += 0.5*pow(saturate(dot(reflect(ray,n),flight.sun.xyz)),24.);
    }
    if flight.eye_showcase.w > 0. {
        let warm = normalize(vec3f(0.9,-0.36,0.28));
        let glint = pow(saturate(dot(reflect(ray,n),warm)),12.);
        let cool = saturate(dot(n,normalize(vec3f(-0.6,0.42,0.85))));
        let edge_light = pow(1.-saturate(-dot(ray,n)),2.);
        let light = vec3f(0.28,0.34,0.42) + vec3f(0.62,0.78,1.)*cool;
        let amber = vec3f(1.,0.61,0.31);
        color = s.color.rgb * (light + amber*saturate(dot(n,warm)));
        color += amber * (edge_light*0.55 + glint*0.6);
    }
    return display(mix(color,haze(ray),fog(length(view))));
}

struct Background {
    @builtin(position) clip: vec4f,
    @location(0) ray: vec3f,
}

@vertex
fn screen(@builtin(vertex_index) i: u32) -> Background {
    let ndc = vec2f(f32(i&1u),f32(i>>1u))*4.-1.;
    return Background(vec4f(ndc,1.,1.),(flight.rays*vec4f(ndc,0.5,1.)).xyz);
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

fn clouds(ray: vec3f, mist: vec3f) -> vec3f {
    let dot_sun = saturate(dot(ray,flight.sun.xyz));
    let gradient = pow(saturate(ray.z),0.65);
    var c = mix(mist,vec3f(0.09,0.33,0.66),gradient);
    let cloud = ray.xy * vec2f(1.7,4.2) / max(ray.z+0.07,0.07);
    let puff = noise(cloud)*0.68 + noise(cloud*3.)*0.23 + noise(cloud*8.)*0.09;
    let cloud_light = mix(vec3f(0.95,0.96,1.),vec3f(1.,0.9,0.76),dot_sun);
    c = mix(c,cloud_light,0.48*smoothstep(0.46,0.84,puff)*smoothstep(0.,0.2,ray.z));
    c += vec3f(1.,0.73,0.39) * (0.25*pow(dot_sun,16.) + 0.48*pow(dot_sun,170.));
    return mix(c,vec3f(1.,1.,0.91),smoothstep(0.99946,0.99961,dot_sun));
}

fn sky(ray: vec3f, mist: vec3f) -> vec3f {
    // Noise is in [0,1]. Above the sum of each ridge's amplitudes it is invisible.
    if ray.z >= 0.194 { return clouds(ray,mist); }
    let ridge = normalize(ray.xy);
    let near_color = mist*vec3f(0.64,0.74,0.86);
    let fade = smoothstep(0.,0.08,ray.z);
    var near_weight = 0.;
    if ray.z < 0.094 {
        let low = 0.012+0.059*noise(ridge*13.) + 0.017*noise(ridge*48.) + 0.006*noise(ridge*156.);
        if ray.z <= low-0.002 { return mix(mist,near_color,fade); }
        near_weight = 1.-smoothstep(low-0.002,low,ray.z);
    }
    let high = 0.028+0.106*noise(ridge*7.) + 0.045*noise(ridge*23.) + 0.015*noise(ridge*84.);
    var c = mist*vec3f(0.82,0.86,0.94);
    if ray.z > high-0.002 {
        c = mix(clouds(ray,mist),c,1.-smoothstep(high-0.002,high,ray.z));
    }
    return mix(mist,mix(c,near_color,near_weight),fade);
}

fn grid(p:vec2f, aa:vec2f, spacing:f32, width:f32) -> f32 {
    let d = abs(fract(p / spacing + 0.5)-0.5) * spacing;
    let spread = max(aa,vec2f(width));
    let ink = (1.-smoothstep(vec2f(0.),spread,d)) * width/spread;
    return max(ink.x,ink.y);
}

fn ground(p:vec2f, aa:vec2f) -> vec3f {
    let thin = grid(p,aa,0.2,0.002);
    let regular = grid(p,aa,1.,0.014);
    let major = grid(p,aa,5.,0.038);
    let d = abs(fract(p/5.+0.5)-0.5)*5.;
    let ticks = 1.-smoothstep(0.07,0.12,max(d.x,d.y));
    let tile_value = hash(floor(p/5.));
    var floor_color = vec3f(0.11,0.33,0.59) + vec3f(0.055*tile_value);
    let ink = 0.16*thin + 0.31*regular + 0.66*major + 0.44*ticks;
    floor_color = mix(floor_color,vec3f(0.54,0.9,1.),saturate(ink));
    // Keep launch markings local, including their antialiased edges.
    let width = max(aa.x,aa.y)*0.5;
    let axis = abs(p.y);
    if width < 0.9 && axis < 3.25 && p.x > -3. && p.x < 64. {
        var paint = 0.;
        if p.x < 3. {
            let radius = length(p);
            paint = line(radius-1.6,0.045,width) + line(radius-1.8,0.012,width);
        }
        if p.x > 1.8 {
            let lane = line(axis-1.4,0.022,aa.y)*smoothstep(0.4,0.43,fract(p.x*0.5));
            let chevron = line(fract((p.x+axis*0.7)/5.)-0.5,0.035,aa.x/5.)*(1.-smoothstep(0.32,0.38,axis));
            paint = max(paint,max(lane,chevron));
        }
        floor_color = mix(floor_color,vec3f(0.92,0.97,1.),saturate(paint)*(1.-smoothstep(0.12,0.9,width)));
    }
    let sun = visibility(vec3f(p,0.));
    let body = flight.body[3].xyz;
    let hit = body.xy - flight.sun.xy * body.z / flight.sun.z;
    let soft = 0.1+0.05*body.z;
    let shadow = (1.-smoothstep(soft*0.3,soft*1.6,length(p-hit)))*exp(-body.z*0.42);
    floor_color *= (0.57+0.43*sun)*(1.-0.5*shadow);
    return floor_color;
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
    let mist = haze(ray);
    let distance = max(eye.z,0.001) / max(-ray.z,0.00001);
    let p = eye.xy+ray.xy*distance;
    let aa = max(fwidth(p),vec2f(0.00001));
    if ray.z>=0. { return display(sky(ray,mist)); }
    if distance>800. { return display(mist); }
    return display(mix(ground(p,aa),mist,fog(distance)));
}
