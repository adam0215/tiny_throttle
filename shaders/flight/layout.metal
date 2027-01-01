#include <metal_stdlib>
using namespace metal;

namespace scene {

template <typename T> inline T choose(T a, T b, bool condition) {
    return condition ? b : a;
}
inline float2 choose(float2 a, float2 b, bool2 mask) {
    return select(a, b, mask);
}
inline float3 choose(float3 a, float3 b, bool3 mask) {
    return select(a, b, mask);
}
inline float4 choose(float4 a, float4 b, bool4 mask) {
    return select(a, b, mask);
}
inline float4 unpack4x8unorm(uint x) {
    return float4(as_type<uchar4>(x)) * (1.0f / 255);
}

constexpr sampler linear_filter(coord::normalized, filter::linear, mip_filter::linear,
                                address::clamp_to_edge);
constexpr sampler filtering(coord::normalized, filter::linear, compare_func::less_equal,
                            address::clamp_to_edge);
constexpr sampler detail_filter(coord::normalized, filter::linear, mip_filter::linear, max_anisotropy(4),
                                address::repeat);
constexpr sampler longitude(coord::normalized, filter::linear, mip_filter::linear, max_anisotropy(4),
                            s_address::repeat, t_address::clamp_to_edge);

struct Mooring {
    float4 pivot;
    float4 tilt;
};
struct Flight {
    float4x4 vp;
    float4x4 rays;
    float4x4 body;
    float4x4 light;
    float4 shadow_scale;
    float4 receiver;
    float4 splash[4];
    float4 rebound[2];
    float4 eye_showcase;
    float4 sun;
    float4 phase;
    float4 rpm;
    float4 prop;
    float4 mirror;
    float4 key;
    float4 air;
    uint4 switches;
    float4 finish;
    float4 material;
    uint4 selected;
    float4 probes[6];
    float4 palette[26];
    float4 lamps[2];
    float4 effects;
    float4 location;
    float4 water;
    float4 scatter;
    float4 dust;
    float4 volume;
    float4 atmosphere;
    float4 skylight[4];
    float4 wind;
    float4 ambient;
    float4 solar;
    float4 wake;
    float4 immersion;
    float4 discs[4];
    Mooring moorings[32];
    float4 lattice[97];
    float4 traces[3];
};
struct Instance {
    float3 p;
    float3 normal;
    float4 x;
    float4 y;
    float4 z;
    float4 color;
    float4 bevel;
    uint id;
    uint stock;
};
struct Surface {
    float4 clip [[position]];
    float3 point;
    float3 normal;
    float4 color;
    float3 local;
    float3 size [[flat]];
    uint id [[flat]];
    float3 ambient;
    uint stock [[flat]];
};
struct Background {
    float4 clip [[position]];
    float3 ray;
};
struct Mip {
    float4 clip [[position]];
    float2 uv;
    uint layer [[flat]];
};
struct CaptureBox {
    float4 eye;
    float4 half_size;
};
struct ReflectionIndex {
    CaptureBox probes[12];
    uint4 masks[768];
};
struct CraftVertex {
    float3 position;
    float3 normal;
    float4 swatch;
    float3 rotor;
};
struct AircraftCoating {
    float3 n;
    float3 v;
    float3 base;
    float kind;
    float soft;
    bool metalness;
    float opacity;
    bool swatch;
};
struct Horizon {
    float4 clip [[position]];
    float3 point;
    float3 radiance;
    float2 canopy;
};
struct GroundVertex {
    float3 position;
    float4 normal_silt;
    float4 tint;
};
struct Field {
    float4 clip [[position]];
    float3 point;
    float4 normal_silt;
    float4 tint;
    float cover;
    float4 tracks;
};
struct Fastener {
    float head;
    float oxide;
    float2 slope;
};
struct Sampled {
    float3 tint;
    float ao;
    float2 slope;
    float rough;
    float height;
};
struct ReliefFrame {
    float3 u;
    float3 v;
};
struct Frond {
    float4 clip [[position]];
    float3 point;
    float3 normal;
    float4 tint;
    float2 uv;
    uint layer [[flat]];
    uint coarse [[flat]];
    float4 ambient;
    float4 air;
};
struct Planting {
    float3 bed;
    float4 height;
    float4 tint;
    uint2 bits;
};
struct Sward {
    float4 clip [[position]];
    float3 world;
    float2 uv;
    float4 colour;
    uint layer [[flat]];
};
struct Bead {
    float4 clip [[position]];
    float2 st;
    float4 ink;
    uint sheet [[flat]];
};
struct Debris {
    float4 center;
    float4 tint;
    float4 motion;
};
struct Loft {
    float4 clip [[position]];
    float2 st;
    float4 ink;
    float4 motion [[flat]];
};
struct Mirrored {
    float4 clip [[position]];
    float3 point;
    float3 tint;
    float3 normal;
    float above;
    float emission;
};
struct Swell {
    float4 clip [[position]];
    float3 point;
    float2 slope;
    float energy;
    float4 gain;
    float4 flow;
};
struct GravityWave {
    float2 direction;
    float k;
    float omega;
    float amplitude;
    float delay;
    bool echo;
};
struct WaveSite {
    float2 q;
    float t;
    float4 shape;
    float shift;
    float2 dx;
    float2 dy;
    float3x2 grad;
    float2x2 jacobian;
};
struct TideSite {
    float2 q;
    float shift;
    float echo;
    float time;
};
struct Breaker {
    float4 clip [[position]];
    float3 point;
    float2 slope;
    float energy;
    float4 gain;
    float4 flow;
    float4 lip;
    float2 stretch;
    float2 edge;
};
struct Sheets {
    float4 color [[color(0)]];
    uint mask [[sample_mask]];
};
// Each stage declares only the bindings reachable by its entry point.
// Metal lowers the handles to direct texture arguments. No argument buffer.
struct Maps {
    constant Flight &flight;
    depth2d<float> atlas;
    texture3d<float> airframes;
    texture3d<float> irradiance;
    texture3d<float> bent;
    texture2d<float> ground_light;
    texture2d_array<float> grain_maps;
    texturecube_array<float> local_env;
    texturecube<float> dome;
    texture2d<float> plane_light;
    depth2d<float> silhouette;
    depth2d<float> actors;
    texture2d<float> floor_sun;
    texture3d<float> air_volume;
    texture3d<float> fine_light;
    texture2d<float> charts;
    depth2d<float> detail_shadow;
    texture2d_array<float> decal_map;
    texture2d<float> panorama;
    depth2d<float> key_shadow;
    texture3d<float, access::write> integral;
    texture2d_array<float, access::write> rough_env;
    device const uint *addresses;
    constant ReflectionIndex *regions;
    constant uint4 *shadow_cells;
};

// Static geometry is packed in metres, except the airframe in millimetres.
struct Vertex {
    packed_float3 p, normal;
    packed_float4 bevel;
};
struct Transform {
    float4 x, y, z;
    ushort4 paint;
    uint id, stock;
};
struct Hull {
    packed_float3 p, n;
    packed_float4 paint;
    packed_float3 rotor;
};
struct Survey {
    packed_float3 p;
    packed_short4 normal;
    uchar4 tint;
};
struct Bed {
    packed_float3 p;
    packed_float4 height;
    uchar4 tint;
    uint2 bits;
};
struct Distance {
    packed_float3 p, rgb;
    packed_float2 canopy;
};
struct Foreshore {
    float4 a, face_a, b, face_b;
};

inline Instance instance(Vertex v, Transform m) {
    return {float3(v.p), float3(v.normal), m.x, m.y, m.z, float4(m.paint) / 65535.0f, float4(v.bevel),
            m.id,        m.stock};
}
inline GroundVertex ground_point(Survey v) {
    return {float3(v.p), max(float4(v.normal) / 32767.0f, -1.0f), float4(v.tint) / 255.0f};
}
inline CraftVertex part(Hull v) {
    return {float3(v.p), float3(v.n), float4(v.paint), float3(v.rotor)};
}
inline Planting cluster(Bed b) {
    return {float3(b.p), float4(b.height), float4(b.tint) / 255.0f, b.bits};
}
static_assert(sizeof(Vertex) == 40, "Check Vertex stride");
static_assert(sizeof(Transform) == 64, "Check Transform stride");
static_assert(sizeof(Hull) == 52, "Check Hull stride");
static_assert(sizeof(Survey) == 24, "Check Survey stride");
static_assert(sizeof(Bed) == 40, "Check Bed stride");
static_assert(sizeof(Distance) == 32, "Check Distance stride");
static_assert(sizeof(Debris) == 48, "Check Debris stride");
static_assert(sizeof(Foreshore) == 64, "Check Foreshore stride");
static_assert(sizeof(Flight) == 4064, "Check Flight stride");
constant auto REDUCED = 0x40000000u;
constant auto RUNWAY_SPAN = float2(32., 9.);
constant auto RUNWAY_ORIGIN = float2(0., -4.5);
constant auto FURNITURE_Y = 4.05;
constant auto RANGE_Y = 7.49;
constant auto SINK_X = 8.23;
constant auto QUAY_STEP = 31.5;
constant auto EARTH = 6371.;
constant auto BETA_R = float3(0.005802, 0.013558, 0.0331);
constant auto BETA_M = float3(0.003996);
constant auto KEY = float3(0.49, -0.5, 0.76);
constant auto COURSE = 0.96;
constant auto RIM_M = 10. * COURSE / 256.;
constant auto SCANS = array<float4, 15>{float4(0.39, 0.31, 0.24, 0.56),  float4(0.65, 0.57, 0.47, 0.61),
                                        float4(0.69, 0.57, 0.37, 0.64),  float4(0.36, 0.36, 0.35, 0.35),
                                        float4(0.54, 0.45, 0.35, 0.17),  float4(0.60, 0.52, 0.37, 0.92),
                                        float4(0.68, 0.57, 0.45, 0.42),  float4(0.61, 0.51, 0.37, 0.48),
                                        float4(0.42, 0.35, 0.22, 0.52),  float4(0.495, 0.488, 0.481, 0.15625),
                                        float4(0.48, 0.44, 0.36, 0.23),  float4(0.59, 0.55, 0.39, 0.65),
                                        float4(0.632, 0.494, 0.343, 1.), float4(0.834, 0.805, 0.786, 0.52),
                                        float4(0.570, 0.671, 0.805, 2.4)};
constant auto RELIEF_M =
    array<float, 12>{0.016, 0.036, 0.0045, 0.014, 0.065, 0.022, 0.053, 0.018, 0.032, 0.016, 0.013, 0.026};
constant auto DRY = 0u;
constant auto CAUSTICS = 1u;
constant auto SHORE = 2u;
constant auto DECK = 3u;
constant auto HUSK = 1u;
constant auto RUSH = 2u;
constant auto PEBBLE_VERTICES = 13u;
constant auto STALK_BASE = PEBBLE_VERTICES + 32u * 4u;
constant auto REED_BASE = STALK_BASE + 32u * 64u;
constant auto SECTION = array<float4, 14>{
    float4(-0.117, 0.56, 0., 0.11),   float4(-0.016, 0.81, 0.009, 0.29), float4(0.004, 0.946, 0.045, 0.76),
    float4(0.027, 1., 0.124, 1.),     float4(0.065, 0.95, 0.154, 0.93),  float4(0.083, 0.79, 0.142, 0.88),
    float4(0.093, 0.64, 0.079, 0.68), float4(0.156, 0.45, 0.021, 0.54),  float4(0.228, 0.35, 0., 0.46),
    float4(0.365, 0.25, 0., 0.32),    float4(0.512, 0.168, 0., 0.23),    float4(0.657, 0.084, 0., 0.14),
    float4(0.81, 0.018, 0., 0.05),    float4(1., -0.085, 0., 0.)};

constant float4 YARD_MAP = float4(2.625, 4, 21, -140) / 1026;
constant float4 FARM_MAP = float4(3, 4, -36, 0) / 1026;

} // namespace scene
