// Vegas Shaders' ambient occlusion, bounce light and light in the air over what is on screen (UNOFFICIAL port of
// AmbientOcclusionEstimate.frag `GTAOValue`, BounceLightGather.frag and their combines;
// vegas_light.rs, docs/design/vegas-shaders.md), on the picture's linear light before the bloom
// and the tone mapping. One entry for three passes: GATHER at half size (rgb the light that
// bounces here, a how open a place is), BLUR along one way and then the other, and APPLY. The
// light in the air goes the same way (VolumetricLightMarch.frag, `CompositeAir`): SHAFTS (r the
// air the sun lights, g all of it), BLUR twice, and SHAFTS with APPLY; so do the reflections,
// MIRROR (Reflections.glsl, ReflectionsTrace.frag, ReflectionsComposite.frag), by the surfaces'
// own normals and roughness where the engine keeps them (nvf_assets surface_buffer.wesl). KEEP
// after the smoothing holds on to some of last frame's (AmbientLightAccumulate.frag and the
// others' alike). The light grid (vegas_grid.wesl) gives the reflections what lies off the screen.
// `val` gives the menu's values (nvf_assets vegas_values.rs).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::globals::Globals;
import nvf_assets::first_person_depth::FIRST_PERSON_DEPTH_SHARE;
import nvf_assets::sky_from::sky_from;
import nvf_assets::vegas_values as vv;
@if(MIRROR && !KEEP && !BLUR) import nvf_assets::surface_buffer::{nvf_surface_decode_normal, nvf_surface_mark, nvf_surface_bounce, nvf_surface_weight, MARK_NONE, KIND_FOLIAGE, KIND_NONE};
@if(MIRROR && !KEEP && !BLUR) import nvforever::vegas_grid::{Grid, along};
@if(SHAFTS && !APPLY && !KEEP && !BLUR) import bevy_pbr::render::mesh_view_types::{Lights, DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT};

@if(GRID) import nvforever::vegas_grid::{Grid, DIMS, LAMPS, across, atlas_cell, basis, cell_uv, light_at, lobe};

