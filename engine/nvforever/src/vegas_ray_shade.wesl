// The sun's and the lamps' shadows by rays (UNOFFICIAL port of Vegas Shaders'
// `[Shaders.ShadowsExteriors.RT]` and `[Shaders.ShadowsInteriors.RT]`: RtSunShadow.comp,
// RtLampTrace.comp, RtLampTraceMany.comp, RtShadowDenoise*.comp; vegas_ray_shade.rs), before the
// world is drawn, from its depth. SEND: for each pixel a ray to a point of the sun's disc, one to a
// point of each of its strongest lamps and one to one of the others. CLEAN: over frames. WIDEN: over
// what is round it, as wide as each shadow's own soft edge, and into the form the engine's light
// loops read (vegas_ray_shadows.wesl).

import nvf_assets::vegas_values as vv;
import nvforever::vegas_light::{val, place, from_eye, eye_at, depth_of, l, globals, FAR, PI};
import nvforever::vegas_rays::{rays, lamps, Lamp};
@if(SEND) import nvforever::vegas_rays::{lamp_at, brightness, blocked, SHADES, SHADES_LAMPS};
@if(SEND) enable wgpu_ray_query;

// What a pixel keeps. a: how much of each of its lamps is seen; b: how wide their soft edges are
// there, in the world (0: no edge known); c: the sun's two, x and y, z how far the surface is, w over
// how many frames the sun's; d: the lamps' own numbers and one, and from bit 10 over how many frames.
@if(!SEND) @group(1) @binding(0) var t_a: texture_2d<f32>;
@if(!SEND) @group(1) @binding(1) var t_b: texture_2d<f32>;
@if(!SEND) @group(1) @binding(2) var t_c: texture_2d<f32>;
@if(!SEND) @group(1) @binding(3) var t_d: texture_2d<u32>;
@if(!SEND) @group(1) @binding(4) var h_a: texture_2d<f32>;
@if(!SEND) @group(1) @binding(5) var h_b: texture_2d<f32>;
@if(!SEND) @group(1) @binding(6) var h_c: texture_2d<f32>;
@if(!SEND) @group(1) @binding(7) var h_d: texture_2d<u32>;

@if(!WIDEN) @group(3) @binding(0) var out_a: texture_storage_2d<rgba16float, write>;
@if(!WIDEN) @group(3) @binding(1) var out_b: texture_storage_2d<rgba16float, write>;
@if(!WIDEN) @group(3) @binding(2) var out_c: texture_storage_2d<rgba16float, write>;
@if(!WIDEN) @group(3) @binding(3) var out_d: texture_storage_2d<rgba16uint, write>;
@if(WIDEN) @group(3) @binding(0) var out_lamps: texture_storage_2d<rgba32float, write>;
@if(WIDEN) @group(3) @binding(1) var out_sun: texture_storage_2d<rg32float, write>;

struct Shade {
    // The world's pixels: the main pass's size; how many of them one of this pass's is wide; how
    // many frames there were since the last (0: nothing is kept).
    size: vec2<f32>,
    wide: f32,
    kept: f32,
    // The sun: how wide its disc is (the tangent of half), 1 traced; the lamps: how many a pixel, 1
    // for one ray to the others.
    sun: vec2<f32>,
    lamps: vec2<f32>,
    // How far off a surface a ray to a lamp starts and how short of the lamp it stops; 1: the
    // lamps' own models stop none.
    off: vec2<f32>,
    short: f32,
    skip: f32,
}
@group(3) @binding(4) var<uniform> how: Shade;

const LAMPS: u32 = 64u;
const REST: u32 = 1023u;

fn here_of(px: vec2<i32>) -> vec2<i32> {
    // The world's pixel in the middle of one here.
    return vec2<i32>((vec2<f32>(px) + 0.5) * how.wide);
}

fn place_px(px: vec2<i32>) -> vec3<f32> {
    return place((vec2<f32>(px) + 0.5) / how.size, depth_of(clamp(px, vec2(0), vec2<i32>(how.size) - 1)));
}

