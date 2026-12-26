// Rays through the scene of vegas_rays.rs (UNOFFICIAL port of Vegas Shaders' RtHit.glsl,
// RtAlpha.glsl, RtTextures.glsl and RtLampLight.glsl): what one meets, what that looks like, and
// what light reaches it. Group 2 of a pass that traces. Places are the world's less
// `rays.origin`, whose middle the scene is seen from.

enable wgpu_ray_query;

struct Rays {
    // The scene's middle in the world, w how many lamps there are.
    origin: vec4<f32>,
    // The way to the sun or the moon, w 1 while it lights; its light on a white surface.
    sun: vec4<f32>,
    sun_light: vec4<f32>,
    // The light from round about where the engine has no cube of it; w how bright that is (0: none).
    ambient: vec4<f32>,
    // x a pixel's angle, y the frame's number, z 1 indoors, w which lamp is your flashlight, from
    // 1 (0: none).
    how: vec4<f32>,
    // How the engine's cube of the light round about is turned.
    turn: vec4<f32>,
}

struct Lamp {
    at: vec4<f32>,
    light: vec4<f32>,
    way: vec4<f32>,
    // x its own number while it is near (0: its shadow is not traced), y how large it is, z where it
    // stands in the engine's list (below 0: nowhere).
    who: vec4<f32>,
}

struct Thing {
    first: u32,
    flags: u32,
    picture: u32,
    cut_picture: u32,
    colour: vec4<f32>,
    glow: vec4<f32>,
    uv: vec4<f32>,
    shift: vec2<f32>,
    glow_picture: u32,
    shine: u32,
    land: vec4<u32>,
}

@group(2) @binding(0) var scene: acceleration_structure;
@group(2) @binding(1) var<storage, read> things: array<Thing>;
@group(2) @binding(2) var<storage, read> triangles: array<u32>;
@group(2) @binding(3) var pictures: texture_2d_array<f32>;
@group(2) @binding(4) var cuts: texture_2d_array<f32>;
@group(2) @binding(5) var tiled: sampler;
@group(2) @binding(6) var<uniform> rays: Rays;
@group(2) @binding(7) var<storage, read> lamps: array<Lamp>;
@group(2) @binding(8) var around: texture_cube<f32>;

const WORDS: u32 = 9u;
const NONE: u32 = 0xffffu;
const CUT: u32 = 1u;
const LAND: u32 = 2u;
const UNLIT: u32 = 4u;
const TINTS: u32 = 16u;
const LEAF: u32 = 32u;
// What rays may meet: all; all but posters and stains; all but those and the lamps' own models.
const ALL: u32 = 0xffu;
const SHADES: u32 = 0xbfu;
const SHADES_LAMPS: u32 = 0xb7u;

struct Hit {
    // How far along the ray; below 0: nothing.
    t: f32,
    thing: u32,
    triangle: u32,
    at: vec2<f32>,
    // Whether it is the back of the triangle.
    behind: bool,
    turn: mat4x3<f32>,
    back: mat4x3<f32>,
}

fn shares(at: vec2<f32>) -> vec3<f32> {
    return vec3(1.0 - at.x - at.y, at.x, at.y);
}

// The picture's place there, by the triangle's corners and the thing's own shift of it.
fn picture_at(thing: u32, triangle: u32, at: vec2<f32>) -> vec2<f32> {
    let w = (things[thing].first + triangle) * WORDS;
    let b = shares(at);
    let uv = unpack2x16float(triangles[w]) * b.x + unpack2x16float(triangles[w + 1u]) * b.y + unpack2x16float(triangles[w + 2u]) * b.z;
    let m = things[thing].uv;
    return m.xy * uv.x + m.zw * uv.y + things[thing].shift;
}

