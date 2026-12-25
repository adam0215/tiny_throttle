// Single scattering in a spherical atmosphere. Kilometres, optical depth
// along the sun path and view path. Evaluated only on sky bake.
const EARTH=6371.;
const BETA_R=vec3f(0.005802,0.013558,0.0331);
const BETA_M=vec3f(0.003996);
fn particles(h:f32)->vec2f {
    return exp(-max(h,0.)/vec2f(8.,1.2));
}
fn boundary(p:vec3f,d:vec3f)->f32 {
    let b=dot(p,d);
    return sqrt(max(0.,b*b+(EARTH+80.)*(EARTH+80.)-dot(p,p)))-b;
}
fn extinction(depth:vec2f)->vec3f {
    return exp(-BETA_R*depth.x-BETA_M*1.11*depth.y);
}
fn scattered(ray:vec3f,sun:vec3f)->vec3f {
    let eye=vec3f(0.,0.,EARTH+0.9);
    let extent=boundary(eye,ray);
    var view=vec2f(0.);
    var gas=vec3f(0.);
    var aerosol=vec3f(0.);
    for(var i=0;i<12;i++){
        // Quadratic steps resolve the thin aerosol layer near the observer.
        let a=f32(i)/12.;
        let b=a+1./12.;
        let p=eye+ray*(extent*0.5*(a*a+b*b));
        let mass=particles(length(p)-EARTH)*(extent*(b*b-a*a));
        let path=boundary(p,sun);
        var beam=vec2f(0.);
        for(var j=0;j<5;j++){
            let u=f32(j)/5.;
            let v=u+0.2;
            beam+=particles(length(p+sun*(0.5*path*(u*u+v*v)))-EARTH)*(path*(v*v-u*u));
        }
        let trans=extinction(view+mass*0.5+beam);
        gas+=mass.x*trans;
        aerosol+=mass.y*trans;
        view+=mass;
    }
    let mu=dot(ray,sun);
    let g=0.76;
    let rayleigh=0.0596831*(1.+mu*mu);
    let mie=0.0795775*(1.-g*g)/pow(max(0.001,1.+g*g-2.*g*mu),1.5);
    return 17.*(gas*BETA_R*rayleigh+aerosol*BETA_M*mie)+vec3f(0.035,0.066,0.11);
}

// Continuous three-dimensional density sampled through a 1.1 km layer.
// Integrate direct illumination through the same density for self-shadowing.
fn weather(p:vec3f)->f32 {
    let plane=p.xy*0.56+vec2f(3.2,1.1);
    let z=p.z*3.1;
    let slice=floor(z);
    let phase=vec2f(4.27,8.16);
    let m=mix(noise(plane*2.7+slice*phase),noise(plane*2.7+(slice+1.)*phase),smoothstep(0.,1.,fract(z)));
    let bank=0.62*noise(plane)+0.23*m+0.15*noise(plane*8.+m+z);
    let shape=saturate(1.-abs(p.z-2.55)*1.82);
    return smoothstep(0.52,0.74,bank+0.12*shape)*shape;
}
fn cloud_layer(ray:vec3f,clear:vec3f)->vec3f {
    if ray.z<0.042 {return clear;}
    let sun=flight.sun.xyz;
    let count=select(18,36,ray.z<0.31);
    let step=1.1/(f32(count)*ray.z);
    // Erode the cloud silhouette once per baked sky texel. At low
    // elevations the layer spans many kilometres, so fade the finer bands.
    let st=ray.xy*(2.49/ray.z);
    let curls=vec2f(noise(st*2.7),noise(st*3.1+3.4));
    let fine=st+curls*0.056;
    let billow=0.16*(noise(fine*7.1)-0.5)+0.085*(noise(fine*17.73)-0.5)
            +0.041*(noise(fine*39.7)-0.5);
    let erosion=billow*smoothstep(0.08,0.38,ray.z);
    var trans=1.;
    var result=vec3f(0.);
    for(var i=0;i<count;i++){
        let p=ray*(2./ray.z+step*(f32(i)+0.5));
        let density=weather(p);
        let water=saturate(density+erosion*saturate(9.*density));
        if water>0.001 {
            var tau=0.;
            for(var k=0;k<4;k++){
                tau+=weather(p+sun*(0.09+0.19*f32(k)));
            }
            let opacity=1.-exp(-water*step*4.6);
            let edge=pow(saturate(dot(ray,sun)),8.);
            let light=vec3f(0.32,0.39,0.51)+flight.key.rgb*(0.82+1.5*edge)*exp(-tau*0.85);
            result+=trans*opacity*light;
            trans*=1.-opacity;
        }
    }
    return mix(clear,clear*trans+result,smoothstep(0.042,0.22,ray.z));
}

