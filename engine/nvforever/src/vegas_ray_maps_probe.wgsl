// Whether the card reads a micromap as vegas_ray_maps.wgsl writes it (UNOFFICIAL port of Vegas Shaders'
// RtOmmProbe.comp; vegas_ray_maps.rs): rays straight down on triangles whose states are known, before
// any thing of the game has one.
enable wgpu_ray_query;

struct Probe {
    level: u32,
    count: u32,
    looks: u32,
    seed: u32,
}

@group(0) @binding(0) var<uniform> probe: Probe;
@group(0) @binding(1) var scene: acceleration_structure;
// The corners, nine numbers a triangle.
@group(0) @binding(2) var<storage, read> places: array<f32>;
@group(0) @binding(3) var<storage, read> states: array<u32>;
// How many rays were asked; how many met the solid otherwise than they should, the open, the unknown.
@group(0) @binding(4) var<storage, read_write> out: array<atomic<u32>, 4>;

@compute @workgroup_size(64)
fn ask(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= probe.looks {
        return;
    }
    var s = id.x * 9781u + probe.seed * 6271u + 17u;
    let first = turn(&s);
    let t = min(u32(first * f32(probe.count)), probe.count - 1u);
    var at = vec2(turn(&s), turn(&s));
    if at.x + at.y > 1.0 {
        at = 1.0 - at;
    }
    // Not on an edge, where the neighbour may be met.
    let n = f32(1u << probe.level);
    let off = abs(fract(vec3(at.x, at.y, at.x + at.y) * n + 0.5) - 0.5);
    if min(off.x, min(off.y, off.z)) < 0.03 {
        return;
    }
    let k = 9u * t;
    let a = vec3(places[k], places[k + 1u], places[k + 2u]);
    let b = vec3(places[k + 3u], places[k + 4u], places[k + 5u]);
    let c = vec3(places[k + 6u], places[k + 7u], places[k + 8u]);
    let place = a * (1.0 - at.x - at.y) + b * at.x + c * at.y;
    let bit = t * bits_each(probe.level) + 2u * number(at, probe.level);
    let state = (states[bit >> 5u] >> (bit & 31u)) & 3u;
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(RAY_FLAG_NONE, 0xffu, 0.0, 20.0, place + vec3(0.0, 0.0, 10.0), vec3(0.0, 0.0, -1.0)));
    var asked = false;
    for (var i = 0u; i < 16u; i += 1u) {
        if !rayQueryProceed(&q) {
            break;
        }
        // (Left alone: only counted.)
        asked = true;
    }
    let met = rayQueryGetCommittedIntersection(&q).kind != RAY_QUERY_INTERSECTION_NONE;
    atomicAdd(&out[0], 1u);
    if state == 1u && (!met || asked) {
        atomicAdd(&out[1], 1u);
    }
    if state == 0u && (met || asked) {
        atomicAdd(&out[2], 1u);
    }
    if state == 3u && (met || !asked) {
        atomicAdd(&out[3], 1u);
    }
}

fn turn(s: ptr<function, u32>) -> f32 {
    *s = *s * 747796405u + 2891336453u;
    let w = ((*s >> ((*s >> 28u) + 4u)) ^ *s) * 277803737u;
    return f32(((w >> 22u) ^ w) >> 8u) / 16777216.0;
}

// Which small triangle a place on a triangle lies in, along Vulkan's own curve (the specification of
// VK_EXT_opacity_micromap, "BarycentricsToSpaceFillingCurveIndex").
fn number(at: vec2<f32>, level: u32) -> u32 {
    let u = clamp(at, vec2(0.0), vec2(1.0));
    let n = 1u << level;
    let f = u * f32(n);
    var i = vec2<u32>(f);
    let part = f - vec2<f32>(i);
    i = min(i, vec2(n - 1u));
    let both = i.x + i.y;
    if both >= n {
        i.x -= both - n + 1u;
    }
    var w = ~(i.x + i.y);
    if part.x + part.y >= 1.0 && both < n - 1u {
        w -= 1u;
    }
    var b0 = ~(i.x ^ w) & (n - 1u);
    let t = (i.x ^ i.y) & b0;
    var g = t;
    g ^= g >> 1u;
    g ^= g >> 2u;
    g ^= g >> 4u;
    g ^= g >> 8u;
    let b1 = ((g ^ i.x) & ~b0) | t;
    return spread(b0) | (spread(b1) << 1u);
}

fn spread(v: u32) -> u32 {
    var b = (v | (v << 8u)) & 0x00ff00ffu;
    b = (b | (b << 4u)) & 0x0f0f0f0fu;
    b = (b | (b << 2u)) & 0x33333333u;
    return (b | (b << 1u)) & 0x55555555u;
}

// The bits a triangle's states take: a whole byte for one alone.
fn bits_each(level: u32) -> u32 {
    return max(2u << (2u * level), 8u);
}