// Whether a ray stops there: always, but for a cut-out's holes.
fn stops(thing: u32, triangle: u32, at: vec2<f32>) -> bool {
    if (things[thing].flags & CUT) == 0u || things[thing].cut_picture == NONE {
        return true;
    }
    return textureSampleLevel(cuts, tiled, picture_at(thing, triangle, at), things[thing].cut_picture, 0.0).r >= things[thing].colour.w;
}

// What a ray meets first; `whole`: cut-outs as if they had no holes.
fn meet_first(start: vec3<f32>, way: vec3<f32>, near: f32, far: f32, which: u32, whole: bool) -> Hit {
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(select(RAY_FLAG_NONE, RAY_FLAG_FORCE_OPAQUE, whole), which, near, far, start, way));
    var n = 0u;
    while rayQueryProceed(&q) {
        let c = rayQueryGetCandidateIntersection(&q);
        if c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && stops(c.instance_custom_data, c.primitive_index, c.barycentrics) {
            rayQueryConfirmIntersection(&q);
        }
        n += 1u;
        if n > 256u {
            rayQueryTerminate(&q);
            break;
        }
    }
    let h = rayQueryGetCommittedIntersection(&q);
    var out: Hit;
    out.t = -1.0;
    if h.kind != RAY_QUERY_INTERSECTION_NONE {
        out.t = h.t;
        out.thing = h.instance_custom_data;
        out.triangle = h.primitive_index;
        out.at = h.barycentrics;
        out.behind = !h.front_face;
        out.turn = h.object_to_world;
        out.back = h.world_to_object;
    }
    return out;
}

fn meet(start: vec3<f32>, way: vec3<f32>, near: f32, far: f32, which: u32) -> Hit {
    return meet_first(start, way, near, far, which, false);
}

fn meet_whole(start: vec3<f32>, way: vec3<f32>, near: f32, far: f32, which: u32) -> Hit {
    return meet_first(start, way, near, far, which, true);
}

// Whether nothing stands between.
fn clear_way(start: vec3<f32>, way: vec3<f32>, near: f32, far: f32, which: u32) -> bool {
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, which, near, far, start, way));
    var n = 0u;
    while rayQueryProceed(&q) {
        let c = rayQueryGetCandidateIntersection(&q);
        if c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && stops(c.instance_custom_data, c.primitive_index, c.barycentrics) {
            rayQueryConfirmIntersection(&q);
        }
        n += 1u;
        if n > 256u {
            rayQueryTerminate(&q);
            break;
        }
    }
    return rayQueryGetCommittedIntersection(&q).kind == RAY_QUERY_INTERSECTION_NONE;
}

// How much light comes through (0 or 1; between, through leaves that let `leaves` of it by), and
// how far off what stops it is (0: nothing), the nearest of it where asked.
struct Blocked {
    seen: f32,
    t: f32,
}

fn blocked(start: vec3<f32>, way: vec3<f32>, near: f32, far: f32, which: u32, nearest: bool, leaves: f32) -> Blocked {
    var q: ray_query;
    rayQueryInitialize(&q, scene, RayDesc(select(RAY_FLAG_TERMINATE_ON_FIRST_HIT, RAY_FLAG_NONE, nearest), which, near, far, start, way));
    var n = 0u;
    var seen = 1.0;
    var leaf = 0.0;
    while rayQueryProceed(&q) {
        let c = rayQueryGetCandidateIntersection(&q);
        if c.kind == RAY_QUERY_INTERSECTION_TRIANGLE && stops(c.instance_custom_data, c.primitive_index, c.barycentrics) {
            if leaves > 0.0 && (things[c.instance_custom_data].flags & LEAF) != 0u {
                seen *= leaves;
                leaf = select(min(leaf, c.t), c.t, leaf <= 0.0);
            } else {
                rayQueryConfirmIntersection(&q);
            }
        }
        n += 1u;
        if n > 256u {
            rayQueryTerminate(&q);
            break;
        }
    }
    let h = rayQueryGetCommittedIntersection(&q);
    if h.kind != RAY_QUERY_INTERSECTION_NONE {
        return Blocked(0.0, h.t);
    }
    return Blocked(seen, leaf);
}