struct Light {
    // x, y: the projection's scales; z: the near plane; w: the frame's number.
    proj: vec4<f32>,
    // Linear light from round about, for bounce that would come from off the screen, w how much
    // of it.
    ambient: vec4<f32>,
    // The occlusion: its reach (0: off), how dark, how light it stays at the least, the
    // brightness it spares.
    shade: vec4<f32>,
    // The bounce: how much (0: off), its reach, how far it is seen; w: 1 for Ambient Light's own
    // darkening (a power) in place of the occlusion's (a share).
    bounce: vec4<f32>,
    // The light in the air: how much it adds, how much shaded air dims, the air's thickness per
    // unit, how far it is worked out.
    air: vec4<f32>,
    // The light's way, w how it gathers round it; its colour, w its share now.
    sun: vec4<f32>,
    sun_light: vec4<f32>,
    // The eye's right, up and back, w the eye.
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // The clouds' shade: the light's way, w how much it darkens.
    clouds: vec4<f32>,
    // The sky as wet ground mirrors it: overhead, and at the horizon.
    sky_top: vec4<f32>,
    sky_low: vec4<f32>,
    // How far apart the smoothing's samples lie (1: a pixel): x the surfaces' light's, y the
    // reflections', z the air's; w how deep a gap it smooths across.
    blur: vec4<f32>,
    // How much of last frame's stays: x the surfaces' light, y the reflections, z the air; 0
    // while there is none.
    kept: vec4<f32>,
    // From a place relative to the eye to last frame's picture.
    before: mat4x4<f32>,
    // The older occlusion's bias, its kind (0 older, 1 by angles, 2 Ambient Light's), w 1 where
    // the shade spares direct light.
    how: vec4<f32>,
    // The way to the sun or the moon, w its light's brightness.
    day: vec4<f32>,
    // The wide look of the light in the air: x how the dust thins upward, y the glow's share,
    // z its g, w the clouds' shade in it.
    wide: vec4<f32>,
    // The rays of the reflections: reach, steps, seen up to, thickness.
    rays: vec4<f32>,
    // x: 1 for every surface, 0 for wet ground alone; y how much wet ground reflects, z up to
    // what roughness, w over what share of the picture's edge it fades.
    pools: vec4<f32>,
    // The surroundings: x their light's strength, y the cube's levels, z 1 with one; w 1 with the
    // surfaces' normals and roughness.
    cube: vec4<f32>,
    cube_turn: vec4<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var gathered: texture_2d<f32>;
@if(MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var<uniform> globals: Globals;
@group(0) @binding(5) var<uniform> l: Light;

@if(SHAFTS && !APPLY && !KEEP && !BLUR) @group(1) @binding(0) var<uniform> lights: Lights;
@if(SHAFTS && !APPLY && !KEEP && !BLUR) @group(1) @binding(1) var shadow_maps: texture_depth_2d_array;
@if(SHAFTS && !APPLY && !KEEP && !BLUR) @group(1) @binding(2) var shadow_sampler: sampler_comparison;
@if(SHAFTS && !APPLY && !KEEP && !BLUR) @group(1) @binding(3) var cloud_shade: texture_2d<f32>;

@if(MIRROR && !KEEP && !BLUR) @group(1) @binding(0) var surface_0: texture_2d<f32>;
@if(MIRROR && !KEEP && !BLUR) @group(1) @binding(1) var surface_1: texture_2d<f32>;
@if(MIRROR && !KEEP && !BLUR) @group(1) @binding(2) var cube: texture_cube<f32>;
@if(MIRROR && !KEEP && !BLUR) @group(1) @binding(3) var grid_light: texture_2d<f32>;
@if(MIRROR && !KEEP && !BLUR) @group(1) @binding(4) var grid_colour: texture_2d<f32>;
@if(MIRROR && !KEEP && !BLUR) @group(1) @binding(5) var<uniform> grid: Grid;

@if(CLOUDS) @group(1) @binding(0) var shade: texture_2d<f32>;

const PI: f32 = 3.14159265;
// The occlusion fades out between these (game units), as the fog takes over.
const OPEN_FROM: f32 = 2000.0;
const OPEN_BY: f32 = 8000.0;
const FAR: f32 = 1.0e9;

fn val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

// How far before the eye a pixel lies; the held gun and arms, whose depth is squeezed, and the
// sky count as far.
fn depth_of(px: vec2<i32>) -> f32 {
    let size = vec2<i32>(textureDimensions(depth));
    let at = clamp(px, vec2(0), size - 1);
    let d = textureLoad(depth, at, 0);
    let z = l.proj.z / max(d, 1.0e-9);
    let ndc = (vec2<f32>(at) + 0.5) / vec2<f32>(size) * 2.0 - 1.0;
    let way = vec3(ndc.x / l.proj.x, -ndc.y / l.proj.y, -1.0);
    let long = length(way);
    let up = (l.right.y * way.x + l.up.y * way.y + l.back.y * way.z) / long;
    return select(z, FAR, z * long >= sky_from(up) || d > 1.0 - FIRST_PERSON_DEPTH_SHARE);
}

fn place(uv: vec2<f32>, z: f32) -> vec3<f32> {
    return vec3((uv.x * 2.0 - 1.0) / l.proj.x, (1.0 - uv.y * 2.0) / l.proj.y, 1.0) * z;
}

fn place_at(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(depth));
    let px = floor(clamp(uv, vec2(0.0), vec2(0.99999)) * size);
    return place((px + 0.5) / size, depth_of(vec2<i32>(px)));
}

// The way a surface faces, from the nearer neighbour each way; toward the eye is negative z.
fn facing(uv: vec2<f32>, p: vec3<f32>) -> vec3<f32> {
    // In whole pixels: half a pixel's rounding would make a neighbour the place itself.
    let size = vec2<f32>(textureDimensions(depth));
    let px = floor(clamp(uv, vec2(0.0), vec2(0.99999)) * size);
    let r = place_of(px + vec2(1.0, 0.0), size) - p;
    let left = p - place_of(px - vec2(1.0, 0.0), size);
    let up = place_of(px - vec2(0.0, 1.0), size) - p;
    let down = p - place_of(px + vec2(0.0, 1.0), size);
    // (At the picture's rim the one inside it.)
    let x = select(left, r, px.x < size.x - 1.0 && (px.x < 1.0 || abs(r.z) < abs(left.z)));
    let y = select(down, up, px.y > 0.0 && (px.y > size.y - 2.0 || abs(up.z) < abs(down.z)));
    let across = cross(x, y);
    let long = length(across);
    if !(long > 1.0e-12) {
        return -normalize(p);
    }
    let n = across / long;
    return select(n, -n, dot(n, p) > 0.0);
}

fn place_of(px: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    return place((px + 0.5) / size, depth_of(vec2<i32>(px)));
}

fn noise(px: vec2<f32>) -> vec2<f32> {
    let a = fract(52.9829189 * fract(dot(px + 5.588238 * (l.proj.w % 8.0), vec2(0.06711056, 0.00583715))));
    let b = fract(52.9829189 * fract(dot(px.yx + 13.1 + 5.588238 * (l.proj.w % 8.0), vec2(0.06711056, 0.00583715))));
    return vec2(a, b);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// A place of the picture in the world, relative to the eye.
fn from_eye(p: vec3<f32>) -> vec3<f32> {
    return l.right.xyz * p.x + l.up.xyz * p.y - l.back.xyz * p.z;
}

fn eye_at() -> vec3<f32> {
    return vec3(l.right.w, l.up.w, l.back.w);
}

fn on_screen(p: vec3<f32>) -> vec2<f32> {
    return vec2(p.x * l.proj.x, -p.y * l.proj.y) / max(p.z, 1.0e-3) * 0.5 + 0.5;
}

// The colour of a surface by the light it sends here, as far as round-about light explains it
// (AmbientLight.glsl `SurfaceColour`).
fn surface_colour(c: vec3<f32>) -> vec3<f32> {
    let round_about = max(l.ambient.rgb, vec3(0.25 * luma(l.ambient.rgb) + 1.0e-4));
    let raw = max(c, vec3(0.0)) / round_about;
    let level = max(luma(raw), 1.0e-4);
    return min(level, 0.6) * min(mix(vec3(1.0), raw / level, saturate(0.6 / level)), vec3(3.0));
}

@if(GATHER) fn inside(uv: vec2<f32>) -> f32 {
    return select(0.0, 1.0, all(uv >= vec2(0.0)) && all(uv <= vec2(1.0)));
}

// How open a place is to the light round it: the highest things along two lines through it.
@if(GATHER) fn openness(uv: vec2<f32>, p: vec3<f32>, n: vec3<f32>, turn: vec2<f32>) -> f32 {
    let v = normalize(-p);
    let radius = l.shade.x;
    var reach = radius / p.z * 0.5 * l.proj.xy;
    let size = vec2<f32>(textureDimensions(depth));
    reach *= min(1.0, val(vv::OCCLUDE_PIXELS) / size.x / max(reach.x, 1.0e-6));
    let fall = -1.0 / (0.615 * radius);
    let fall_add = 0.385 / 0.615 + 1.0;
    var sum = 0.0;
    for (var i = 0; i < 2; i += 1) {
        let phi = (f32(i) + turn.x) * PI * 0.5;
        let o = vec2(cos(phi), sin(phi));
        let across = vec3(o, 0.0);
        let level = across - dot(across, v) * v;
        let axis = normalize(cross(level, v));
        let flat_n = n - axis * dot(n, axis);
        let len = length(flat_n);
        let c = saturate(dot(flat_n, v) / max(len, 1.0e-4));
        let g = select(1.0, -1.0, dot(level, flat_n) < 0.0) * acos(c);
        let low0 = cos(g + PI * 0.5);
        let low1 = cos(g - PI * 0.5);
        var h0 = low0;
        var h1 = low1;
        for (var j = 0; j < 4; j += 1) {
            var t = (f32(j) + turn.y) * 0.25;
            t *= t;
            let step = vec2(o.x, -o.y) * (reach * t + 2.0 / size);
            let a = place_at(uv + step) - p;
            let b = place_at(uv - step) - p;
            let la = length(a);
            let lb = length(b);
            // (Nothing is known past the picture's edge.)
            h0 = max(h0, mix(low0, dot(a, v) / max(la, 1.0e-4), saturate(la * fall + fall_add) * inside(uv + step)));
            h1 = max(h1, mix(low1, dot(b, v) / max(lb, 1.0e-4), saturate(lb * fall + fall_add) * inside(uv - step)));
        }
        let e0 = g + clamp(-acos(clamp(h1, -1.0, 1.0)) - g, -PI * 0.5, PI * 0.5);
        let e1 = g + clamp(acos(clamp(h0, -1.0, 1.0)) - g, -PI * 0.5, PI * 0.5);
        sum += len * ((c + 2.0 * e0 * sin(g) - cos(2.0 * e0 - g)) + (c + 2.0 * e1 * sin(g) - cos(2.0 * e1 - g))) * 0.25;
    }
    return saturate(1.0 - (1.0 - saturate(sum * 0.5)) * l.shade.y);
}

@if(GATHER) fn noise3(at: vec2<f32>) -> vec3<f32> {
    let a = noise(at);
    return vec3(a, fract(52.9829189 * fract(dot(at + 47.0, vec2(0.00583715, 0.06711056)))));
}

// The older shade: five pairs of places round it, those behind something counted
// (AmbientOcclusionEstimate.frag `PackedSSAOValues`).
@if(GATHER) fn older(uv: vec2<f32>, p: vec3<f32>, n: vec3<f32>, px: vec2<f32>) -> f32 {
    let radius = l.shade.x;
    let bias = saturate(l.how.x);
    let first = noise3(px);
    let angle = -first.x * 0.5 * PI;
    let turned = vec3(-sin(angle), cos(angle), 0.0);
    let t = normalize(turned - n * dot(turned, n));
    let b = cross(n, t);
    var shut = vec2(0.0);
    for (var i = 0; i < 5; i += 1) {
        let f = f32(i);
        let one = noise3(px + f);
        let raw = vec3(one.xy * 2.0 - 1.0, one.z);
        var x = normalize(t * raw.x + n * raw.z + b * 1.0e-4);
        var y = normalize(b * raw.y + n * raw.z + t * 1.0e-4);
        let far = noise3(px * 0.5 * f + 3.0 * f);
        let scale = mix(bias, 1.0, pow(1.0 + f / 5.0, 2.0));
        x *= far * scale;
        y *= far * scale;
        let px3 = p + select(x, -x, dot(n, x) < 0.0) * radius;
        let py3 = p + select(y, -y, dot(n, y) < 0.0) * radius;
        let seen = vec2(place_at(on_screen(px3)).z, place_at(on_screen(py3)).z);
        let deep = vec2(px3.z, py3.z);
        let gap = abs(deep - seen);
        var counts = select(vec2(0.0), vec2(1.0), seen < deep) * select(vec2(0.0), vec2(1.0), gap < vec2(radius));
        counts *= select(1.0 - gap * gap / (radius * radius), 1.0 - gap / radius, vec2(i < 2));
        shut += counts;
    }
    let open = saturate(1.0 - shut / 5.0 * l.shade.y);
    return open.x * open.y;
}

// The surface's way over some pixels round here, of the same plane: low-poly rocks have no
// facets in the shade then (AmbientLightSmoothPass.frag).
@if(GATHER) fn smoothed(uv: vec2<f32>, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let least = val(vv::AMBIENT_SMOOTH);
    if least < 0.5 && val(vv::AMBIENT_SMOOTH_WIDE) <= 0.0 {
        return n;
    }
    let texel = 1.0 / vec2<f32>(textureDimensions(gathered));
    let unit = 2.0 * p.z * texel.x / l.proj.x;
    let spacing = clamp(val(vv::AMBIENT_SMOOTH_WIDE) / max(unit, 1.0e-4), least, 192.0) * 0.5;
    var sum = n;
    for (var i = 0; i < 8; i += 1) {
        let out = f32(i / 4 + 1);
        let way = select(vec2(select(-1.0, 1.0, (i & 1) == 0), 0.0), vec2(0.0, select(-1.0, 1.0, (i & 1) == 0)), (i & 2) != 0);
        let at = uv + way * texel * (out * spacing);
        if any(at < vec2(0.0)) || any(at > vec2(1.0)) {
            continue;
        }
        let q = place_at(at);
        if q.z >= FAR {
            continue;
        }
        let other = facing(at, q);
        let plane = abs(dot(q - p, n));
        sum += other * (saturate(1.0 - plane / max(p.z * 0.001 * out * spacing, 0.5)) * smoothstep(0.5, 0.8, dot(other, n)));
    }
    return normalize(sum);
}

// 32 parts of the half circle over a surface, those from t0 to t1.
@if(GATHER) fn sectors(t0: f32, t1: f32) -> u32 {
    let a = u32(clamp(t0, 0.0, 1.0) * 32.0 + 0.5);
    let b = u32(clamp(t1, 0.0, 1.0) * 32.0 + 0.5);
    if b <= a {
        return 0u;
    }
    return (0xffffffffu >> (32u - (b - a))) << a;
}

@if(GATHER) fn slice_sin(c: f32, side: f32, cos_n: f32, sin_n: f32) -> f32 {
    let s = side * sqrt(max(1.0 - c * c, 0.0));
    return select(s * cos_n - c * sin_n, side, c * cos_n + s * sin_n < 0.0);
}

@if(GATHER) fn arc(h0: f32, h1: f32, n: f32, cos_n: f32) -> f32 {
    let a = n + clamp(-acos(clamp(h1, -1.0, 1.0)) - n, -PI * 0.5, PI * 0.5);
    let b = n + clamp(acos(clamp(h0, -1.0, 1.0)) - n, -PI * 0.5, PI * 0.5);
    let sin_n = sin(n);
    return (cos_n + 2.0 * a * sin_n - cos(2.0 * a - n)) * 0.25 + (cos_n + 2.0 * b * sin_n - cos(2.0 * b - n)) * 0.25;
}

// Ambient Light's search (AmbientLightEstimate.frag): how open a place is, and with it the light
// that the things found on the way send here (its `NVR_GI`: which of 32 parts of each slice each
// thing covers first; Therrien, Levesque, Gilet 2023).
@if(GATHER) fn round_about(uv: vec2<f32>, p: vec3<f32>, n: vec3<f32>, px: vec2<f32>) -> vec4<f32> {
    let most = l.bounce.z;
    let fade = smoothstep(40.0, 80.0, p.z) * (1.0 - smoothstep(most * 0.7, most, p.z));
    if fade <= 0.0 {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let gathers = val(vv::AMBIENT_GATHER) > 0.5 && l.bounce.x > 0.0;
    let fine = i32(val(vv::AMBIENT_FINE) + 0.5);
    let slices = select(2, fine + 2, gathers);
    let steps = select(4, 4 + 2 * fine, gathers);
    let v = normalize(-p);
    let turn = noise3(px);
    let radius = l.shade.x;
    let texel = 1.0 / vec2<f32>(textureDimensions(gathered));
    var reach = radius * l.proj.xy / (2.0 * p.z);
    reach *= min(1.0, 0.08 / reach.x);
    let bias = radians(val(vv::AMBIENT_BIAS));
    let thick = max(val(vv::AMBIENT_THICK), 1.0);
    var open = 0.0;
    var all = 0.0;
    var clear = 0.0;
    var light = vec3(0.0);
    for (var slice = 0; slice < slices; slice += 1) {
        let phi = (f32(slice) + turn.x) * (PI / f32(slices));
        let way = vec2(cos(phi), -sin(phi));
        let across = vec3(cos(phi), sin(phi), 0.0);
        let level = across - dot(across, v) * v;
        let axis = normalize(cross(level, v));
        let flat_n = n - axis * dot(n, axis);
        let len = length(flat_n) + 1.0e-5;
        let c = saturate(dot(flat_n, v) / len);
        let g = select(-1.0, 1.0, dot(level, flat_n) >= 0.0) * acos(c);
        let sin_g = sin(g);
        let low = vec2(cos(g + PI * 0.5 - bias), cos(g - PI * 0.5 + bias));
        var h = low;
        var covered = 0u;
        var got = vec3(0.0);
        for (var k = 0; k < steps; k += 1) {
            var s = (f32(k) + fract(turn.y + f32(k) * 0.618034)) / f32(steps);
            s *= s;
            var off = way * reach * max(s, 2.0 * texel.x);
            if val(vv::AMBIENT_AWAY) > 0.5 {
                off = way * reach * s * max(1.0, val(vv::AMBIENT_AWAY_BY) * texel.x / max(reach.x * s, 1.0e-6));
            }
            for (var side = 0; side < 2; side += 1) {
                let at = uv + select(-off, off, side == 0);
                let q = place_at(at);
                if q.z >= FAR {
                    continue;
                }
                let delta = q - p;
                let dist = length(delta) + 1.0e-4;
                let dir = delta / dist;
                let weight = saturate((radius - dist) / (radius * 0.6)) * inside(at) * step(40.0, q.z);
                let up = dot(dir, v);
                h[side] = max(h[side], mix(low[side], up, weight));
                if gathers && weight > fract(turn.z + f32(k * 2 + side) * 0.618034) {
                    let toward = select(-1.0, 1.0, side == 0);
                    let front = slice_sin(up, toward, c, sin_g);
                    let back = slice_sin(dot(normalize(delta - v * thick), v), toward, c, sin_g);
                    let bits = sectors(0.5 + 0.5 * min(front, back), 0.5 + 0.5 * max(front, back));
                    let fresh = bits & ~covered;
                    if fresh != 0u {
                        let turned_here = saturate(-dot(facing(at, q), dir) * 8.0);
                        got += (f32(countOneBits(fresh)) * turned_here) * clamp(textureSampleLevel(picture, picture_sampler, at, 0.0).rgb, vec3(0.0), vec3(1.0));
                    }
                    covered |= bits;
                }
            }
        }
        let full = len * arc(low.x, low.y, g, c);
        open += len * arc(h.x, h.y, g, c);
        all += full;
        clear += full * (1.0 - f32(countOneBits(covered)) / 32.0);
        light += full * got / 32.0;
    }
    if gathers && val(vv::AMBIENT_THIN) > 0.5 {
        open = clear;
    }
    let seen = pow(saturate(open / max(all, 1.0e-4)), 1.5 * l.shade.y);
    return vec4(light / max(all, 1.0e-4) * fade, mix(1.0, seen, fade));
}

// The light lit surfaces near by send here: eight places on a ring over the surface.
@if(GATHER) fn bounce(p: vec3<f32>, n: vec3<f32>, turn: vec2<f32>) -> vec3<f32> {
    let most = l.bounce.z;
    let fade = smoothstep(40.0, 80.0, p.z) * (1.0 - smoothstep(most * 0.7, most, p.z));
    if fade <= 0.0 {
        return vec3(0.0);
    }
    let radius = min(l.bounce.y, 0.12 * p.z / l.proj.x);
    let up = select(vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0), abs(n.z) < 0.99);
    let t = normalize(cross(up, n));
    let b = cross(n, t);
    var light = vec3(0.0);
    var weights = 0.0;
    var seen = 0.0;
    let ours = val(vv::AMBIENT_ON) < 0.5;
    let count = select(8, 4, ours && val(vv::BOUNCE_HALF) > 0.5);
    let again = select(0.0, val(vv::BOUNCE_AGAIN) * 0.6 * l.bounce.x, ours && l.kept.x > 0.0);
    for (var i = 0; i < count; i += 1) {
        let a = (f32(i) + turn.x) * (2.0 * PI / f32(count));
        let r = radius * (0.15 + 0.85 * fract(turn.y + f32(i) * 0.618034));
        let aim = p + (t * cos(a) + b * sin(a)) * r + n * (r * 0.25);
        let uv = vec2(aim.x * l.proj.x, -aim.y * l.proj.y) / max(aim.z, 1.0e-3) * 0.5 + 0.5;
        if aim.z <= 0.0 || any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
            continue;
        }
        let s = place_at(uv);
        if s.z >= FAR {
            continue;
        }
        seen += 1.0;
        let to = s - p;
        let dir = to / (length(to) + 0.001);
        let weight = saturate(dot(n, dir)) * saturate(dot(facing(uv, s), -dir)) * saturate(1.0 - length(s - aim) / radius);
        var sent = clamp(textureSampleLevel(picture, picture_sampler, uv, 1.0).rgb, vec3(0.0), vec3(4.0));
        if again > 0.0 {
            // What bounced there last frame bounces on.
            let peak = max(max(sent.r, sent.g), max(sent.b, 1.0e-4));
            sent += textureSampleLevel(gathered, picture_sampler, uv, 0.0).rgb * (sent / peak) * again;
        }
        light += sent * weight;
        weights += weight;
    }
    // What would come from off the screen: the light seen here, and round about.
    let unknown = (f32(count) - seen) * weights / max(seen, 1.0);
    light += mix(l.ambient.rgb, light / max(weights, 1.0e-4), seen / f32(count)) * (unknown * l.ambient.w);
    return light * (2.0 / f32(count) * fade);
}

@if(GATHER) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let p = place_at(in.uv);
    if p.z >= max(OPEN_BY, l.bounce.z) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    var n = facing(in.uv, p);
    let px = floor(in.position.xy);
    let turn = noise(px);
    var open = 1.0;
    var light = vec3(0.0);
    if l.how.y > 1.5 {
        n = smoothed(in.uv, p, n);
        let all = round_about(in.uv, p, n, px);
        light = all.rgb;
        open = select(1.0, all.a, l.shade.x > 0.0);
        if val(vv::AMBIENT_GATHER) > 0.5 {
            return vec4(light, open);
        }
    } else if l.shade.x > 0.0 && p.z < OPEN_BY {
        if l.how.y > 0.5 {
            open = openness(in.uv, p, n, turn);
        } else {
            open = older(in.uv, p, n, px);
        }
        open = mix(open, 1.0, saturate((p.z - OPEN_FROM) / (OPEN_BY - OPEN_FROM)));
    }
    if l.bounce.x > 0.0 {
        light = bounce(p, n, turn);
    }
    return vec4(light, open);
}

