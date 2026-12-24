// Vegas Shaders' ambient occlusion, bounce light and light in the air over what is on screen (UNOFFICIAL port of
// AmbientOcclusionEstimate.frag `GTAOValue`, BounceLightGather.frag and their combines;
// vegas_light.rs, docs/design/vegas-shaders.md), on the picture's linear light before the bloom
// and the tone mapping. One entry for three passes: GATHER at half size (rgb the light that
// bounces here, a how open a place is), BLUR along one way and then the other, and APPLY. The
// light in the air goes the same way (VolumetricLightMarch.frag, `CompositeAir`): SHAFTS (r the
// air the sun lights, g all of it), BLUR twice, and SHAFTS with APPLY; so do the reflections,
// MIRROR.
// `val` gives the menu's values (nvf_assets vegas_values.rs).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::globals::Globals;
import nvf_assets::first_person_depth::FIRST_PERSON_DEPTH_SHARE;
import nvf_assets::vegas_values as vv;
@if(SHAFTS && !APPLY) import bevy_pbr::render::mesh_view_types::{Lights, DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT};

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
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var gathered: texture_2d<f32>;
@if(MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var<uniform> globals: Globals;
@group(0) @binding(5) var<uniform> l: Light;

@if(SHAFTS && !APPLY) @group(1) @binding(0) var<uniform> lights: Lights;
@if(SHAFTS && !APPLY) @group(1) @binding(1) var shadow_maps: texture_depth_2d_array;
@if(SHAFTS && !APPLY) @group(1) @binding(2) var shadow_sampler: sampler_comparison;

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
    let d = textureLoad(depth, clamp(px, vec2(0), size - 1), 0);
    return select(l.proj.z / max(d, 1.0e-9), FAR, d <= 0.0 || d > 1.0 - FIRST_PERSON_DEPTH_SHARE);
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
    let t = 1.0 / vec2<f32>(textureDimensions(depth));
    let r = place_at(uv + vec2(t.x, 0.0)) - p;
    let left = p - place_at(uv - vec2(t.x, 0.0));
    let up = place_at(uv - vec2(0.0, t.y)) - p;
    let down = p - place_at(uv + vec2(0.0, t.y));
    let x = select(left, r, abs(r.z) < abs(left.z));
    let y = select(down, up, abs(up.z) < abs(down.z));
    let n = normalize(cross(x, y));
    return select(n, -n, dot(n, p) > 0.0);
}

fn noise(px: vec2<f32>) -> vec2<f32> {
    let a = fract(52.9829189 * fract(dot(px + 5.588238 * (l.proj.w % 8.0), vec2(0.06711056, 0.00583715))));
    let b = fract(52.9829189 * fract(dot(px.yx + 13.1 + 5.588238 * (l.proj.w % 8.0), vec2(0.06711056, 0.00583715))));
    return vec2(a, b);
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
    let open = saturate(sum * 0.5);
    return select(saturate(1.0 - (1.0 - open) * l.shade.y), pow(open, 1.5 * l.shade.y), l.bounce.w > 0.5);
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
    for (var i = 0; i < 8; i += 1) {
        let a = (f32(i) + turn.x) * (PI / 4.0);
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
        light += clamp(textureSampleLevel(picture, picture_sampler, uv, 1.0).rgb, vec3(0.0), vec3(4.0)) * weight;
        weights += weight;
    }
    // What would come from off the screen: the light seen here, and round about.
    let unknown = (8.0 - seen) * weights / max(seen, 1.0);
    light += mix(l.ambient.rgb, light / max(weights, 1.0e-4), seen / 8.0) * (unknown * l.ambient.w);
    return light * (0.25 * fade);
}

@if(GATHER) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let p = place_at(in.uv);
    if p.z >= max(OPEN_BY, l.bounce.z) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let n = facing(in.uv, p);
    let turn = noise(floor(in.position.xy));
    var open = 1.0;
    if l.shade.x > 0.0 && p.z < OPEN_BY {
        open = mix(openness(in.uv, p, n, turn), 1.0, saturate((p.z - OPEN_FROM) / (OPEN_BY - OPEN_FROM)));
    }
    var light = vec3(0.0);
    if l.bounce.x > 0.0 {
        light = bounce(p, n, turn);
    }
    return vec4(light, open);
}

// How much a place `other` deep counts for one `here` deep.
fn same(here: f32, other: f32) -> f32 {
    return 1.0 / (1.0 + abs(other - here) / max(here * 0.01, 2.0));
}

@if(BLUR) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(gathered));
    @if(ACROSS) let way = vec2(1.0, 0.0) / size;
    @if(!ACROSS) let way = vec2(0.0, 1.0) / size;
    let here = place_at(in.uv).z;
    var sum = textureSampleLevel(gathered, picture_sampler, in.uv, 0.0);
    var weights = 1.0;
    for (var i = 1; i <= 4; i += 1) {
        for (var side = -1.0; side <= 1.0; side += 2.0) {
            let uv = in.uv + way * (f32(i) * side);
            let w = exp(-f32(i * i) * 0.12) * pow(same(here, place_at(uv).z), 4.0);
            sum += textureSampleLevel(gathered, picture_sampler, uv, 0.0) * w;
            weights += w;
        }
    }
    return sum / weights;
}