fn from_oct(v: u32) -> vec3<f32> {
    let e = unpack2x16snorm(v);
    var n = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if n.z < 0.0 {
        n = vec3((1.0 - abs(e.yx)) * select(vec2(-1.0), vec2(1.0), e >= vec2(0.0)), n.z);
    }
    return n;
}

// What a ray met, as it is lit: where, which way it faces (the triangle, and with its corners'
// smoothing), its colour, its own glow.
struct Met {
    at: vec3<f32>,
    flat_n: vec3<f32>,
    n: vec3<f32>,
    colour: vec3<f32>,
    glow: vec3<f32>,
    rough: f32,
    metal: f32,
    land: bool,
}

// A picture's colour, `span` of the picture wide.
fn tile(layer: u32, uv: vec2<f32>, span: f32) -> vec3<f32> {
    let size = f32(textureDimensions(pictures).x);
    return textureSampleLevel(pictures, tiled, uv, layer, log2(max(span * size, 1.0e-6))).rgb;
}

// `wide`: how wide the ray is where it ends.
fn look(h: Hit, start: vec3<f32>, way: vec3<f32>, wide: f32) -> Met {
    var out: Met;
    let thing = things[h.thing];
    let w = (thing.first + h.triangle) * WORDS;
    out.at = start + way * h.t;
    let turn = mat3x3(h.turn[0], h.turn[1], h.turn[2]);
    // (A mirrored or stretched thing's normals turn by the inverse's other way round.)
    let back = transpose(mat3x3(h.back[0], h.back[1], h.back[2]));
    var n = normalize(back * from_oct(triangles[w + 6u]));
    n = select(n, -n, dot(n, way) > 0.0);
    out.flat_n = n;
    let b = shares(h.at);
    var s = back * (from_oct(triangles[w + 3u]) * b.x + from_oct(triangles[w + 4u]) * b.y + from_oct(triangles[w + 5u]) * b.z);
    s = select(n, normalize(s), dot(s, s) > 1.0e-10);
    s = select(s, -s, dot(s, n) < 0.0);
    let turned = dot(s, -way);
    out.n = select(s, normalize(s - way * (0.02 - turned)), turned < 0.02);
    let scale = pow(max(abs(determinant(turn)), 1.0e-20), 1.0 / 3.0);
    let across = wide / max(dot(n, -way), 0.2);
    var colour = thing.colour.rgb * unpack4x8unorm(triangles[w + 7u]).rgb;
    out.land = (thing.flags & LAND) != 0u;
    if out.land {
        let repeat = bitcast<f32>(thing.land.w);
        let uv = (h.back * vec4(out.at, 1.0)).xy / repeat;
        let span = across / (repeat * scale);
        var ground = vec3(0.4);
        if thing.picture != NONE {
            ground = tile(thing.picture, uv, span);
        }
        for (var k = 0u; k < 6u; k += 1u) {
            let much = dot(vec3<f32>(vec3((triangles[w] >> (5u * k)) & 31u, (triangles[w + 1u] >> (5u * k)) & 31u, (triangles[w + 2u] >> (5u * k)) & 31u)), b) / 31.0;
            let layer = (thing.land[k / 2u] >> (16u * (k % 2u))) & 0xffffu;
            if much > 0.004 && layer != NONE {
                ground = mix(ground, tile(layer, uv, span), much);
            }
        }
        colour *= ground;
    } else {
        let uv = picture_at(h.thing, h.triangle, h.at);
        let m = thing.uv;
        let span = across * bitcast<f32>(triangles[w + 8u]) * sqrt(abs(m.x * m.w - m.y * m.z)) / scale;
        if thing.picture != NONE {
            colour *= tile(thing.picture, uv, span);
        }
        var glow = thing.glow.rgb;
        if thing.glow_picture != NONE {
            glow *= tile(thing.glow_picture, uv, span);
        }
        out.glow = glow;
    }
    out.rough = unpack4x8unorm(thing.shine).x;
    out.metal = unpack4x8unorm(thing.shine).y;
    let tints = (thing.flags & TINTS) != 0u;
    if tints {
        out.glow *= colour;
    }
    if (thing.flags & UNLIT) != 0u {
        if !tints || all(thing.glow.rgb <= vec3(0.0)) {
            out.glow = colour;
        }
        colour = vec3(0.0);
    }
    out.colour = min(colour, vec3(1.0));
    return out;
}