// The way the surface there faces, in the eye's space, from the nearer neighbour each way.
fn faces(px: vec2<i32>, p: vec3<f32>) -> vec3<f32> {
    let r = place_px(px + vec2(1, 0)) - p;
    let left = p - place_px(px - vec2(1, 0));
    let up = place_px(px - vec2(0, 1)) - p;
    let down = p - place_px(px + vec2(0, 1));
    // (At the picture's rim the one inside it.)
    let last = vec2<i32>(how.size) - 1;
    let x = select(left, r, px.x < last.x && (px.x == 0 || abs(r.z) < abs(left.z)));
    let y = select(down, up, px.y > 0 && (px.y == last.y || abs(up.z) < abs(down.z)));
    let across = cross(x, y);
    let long = length(across);
    if !(long > 1.0e-12) {
        return -normalize(p);
    }
    let n = across / long;
    return select(n, -n, dot(n, p) > 0.0);
}

fn chance(px: vec2<i32>, k: f32) -> vec2<f32> {
    let at = vec2<f32>(px) + 0.5;
    let f = l.proj.w % 256.0;
    return vec2(
        fract(52.9829189 * fract(0.06711056 * at.x + 0.00583715 * at.y) + 0.7548777 * f + 0.41421356 * k),
        fract(52.9829189 * fract(0.06711056 * (at.y + 37.0) + 0.00583715 * (at.x + 113.0)) + 0.5698403 * f + 0.73205081 * k),
    );
}

@if(SEND) var<workgroup> reach_low: array<atomic<i32>, 3>;
@if(SEND) var<workgroup> reach_high: array<atomic<i32>, 3>;
@if(SEND) var<workgroup> near_lamps: array<u32, LAMPS>;
@if(SEND) var<workgroup> near_count: atomic<u32>;

// What a march over the depth toward a light meets close by (`rtContactShadow`): what the screen
// has and the scene lacks.
@if(SEND) fn touches(p: vec3<f32>, n: vec3<f32>, way: vec3<f32>, long: f32, far: f32, start: f32) -> bool {
    let pixel = 2.0 * p.z / (l.proj.y * how.size.y);
    let reach = min(min(long * pixel, 64.0), far);
    let thick = 4.0 + 0.004 * p.z;
    for (var i = 0; i < 8; i += 1) {
        let q = p + n * (0.5 + 0.0015 * p.z) + way * reach * (f32(i) + start) / 8.0;
        if q.z <= l.proj.z {
            return false;
        }
        let uv = vec2(q.x * l.proj.x, -q.y * l.proj.y) / q.z * 0.5 + 0.5;
        if any(uv < vec2(0.0)) || any(uv >= vec2(1.0)) {
            return false;
        }
        let behind = q.z - depth_of(vec2<i32>(uv * how.size));
        if behind > 0.3 + 0.001 * p.z && behind < thick {
            return true;
        }
    }
    return false;
}