// The four half-size places round here, those of the same surface.
@if(APPLY) fn gathered_at(uv: vec2<f32>, here: f32) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(gathered));
    let at = uv * size - 0.5;
    let base = floor(at);
    let f = at - base;
    var sum = vec4(0.0);
    var weights = 1.0e-5;
    for (var y = 0; y < 2; y += 1) {
        for (var x = 0; x < 2; x += 1) {
            let o = vec2(f32(x), f32(y));
            let w2 = mix(1.0 - f, f, o);
            let px = clamp(base + o, vec2(0.0), size - 1.0);
            let w = w2.x * w2.y * same(here, place_at((px + 0.5) / size).z) + 1.0e-5;
            sum += textureLoad(gathered, vec2<i32>(px), 0) * w;
            weights += w;
        }
    }
    return sum / weights;
}

@if(APPLY && !SHAFTS && !MIRROR) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let here = depth_of(vec2<i32>(in.position.xy));
    if here >= FAR {
        return scene;
    }
    let got = gathered_at(in.uv, here);
    let luma = dot(scene.rgb, vec3(0.2126, 0.7152, 0.0722));
    // Bright places keep more of their light.
    let least = l.shade.w;
    let open = mix(mix(l.shade.z, 1.0, got.a), 1.0, smoothstep(least * 0.5, least * 1.5 + 0.15, luma));
    let peak = max(max(scene.r, scene.g), max(scene.b, 0.0001));
    let lit = got.rgb * (scene.rgb / peak) * (0.6 * l.bounce.x);
    return vec4(scene.rgb * select(1.0, open, l.shade.x > 0.0) + lit, scene.a);
}

// How much of the light reaches a place in the air, by the sun's or the moon's shadow maps: the
// cascade a surface that deep would read, with no softening; lit beyond them.
@if(SHAFTS && !APPLY) fn lit_at(light: u32, world: vec3<f32>, z: f32) -> f32 {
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

@if(SHAFTS && !APPLY) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    // The sun's or the moon's light: the one whose shadows reach farthest.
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
    let size = vec2<f32>(textureDimensions(depth));
    let deep = min(depth_of(vec2<i32>(in.uv * size)), l.air.w);
    let one = place(in.uv, 1.0);
    let ray = l.right.xyz * one.x + l.up.xyz * one.y - l.back.xyz;
    let eye = vec3(l.right.w, l.up.w, l.back.w);
    let sigma = l.air.z * length(ray);
    let stride = deep / 16.0;
    let turn = noise(floor(in.position.xy)).x;
    var lit = 0.0;
    var all = 0.0;
    for (var i = 0; i < 16; i += 1) {
        let t = (f32(i) + turn) * stride;
        let left = exp(-sigma * t);
        var share = 1.0;
        if light >= 0 {
            share = lit_at(u32(light), eye + ray * t, t);
        }
        lit += share * left;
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
    let air = gathered_at(in.uv, depth_of(vec2<i32>(in.position.xy)));
    let one = place(in.uv, 1.0);
    let c = dot(normalize(l.right.xyz * one.x + l.up.xyz * one.y - l.back.xyz), l.sun.xyz);
    let g = l.sun.w;
    let phase = min((1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * c, 1.0e-4), 1.5), 8.0);
    let fade = l.sun_light.w;
    let dimmed = scene.rgb * (1.0 - l.air.y * fade * saturate(air.g - air.r));
    return vec4(dimmed + l.sun_light.rgb * (l.air.x * fade * phase * air.r), scene.a);
}

// 1 where a place is open to the rain, 0 under a roof (nvf_assets terrain_pbr.wesl
// `vegas_open_sky`, by the same map of what stands over the ground).
@if(MIRROR && !APPLY) fn open_cell(cell: vec2<i32>, y: f32) -> f32 {
    let c = ((cell % 48) + 48) % 48;
    let i = u32(c.x + 48 * c.y);
    let pair = unpack2x16unorm(globals.vegas.cover[i / 8u][(i / 2u) % 4u]);
    let top = select(pair.x, pair.y, (i & 1u) != 0u) * 8192.0 - 4096.0 + globals.vegas.cover_at.z;
    return 1.0 - saturate((top - y - 60.0) / 40.0);
}