// How much of a lamp's light there is at a place, for a white surface that faces it (the engine's
// own falloff, lights/display_shader.rs `PHYSICAL_ATTENUATION`).
fn lamp_at(lamp: Lamp, at: vec3<f32>) -> vec3<f32> {
    let d = lamp.at.xyz - at;
    let u = dot(d, d) / max(lamp.at.w * lamp.at.w, 1.0e-6);
    if u >= 1.0 {
        return vec3(0.0);
    }
    var much = (1.0 - u * u) * (1.0 - u * u) * 0.22 / (u + 0.09);
    if lamp.light.w > 0.0 {
        let cone = saturate(dot(lamp.way.xyz, normalize(-d)) * lamp.light.w + lamp.way.w);
        much *= cone * cone;
    }
    return lamp.light.rgb * much;
}

fn brightness(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// The way to a lamp from a place just off a surface is clear; the lamp's own bulb and shade, and
// what it hangs at within `spare` units of it, do not count.
fn lamp_seen(lamp: Lamp, start: vec3<f32>, spare: f32) -> bool {
    let d = lamp.at.xyz - start;
    let far = length(d);
    return clear_way(start, d / max(far, 1.0e-3), 0.5, max(far - spare, 0.6), SHADES_LAMPS);
}

// The light from round about on a white surface that faces `n`, as the engine's own shading has it.
fn round_about(n: vec3<f32>) -> vec3<f32> {
    if rays.ambient.w <= 0.0 {
        return rays.ambient.rgb;
    }
    let q = rays.turn;
    var way = n + 2.0 * cross(q.xyz, cross(q.xyz, n) + q.w * n);
    way.z = -way.z;
    return max(textureSampleLevel(around, tiled, way, 0.0).rgb * rays.ambient.w, vec3(0.0));
}

// What lights a place that a ray met (`RtShadeHit`): the light from round about, `round` from
// the light grid, the sun and the lamps; the sun by a ray of its own, and so the lamp that lights
// it most where `lamp_ray`, but never your own flashlight.
fn light_on(m: Met, round: vec3<f32>, sun_ray: bool, most_lamps: u32, lamp_ray: bool, torch: bool) -> vec3<f32> {
    var light = round_about(m.n) + round;
    let off = m.at + m.flat_n * 1.0;
    let sun = dot(m.n, rays.sun.xyz) * rays.sun.w;
    if sun > 0.0 && (!sun_ray || clear_way(off, rays.sun.xyz, 0.5, 30000.0, SHADES)) {
        light += rays.sun_light.rgb * sun;
    }
    var best = -1;
    var best_light = vec3(0.0);
    for (var i = 0u; i < min(u32(rays.origin.w), most_lamps); i += 1u) {
        let lamp = lamps[i];
        let own = i + 1u == u32(rays.how.w);
        if own && !torch {
            continue;
        }
        let c = lamp_at(lamp, m.at) * max(dot(m.n, normalize(lamp.at.xyz - m.at)), 0.0);
        if lamp_ray && !own && brightness(c) > brightness(best_light) {
            light += best_light;
            best = i32(i);
            best_light = c;
        } else {
            light += c;
        }
    }
    if best >= 0 && lamp_seen(lamps[best], off, 24.0) {
        light += best_light;
    }
    return light;
}