// How much a place `other` deep counts for one `here` deep.
fn same(here: f32, other: f32) -> f32 {
    return 1.0 / (1.0 + abs(other - here) / max(max(here * 0.01, 2.0) * l.blur.w, 0.01));
}

@if(BLUR) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(gathered));
    @if(ACROSS) let way = vec2(1.0, 0.0) / size;
    @if(!ACROSS) let way = vec2(0.0, 1.0) / size;
    @if(MIRROR) let apart = l.blur.y;
    @if(SHAFTS) let apart = l.blur.z;
    @if(!MIRROR && !SHAFTS) let apart = l.blur.x;
    let here = place_at(in.uv).z;
    var sum = textureSampleLevel(gathered, picture_sampler, in.uv, 0.0);
    if apart <= 0.0 {
        return sum;
    }
    var weights = 1.0;
    for (var i = 1; i <= 4; i += 1) {
        for (var side = -1.0; side <= 1.0; side += 2.0) {
            let uv = in.uv + way * (f32(i) * side * apart);
            let w = exp(-f32(i * i) * 0.12) * pow(same(here, place_at(uv).z), 4.0);
            sum += textureSampleLevel(gathered, picture_sampler, uv, 0.0) * w;
            weights += w;
        }
    }
    return sum / weights;
}