@if(SEND) @compute @workgroup_size(8, 8)
fn shade_pass(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) me: u32) {
    let size = textureDimensions(out_a);
    let px = vec2<i32>(id.xy);
    let world_px = here_of(px);
    let p = place_px(world_px);
    let there = all(id.xy < size) && p.z < FAR;
    let to = from_eye(p);
    let at = eye_at() + to - rays.origin.xyz;
    // The lamps that reach this block of pixels.
    let many = min(u32(rays.origin.w), LAMPS * 4u);
    if there {
        for (var k = 0; k < 3; k += 1) {
            atomicMin(&reach_low[k], i32(floor(at[k])) - 1000000);
            atomicMax(&reach_high[k], i32(ceil(at[k])) + 1000000);
        }
    }
    workgroupBarrier();
    let low = vec3(f32(atomicLoad(&reach_low[0])), f32(atomicLoad(&reach_low[1])), f32(atomicLoad(&reach_low[2]))) + 1000000.0;
    let high = vec3(f32(atomicLoad(&reach_high[0])), f32(atomicLoad(&reach_high[1])), f32(atomicLoad(&reach_high[2]))) - 1000000.0;
    if how.lamps.x > 0.5 {
        for (var i = me; i < many; i += 64u) {
            let lamp = lamps[i];
            let apart = max(max(low - lamp.at.xyz, lamp.at.xyz - high), vec3(0.0));
            if lamp.who.x > 0.0 && dot(apart, apart) < lamp.at.w * lamp.at.w {
                let k = atomicAdd(&near_count, 1u);
                if k < LAMPS {
                    near_lamps[k] = i;
                }
            }
        }
    }
    workgroupBarrier();
    if any(id.xy >= size) {
        return;
    }
    var a = vec4(1.0);
    var b = vec4(0.0);
    var c = vec4(-1.0, 0.0, p.z, 1.0);
    var d = vec4(0u);
    if there {
        let n_eye = faces(world_px, p);
        let n = normalize(from_eye(n_eye));
        let foot = p.z / (l.proj.y * how.size.y);
        // The sun.
        let far = val(vv::RAY_SUN_FAR);
        if how.sun.y > 0.5 && rays.sun.w > 0.5 && p.z < far {
            let facing = dot(n, rays.sun.xyz);
            c.x = 0.0;
            if facing > 0.0 {
                let slope = min(1.0 / max(facing, 0.05), 4.0);
                let start = at + n * (val(vv::RAY_SUN_OFF) + val(vv::RAY_SUN_OFF_FAR) * p.z + foot * slope) + rays.sun.xyz * (val(vv::RAY_SUN_START) * slope);
                let t1 = normalize(cross(rays.sun.xyz, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), abs(rays.sun.z) < 0.9)));
                let t2 = cross(rays.sun.xyz, t1);
                let u = chance(px, 0.0);
                let way = normalize(rays.sun.xyz + (t1 * cos(2.0 * PI * u.y) + t2 * sin(2.0 * PI * u.y)) * sqrt(u.x) * how.sun.x);
                let got = blocked(start, way, 0.0, val(vv::RAY_SUN_LONG), SHADES, (val(vv::RAY_SUN_NEAREST) > 0.5), val(vv::RAY_SUN_LEAVES));
                c.x = got.seen;
                if got.t > 0.0 {
                    c.y = max(got.t * how.sun.x, 1.0e-3);
                }
                if c.x > 0.0 && val(vv::RAY_SUN_TOUCH) > 0.0 {
                    let way_eye = vec3(dot(rays.sun.xyz, l.right.xyz), dot(rays.sun.xyz, l.up.xyz), -dot(rays.sun.xyz, l.back.xyz));
                    if touches(p, n_eye, way_eye, val(vv::RAY_SUN_TOUCH_LONG), 64.0, u.x) {
                        c.x *= 1.0 - val(vv::RAY_SUN_TOUCH);
                        c.y = 1.0e-3;
                    }
                }
            }
        }
        // The lamps: the strongest here, each by a ray of its own, and one of the others.
        let found = min(atomicLoad(&near_count), LAMPS);
        let own = u32(how.lamps.x);
        var top = array<u32, 3>(REST, REST, REST);
        var top_light = vec3(0.0);
        var all_light = 0.0;
        for (var k = 0u; k < found; k += 1u) {
            let i = near_lamps[k];
            let way = lamps[i].at.xyz - at;
            let light = brightness(lamp_at(lamps[i], at)) * saturate(dot(n, normalize(way)) + 0.1);
            all_light += light;
            var j = 0u;
            while j < own && light <= top_light[j] {
                j += 1u;
            }
            if j < own {
                for (var m = own - 1u; m > j; m -= 1u) {
                    top[m] = top[m - 1u];
                    top_light[m] = top_light[m - 1u];
                }
                top[j] = i;
                top_light[j] = light;
            }
        }
        // One of the others, as likely as it is bright here.
        var other = REST;
        let rest = all_light - top_light.x - top_light.y - top_light.z;
        if how.lamps.y > 0.5 && rest > 1.0e-4 {
            var pick = chance(px, 9.0).x * rest;
            for (var k = 0u; k < found; k += 1u) {
                let i = near_lamps[k];
                if i == top[0] || i == top[1] || i == top[2] {
                    continue;
                }
                pick -= brightness(lamp_at(lamps[i], at)) * saturate(dot(n, normalize(lamps[i].at.xyz - at)) + 0.1);
                other = i;
                if pick <= 0.0 {
                    break;
                }
            }
        }
        let start = at + n * (how.off.x + how.off.y * p.z + foot);
        for (var k = 0u; k < 4u; k += 1u) {
            var i = other;
            if k < 3u {
                i = top[k];
                if k >= own || top_light[k] <= 1.0e-4 {
                    i = REST;
                }
            }
            if i == REST {
                continue;
            }
            let lamp = lamps[i];
            d[k] = select(u32(lamp.who.x), REST, k == 3u);
            let straight = lamp.at.xyz - start;
            if dot(straight, n) <= 0.0 {
                a[k] = 0.0;
                continue;
            }
            let u = chance(px, f32(k) + 1.0);
            let ahead = normalize(straight);
            let t1 = normalize(cross(ahead, select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(ahead.y) > 0.9)));
            let t2 = cross(ahead, t1);
            let way = straight + (t1 * cos(2.0 * PI * u.y) + t2 * sin(2.0 * PI * u.y)) * sqrt(u.x) * lamp.who.y;
            let long = length(way);
            let got = blocked(start, way / long, 0.0, max(long - how.short, 0.6), select(SHADES, SHADES_LAMPS, how.skip > 0.5), false, 0.0);
            a[k] = got.seen;
            if got.t > 0.0 {
                b[k] = max(lamp.who.y * got.t / max(long - got.t, 1.0), 1.0e-3);
            }
            if a[k] > 0.0 && val(vv::RAY_LAMP_TOUCH) > 0.0 && k < 3u {
                let way_eye = vec3(dot(ahead, l.right.xyz), dot(ahead, l.up.xyz), -dot(ahead, l.back.xyz));
                if touches(p, n_eye, way_eye, val(vv::RAY_LAMP_TOUCH_LONG), long * 0.5, u.x) {
                    a[k] *= 1.0 - val(vv::RAY_LAMP_TOUCH);
                    b[k] = 1.0e-3;
                }
            }
        }
    }
    textureStore(out_a, id.xy, a);
    textureStore(out_b, id.xy, b);
    textureStore(out_c, id.xy, c);
    textureStore(out_d, id.xy, d | (vec4(1u << 10u) * vec4<u32>(d > vec4(0u))));
}