// These inputs are visible only to the six cube-face bakes. Flight,
// probe captures and water sample the resolved scene-linear cubemap.
@group(0) @binding(25) var panorama:texture_2d<f32>;

fn solar_chart(ray:vec3f)->vec2f {
    let source=flight.skylight[3];
    let heading=ray.xy/max(length(ray.xy),0.000001);
    let front=dot(heading,source.xy);
    let right=dot(heading,vec2f(source.y,-source.x));
    let azimuth=atan2(right,front+0.000001);

    // Monotone latitude retargeting. Match the solar centre and preserve
    // both poles of the photographed hemisphere without tilting the sea.
    let z=saturate(ray.z);
    let solar=clamp(abs(flight.solar.z),0.001,0.999999);
    let delta=z-solar;
    let limit=select(vec2f(source.z,solar),vec2f(1.-source.z,1.-solar),delta>=0.);
    let slope=mix(source.w,limit.x/limit.y,abs(delta)/limit.y);
    let warped=source.z+delta*slope;
    let facing=max(0.,front);
    let t=mix(z,warped,facing*facing);
    return vec2f(0.5+0.5/4096.+azimuth*0.15915494,1.-asin(saturate(t))*0.63661977);
}

fn continuous(d:vec2f)->vec2f {
    // atan2 jumps by one texture width behind the sun. The seam needs
    // the local filter footprint on both sides, even at grazing incidence.
    return vec2f(d.x-round(d.x),d.y);
}

// A fixed stereographic chart keeps stars stationary through roll and
// seamless at the cube edges. Resolve them with the sky, once per edit.
fn night_sky(ray:vec3f,mist:vec3f,overcast:f32)->vec3f {
    let high=smoothstep(0.,0.52,ray.z);
    let st=ray.xy*(176./(1.+ray.z));
    let cell=floor(st);
    let seed=hash(cell);
    let offset=vec2f(hash(cell+21.),hash(cell-53.))*0.6+0.2;
    let delta=fract(st)-offset;
    let stars=smoothstep(0.986,1.,seed)*exp(-dot(delta,delta)*67.);
    let veil=saturate(overcast);
    let sky=mix(mist,vec3f(0.007,0.016,0.045),high);
    let angle2=max(0.,2.-2.*dot(ray,flight.sun.xyz));
    let halo=0.081/(1.+31.*angle2)+0.30/(1.+1670.*angle2);
    return sky+vec3f(0.048,0.065,0.10)*(high*veil)
        +vec3f(0.63,0.79,1.)*(halo+high*stars*(1.-veil)*0.39);
}

@fragment
fn atmosphere(i: Background) -> @location(0) vec4f {
    let ray=normalize(i.ray);
    let mist=airlight(ray);
    if regional_scene() {
        let uv=solar_chart(ray);
        let dx=continuous(dpdx(uv));
        let dy=continuous(dpdy(uv));
        if ray.z<=0. {return vec4f(mist,1.);}
        let pixel=textureSampleGrad(panorama,detail_filter,uv,dx,dy);
        let captured=(exp2(6.*pixel.rgb)-1.)/7.;
        let clear=scattered(ray,vec3f(flight.solar.xy,abs(flight.solar.z)));
        // Preserve the cloud contour beside a hot sun. The first lobe is
        // close forward scatter from aerosols. The second is the wider veil.
        let angle2=max(0.,2.-2.*dot(ray,flight.solar.xyz));
        let aureole=10./(1.+4200.*angle2)+0.43/(1.+112.*angle2);
        let beam=mix(vec3f(1.,0.94,0.86),flight.key.rgb,0.55);
        let transmission=mix(0.68,0.89,smoothstep(0.,0.29,ray.z));
        let cloud=(clear*0.095+captured*transmission)*flight.ambient.rgb;
        let veil=smoothstep(0.18,1.05,captured.r)*0.52;
        let open=mix(mist,cloud,smoothstep(0.,0.112,ray.z));
        let day=open+beam*(aureole*smoothstep(0.,0.032,ray.z)*smoothstep(-0.02,0.06,flight.solar.z));
        return vec4f(mix(day,night_sky(ray,mist,veil),flight.solar.w),1.);
    }
    if ray.z<=0. {return vec4f(mist,1.);}
    let sky=cloud_layer(ray,scattered(ray,vec3f(flight.solar.xy,abs(flight.solar.z))));
    let day=mix(mist,sky*flight.ambient.rgb,smoothstep(0.,0.19,ray.z));
    let veil=smoothstep(0.35,1.3,sky.r);
    return vec4f(mix(day,night_sky(ray,mist,veil),flight.solar.w),1.);
}