// This frame's, with last frame's at the same spot where it still fits what is round it now.
@if(KEEP) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    @if(MIRROR) let much = l.kept.y;
    @if(SHAFTS) let much = l.kept.z;
    @if(!MIRROR && !SHAFTS) let much = l.kept.x;
    let px = vec2<i32>(in.position.xy);
    // (What is no number is let go: kept, it would spread.)
    let fresh = textureLoad(picture, px, 0);
    @if(MIRROR || SHAFTS) let none = vec4(0.0);
    @if(!MIRROR && !SHAFTS) let none = vec4(0.0, 0.0, 0.0, 1.0);
    let now = select(none, min(fresh, vec4(60000.0)), all(fresh >= vec4(0.0)));
    if much <= 0.0 {
        return now;
    }
    let size = vec2<i32>(textureDimensions(picture));
    var low = now;
    var high = now;
    for (var i = 0; i < 8; i += 1) {
        let o = vec2(i % 3 - 1, i / 3 - 1);
        let near = textureLoad(picture, clamp(px + select(o, vec2(1, 1), i == 4), vec2(0), size - 1), 0);
        if all(near >= vec4(0.0)) {
            low = min(low, near);
            high = max(high, near);
        }
    }
    let margin = (high - low) * 0.25 + 1.0e-4;
    let was = l.before * vec4(from_eye(place(in.uv, min(depth_of(vec2<i32>(in.uv * vec2<f32>(textureDimensions(depth)))), 200000.0))), 1.0);
    let at = was.xy / max(was.w, 1.0e-3) * vec2(0.5, -0.5) + 0.5;
    if was.w <= 0.0 || any(at < vec2(0.0)) || any(at > vec2(1.0)) {
        return now;
    }
    let old = clamp(textureSampleLevel(gathered, picture_sampler, at, 0.0), low - margin, high + margin);
    // Less of it the further the spot moved on screen.
    let moved = length((at - in.uv) * vec2<f32>(size));
    return mix(now, old, much / (1.0 + moved / 8.0));
}

// The four half-size places round here, those of the same surface.
@if(APPLY) fn gathered_at(uv: vec2<f32>, here: f32, hard: bool) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(gathered));
    let at = uv * size - 0.5;
    let base = floor(at);
    let f = at - base;
    var sum = vec4(0.0);
    var weights = 1.0e-9;
    for (var y = 0; y < 2; y += 1) {
        for (var x = 0; x < 2; x += 1) {
            let o = vec2(f32(x), f32(y));
            let w2 = mix(1.0 - f, f, o);
            let px = clamp(base + o, vec2(0.0), size - 1.0);
            let there = place_at((px + 0.5) / size).z;
            var w = w2.x * w2.y;
            if hard {
                w *= saturate(1.0 - abs(there - here) / max(here * 0.03, 2.0)) + 1.0e-4 / (1.0 + abs(there - here));
            } else {
                w = w * same(here, there) + 1.0e-5;
            }
            sum += textureLoad(gathered, vec2<i32>(px), 0) * w;
            weights += w;
        }
    }
    return sum / weights;
}

@if(APPLY && !SHAFTS && !MIRROR && !GRID) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let here = depth_of(vec2<i32>(in.position.xy));
    if here >= FAR {
        return scene;
    }
    let ambient = l.how.y > 1.5;
    let got = gathered_at(in.uv, here, val(select(vv::BOUNCE_EDGES, vv::AMBIENT_EDGES, ambient)) > 0.5);
    let bright = luma(scene.rgb);
    var open = mix(l.shade.z, 1.0, got.a);
    let colour = surface_colour(scene.rgb);
    if ambient && l.how.w > 0.5 {
        // Only the light from round about is shaded, not the lamps' or the sun's.
        let share = saturate(luma(colour * l.ambient.rgb) / max(bright, 1.0e-5));
        open = 1.0 - (1.0 - open) * share;
    } else {
        // Bright places keep more of their light.
        let least = l.shade.w;
        open = mix(open, 1.0, smoothstep(least * 0.5, least * 1.5 + 0.15, bright));
    }
    var lit = scene.rgb * select(1.0, open, l.shade.x > 0.0);
    if val(vv::ROOF_ON) > 0.5 && l.day.w >= 0.0 {
        let p = place(in.uv, here);
        let n = facing(in.uv, p);
        let world_n = normalize(from_eye(n));
        let seen = roof(eye_at() + from_eye(p), world_n);
        let sky = luma(l.ambient.rgb) * val(vv::ROOF_SCALE);
        // Whether the sun is on it, by its brightness.
        let sun = l.day.w * saturate(dot(world_n, l.day.xyz)) * smoothstep(0.5, 1.5, bright / max(sky, 1.0e-5));
        let share = select(1.0, sky / max(sky + sun, 1.0e-5), val(vv::ROOF_SHARE) > 0.5);
        let shut = saturate(val(vv::ROOF_MUCH) * (1.0 - seen) * share);
        let cap = val(vv::ROOF_CAP);
        let most = select(1.0, (1.0 - seen) * cap * val(vv::ROOF_MUCH) * sky / max(luma(lit), 1.0e-6), cap > 0.0);
        lit *= 1.0 - min(min(shut, 1.0 - l.shade.z * select(0.0, 1.0, l.shade.x > 0.0)), most);
    }
    if ambient {
        var back = got.rgb * colour * l.bounce.x;
        if l.how.w > 0.5 && val(vv::AMBIENT_ROOMS) > 0.5 && globals.vegas.snow.z > 0.5 {
            // A room gets back no more than the shade took.
            back *= min(1.0, val(vv::AMBIENT_ROOM_SHARE) * max(luma(scene.rgb - lit), 0.0) / max(luma(back), 1.0e-5) + 0.25);
        }
        return vec4(lit + back, scene.a);
    }
    let peak = max(max(scene.r, scene.g), max(scene.b, 0.0001));
    return vec4(lit + got.rgb * (scene.rgb / peak) * (0.6 * l.bounce.x), scene.a);
}