// A lamp's place among a pixel's four: 4 for none.
fn find(d: vec4<u32>, who: u32) -> u32 {
    for (var k = 0u; k < 4u; k += 1u) {
        if (d[k] & 1023u) == who {
            return k;
        }
    }
    return 4u;
}

@if(CLEAN) @compute @workgroup_size(8, 8)
fn shade_pass(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(textureDimensions(out_a));
    let px = vec2<i32>(id.xy);
    if any(px >= size) {
        return;
    }
    var a = textureLoad(t_a, px, 0);
    var b = textureLoad(t_b, px, 0);
    var c = textureLoad(t_c, px, 0);
    var d = textureLoad(t_d, px, 0);
    let p = place_px(here_of(px));
    if c.z < FAR * 0.0001 && how.kept > 0.5 {
        let was = l.before * vec4(from_eye(p), 1.0);
        let at = (was.xy / max(was.w, 1.0e-3) * vec2(0.5, -0.5) + 0.5) * vec2<f32>(size);
        let q = vec2<i32>(floor(at));
        if was.w > 0.0 && all(q >= vec2(0)) && all(q < size) {
            let old_c = textureLoad(h_c, q, 0);
            if abs(old_c.z - was.w) < 0.03 * was.w + 2.0 {
                let pace = clamp(1.0 / (60.0 * max(globals.delta_time, 1.0e-3)), 0.25, 4.0);
                let old_a = textureLoad(h_a, q, 0);
                let old_b = textureLoad(h_b, q, 0);
                let old_d = textureLoad(h_d, q, 0);
                // What is seen round here now: old answers far from it are let go.
                var sum_sun = vec2(0.0);
                var n_sun = 0.0;
                var sum = vec4(0.0);
                var n = vec4(0.0);
                for (var y = -2; y <= 2; y += 1) {
                    for (var x = -2; x <= 2; x += 1) {
                        let r = clamp(px + vec2(x, y), vec2(0), size - 1);
                        let c_r = textureLoad(t_c, r, 0);
                        if abs(c_r.z - c.z) > 0.03 * c.z + 2.0 {
                            continue;
                        }
                        if c_r.x >= 0.0 {
                            sum_sun += vec2(c_r.x, c_r.x * c_r.x);
                            n_sun += 1.0;
                        }
                        let a_r = textureLoad(t_a, r, 0);
                        let d_r = textureLoad(t_d, r, 0);
                        for (var k = 0u; k < 4u; k += 1u) {
                            if (d[k] & 1023u) == 0u {
                                continue;
                            }
                            let j = find(d_r, d[k] & 1023u);
                            if j < 4u {
                                sum[k] += a_r[j];
                                n[k] += 1.0;
                            }
                        }
                    }
                }
                if c.x >= 0.0 && old_c.x >= 0.0 {
                    let mean = sum_sun.x / max(n_sun, 1.0);
                    let spread = sqrt(max(sum_sun.y / max(n_sun, 1.0) - mean * mean, 0.0)) + 0.5 / max(sqrt(n_sun), 1.0);
                    let held = clamp(old_c.x, mean - spread, mean + spread);
                    let frames = min(old_c.w * (1.0 - saturate(abs(held - old_c.x) * 4.0)), max(val(vv::RAY_SUN_KEEP) * pace, 1.0));
                    c.x = mix(held, c.x, 1.0 / (frames + 1.0));
                    c.y = select(select(old_c.y, c.y, old_c.y <= 0.0), mix(old_c.y, c.y, max(1.0 / (frames + 1.0), 0.1)), c.y > 0.0 && old_c.y > 0.0);
                    c.w = frames + 1.0;
                }
                for (var k = 0u; k < 4u; k += 1u) {
                    let who = d[k] & 1023u;
                    let j = select(4u, find(old_d, who), who > 0u);
                    if j == 4u {
                        continue;
                    }
                    let mean = sum[k] / max(n[k], 1.0);
                    let spread = sqrt(max(mean - mean * mean, 0.0)) + 0.5 / max(sqrt(n[k]), 1.0);
                    let held = clamp(old_a[j], mean - spread, mean + spread);
                    let most = max(select(val(vv::RAY_LAMP_KEEP), val(vv::RAY_LAMP_KEEP_REST), k == 3u) * pace, 1.0);
                    let frames = min(f32(old_d[j] >> 10u) * (1.0 - saturate(abs(held - old_a[j]) * 4.0)), min(most, 62.0));
                    a[k] = mix(held, a[k], 1.0 / (frames + 1.0));
                    b[k] = select(max(old_b[j], b[k]), mix(old_b[j], b[k], max(1.0 / (frames + 1.0), 0.1)), b[k] > 0.0 && old_b[j] > 0.0);
                    d[k] = who | (u32(frames + 1.0) << 10u);
                }
            }
        }
    }
    textureStore(out_a, px, a);
    textureStore(out_b, px, b);
    textureStore(out_c, px, c);
    textureStore(out_d, px, d);
}