@if(MIRROR && !APPLY) fn open_sky(at: vec3<f32>, normal: vec3<f32>) -> f32 {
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

// Reflections (ReflectionsTrace.frag, ReflectionsComposite.frag) of what is on screen: wet
// ground and walls, dry ground, floors indoors. rgb the light mirrored toward the eye, a what is
// left of the surface's own.
@if(MIRROR && !APPLY) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let none = vec4(0.0, 0.0, 0.0, 1.0);
    let p = place_at(in.uv);
    let seen = val(vv::MIRROR_SEEN);
    if p.z >= seen || p.z < 40.0 {
        return none;
    }
    let n = facing(in.uv, p);
    let world_n = l.right.xyz * n.x + l.up.xyz * n.y - l.back.xyz * n.z;
    let eye = vec3(l.right.w, l.up.w, l.back.w);
    let at = eye + l.right.xyz * p.x + l.up.xyz * p.y - l.back.xyz * p.z;
    let indoors = globals.vegas.snow.z > 0.5;
    let flat = smoothstep(0.7, 0.95, world_n.y);
    let wall = val(vv::MIRROR_WALLS) * 0.35 * (1.0 - smoothstep(0.3, 0.7, abs(world_n.y)));
    var wet = 0.0;
    if !indoors && globals.vegas.wet.x > 0.0 {
        wet = globals.vegas.wet.x * open_sky(at, world_n);
    }
    let dry = flat * select(val(vv::MIRROR_GROUND), val(vv::MIRROR_FLOORS), indoors);
    let much = (mix(dry, val(vv::MIRROR_RAIN) * flat, wet) + val(vv::MIRROR_RAIN) * wall * wet) * (1.0 - smoothstep(seen * 0.7, seen, p.z));
    let v = normalize(-p);
    let rough = mix(val(vv::MIRROR_ROUGH), val(vv::MIRROR_WET_ROUGH), wet);
    // Schlick, water's or a dielectric's, less on the rough.
    let f0 = mix(0.04, 0.02, wet);
    let share = saturate(much * (f0 + (max(1.0 - rough, f0) - f0) * pow(1.0 - saturate(dot(n, v)), 5.0)));
    if share < 0.002 {
        return none;
    }
    // A ray for this pixel, spread by the roughness.
    let turn = noise(floor(in.position.xy));
    let a = turn.x * 2.0 * PI;
    let spread = rough * rough * sqrt(turn.y / max(1.0 - turn.y, 0.05)) * 0.5;
    let side = normalize(cross(n, select(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), abs(n.x) > 0.9)));
    let bent = normalize(n + (side * cos(a) + cross(n, side) * sin(a)) * spread);
    var r = reflect(-v, bent);
    r = select(r, reflect(-v, n), dot(r, n) <= 0.02);
    let steps = val(vv::MIRROR_STEPS);
    let far = val(vv::MIRROR_FAR);
    // Steps that grow, from a thumb's width to the ray's reach.
    let grow = pow(far / 8.0, 1.0 / steps);
    var before = 0.0;
    var t = 8.0 * (0.6 + 0.8 * turn.x);
    var hit = vec3(-1.0);
    for (var i = 0.0; i < steps; i += 1.0) {
        let q = p + n * (0.002 * p.z) + r * t;
        if q.z <= l.proj.z {
            break;
        }
        let uv = vec2(q.x * l.proj.x, -q.y * l.proj.y) / q.z * 0.5 + 0.5;
        if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
            break;
        }
        let behind = q.z - place_at(uv).z;
        if behind > 0.0 && behind < (t - before) * 1.5 * max(abs(r.z), 0.3) + 16.0 * val(vv::MIRROR_THICK) {
            // Narrow it down between the last two steps.
            var lo = before;
            var hi = t;
            for (var k = 0; k < 5; k += 1) {
                let m = (lo + hi) * 0.5;
                let w = p + n * (0.002 * p.z) + r * m;
                let wuv = vec2(w.x * l.proj.x, -w.y * l.proj.y) / max(w.z, 1.0e-3) * 0.5 + 0.5;
                if w.z > place_at(wuv).z {
                    hi = m;
                } else {
                    lo = m;
                }
            }
            let w = p + n * (0.002 * p.z) + r * hi;
            hit = vec3(vec2(w.x * l.proj.x, -w.y * l.proj.y) / max(w.z, 1.0e-3) * 0.5 + 0.5, 1.0);
            break;
        }
        before = t;
        t *= grow;
    }
    let world_r = l.right.xyz * r.x + l.up.xyz * r.y - l.back.xyz * r.z;
    // Nothing on screen: the sky, where the ray goes up to it; indoors nothing is mirrored.
    var trust = 0.0;
    var other = vec4(0.0);
    if !indoors && val(vv::MIRROR_SKY) > 0.5 {
        other = vec4(mix(l.sky_low.rgb, l.sky_top.rgb, sqrt(saturate(world_r.y))), smoothstep(-0.05, 0.1, world_r.y) * l.sky_top.w);
    }
    var light = vec3(0.0);
    if hit.z > 0.0 {
        let border = min(hit.xy, 1.0 - hit.xy);
        trust = saturate(min(border.x, border.y) * 12.0);
        light = clamp(textureSampleLevel(picture, picture_sampler, hit.xy, 0.0).rgb, vec3(0.0), vec3(8.0));
    }
    let much_seen = trust + (1.0 - trust) * other.a;
    let mirrored = light * trust + other.rgb * other.a * (1.0 - trust);
    return vec4(mirrored * share, 1.0 - share * much_seen);
}

@if(MIRROR && APPLY) @fragment
fn light_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let here = depth_of(vec2<i32>(in.position.xy));
    if here >= FAR {
        return scene;
    }
    let got = gathered_at(in.uv, here);
    return vec4(scene.rgb * got.a + got.rgb, scene.a);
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