// How much of the light reaches a place in the air, by the sun's or the moon's shadow maps: the
// cascade a surface that deep would read, with no softening; lit beyond them.
@if(SHAFTS && !APPLY && !KEEP && !BLUR) fn lit_at(light: u32, world: vec3<f32>, z: f32) -> f32 {
    let n = lights.directional_lights[light].num_cascades;
    var i = 0u;
    while i < n && z >= lights.directional_lights[light].cascades[i].far_bound {
        i += 1u;
    }
    if i >= n {
        return 1.0;
    }
    let offset = world + lights.directional_lights[light].shadow_depth_bias * lights.directional_lights[light].direction_to_light;
    let clip = lights.directional_lights[light].cascades[i].clip_from_world * vec4(offset, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let ndc = clip.xyz / clip.w;
    if any(ndc.xy < vec2(-1.0)) || ndc.z < 0.0 || any(ndc > vec3(1.0)) {
        return 1.0;
    }
    return textureSampleCompareLevel(shadow_maps, shadow_sampler, ndc.xy * vec2(0.5, -0.5) + 0.5, i32(lights.directional_lights[light].depth_texture_base_index + i), ndc.z);
}

// The sun's or the moon's light: the one whose shadows reach farthest; -1: none has any.
@if(SHAFTS && !APPLY && !KEEP && !BLUR) fn sun_of() -> i32 {
    var light = -1;
    var reach = 0.0;
    for (var i = 0u; i < lights.n_directional_lights; i += 1u) {
        let n = lights.directional_lights[i].num_cascades;
        if (lights.directional_lights[i].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u || n == 0u {
            continue;
        }
        let far = lights.directional_lights[i].cascades[n - 1u].far_bound;
        if far > reach {
            reach = far;
            light = i32(i);
        }
    }
    return light;
}

// How much light the clouds let through to a place `t` along a ray (the wide look).
@if(SHAFTS && !APPLY && !KEEP && !BLUR) fn cloud_over(eye: vec3<f32>, ray: vec3<f32>, t: f32) -> f32 {
    if l.wide.w <= 0.0 {
        return 1.0;
    }
    let range = val(vv::CLOUD_SHADE_RANGE);
    let grain = range / f32(textureDimensions(cloud_shade).x);
    let at = (ray.xz * t + l.day.xz / max(l.day.y, 0.1) * max(-ray.y * t, 0.0)) / 70.0;
    let uv = (at + eye.xz / 70.0 - floor(eye.xz / 70.0 / grain) * grain) / range + 0.5;
    let border = min(uv, 1.0 - uv);
    return mix(1.0, textureSampleLevel(cloud_shade, picture_sampler, uv, 0.0).r, saturate(min(border.x, border.y) * 10.0) * l.wide.w);
}

@if(SHAFTS && !APPLY && !KEEP && !BLUR) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let light = sun_of();
    let size = vec2<f32>(textureDimensions(depth));
    let deep = min(depth_of(vec2<i32>(in.uv * size)), l.air.w);
    let one = place(in.uv, 1.0);
    let ray = l.right.xyz * one.x + l.up.xyz * one.y - l.back.xyz;
    let eye = vec3(l.right.w, l.up.w, l.back.w);
    let sigma = l.air.z * length(ray);
    let steps = i32(max(val(vv::SHAFTS_STEPS), 4.0));
    let stride = deep / f32(steps);
    // The dust thins upward (the wide look).
    let rise = max(ray.y, 0.0) * l.wide.x;
    let turn = noise(floor(in.position.xy)).x;
    var lit = 0.0;
    var all = 0.0;
    for (var i = 0; i < steps; i += 1) {
        let t = (f32(i) + turn) * stride;
        let left = exp(-(sigma + rise) * t);
        var share = 1.0;
        if light >= 0 {
            share = lit_at(u32(light), eye + ray * t, t);
        }
        lit += share * cloud_over(eye, ray, t) * left;
        all += left;
    }
    return vec4(vec2(lit, all) * sigma * stride, 0.0, 1.0);
}

@if(SHAFTS && APPLY) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    // No air lies before the gun and the arms.
    if textureLoad(depth, vec2<i32>(in.position.xy), 0) > 1.0 - FIRST_PERSON_DEPTH_SHARE {
        return scene;
    }
    let air = gathered_at(in.uv, depth_of(vec2<i32>(in.position.xy)), false);
    let one = place(in.uv, 1.0);
    let c = dot(normalize(l.right.xyz * one.x + l.up.xyz * one.y - l.back.xyz), l.sun.xyz);
    let g = l.sun.w;
    var phase = min((1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * c, 1.0e-4), 1.5), 8.0);
    if l.wide.y > 0.0 {
        let tight = l.wide.z;
        phase = mix(phase, min((1.0 - tight * tight) / pow(max(1.0 + tight * tight - 2.0 * tight * c, 1.0e-4), 1.5), 40.0), l.wide.y);
    }
    let fade = l.sun_light.w;
    let dimmed = scene.rgb * (1.0 - l.air.y * fade * saturate(air.g - air.r));
    return vec4(dimmed + l.sun_light.rgb * (l.air.x * fade * phase * air.r), scene.a);
}

// 1 where a place is open to the rain, 0 under a roof (nvf_assets terrain_pbr.wesl
// `vegas_open_sky`, by the same map of what stands over the ground).
@if((MIRROR && !KEEP && !BLUR) || (APPLY && !SHAFTS)) fn open_cell(cell: vec2<i32>, y: f32) -> f32 {
    let c = ((cell % 48) + 48) % 48;
    let i = u32(c.x + 48 * c.y);
    let pair = unpack2x16unorm(globals.vegas.cover[i / 8u][(i / 2u) % 4u]);
    let top = select(pair.x, pair.y, (i & 1u) != 0u) * 8192.0 - 4096.0 + globals.vegas.cover_at.z;
    return 1.0 - saturate((top - y - 60.0) / 40.0);
}

@if(MIRROR && !KEEP && !BLUR) fn open_sky(at: vec3<f32>, normal: vec3<f32>) -> f32 {
    if globals.vegas.cover_at.w < 0.5 {
        return 1.0;
    }
    let p = at + normal * mix(2.0, 40.0, saturate(1.0 - abs(normal.y) * 1.5));
    let cell = vec2<i32>(floor(p.xz / 48.0));
    let from_corner = cell - vec2<i32>(globals.vegas.cover_at.xy);
    if any(from_corner < vec2(0)) || any(from_corner > vec2(47)) {
        return 1.0;
    }
    return open_cell(cell, p.y);
}

// How much of a place lies open to the sky at height `y` in the map of what stands over the
// ground, soft at the edge of cover.
@if((MIRROR && !KEEP && !BLUR) || (APPLY && !SHAFTS)) fn sky_over(at: vec3<f32>) -> f32 {
    let cell = vec2<i32>(floor(at.xz / 48.0));
    let from_corner = cell - vec2<i32>(globals.vegas.cover_at.xy);
    if any(from_corner < vec2(0)) || any(from_corner > vec2(47)) {
        return 1.0;
    }
    let c = ((cell % 48) + 48) % 48;
    let i = u32(c.x + 48 * c.y);
    let pair = unpack2x16unorm(globals.vegas.cover[i / 8u][(i / 2u) % 4u]);
    let top = select(pair.x, pair.y, (i & 1u) != 0u) * 8192.0 - 4096.0 + globals.vegas.cover_at.z;
    return saturate((at.y - top) / val(vv::ROOF_SOFT) + 0.5);
}