@if(WIDEN) @compute @workgroup_size(8, 8)
fn shade_pass(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<i32>(textureDimensions(out_lamps));
    let px = vec2<i32>(id.xy);
    if any(px >= size) {
        return;
    }
    var a = textureLoad(t_a, px, 0);
    let b = textureLoad(t_b, px, 0);
    let c = textureLoad(t_c, px, 0);
    let d = textureLoad(t_d, px, 0);
    let who = d & vec4(1023u);
    var sun = c.x;
    if c.z < FAR * 0.0001 {
        let p = place_px(here_of(px));
        let n = faces(here_of(px), p);
        let pixel = 2.0 * p.z / (l.proj.y * f32(size.y));
        let most = vec2(val(vv::RAY_SUN_BLUR), val(vv::RAY_LAMP_BLUR)) / how.wide * select(0.0, 1.0, how.kept >= 0.0);
        // How wide the soft edges round here are: a pixel in the light knows of none itself.
        var soft_sun = c.y;
        var soft = b;
        for (var i = 0; i < 8; i += 1) {
            let turn = f32(i) * 2.39996323 + chance(px, 3.0).x * 2.0 * PI;
            let q = px + vec2<i32>(round(vec2(cos(turn), sin(turn)) * max(most.x, most.y) * sqrt((f32(i) + 0.5) / 8.0)));
            if any(q < vec2(0)) || any(q >= size) {
                continue;
            }
            let c_q = textureLoad(t_c, q, 0);
            if abs(c_q.z - c.z) > 0.05 * c.z + 4.0 {
                continue;
            }
            let apart = length(vec2<f32>(q - px)) * pixel;
            // (Only an edge that reaches here.)
            soft_sun = max(soft_sun, select(0.0, c_q.y, c_q.y > apart));
            let b_q = textureLoad(t_b, q, 0);
            let d_q = textureLoad(t_d, q, 0);
            for (var k = 0u; k < 4u; k += 1u) {
                let j = select(4u, find(d_q, who[k]), who[k] > 0u);
                if j < 4u && b_q[j] > apart {
                    soft[k] = max(soft[k], b_q[j]);
                }
            }
        }
        // (Settled over frames, an edge needs less.)
        let ends_sun = min(soft_sun / pixel, most.x) * mix(1.0, 0.4, saturate(c.w / 32.0));
        let ends = min(soft / pixel, vec4(most.y)) * mix(vec4(1.0), vec4(0.4), saturate(vec4<f32>(d >> vec4(10u)) / 32.0));
        let far = max(ends_sun, max(max(ends.x, ends.y), max(ends.z, ends.w)));
        if far >= 0.75 {
            var sum = a;
            var weights = vec4(1.0);
            var sum_sun = max(sun, 0.0);
            var weight_sun = 1.0;
            let start = chance(px, 5.0).y * 2.0 * PI;
            for (var i = 0; i < 16; i += 1) {
                let r = far * sqrt((f32(i) + 0.5) / 16.0);
                let turn = f32(i) * 2.39996323 + start;
                let q = px + vec2<i32>(round(vec2(cos(turn), sin(turn)) * r));
                if any(q < vec2(0)) || any(q >= size) {
                    continue;
                }
                let c_q = textureLoad(t_c, q, 0);
                let away = abs(dot(n, place((vec2<f32>(q) + 0.5) / vec2<f32>(size), c_q.z) - p));
                let w = saturate(1.0 - away / (0.004 * p.z + 1.0));
                if w <= 0.0 {
                    continue;
                }
                if r <= ends_sun && c_q.x >= 0.0 {
                    sum_sun += c_q.x * w;
                    weight_sun += w;
                }
                let a_q = textureLoad(t_a, q, 0);
                let d_q = textureLoad(t_d, q, 0);
                for (var k = 0u; k < 4u; k += 1u) {
                    if who[k] == 0u || r > ends[k] {
                        continue;
                    }
                    let j = find(d_q, who[k]);
                    if j < 4u {
                        sum[k] += a_q[j] * w;
                        weights[k] += w;
                    }
                }
            }
            a = sum / weights;
            sun = select(sun, sum_sun / weight_sun, sun >= 0.0);
        }
    }
    // Each lamp by its number in the engine's list this frame.
    var out = vec4(0.0);
    for (var k = 0u; k < 4u; k += 1u) {
        if who[k] == 0u {
            continue;
        }
        let share = clamp(a[k], 0.0, 0.999);
        if who[k] == REST {
            out[k] = 60000.0 + min(share, 0.99);
            continue;
        }
        for (var i = 0u; i < u32(rays.origin.w); i += 1u) {
            if u32(lamps[i].who.x) == who[k] {
                if lamps[i].who.z >= 0.0 {
                    out[k] = lamps[i].who.z + 1.0 + share;
                }
                break;
            }
        }
    }
    textureStore(out_lamps, px, out);
    textureStore(out_sun, px, vec4(select(c.z, 0.0, c.z >= FAR * 0.0001), sun, 0.0, 0.0));
}
