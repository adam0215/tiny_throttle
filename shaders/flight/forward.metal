namespace scene {
inline float projected_visibility(thread const Maps &maps, float3 p);
inline float grid(float2 p, float2 aa, float spacing, float width);
inline float4 output_light(float3 hdr);
inline float2 field_uv(thread const Maps &maps, float2 p);
inline float field_weight(float2 uv);
inline float direct_shadow(thread const Maps &maps, float3 p, float3 n);
inline float floor_shadow(thread const Maps &maps, float3 p, float2 uv);
inline float4 inspect_surface(thread const Maps &maps, float3 p, float3 base, float3 n, float rough,
                              float3 gi, float sun, bool far);
inline float3 field_span(thread const Maps &maps);
inline float field_height(thread const Maps &maps);
inline float3 bounce(thread const Maps &maps, float3 p, float3 n);
inline float3 diffuse_volume(thread const Maps &maps, float3 p, float3 n, bool canopy);
inline uint chart_descriptor(thread const Maps &maps, Surface s, uint face);
inline float3 chart_coordinates(thread const Maps &maps, uint desc, float2 local);
inline float2 face_uv(float3 local, uint axis);
inline float3 static_bounce(thread const Maps &maps, Surface s, float3 face_n, float3 n);
inline float3 surface_bounce(thread const Maps &maps, Surface s, float3 face_n, float3 n, bool deck);
inline float lamp_output(thread const Maps &maps, float3 p);
inline float3 electric(thread const Maps &maps, float3 p);
inline float3 radiance(thread const Maps &maps, float3 p, float3 r, float rough);
inline float4 in_flight(thread const Maps &maps, Surface s, bool blended);
inline float3 linear_rgb(float3 c);
inline float3 pigment(float3 c);
inline float3 fresnel(float c, float3 f0);
inline float2 water_load(float2 response, float dose, float hollow);
inline float surface_roughness(float rough, float film);
inline float3 shade(thread const Maps &maps, float3 p, float3 n, float3 v, float3 base, float rough,
                    float metalness, float coat, float brush, float3 indirect, float sun);
inline float3 shade_layer(thread const Maps &maps, float3 p, float3 n, float3 v, float3 base, float rough,
                          float metalness, float coat, float brush, float3 indirect, float sun, float access,
                          bool reflect_frame, float water = 0.);
inline float beads(thread const Maps &maps, float3 v);
inline float4 horizon_light(thread const Maps &maps, Horizon i);
inline float3 soil_tint(float3 tint, float silt);
inline float4 room_light(thread const Maps &maps, float3 p, float3 n, float3 bounce_light);
inline float3 garden_exposure(thread const Maps &maps, float3 p);
inline float casement(float3 p, float3 r, float rough);
inline float4 interior(thread const Maps &maps, Surface s, float3 face, uint id, bool deck);
inline float penumbra_visibility(thread const Maps &maps, float2 uv, float z, float softness, float3 n);
inline float detail_lod(float2 x, float2 y);
inline float4 microstructure(thread const Maps &maps, uint layer, float2 st, float2 x, float2 y);
inline float micro_weight(float span);
inline float4 pores(thread const Maps &maps, float2 uv, float2 x, float2 y);
inline float2 solid_field(thread const Maps &maps, float3 p);
inline float2 cut_slope(float depth, float2 x, float2 y);
inline float2 log_frame(float3 local, float3 size, float seed);
inline float2 traffic_uv(thread const Maps &maps, float2 q);
inline float4 traffic(thread const Maps &maps, float2 p, float4 neutral);
inline float downwash(thread const Maps &maps, float3 p);
inline Sampled outcrop(thread const Maps &maps, Sampled a, float3 p, float3 n, float2 field,
                       float3 px, float3 py, float span, thread float3 *gradient);
inline float handling(thread const Maps &maps, float2 uv, float2 x, float2 y, float seed);
inline float edge_distance(float3 rim);
inline float4 crystals(thread const Maps &maps, float2 uv, float2 x, float2 y);
inline float weather_noise(thread const Maps &maps, float2 p);
inline float4 ground_detail(float4 t);
inline Sampled sample_scan(thread const Maps &maps, uint k, float2 st, float2 dx, float2 dy);
inline Sampled planed_scan(thread const Maps &maps, uint k, float2 st, float2 x, float2 y);
inline Sampled mix_scan(Sampled a, Sampled b, float w);
inline ReliefFrame relief_frame(float3 n, float2 du, float2 dv, float3 p, float3 q);
inline float3 from_slope(float3 n, ReliefFrame f, float2 slope);
inline float relief_area(thread const Maps &maps, float2 dx, float2 dy, float det);
inline float3 foot_light(thread const Maps &maps, float3 p, float3 n);
inline float pixel_span(float3 dx, float3 dy);
inline float4 regional(thread const Maps &maps, Surface s, float3 face, uint id, bool edit, bool sample_mode,
                       uint exposure);
inline float2 breeze(thread const Maps &maps, float2 p);
inline float3 rotor_jet(thread const Maps &maps, float3 p);
inline float2x3 linen(thread const Maps &maps, float3 p, float3 along, float3 across, float2 st);
inline float mean_level(thread const Maps &maps);
inline float3 bed_at(thread const Maps &maps, float2 p);
inline float4 reflected_color(thread const Maps &maps, Mirrored i);
inline float3 planar_light(thread const Maps &maps, float3 p, float3 r, bool quay, float path);
inline float3 reflected_web(thread const Maps &maps, float3 p, float3 n, float3 dx, float3 dy, float d);
inline float2 film_at(thread const Maps &maps, float3 p, float wick, float grain);
inline float wash(thread const Maps &maps, float2 p, float t, float4 field, float2 drift, float3 f);
inline float3 water_path_light(thread const Maps &maps, float3 color, float3 ray, float d);
inline float3 below_horizon(thread const Maps &maps, float3 ray);
inline float4 air_at(thread const Maps &maps, float2 uv, float d);
inline float4 floor_decal(thread const Maps &maps, float2 p, float2 dx, float2 dy);
inline float2x4 wave_sum(thread const Maps &maps, WaveSite site);
inline float3 height_sum(thread const Maps &maps, TideSite site);
} // namespace scene