// How much of the sky a surface sees past what stands over it (AmbientOcclusionSky.frag).
@if((MIRROR && !KEEP && !BLUR) || (APPLY && !SHAFTS)) fn roof(at: vec3<f32>, n: vec3<f32>) -> f32 {
    if globals.vegas.cover_at.w < 0.5 {
        return 1.0;
    }
    let p = at + n * 24.0;
    let reach = val(vv::ROOF_FAR);
    let covered = 1.0 - sky_over(p + vec3(0.0, 32.0, 0.0));
    let sides = saturate(val(vv::ROOF_SIDES) * covered);
    var total = 0.034 * saturate(n.y);
    var open = total * sky_over(p + vec3(0.0, reach * 0.4, 0.0));
    for (var i = 0; i < 8; i += 1) {
        let a = (f32(i) + 0.5) * (PI / 4.0);
        let h = vec3(cos(a), 0.0, sin(a));
        for (var k = 0; k < 2; k += 1) {
            let dir = select(h * 0.5 + vec3(0.0, 0.8660254, 0.0), h * 0.8660254 + vec3(0.0, 0.5, 0.0), k == 1);
            let w = select(0.0324, 0.0884, k == 1) * saturate(dot(dir, n));
            var clear = sky_over(p + dir * (reach * 0.4)) * sky_over(p + dir * reach);
            if k == 1 && sides > 0.0 {
                clear = mix(clear, sky_over(p + h * reach), sides);
            }
            open += w * clear;
            total += w;
        }
    }
    var seen = select(1.0, open / total, total > 1.0e-5);
    // The map ends about 1150 units off.
    let off = abs((p.xz / 48.0 - globals.vegas.cover_at.xy) / 24.0 - 1.0);
    seen = mix(seen, 1.0, saturate((max(off.x, off.y) - 0.8) * 5.0));
    return saturate(seen / val(vv::ROOF_OPEN_AT));
}

// What of a surface reflects: how much, how rough it is, its way (in the eye's space), what it
// gives back straight on, whether a ray is worth it, how wet; `weight` is what the engine's own
// cube has put on it already, where it has.
@if(MIRROR && !KEEP && !BLUR) struct Shine {
    amount: f32,
    rough: f32,
    n: vec3<f32>,
    f0: f32,
    ray: bool,
    wet: f32,
    mirror: f32,
    weight: vec3<f32>,
}

@if(MIRROR && !KEEP && !BLUR) fn shine(uv: vec2<f32>, p: vec3<f32>) -> Shine {
    var out: Shine;
    out.f0 = 0.04;
    out.ray = true;
    let seen = l.rays.z;
    if p.z >= seen || p.z < 40.0 {
        return out;
    }
    let flat_n = facing(uv, p);
    out.n = flat_n;
    let world_n = normalize(from_eye(flat_n));
    let at = eye_at() + from_eye(p);
    let indoors = globals.vegas.snow.z > 0.5;
    let level = smoothstep(0.7, 0.95, world_n.y);
    let everything = l.pools.x > 0.5;
    if !indoors && globals.vegas.wet.x > 0.0 {
        out.wet = globals.vegas.wet.x * open_sky(at, world_n);
    }
    let fade = 1.0 - smoothstep(seen * 0.7, seen, p.z);
    var dry = 0.0;
    var rough = val(vv::MIRROR_ROUGH);
    if everything {
        dry = level * select(val(vv::MIRROR_GROUND), val(vv::MIRROR_FLOORS), indoors);
    }
    let known = i32(val(vv::MIRROR_KNOWN) + 0.5);
    // Water that stands, by the gloss the surface has here (terrain_pbr.wesl `vegas_wet`).
    var stands = 0.0;
    var own_gloss = 1.0;
    // (One black texel stands in where the engine keeps no such picture.)
    if textureDimensions(surface_0).x > 1u && (known > 0 || !everything) {
        let size = vec2<f32>(textureDimensions(surface_0));
        let px = vec2<i32>(clamp(uv * size, vec2(0.0), size - 1.0));
        let t0 = textureLoad(surface_0, px, 0);
        let t1 = textureLoad(surface_1, px, 0);
        let kind = nvf_surface_bounce(t1);
        let mark = nvf_surface_mark(t0);
        own_gloss = max(t0.b, 0.02);
        stands = out.wet * level * (1.0 - smoothstep(0.12, 0.35, own_gloss));
        if kind == KIND_FOLIAGE || (kind == KIND_NONE && mark == MARK_NONE) {
            // Grass and leaves, and what is not lit.
            out.amount = 0.0;
            return out;
        }
        // The bumps bend it, but never through the surface.
        let bumped = nvf_surface_decode_normal(t0.rg);
        let bent = normalize(vec3(dot(bumped, l.right.xyz), dot(bumped, l.up.xyz), -dot(bumped, l.back.xyz)));
        out.n = normalize(mix(flat_n, bent, val(vv::MIRROR_BUMP) * step(0.2, dot(bent, flat_n))));
        if everything && (mark != MARK_NONE || known > 1) {
            let own = clamp(t0.b * val(vv::MIRROR_KNOWN_ROUGH), 0.02, 1.0);
            let most = val(vv::MIRROR_KNOWN_MOST);
            let past = smoothstep(most * 0.6, most, own);
            dry = mix(val(vv::MIRROR_KNOWN_MUCH), val(vv::MIRROR_PROBE), past);
            rough = own;
            out.ray = past < 1.0 && (level > 0.0 || out.wet > 0.05 || val(vv::MIRROR_ALL) > 0.5);
            if mark != MARK_NONE {
                out.weight = nvf_surface_weight(t1);
            }
        }
    }
    let wall = val(vv::MIRROR_WALLS) * 0.35 * (1.0 - smoothstep(0.3, 0.7, abs(world_n.y)));
    let wet_much = l.pools.y * (level + wall) * select(1.0 - stands, 1.0, val(vv::PUDDLE_SHOWN) > 0.5);
    out.amount = mix(dry, wet_much, out.wet) * fade;
    out.rough = mix(rough, mix(val(vv::MIRROR_WET_ROUGH), min(val(vv::MIRROR_WET_ROUGH), own_gloss), stands), out.wet);
    out.f0 = mix(0.04, 0.02, out.wet);
    out.weight *= 1.0 - out.wet;
    if !everything {
        out.amount *= 1.0 - smoothstep(l.pools.z * 0.5, l.pools.z, out.rough);
    }
    if everything && val(vv::MIRROR_MUCH) > 0.0 && (val(vv::MIRROR_SMOOTH) < 0.5 || out.rough < 0.05) {
        out.mirror = val(vv::MIRROR_MUCH) * (1.0 - out.wet) * select(0.0, 1.0, out.amount > 0.0 && out.ray);
        out.rough = mix(out.rough, min(out.rough, val(vv::MIRROR_ROUGH)), out.mirror);
        out.f0 = mix(out.f0, 1.0, out.mirror);
        out.weight *= 1.0 - out.mirror;
    }
    return out;
}

// What a rough surface gives back over a half sphere (Karis's fit, with less at a glance on the
// rough).
@if(MIRROR && APPLY) fn gives_back(rough: f32, ndv: f32, f0: f32) -> f32 {
    let r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    let ab = vec2(-1.04, 1.04) * a + r.zw;
    let f90 = max(clamp(50.0 * f0, 0.0, 1.0) * saturate(1.0 - rough), f0);
    return f0 * ab.x + f90 * ab.y;
}

// The live surroundings along a way in the world, as the engine's own shading reads its cube.
@if(MIRROR && !KEEP && !BLUR) fn surroundings(way: vec3<f32>, rough: f32) -> vec3<f32> {
    let q = l.cube_turn;
    var dir = way + 2.0 * cross(q.xyz, cross(q.xyz, way) + q.w * way);
    dir.z = -dir.z;
    return clamp(textureSampleLevel(cube, picture_sampler, dir, rough * l.cube.y).rgb * l.cube.x, vec3(0.0), vec3(64.0));
}

