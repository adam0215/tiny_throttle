vertex float4 tt_shadow(uint vi [[vertex_id]], uint inst [[instance_id]],
                        device const scene::Vertex *data [[buffer(1)]],
                        device const scene::Transform *objects [[buffer(2)]],
                        constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::shadow(inputs, scene::instance(data[vi], objects[inst]));
}

vertex scene::Surface tt_mesh(uint vi [[vertex_id]], uint inst [[instance_id]],
                              device const scene::Vertex *data [[buffer(1)]],
                              device const scene::Transform *objects [[buffer(2)]],
                              device const uint *visible [[buffer(3)]],
                              constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::mesh(inputs, scene::instance(data[vi], objects[visible[inst]]));
}

vertex scene::Surface
tt_lit_mesh(uint vi [[vertex_id]], uint inst [[instance_id]], device const scene::Vertex *data [[buffer(1)]],
            device const scene::Transform *objects [[buffer(2)]], device const uint *visible [[buffer(3)]],
            constant scene::Flight &uniforms [[buffer(0)]], device const uint *addresses [[buffer(4)]],
            texture3d<float> irradiance [[texture(5)]], texture3d<float> bent [[texture(6)]],
            texture3d<float> fine_light [[texture(16)]], texture2d_array<float> decal_map [[texture(20)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.fine_light = fine_light;
    inputs.decal_map = decal_map;
    return scene::lit_mesh(inputs, scene::instance(data[vi], objects[visible[inst]]));
}

vertex scene::Surface
tt_level_mesh(uint vi [[vertex_id]], uint inst [[instance_id]],
              device const scene::Vertex *data [[buffer(1)]],
              device const scene::Transform *objects [[buffer(2)]], device const uint *visible [[buffer(3)]],
              constant scene::Flight &uniforms [[buffer(0)]], device const uint *addresses [[buffer(4)]],
              texture3d<float> irradiance [[texture(5)]], texture3d<float> bent [[texture(6)]],
              texture3d<float> fine_light [[texture(16)]], texture2d<float> charts [[texture(17)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.fine_light = fine_light;
    inputs.charts = charts;
    return scene::level_mesh(inputs, scene::instance(data[vi], objects[visible[inst]]));
}

vertex scene::Background tt_screen(uint vi [[vertex_id]], uint inst [[instance_id]],
                                   constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::screen(inputs, vi);
}

fragment float4 tt_tile_lights(scene::Mip item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::tile_lights(inputs, item);
}

fragment float4 tt_landscape(
    scene::Background item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
    device const uint *addresses [[buffer(4)]], constant scene::ReflectionIndex *regions [[buffer(5)]],
    constant uint4 *shadow_cells [[buffer(6)]], depth2d<float> atlas [[texture(1)]],
    texture3d<float> airframes [[texture(3)]], texture3d<float> irradiance [[texture(5)]],
    texture3d<float> bent [[texture(6)]], texture2d<float> ground_light [[texture(7)]],
    texture2d_array<float> grain_maps [[texture(8)]], texturecube_array<float> local_env [[texture(10)]],
    texturecube<float> dome [[texture(11)]], texture2d<float> plane_light [[texture(12)]],
    depth2d<float> silhouette [[texture(13)]], depth2d<float> actors [[texture(18)]], texture2d<float> floor_sun [[texture(14)]],
    texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]],
    depth2d<float> detail_shadow [[texture(19)]], texture2d_array<float> decal_map [[texture(20)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.regions = regions;
    inputs.shadow_cells = shadow_cells;
    inputs.atlas = atlas;
    inputs.airframes = airframes;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.ground_light = ground_light;
    inputs.grain_maps = grain_maps;
    inputs.local_env = local_env;
    inputs.dome = dome;
    inputs.plane_light = plane_light;
    inputs.silhouette = silhouette; inputs.actors = actors;
    inputs.floor_sun = floor_sun;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    inputs.detail_shadow = detail_shadow;
    inputs.decal_map = decal_map;
    return scene::landscape(inputs, item);
}

fragment float tt_resolve_floor(scene::Mip item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                                constant uint4 *shadow_cells [[buffer(6)]],
                                depth2d<float> atlas [[texture(1)]],
                                depth2d<float> detail_shadow [[texture(19)]]) {
    scene::Maps inputs{uniforms};
    inputs.shadow_cells = shadow_cells;
    inputs.atlas = atlas;
    inputs.detail_shadow = detail_shadow;
    return scene::resolve_floor(inputs, item);
}

fragment float4 tt_atmosphere(scene::Background item [[stage_in]],
                              constant scene::Flight &uniforms [[buffer(0)]],
                              texture2d<float> panorama [[texture(25)]]) {
    scene::Maps inputs{uniforms};
    inputs.panorama = panorama;
    return scene::atmosphere(inputs, item);
}

fragment float4 tt_capture_surface(scene::Surface item [[stage_in]],
                                   constant scene::Flight &uniforms [[buffer(0)]],
                                   device const uint *addresses [[buffer(4)]],
                                   depth2d<float> atlas [[texture(1)]],
                                   texture3d<float> irradiance [[texture(5)]],
                                   texture3d<float> bent [[texture(6)]],
                                   texture3d<float> fine_light [[texture(16)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.atlas = atlas;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.fine_light = fine_light;
    return scene::capture_surface(inputs, item);
}

fragment float4 tt_capture_ground(scene::Field item [[stage_in]],
                                  constant scene::Flight &uniforms [[buffer(0)]],
                                  device const uint *addresses [[buffer(4)]],
                                  depth2d<float> atlas [[texture(1)]],
                                  texture3d<float> irradiance [[texture(5)]],
                                  texture3d<float> bent [[texture(6)]],
                                  texture3d<float> fine_light [[texture(16)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.atlas = atlas;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.fine_light = fine_light;
    return scene::capture_ground(inputs, item);
}

fragment float4 tt_capture_background(scene::Background item [[stage_in]],
                                      constant scene::Flight &uniforms [[buffer(0)]],
                                      texturecube<float> dome [[texture(11)]]) {
    scene::Maps inputs{uniforms};
    inputs.dome = dome;
    return scene::capture_background(inputs, item);
}

vertex scene::Mip tt_reduce(uint vi [[vertex_id]], uint inst [[instance_id]]) {
    return scene::reduce(vi, inst);
}

kernel void tt_prefilter(uint3 gid [[thread_position_in_grid]],
                         constant scene::Flight &uniforms [[buffer(0)]],
                         texturecube_array<float> local_env [[texture(10)]],
                         texture2d_array<float, access::write> rough_env [[texture(29)]]) {
    scene::Maps inputs{uniforms};
    inputs.local_env = local_env;
    inputs.rough_env = rough_env;
    scene::prefilter(inputs, gid);
}

vertex float4 tt_cast_key(uint vi [[vertex_id]], uint inst [[instance_id]],
                          device const scene::Hull *data [[buffer(1)]],
                          constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::cast_key(inputs, scene::part(data[vi]), inst);
}

// Pass through the four coverage bits from the rasterizer. Implicit
// coverage can lose a neighbouring triangle's samples on thin bevels
// and propeller edges. The island camera exercises both on Apple M1.
struct AircraftPixel {
    float4 color [[color(0)]];
    uint coverage [[sample_mask]];
};

vertex scene::Surface tt_craft(uint vi [[vertex_id]], uint inst [[instance_id]],
                               device const scene::Hull *data [[buffer(1)]],
                               constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::craft(inputs, scene::part(data[vi]));
}

fragment AircraftPixel tt_shell(
    scene::Surface item [[stage_in]], uint coverage [[sample_mask]],
    constant scene::Flight &uniforms [[buffer(0)]], device const uint *addresses [[buffer(4)]],
    constant scene::ReflectionIndex *regions [[buffer(5)]], constant uint4 *shadow_cells [[buffer(6)]],
    depth2d<float> atlas [[texture(1)]], texture3d<float> airframes [[texture(3)]],
    texture3d<float> irradiance [[texture(5)]], texture3d<float> bent [[texture(6)]],
    texture2d_array<float> grain_maps [[texture(8)]], texturecube_array<float> local_env [[texture(10)]],
    texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]],
    depth2d<float> detail_shadow [[texture(19)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.regions = regions;
    inputs.shadow_cells = shadow_cells;
    inputs.atlas = atlas;
    inputs.airframes = airframes;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.grain_maps = grain_maps;
    inputs.local_env = local_env;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    inputs.detail_shadow = detail_shadow;
    return {scene::shell(inputs, item), coverage};
}

fragment AircraftPixel tt_finish(
    scene::Surface item [[stage_in]], uint coverage [[sample_mask]],
    constant scene::Flight &uniforms [[buffer(0)]], device const uint *addresses [[buffer(4)]],
    constant scene::ReflectionIndex *regions [[buffer(5)]], constant uint4 *shadow_cells [[buffer(6)]],
    depth2d<float> atlas [[texture(1)]], texture3d<float> airframes [[texture(3)]],
    texture3d<float> irradiance [[texture(5)]], texture3d<float> bent [[texture(6)]],
    texture2d_array<float> grain_maps [[texture(8)]], texturecube_array<float> local_env [[texture(10)]],
    texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]],
    depth2d<float> detail_shadow [[texture(19)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.regions = regions;
    inputs.shadow_cells = shadow_cells;
    inputs.atlas = atlas;
    inputs.airframes = airframes;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.grain_maps = grain_maps;
    inputs.local_env = local_env;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    inputs.detail_shadow = detail_shadow;
    return {scene::finish(inputs, item), coverage};
}

fragment float4 tt_showcase(scene::Surface item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                            depth2d<float> key_shadow [[texture(27)]]) {
    scene::Maps inputs{uniforms};
    inputs.key_shadow = key_shadow;
    return scene::showcase(inputs, item);
}

vertex float4 tt_cast_sun(uint vi [[vertex_id]], uint inst [[instance_id]],
                          device const scene::Hull *data [[buffer(1)]],
                          constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::cast_sun(inputs, scene::part(data[vi]));
}

vertex scene::Horizon tt_ridge(uint vi [[vertex_id]], uint inst [[instance_id]],
                               device const scene::Distance *data [[buffer(1)]],
                               constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::ridge(inputs, data[vi].p, data[vi].rgb, data[vi].canopy);
}

fragment float4 tt_peaks(scene::Horizon item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                         texture2d_array<float> grain_maps [[texture(8)]]) {
    scene::Maps inputs{uniforms};
    inputs.grain_maps = grain_maps;
    return scene::peaks(inputs, item);
}

fragment float4 tt_capture_peaks(scene::Horizon item [[stage_in]],
                                 constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::capture_peaks(inputs, item);
}

vertex scene::Field tt_relief(uint vi [[vertex_id]],
                              device const scene::Survey *data [[buffer(1)]],
                              constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::relief(inputs, scene::ground_point(data[vi]));
}

vertex float4 tt_hill_shadow(uint vi [[vertex_id]], uint inst [[instance_id]],
                             device const scene::Survey *data [[buffer(1)]],
                             constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::hill_shadow(inputs, scene::ground_point(data[vi]));
}

fragment float4 tt_soil(scene::Field item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                        device const uint *addresses [[buffer(4)]],
                        constant uint4 *shadow_cells [[buffer(6)]], depth2d<float> atlas [[texture(1)]],
                        texture3d<float> irradiance [[texture(5)]], texture3d<float> bent [[texture(6)]],
                        texture2d<float> ground_light [[texture(7)]],
                        texture2d_array<float> grain_maps [[texture(8)]],
                        texturecube<float> dome [[texture(11)]], depth2d<float> silhouette [[texture(13)]], depth2d<float> actors [[texture(18)]],
                        texture3d<float> air_volume [[texture(15)]],
                        texture3d<float> fine_light [[texture(16)]],
                        depth2d<float> detail_shadow [[texture(19)]],
                        texture2d_array<float> decal_map [[texture(20)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.shadow_cells = shadow_cells;
    inputs.atlas = atlas;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.ground_light = ground_light;
    inputs.grain_maps = grain_maps;
    inputs.dome = dome;
    inputs.silhouette = silhouette; inputs.actors = actors;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    inputs.detail_shadow = detail_shadow;
    inputs.decal_map = decal_map;
    return scene::soil(inputs, item);
}

fragment float4
tt_inside_pane(scene::Surface item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
               device const uint *addresses [[buffer(4)]],
               constant scene::ReflectionIndex *regions [[buffer(5)]], depth2d<float> atlas [[texture(1)]],
               texture3d<float> airframes [[texture(3)]], texture3d<float> irradiance [[texture(5)]],
               texture3d<float> bent [[texture(6)]], texture2d_array<float> grain_maps [[texture(8)]],
               texturecube_array<float> local_env [[texture(10)]], texturecube<float> dome [[texture(11)]],
               texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.regions = regions;
    inputs.atlas = atlas;
    inputs.airframes = airframes;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.grain_maps = grain_maps;
    inputs.local_env = local_env;
    inputs.dome = dome;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    return scene::inside_pane(inputs, item);
}

fragment float4
tt_outside_pane(scene::Surface item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                device const uint *addresses [[buffer(4)]],
                constant scene::ReflectionIndex *regions [[buffer(5)]], depth2d<float> atlas [[texture(1)]],
                texture3d<float> airframes [[texture(3)]], texture3d<float> irradiance [[texture(5)]],
                texture3d<float> bent [[texture(6)]], texture2d_array<float> grain_maps [[texture(8)]],
                texturecube_array<float> local_env [[texture(10)]], texturecube<float> dome [[texture(11)]],
                texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.regions = regions;
    inputs.atlas = atlas;
    inputs.airframes = airframes;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.grain_maps = grain_maps;
    inputs.local_env = local_env;
    inputs.dome = dome;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    return scene::outside_pane(inputs, item);
}

vertex scene::Frond
tt_branch(uint vi [[vertex_id]], uint inst [[instance_id]], device const scene::Vertex *data [[buffer(1)]],
          device const scene::Transform *objects [[buffer(2)]], device const uint *visible [[buffer(3)]],
          constant scene::Flight &uniforms [[buffer(0)]], device const uint *addresses [[buffer(4)]],
          texture3d<float> irradiance [[texture(5)]], texture3d<float> bent [[texture(6)]],
          texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    return scene::branch(inputs, scene::instance(data[vi], objects[visible[inst]]));
}

fragment float4 tt_foliage(scene::Frond item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                           depth2d<float> atlas [[texture(1)]], texture3d<float> irradiance [[texture(5)]],
                           texture3d<float> bent [[texture(6)]],
                           texture2d_array<float> grain_maps [[texture(8)]],
                           texture2d_array<float> decal_map [[texture(20)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.grain_maps = grain_maps;
    inputs.decal_map = decal_map;
    return scene::foliage(inputs, item);
}

vertex scene::Frond
tt_sprig(uint vi [[vertex_id]], uint inst [[instance_id]], device const scene::Vertex *data [[buffer(1)]],
         device const scene::Transform *objects [[buffer(2)]], device const uint *visible [[buffer(3)]],
         constant scene::Flight &uniforms [[buffer(0)]], device const uint *addresses [[buffer(4)]],
         texture3d<float> irradiance [[texture(5)]], texture3d<float> bent [[texture(6)]],
         texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    return scene::sprig(inputs, scene::instance(data[vi], objects[visible[inst]]));
}

fragment float4 tt_leaf(scene::Frond item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                        depth2d<float> atlas [[texture(1)]], texture3d<float> irradiance [[texture(5)]],
                        texture3d<float> bent [[texture(6)]],
                        texture2d_array<float> grain_maps [[texture(8)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    inputs.irradiance = irradiance;
    inputs.bent = bent;
    inputs.grain_maps = grain_maps;
    return scene::leaf(inputs, item);
}

vertex scene::Sward tt_meadow(uint vi [[vertex_id]], uint inst [[instance_id]],
                              device const scene::Bed *data [[buffer(1)]],
                              constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::meadow(inputs, scene::cluster(data[inst]), vi);
}

fragment float4 tt_grass(scene::Sward item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                         device const uint *addresses [[buffer(4)]], depth2d<float> atlas [[texture(1)]],
                         texture2d_array<float> grain_maps [[texture(8)]],
                         texture3d<float> air_volume [[texture(15)]],
                         texture3d<float> fine_light [[texture(16)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.atlas = atlas;
    inputs.grain_maps = grain_maps;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    return scene::grass(inputs, item);
}

vertex scene::Bead tt_eject(uint vi [[vertex_id]], uint inst [[instance_id]],
                            constant scene::Flight &uniforms [[buffer(0)]],
                            depth2d<float> atlas [[texture(1)]], texture2d<float> ground_light [[texture(7)]],
                            texturecube<float> dome [[texture(11)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    inputs.ground_light = ground_light;
    inputs.dome = dome;
    return scene::eject(inputs, vi, inst);
}

fragment float4 tt_spray(scene::Bead item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::spray(inputs, item);
}

vertex scene::Loft tt_drift(uint vi [[vertex_id]], uint inst [[instance_id]],
                            device const scene::Debris *data [[buffer(1)]],
                            constant scene::Flight &uniforms [[buffer(0)]],
                            depth2d<float> atlas [[texture(1)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    return scene::drift(inputs, data[inst], vi);
}

fragment float4 tt_airborne(scene::Loft item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
                            texture2d_array<float> grain_maps [[texture(8)]]) {
    scene::Maps inputs{uniforms};
    inputs.grain_maps = grain_maps;
    return scene::airborne(inputs, item);
}

vertex scene::Mirrored tt_mirror_model(uint vi [[vertex_id]], uint inst [[instance_id]],
                                       device const scene::Vertex *data [[buffer(1)]],
                                       device const scene::Transform *objects [[buffer(2)]],
                                       constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::mirror_model(inputs, scene::instance(data[vi], objects[inst]));
}

vertex scene::Mirrored tt_mirror_quay(uint vi [[vertex_id]], uint inst [[instance_id]],
                                      device const scene::Vertex *data [[buffer(1)]],
                                      device const scene::Transform *objects [[buffer(2)]],
                                      constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::mirror_quay(inputs, scene::instance(data[vi], objects[inst]));
}

vertex scene::Mirrored tt_mirror_airframe(uint vi [[vertex_id]], uint inst [[instance_id]],
                                          device const scene::Hull *data [[buffer(1)]],
                                          constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::mirror_airframe(inputs, scene::part(data[vi]), inst);
}

vertex scene::Mirrored tt_relief_mirror(uint vi [[vertex_id]], uint inst [[instance_id]],
                                        device const scene::Survey *data [[buffer(1)]],
                                        constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::relief_mirror(inputs, scene::ground_point(data[vi]));
}

fragment float4 tt_reflection_radiance(scene::Mirrored item [[stage_in]],
                                       constant scene::Flight &uniforms [[buffer(0)]],
                                       depth2d<float> atlas [[texture(1)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    return scene::reflection_radiance(inputs, item);
}

fragment float4 tt_dry_reflection(scene::Mirrored item [[stage_in]],
                                  constant scene::Flight &uniforms [[buffer(0)]],
                                  depth2d<float> atlas [[texture(1)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    return scene::dry_reflection(inputs, item);
}

fragment float4 tt_aircraft_light(scene::Mirrored item [[stage_in]],
                                  constant scene::Flight &uniforms [[buffer(0)]],
                                  depth2d<float> atlas [[texture(1)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    return scene::aircraft_light(inputs, item);
}

vertex scene::Swell tt_ocean(uint vi [[vertex_id]], uint inst [[instance_id]],
                             device const packed_float3 *sections [[buffer(1)]],
                             constant scene::Flight &uniforms [[buffer(0)]],
                             texture2d<float> ground_light [[texture(7)]]) {
    scene::Maps inputs{uniforms};
    inputs.ground_light = ground_light;
    return scene::ocean(inputs, vi, sections[inst]);
}

fragment float4 tt_sea_surface(
    scene::Swell item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
    device const uint *addresses [[buffer(4)]], constant scene::ReflectionIndex *regions [[buffer(5)]],
    constant uint4 *shadow_cells [[buffer(6)]], depth2d<float> atlas [[texture(1)]],
    texture2d<float> ground_light [[texture(7)]], texture2d_array<float> grain_maps [[texture(8)]],
    texturecube_array<float> local_env [[texture(10)]], texturecube<float> dome [[texture(11)]],
    texture2d<float> plane_light [[texture(12)]], depth2d<float> silhouette [[texture(13)]], depth2d<float> actors [[texture(18)]],
    texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]],
    depth2d<float> detail_shadow [[texture(19)]], texture2d_array<float> decal_map [[texture(20)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.regions = regions;
    inputs.shadow_cells = shadow_cells;
    inputs.atlas = atlas;
    inputs.ground_light = ground_light;
    inputs.grain_maps = grain_maps;
    inputs.local_env = local_env;
    inputs.dome = dome;
    inputs.plane_light = plane_light;
    inputs.silhouette = silhouette; inputs.actors = actors;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    inputs.detail_shadow = detail_shadow;
    inputs.decal_map = decal_map;
    return scene::sea_surface(inputs, item);
}

vertex scene::Breaker tt_runup(uint vi [[vertex_id]], uint inst [[instance_id]],
                               device const scene::Foreshore *data [[buffer(1)]],
                               constant scene::Flight &uniforms [[buffer(0)]],
                               texture2d<float> ground_light [[texture(7)]]) {
    scene::Maps inputs{uniforms};
    inputs.ground_light = ground_light;
    return scene::runup(inputs, vi, data[inst].a, data[inst].face_a, data[inst].b, data[inst].face_b);
}

fragment scene::Sheets tt_white_water(
    scene::Breaker item [[stage_in]], constant scene::Flight &uniforms [[buffer(0)]],
    device const uint *addresses [[buffer(4)]], constant scene::ReflectionIndex *regions [[buffer(5)]],
    constant uint4 *shadow_cells [[buffer(6)]], depth2d<float> atlas [[texture(1)]],
    texture2d<float> ground_light [[texture(7)]], texture2d_array<float> grain_maps [[texture(8)]],
    texturecube_array<float> local_env [[texture(10)]], texturecube<float> dome [[texture(11)]],
    texture2d<float> plane_light [[texture(12)]], depth2d<float> silhouette [[texture(13)]], depth2d<float> actors [[texture(18)]],
    texture3d<float> air_volume [[texture(15)]], texture3d<float> fine_light [[texture(16)]],
    depth2d<float> detail_shadow [[texture(19)]], texture2d_array<float> decal_map [[texture(20)]]) {
    scene::Maps inputs{uniforms};
    inputs.addresses = addresses;
    inputs.regions = regions;
    inputs.shadow_cells = shadow_cells;
    inputs.atlas = atlas;
    inputs.ground_light = ground_light;
    inputs.grain_maps = grain_maps;
    inputs.local_env = local_env;
    inputs.dome = dome;
    inputs.plane_light = plane_light;
    inputs.silhouette = silhouette; inputs.actors = actors;
    inputs.air_volume = air_volume;
    inputs.fine_light = fine_light;
    inputs.detail_shadow = detail_shadow;
    inputs.decal_map = decal_map;
    return scene::white_water(inputs, item);
}

kernel void tt_shaft_field(uint3 gid [[thread_position_in_grid]],
                           uint3 local [[thread_position_in_threadgroup]],
                           constant scene::Flight &uniforms [[buffer(0)]],
                           depth2d<float> atlas [[texture(1)]],
                           texture3d<float, access::write> integral [[texture(28)]]) {
    scene::Maps inputs{uniforms};
    inputs.atlas = atlas;
    inputs.integral = integral;
    threadgroup float4 sunlit[100];
    scene::shaft_field(inputs, gid, local.xy, sunlit);
}

// Cubemaps are static. Draw directly from the immutable packed arrays and
// leave the camera's visibility streams untouched.
vertex scene::Surface tt_probe_model(uint vi [[vertex_id]], uint inst [[instance_id]],
                                     device const scene::Vertex *data [[buffer(1)]],
                                     device const scene::Transform *objects [[buffer(2)]],
                                     constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::mesh(inputs, scene::instance(data[vi], objects[inst]));
}

vertex scene::Field tt_probe_land(uint vi [[vertex_id]], device const scene::Survey *data [[buffer(1)]],
                                  constant scene::Flight &uniforms [[buffer(0)]]) {
    scene::Maps inputs{uniforms};
    return scene::relief(inputs, scene::ground_point(data[vi]));
}
