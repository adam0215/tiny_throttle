// The same bindings serve every material-specialized entry point.
#define MATERIAL_PASS(NAME) fragment float4 tt_##NAME(scene::Surface item [[stage_in]], \
        constant scene::Flight &uniforms [[buffer(0)]], \
        device const uint * addresses [[buffer(4)]], \
        constant scene::ReflectionIndex * regions [[buffer(5)]], \
        constant uint4 * shadow_cells [[buffer(6)]], \
        depth2d<float> atlas [[texture(1)]], \
        texture3d<float> airframes [[texture(3)]], \
        texture3d<float> irradiance [[texture(5)]], \
        texture3d<float> bent [[texture(6)]], \
        texture2d<float> ground_light [[texture(7)]], \
        texture2d_array<float> grain_maps [[texture(8)]], \
        texturecube_array<float> local_env [[texture(10)]], \
        texturecube<float> dome [[texture(11)]], \
        texture2d<float> plane_light [[texture(12)]], \
        depth2d<float> silhouette [[texture(13)]], \
        depth2d<float> actors [[texture(18)]], \
        texture2d<float> floor_sun [[texture(14)]], \
        texture3d<float> air_volume [[texture(15)]], \
        texture3d<float> fine_light [[texture(16)]], \
        texture2d<float> charts [[texture(17)]], \
        depth2d<float> detail_shadow [[texture(19)]], \
        texture2d_array<float> decal_map [[texture(20)]]) { \
        scene::Maps inputs{uniforms}; \
        inputs.addresses = addresses; \
        inputs.regions = regions; \
        inputs.shadow_cells = shadow_cells; \
        inputs.atlas = atlas; \
        inputs.airframes = airframes; \
        inputs.irradiance = irradiance; \
        inputs.bent = bent; \
        inputs.ground_light = ground_light; \
        inputs.grain_maps = grain_maps; \
        inputs.local_env = local_env; \
        inputs.dome = dome; \
        inputs.plane_light = plane_light; \
        inputs.silhouette = silhouette; \
        inputs.actors = actors; \
        inputs.floor_sun = floor_sun; \
        inputs.air_volume = air_volume; \
        inputs.fine_light = fine_light; \
        inputs.charts = charts; \
        inputs.detail_shadow = detail_shadow; \
        inputs.decal_map = decal_map; \
        return scene::NAME(inputs,item); \
        } 

// Blood supplies the entry points for the selected scene.