// A ray for this pixel, spread by the roughness, in the eye's space.
@if(MIRROR && !APPLY && !KEEP && !BLUR) fn way_of(s: Shine, v: vec3<f32>, turn: vec2<f32>) -> vec3<f32> {
    let n = s.n;
    let a = turn.x * 2.0 * PI;
    let spread = s.rough * s.rough * sqrt(turn.y / max(1.0 - turn.y, 0.05)) * 0.5;
    let side = normalize(cross(n, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), abs(n.x) > 0.9)));
    let bent = normalize(n + (side * cos(a) + cross(n, side) * sin(a)) * spread);
    let plain = reflect(-v, n);
    let r = reflect(-v, bent);
    return select(r, plain, dot(r, n) <= 0.02);
}

// What the ray finds on screen, and how far to trust it.
@if(MIRROR && !APPLY && !KEEP && !BLUR) fn march(p: vec3<f32>, n: vec3<f32>, r: vec3<f32>, turn: f32) -> vec4<f32> {
    let steps = l.rays.y;
    let far = l.rays.x;
    // Steps that grow, from a thumb's width to the ray's reach.
    let grow = pow(far / 8.0, 1.0 / steps);
    var before = 0.0;
    var t = 8.0 * (0.6 + 0.8 * turn);
    let start = p + n * (0.002 * p.z);
    for (var i = 0.0; i < steps; i += 1.0) {
        let q = start + r * t;
        if q.z <= l.proj.z {
            break;
        }
        let uv = on_screen(q);
        if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
            break;
        }
        let behind = q.z - place_at(uv).z;
        if behind > 0.0 && behind < (t - before) * 1.5 * max(abs(r.z), 0.3) + l.rays.w {
            // Narrow it down between the last two steps.
            var lo = before;
            var hi = t;
            for (var k = 0; k < 5; k += 1) {
                let m = (lo + hi) * 0.5;
                let w = start + r * m;
                if w.z > place_at(on_screen(w)).z {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            let hit = on_screen(start + r * hi);
            let border = min(hit, 1.0 - hit);
            let trust = saturate(min(border.x, border.y) / l.pools.w);
            return vec4(clamp(textureSampleLevel(picture, picture_sampler, hit, 0.0).rgb, vec3(0.0), vec3(8.0)), trust);
        }
        before = t;
        t *= grow;
    }
    return vec4(0.0);
}

// What there is where a ray finds nothing: the surroundings, else the light grid, else the sky,
// where the ray goes up to it. `world_r`: the ray's way in the world.
@if(MIRROR && !APPLY && !KEEP && !BLUR) fn elsewhere(p: vec3<f32>, n: vec3<f32>, world_r: vec3<f32>, rough: f32) -> vec4<f32> {
    let indoors = globals.vegas.snow.z > 0.5;
    var other = vec4(0.0);
    if l.pools.x > 0.5 && val(vv::MIRROR_CUBE) > 0.5 && l.cube.z > 0.5 {
        other = vec4(surroundings(world_r, rough) * val(vv::MIRROR_CUBE_MUCH), 1.0);
    } else {
        if val(vv::MIRROR_GRID) > 0.5 && grid.origin.w > 0.0 {
            other = along(grid, grid_light, grid_colour, picture_sampler, from_eye(p), world_r, val(vv::GRID_COLOUR));
            other = vec4(other.rgb * val(vv::MIRROR_GRID_MUCH), other.a);
        }
        if !indoors && val(vv::MIRROR_SKY) > 0.5 {
            let share = (1.0 - other.a) * smoothstep(-0.05, 0.1, world_r.y) * l.sky_top.w;
            other = vec4(other.rgb * other.a + mix(l.sky_low.rgb, l.sky_top.rgb, sqrt(saturate(world_r.y))) * share, other.a + share);
            other = vec4(other.rgb / max(other.a, 1.0e-4), other.a);
        }
    }
    if !indoors && val(vv::ROOF_ON) > 0.5 && val(vv::ROOF_MIRROR) > 0.5 {
        let seen = roof(eye_at() + from_eye(p), normalize(from_eye(n)));
        other = vec4(other.rgb * mix(1.0, mix(val(vv::ROOF_MIRROR_LEAST), 1.0, seen), smoothstep(0.0, 0.15, world_r.y)), other.a);
    }
    return other;
}

// rgb what the ray finds, times a how sure it is.
@if(MIRROR && !APPLY && !KEEP && !BLUR) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let p = place_at(in.uv);
    if p.z >= FAR {
        return vec4(0.0);
    }
    let s = shine(in.uv, p);
    if s.amount <= 0.001 {
        return vec4(0.0);
    }
    let turn = noise(floor(in.position.xy));
    let r = way_of(s, normalize(-p), turn);
    var found = vec4(0.0);
    if s.ray {
        found = march(p, s.n, r, turn.x);
    }
    let other = elsewhere(p, s.n, normalize(from_eye(r)), s.rough);
    let sure = found.a + (1.0 - found.a) * other.a;
    return vec4(found.rgb * found.a + other.rgb * other.a * (1.0 - found.a), sure);
}

@if(MIRROR && APPLY) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.position.xy);
    let scene = textureLoad(picture, px, 0);
    let here = depth_of(px);
    if here >= FAR {
        return scene;
    }
    let p = place(in.uv, here);
    let s = shine(in.uv, p);
    if s.amount <= 0.001 {
        return scene;
    }
    let got = gathered_at(in.uv, here, false);
    let sure = saturate(got.a);
    let found = got.rgb / max(got.a, 1.0e-4);
    let v = normalize(-p);
    let ndv = saturate(dot(s.n, v));
    if any(s.weight > vec3(0.0)) {
        // The engine's cube is on it already: what the ray found takes its place.
        let was = surroundings(normalize(from_eye(reflect(-v, s.n))), s.rough);
        return vec4(max(scene.rgb + s.weight * (found - was) * (saturate(s.amount) * sure), vec3(0.0)), scene.a);
    }
    var share = saturate(s.amount * gives_back(s.rough, ndv, s.f0)) * sure;
    // Under the way the surface really faces, no light comes.
    var colour = scene.rgb;
    let shaded = val(vv::MIRROR_SHADE) * (1.0 - s.mirror) * (1.0 - s.wet) * smoothstep(0.06, 0.42, s.rough);
    if l.pools.x > 0.5 && shaded > 0.0 {
        share *= mix(1.0, saturate(luma(colour) / max(luma(found) * val(vv::MIRROR_SHADE_AT), 1.0e-6)), shaded);
    }
    // A lamp's own highlight on a mirror: no more than what is round it, but for the share that stays.
    let spared = val(vv::MIRROR_LAMPS);
    if l.pools.x > 0.5 && spared < 1.0 && s.rough < 0.15 && share > 0.02 {
        var most = 0.0;
        for (var i = 0; i < 8; i += 1) {
            let a = f32(i) * PI / 4.0;
            let at = px + vec2<i32>(round(vec2(cos(a), sin(a)) * 6.0));
            if abs(depth_of(at) - here) < here * 0.05 + 4.0 {
                most = max(most, luma(textureLoad(picture, clamp(at, vec2(0), vec2<i32>(textureDimensions(picture)) - 1), 0).rgb));
            }
        }
        let own = luma(colour);
        if most > 0.0 && own > most {
            colour *= mix(1.0, mix(most / own, 1.0, spared), share);
        }
    }
    let on_top = select(0.0, val(vv::MIRROR_ADD), l.pools.x > 0.5);
    return vec4(colour * (1.0 - share * (1.0 - on_top)) + found * share, scene.a);
}

// The light grid (AmbientLightScreen, Inject, Propagate.frag): cells round the eye, two sizes of
// them side by side, that keep what light the surfaces seen in them send out and which way
// their walls lie. SCREEN looks at the picture, INJECT starts from what is kept and adds the
// lamps' light on the walls, SPREAD (FIRST: anew) passes it on from cell to cell, APPLY lays it
// on the picture.
@if(GRID) @group(1) @binding(0) var<uniform> grid: Grid;
@if(GRID) @group(1) @binding(1) var t0: texture_2d<f32>;
@if(GRID) @group(1) @binding(2) var t1: texture_2d<f32>;
@if(GRID) @group(1) @binding(3) var t2: texture_2d<f32>;
@if(GRID) @group(1) @binding(4) var t3: texture_2d<f32>;
@if(GRID) @group(1) @binding(5) var t4: texture_2d<f32>;

@if(GRID && !APPLY) struct Cells {
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
    @location(2) c: vec4<f32>,
    @if(!SCREEN) @location(3) d: vec4<f32>,
}

@if(GRID && !APPLY) fn read(t: texture_2d<f32>, uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(t, picture_sampler, uv, 0.0);
}

@if(GRID && SCREEN) @fragment
fn light_pass(in: FullscreenVertexOutput) -> Cells {
    var out: Cells;
    let cell = atlas_cell(in.position.xy);
    let fine = in.position.x >= 128.0;
    let corner = select(grid.origin, grid.origin1, fine);
    if corner.w <= 0.0 {
        return out;
    }
    let old = cell + select(grid.shift.xyz, grid.shift1.xyz, fine);
    if grid.shift.w > 0.5 && all(old >= vec3(0.0)) && all(old < DIMS) {
        let uv = cell_uv(old, select(0.0, 1.0, fine));
        out.a = read(t0, uv);
        out.b = read(t1, uv);
        out.c = read(t2, uv);
    }
    let size = corner.w;
    let centre = across(corner.xyz + (cell + 0.5) * size);
    let seen = vec3(dot(centre, l.right.xyz), dot(centre, l.up.xyz), -dot(centre, l.back.xyz));
    if seen.z < 0.5 * size {
        return out;
    }
    let middle = on_screen(seen);
    if any(middle < vec2(0.0)) || any(middle > vec2(1.0)) {
        return out;
    }
    let extent = 0.6 * size * l.proj.xy / (2.0 * seen.z);
    let low = centre - 0.5 * size;
    var sh = vec4(0.0);
    var colour = vec4(0.0);
    var walls = vec3(0.0);
    var hits = 0.0;
    var empty = 0.0;
    for (var i = 0; i < 16; i += 1) {
        let uv = middle + ((vec2(f32(i % 4), f32(i / 4)) + 0.5) * 0.5 - 1.0) * extent;
        if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
            continue;
        }
        let q = place_at(uv);
        let inside_it = from_eye(q) - low;
        if q.z < FAR && all(inside_it >= vec3(0.0)) && all(inside_it < vec3(size)) {
            let light = clamp(textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb, vec3(0.0), vec3(4.0));
            let b = luma(light);
            let n = across(normalize(from_eye(facing(uv, q))));
            sh += lobe(n) * b;
            colour += vec4(light, b);
            walls += abs(n);
            hits += 1.0;
        } else if q.z > seen.z + size {
            empty += 1.0;
        }
    }
    if hits + empty < 4.0 {
        return out;
    }
    let share = 1.44 / 16.0 * val(vv::GRID_SCREEN);
    out.a = mix(out.a, sh * share, 0.5);
    out.b = mix(out.b, colour * share, 0.5);
    out.c = mix(out.c, vec4(walls * (1.44 / 16.0), hits / 16.0), 0.5);
    return out;
}

@if(GRID && INJECT) @fragment
fn light_pass(in: FullscreenVertexOutput) -> Cells {
    var out: Cells;
    let cell = atlas_cell(in.position.xy);
    let fine = in.position.x >= 128.0;
    let corner = select(grid.origin, grid.origin1, fine);
    if corner.w <= 0.0 {
        return out;
    }
    let level = select(0.0, 1.0, fine);
    let uv = cell_uv(cell, level);
    out.a = read(t0, uv);
    out.c = read(t1, uv);
    let remembers = val(vv::GRID_WALLS) > 0.5;
    if remembers {
        out.b = read(t2, uv);
    }
    let centre = corner.xyz + (cell + 0.5) * corner.w;
    for (var k = 0u; k < u32(grid.lamps_in.x) && any(out.b.xyz > vec3(0.0)); k += 1u) {
        let lamp = grid.lamps[k];
        let to = across(lamp.xyz) - centre;
        let d = length(to);
        if d >= lamp.w + 0.5 * corner.w {
            continue;
        }
        let dir = select(vec3(0.0, 0.0, 1.0), to / d, d > 1.0e-3);
        var fall = saturate(1.0 - max(d - 0.5 * corner.w, 0.0) / lamp.w);
        fall *= fall;
        var through = 1.0;
        if val(vv::GRID_BLOCK) > 0.0 && d > corner.w {
            for (var s = 1; s <= 3; s += 1) {
                let c = floor((centre + to * (f32(s) / 4.0) - corner.xyz) / corner.w);
                if any(c < vec3(0.0)) || any(c >= DIMS) {
                    continue;
                }
                through *= 1.0 - saturate(dot(read(t2, cell_uv(c, level)).xyz, abs(dir)) * val(vv::GRID_BLOCK));
            }
        }
        let light = grid.lamp_light[k].rgb * (fall * through * min(dot(out.b.xyz, abs(dir)), 1.0) * 0.4 * grid.lamps_in.y);
        let b = luma(light);
        out.a += lobe(dir) * b;
        out.c += vec4(light, b);
    }
    return out;
}

@if(GRID && SPREAD) @fragment
fn light_pass(in: FullscreenVertexOutput) -> Cells {
    var out: Cells;
    let cell = atlas_cell(in.position.xy);
    let level = select(0.0, 1.0, in.position.x >= 128.0);
    let uv = cell_uv(cell, level);
    let blocked = read(t0, uv).xyz;
    for (var k = 0; k < 6; k += 1) {
        var way = vec3(0.0);
        way[k / 2] = select(1.0, -1.0, (k & 1) == 1);
        let from_cell = cell - way;
        if any(from_cell < vec3(0.0)) || any(from_cell >= DIMS) {
            continue;
        }
        let at = cell_uv(from_cell, level);
        var sent = max(dot(read(t1, at), basis(way)), 0.0) * val(vv::GRID_SPREAD);
        sent *= 1.0 - saturate(dot(blocked, abs(way)) * val(vv::GRID_BLOCK));
        out.a += lobe(way) * sent;
        let c = read(t3, at);
        out.c += vec4(c.rgb / max(c.a, 1.0e-5), 1.0) * sent;
    }
    out.b = out.a;
    out.d = out.c;
    @if(!FIRST) out.b += read(t2, uv);
    @if(!FIRST) out.d += read(t4, uv);
    return out;
}

@if(GRID && APPLY) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let here = depth_of(vec2<i32>(in.position.xy));
    if here >= l.bounce.z {
        return scene;
    }
    let p = place(in.uv, here);
    let light = light_at(grid, t0, t1, picture_sampler, from_eye(p), normalize(from_eye(facing(in.uv, p))), val(vv::GRID_COLOUR));
    return vec4(scene.rgb + light * grid.lamps_in.z * surface_colour(scene.rgb), scene.a);
}

// The clouds' shade on the ground (VolumetricCloudsComposite.frag), from the picture of it seen
// from above (vegas_clouds.wesl SHADE), on what faces the light.
@if(CLOUDS) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let here = depth_of(vec2<i32>(in.position.xy));
    if here >= FAR {
        return scene;
    }
    let p = place(in.uv, here);
    let n = facing(in.uv, p);
    let world_n = l.right.xyz * n.x + l.up.xyz * n.y - l.back.xyz * n.z;
    let eye = vec3(l.right.w, l.up.w, l.back.w);
    let at = (l.right.xyz * p.x + l.up.xyz * p.y - l.back.xyz * p.z).xz / 70.0;
    let range = val(vv::CLOUD_SHADE_RANGE);
    let texel = range / f32(textureDimensions(shade).x);
    let uv = (at + eye.xz / 70.0 - floor(eye.xz / 70.0 / texel) * texel) / range + 0.5;
    let border = min(uv, 1.0 - uv);
    let through = mix(1.0, textureSampleLevel(shade, picture_sampler, uv, 0.0).r, saturate(min(border.x, border.y) * 10.0));
    let much = l.clouds.w * smoothstep(0.0, 0.25, dot(world_n, l.clouds.xyz));
    return vec4(scene.rgb * mix(1.0, through, much), scene.a);
}
