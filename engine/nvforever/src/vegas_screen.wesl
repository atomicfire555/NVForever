// Vegas Shaders' weather and camera effects that draw over the finished picture (UNOFFICIAL
// port; vegas_screen.rs, docs/design/vegas-shaders.md): motion blur when the view turns
// (MotionBlur.fx.hlsl), fog (VolumetricFog.fx.hlsl), dust motes (DustMotes.fx.hlsl), the
// sandstorm (SandstormReference.frag), gun smoke (GunSmokeHalf.comp), falling snow
// (Snow.fx.hlsl) and rain (Precipitations.fx.hlsl). `val` gives the menu's values (nvf_assets
// vegas_values.rs), which start as Vegas Shaders' defaults. The picture here is linear light,
// already tone mapped.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::globals::Globals;
import nvf_assets::first_person_depth::unsqueeze;
import nvf_assets::sky_from::sky_from;
import nvf_assets::vegas_values as vv;

@if(SUN_SHADOWS) import bevy_pbr::render::mesh_view_types::{Lights, DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT};

struct Screen {
    // x: the storm, y: the rain, z: the snow, each 0..1; w: the near plane.
    amount: vec4<f32>,
    // x, y: the projection's x and y scale; z: how far off the game's picture ends, by which Vegas
    // Shaders' fog measures; w: seconds.
    proj: vec4<f32>,
    // The view's right, up and back in the world; w: the eye.
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // xy: the turn's blur, in texture coordinates; z: the storm's speed (units a second).
    turn: vec4<f32>,
    // xyz: the wind's direction (level, unit).
    wind: vec4<f32>,
    // The sun's direction, and w: how much of a day it is.
    sun: vec4<f32>,
    // Linear light: the sun's, the dust's ambient light, and the snow's.
    sun_light: vec4<f32>,
    ambient: vec4<f32>,
    snow: vec4<f32>,
    // x: whether there is fog; y: how much of a day it is.
    fog: vec4<f32>,
    // Linear light: the fog's colour, and the sky's at the horizon; w what Vegas Shaders' light is
    // times before its curve (vegas_level.rs `exposed`), 0 while NVForever tone maps.
    fog_colour: vec4<f32>,
    // The sun as the fog glows round it; w: Vegas Shaders' light in the picture's units before its
    // curve.
    fog_sun: vec4<f32>,
    horizon: vec4<f32>,
    // Dust motes. x: the chance a cell holds one (0: none), y: a clock that wraps at 1, z: the
    // lamps, w: how much a pixel spans at distance 1.
    motes: vec4<f32>,
    // The eye among the drifting cells (whole cells wrap at 64); w: the lamps a storm has.
    motes_eye: vec4<f32>,
    // Gun smoke. x: puffs, y: smoke in the room, z: sparks; then a ball round the puffs, and the last muzzle flash
    // (w its strength).
    smoke: vec4<f32>,
    smoke_ball: vec4<f32>,
    flash: vec4<f32>,
    // The gun (GunSurface.comp, GunVolume.comp): the muzzle and how hot the barrel glows; the way
    // it points and how far back along it the glow reaches; the shimmer, the shot's ripple and its
    // reach, in pixels at 1080 lines.
    gun: vec4<f32>,
    gun_out: vec4<f32>,
    gun_air: vec4<f32>,
    // The fog (vegas_screen.rs `air` says what stands where).
    air: array<vec4<f32>, 15>,
    // The nearest lamps, from the eye: w their reach; and their light.
    lamps: array<vec4<f32>, 8>,
    lamp_light: array<vec4<f32>, 8>,
    // Puffs: centre and radius; density, age (0 new, 1 gone), 1 for a wisp.
    puffs: array<vec4<f32>, 32>,
    puff_look: array<vec4<f32>, 32>,
    // Sparks: where and how big; where last frame, and what is left of its life.
    sparks: array<vec4<f32>, 24>,
    spark_from: array<vec4<f32>, 24>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> s: Screen;
@if(MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var<uniform> globals: Globals;

const PI: f32 = 3.14159265;

@if(SUN_SHADOWS) @group(1) @binding(0) var<uniform> lights: Lights;
@if(SUN_SHADOWS) @group(1) @binding(1) var shadow_maps: texture_depth_2d_array;
@if(SUN_SHADOWS) @group(1) @binding(2) var shadow_sampler: sampler_comparison;

fn val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

// Three values in a row as a colour, from display values to linear light.
fn colour_of(i: u32) -> vec3<f32> {
    return pow(vec3(val(i), val(i + 1u), val(i + 2u)), vec3(2.2));
}

fn hash13(q: vec3<f32>) -> f32 {
    var p = fract(q * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}

fn value_noise(x: vec3<f32>) -> f32 {
    let i = floor(x);
    var f = x - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(mix(hash13(i), hash13(i + vec3(1.0, 0.0, 0.0)), f.x), mix(hash13(i + vec3(0.0, 1.0, 0.0)), hash13(i + vec3(1.0, 1.0, 0.0)), f.x), f.y),
        mix(mix(hash13(i + vec3(0.0, 0.0, 1.0)), hash13(i + vec3(1.0, 0.0, 1.0)), f.x), mix(hash13(i + vec3(0.0, 1.0, 1.0)), hash13(i + vec3(1.0, 1.0, 1.0)), f.x), f.y),
        f.z,
    );
}

fn billows(p: vec3<f32>) -> f32 {
    return value_noise(p) * 0.55 + value_noise(p * 2.03 + 17.1) * 0.3 + value_noise(p * 4.01 + 41.7) * 0.15;
}

// 1 where a point is open to the sky (vegas_weather.rs `Cover`; terrain_pbr.wesl reads the
// same map for the wet ground).
fn open_sky(p: vec3<f32>) -> f32 {
    if globals.vegas.cover_at.w < 0.5 {
        return 1.0;
    }
    let cell = vec2<i32>(floor(p.xz / 48.0));
    let from_corner = cell - vec2<i32>(globals.vegas.cover_at.xy);
    if any(from_corner < vec2(0)) || any(from_corner > vec2(47)) {
        return 1.0;
    }
    let c = ((cell % 48) + 48) % 48;
    let i = u32(c.x + 48 * c.y);
    let pair = unpack2x16unorm(globals.vegas.cover[i / 8u][(i / 2u) % 4u]);
    let top = select(pair.x, pair.y, (i & 1u) != 0u) * 8192.0 - 4096.0 + globals.vegas.cover_at.z;
    return 1.0 - saturate((top - p.y - 20.0) / 20.0);
}

// The picture blurred along the turn: twelve mirrored pairs, heavier outwards.
fn turned(uv: vec2<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    var weights = 0.0;
    for (var i = 0; i < 12; i += 1) {
        let f = f32(i);
        // (GaussianWeight 6: `turn.w` 180.)
        let w = exp((f * f - 121.0) / s.turn.w);
        let at = s.turn.xy * (f / 24.0);
        sum += (textureSampleLevel(picture, picture_sampler, uv + at, 0.0).rgb + textureSampleLevel(picture, picture_sampler, uv - at, 0.0).rgb) * w;
        weights += 2.0 * w;
    }
    return sum / weights;
}

fn phase(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * c, 1e-4), 1.5));
}

// Light that Vegas Shaders adds before its tone mapping, as the picture here has it after (EARLY:
// it is before it here too, and the fog is worked out in Vegas Shaders' own units).
@if(EARLY) fn mapped(c: vec3<f32>) -> vec3<f32> {
    return c;
}

@if(!EARLY) fn mapped(c: vec3<f32>) -> vec3<f32> {
    if s.horizon.w <= 0.0 {
        return c;
    }
    let y = max(dot(c, vec3(0.2126, 0.7152, 0.0722)), 1.0e-5);
    return min(c * ((1.0 - exp(-y * s.horizon.w)) / y), vec3(1.0));
}

// Vegas Shaders' fog (VolumetricFog.fx.hlsl `ModernFogTerms` and `LegacyFogTerms`): patches that
// drift, thicker at dawn and dusk, thinner upward, lit toward a low sun, a tint with distance and a
// softened horizon. `s.air` holds its values for the hour and the place (vegas_screen.rs `air`).
fn thin_with_height(from_y: f32, to_y: f32, by: f32, ground: f32) -> f32 {
    // The mean of exp(-by * height) between two heights.
    let a = clamp(by * (from_y - ground), -4.0, 60.0);
    let b = clamp(by * (to_y - ground), -4.0, 60.0);
    return select((exp(-a) - exp(-b)) / (b - a), exp(-a), abs(b - a) < 0.01);
}

// How much of a layer that ends upward is between two heights, on the average.
fn layer_share(from_y: f32, to_y: f32) -> f32 {
    let thin = s.air[3].y;
    let a = from_y - s.air[3].x;
    let b = to_y - s.air[3].x;
    if abs(b - a) < 1.0 {
        return exp(-max(0.5 * (a + b), 0.0) * thin);
    }
    let fa = select(-exp(-a * thin) / thin, a - 1.0 / thin, a <= 0.0);
    let fb = select(-exp(-b * thin) / thin, b - 1.0 / thin, b <= 0.0);
    return saturate((fb - fa) / (b - a));
}

fn desaturated(c: vec3<f32>, colour: f32) -> vec3<f32> {
    return max(mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, colour), vec3(0.0));
}

// The haze round the room's lamps (`LampHazeLight`): each lamp's light along the part of the ray
// within its reach, a bright core dimming outward.
fn lamp_haze(dir: vec3<f32>, dist: f32) -> vec3<f32> {
    let g = s.air[10].z;
    let core = s.air[10].y;
    var sum = vec3(0.0);
    for (var i = 0u; i < u32(s.air[10].w); i += 1u) {
        let lamp = s.lamps[i];
        let t0 = dot(lamp.xyz, dir);
        let h2 = max(dot(lamp.xyz, lamp.xyz) - t0 * t0, 0.0);
        let r2 = lamp.w * lamp.w;
        if h2 >= r2 {
            continue;
        }
        let chord = sqrt(r2 - h2);
        let sa = max(t0 - chord, 0.0) - t0;
        let sb = min(t0 + chord, dist) - t0;
        if sb <= sa {
            continue;
        }
        let e2 = core * core * r2;
        let hp = sqrt(h2 + e2);
        let pa = atan(sa / hp);
        let pb = atan(sb / hp);
        let w = e2 / (r2 + e2);
        let along = max(e2 / hp * (pb - pa) - w * (sb - sa), 0.0) / ((1.0 - w) * sqrt(e2));
        let middle = hp * tan(0.5 * (pa + pb));
        sum += s.lamp_light[i].rgb * (along * min(phase(-middle / sqrt(h2 + middle * middle + 1.0e-4), g) * 4.0 * PI, 8.0));
    }
    return sum;
}

fn old_fog(colour: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, far: f32) -> vec3<f32> {
    let end = s.proj.z;
    let dist = min(far, end);
    let depth = dist / end;
    let out_there = s.air[9].w;
    let old = s.air[11];
    let plain = s.air[12];
    let high = s.air[13];
    let look = s.air[14];
    let power = old.w;
    let start = s.air[1].z;
    let reach = max(dist - start, 0.0);
    let wide = high.w * mix(0.005, 1.0, out_there);
    let whole = pow(depth, power) * end / wide;
    let near = pow(reach / end, power) * end / wide;
    let at_y = eye.y + dir.y * dist;
    let strength = old.x;
    let toward = dot(dir, s.sun.xyz) * 0.5 + 0.5;
    let low = 1.0 - saturate(s.sun.y);
    let glow = s.fog_sun.rgb * s.sun.w * (pow(toward, 2.0 + 8.0 * depth) * low * low * 100.0 * s.air[9].z);
    let sky = mix(s.air[8].rgb, s.horizon.rgb, out_there);
    let pure = s.air[8].rgb;
    let far_share = select(0.0, sqrt(smoothstep(s.air[7].y, 1.0, depth)), out_there > 0.5);
    let hides = old.z * (1.0 - far_share * s.sun.w);
    // The plain fog.
    let plain_colour = desaturated(mix(sky, pure, saturate(pow(strength, plain.z))), plain.w / (1.0 + strength));
    let thick = strength * exp(-at_y / (80000.0 * plain.x)) * near * 1.0e-4;
    var out = mix(colour, colour * exp(-thick * hides) + plain_colour * (1.0 - exp(-thick * old.y)), plain.y);
    let softens = far_share * s.air[7].z * saturate(exp(-at_y / (80000.0 * max(s.air[7].w, 1.0e-3))));
    out = mix(out, sky, saturate(softens));
    // The height fog.
    let high_colour = desaturated(mix(sky, pure, saturate(pow(strength, look.z))) + glow, look.x / (1.0 + strength));
    let bend = 1.5 / (power * high.y) * 1.0e-4;
    let lies = strength * high.x * select(1.0, saturate(reach / max(dist, 1.0e-3)), start > 0.0) * whole * thin_with_height(eye.y, at_y, bend, -10000.0 + high.z * 1000.0) * 1.0e-5;
    out = out * mix(1.0, saturate(1.0 - lies * hides), look.w) + high_colour * (saturate(lies * look.y) * look.w);
    return max(mix(colour, mapped(out), s.air[4].w), vec3(0.0));
}

// How much of the air along the view the sun (or the moon) lights, by its shadow maps, beyond
// which all of it is lit (`ShadowStrength`; VolumetricFog.fx.hlsl `SunVisibility`).
@if(SUN_SHADOWS) fn sunlit(eye: vec3<f32>, dir: vec3<f32>, dist: f32, pixel: vec2<f32>) -> f32 {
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
    if light < 0 {
        return 1.0;
    }
    let l = u32(light);
    let deep = max(dot(dir, -s.back.xyz), 0.05);
    let span = min(dist, reach / deep);
    let turn = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))));
    var seen = 0.0;
    for (var k = 0; k < 16; k += 1) {
        let t = (f32(k) + turn) / 16.0 * span;
        let z = t * deep;
        var i = 0u;
        while i < lights.directional_lights[l].num_cascades && z >= lights.directional_lights[l].cascades[i].far_bound {
            i += 1u;
        }
        if i >= lights.directional_lights[l].num_cascades {
            seen += 1.0;
            continue;
        }
        let at = eye + dir * t + lights.directional_lights[l].shadow_depth_bias * lights.directional_lights[l].direction_to_light;
        let clip = lights.directional_lights[l].cascades[i].clip_from_world * vec4(at, 1.0);
        let ndc = clip.xyz / max(clip.w, 1.0e-6);
        if any(ndc.xy < vec2(-1.0)) || ndc.z < 0.0 || any(ndc > vec3(1.0)) {
            seen += 1.0;
            continue;
        }
        seen += textureSampleCompareLevel(shadow_maps, shadow_sampler, ndc.xy * vec2(0.5, -0.5) + 0.5, i32(lights.directional_lights[l].depth_texture_base_index + i), ndc.z);
    }
    return (seen / 16.0 * span + dist - span) / max(dist, 1.0);
}

// `edge`: whether the sky shows right beside this bit of land.
fn fog(colour: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, far: f32, edge: bool, pixel: vec2<f32>) -> vec3<f32> {
    let kind = s.air[8].w;
    if kind > 2.5 {
        return old_fog(colour, eye, dir, far);
    }
    let classic = kind > 1.5;
    let end = s.proj.z;
    let dome = far >= sky_from(dir.y);
    let outdoors = s.air[9].w > 0.5;
    let dist = min(far, end);
    let depth = dist / end;
    let start = s.air[1].z;
    let layered = s.air[3].y > 0.0;
    var patches = 0.5;
    if !dome {
        let reach = min(dist, 12000.0);
        let near = min(300.0, reach);
        let drift = vec3(s.air[1].x, 0.0, s.air[1].y);
        if classic {
            patches = billows((eye + dir * dist + drift) * s.air[0].w);
        } else {
            var sum = vec2(0.0);
            for (var i = 0; i < 4; i += 1) {
                let p = eye + dir * mix(near, reach, (f32(i) + 0.5) / 4.0);
                let w = select(1.0, exp(-max(p.y - s.air[3].x, 0.0) * s.air[3].y), layered);
                sum += vec2(billows((p + drift) * s.air[0].w), 1.0) * w;
            }
            patches = select(0.5, sum.x / sum.y, sum.y > 1.0e-6);
        }
        patches = saturate((patches - 0.5) * 1.8 + 0.5);
    }
    let density = max(s.air[0].x * mix(1.0, patches, select(s.air[0].z, 0.0, dome)) + s.air[0].y, 0.0);
    // How much air there is: flat, and thinner upward, by what is asked of each.
    let run = pow(max(dist - start, 0.0) / end, s.air[1].w) * end * density * 1.0e-5;
    let at_y = eye.y + dir.y * dist;
    var bent = 0.0;
    if layered {
        bent = run * layer_share(eye.y + dir.y * min(dist, start), at_y);
    } else if s.air[2].x > 0.0 {
        bent = run * thin_with_height(eye.y, at_y, s.air[2].y, s.air[2].z);
    }
    let upward = s.air[2].x;
    let least = s.air[2].w;
    let flat_hides = 1.0 - exp(-s.air[3].z * run);
    let flat_adds = 1.0 - exp(-s.air[3].w * run);
    let hides = max(mix(flat_hides, 1.0 - exp(-s.air[3].z * bent), upward), flat_hides * least);
    let adds = max(mix(flat_adds, 1.0 - exp(-s.air[3].w * bent), upward), flat_adds * least);
    // Toward a low sun it glows; rolled off where the picture is tone mapped already.
    let toward = dot(dir, s.sun.xyz) * 0.5 + 0.5;
    let low = 1.0 - saturate(s.sun.y);
    // (By the weather's glare, and closer round the sun the farther off.)
    let glare = s.air[9].x / (1.0 + 2.0 * density);
    let gathers = mix(glare, max(2.0 * glare, 10.0), depth);
    var glow = s.fog_sun.rgb * s.sun.w * (pow(toward, s.air[5].z + gathers) * low * low * 100.0 * s.air[9].z) * select(1.0, 0.0, dome && !classic);
    @if(SUN_SHADOWS) if outdoors && val(vv::FOG_SHADOW) > 0.0 && max(glow.r, max(glow.g, glow.b)) > 1.0e-4 {
        glow *= mix(1.0, sunlit(eye, dir, dist, pixel), val(vv::FOG_SHADOW));
    }
    var tint = mix(s.fog_colour.rgb, s.air[8].rgb, saturate(pow(density, 6.0))) + glow / select(1.0 + max(glow.r, max(glow.g, glow.b)), 1.0, s.horizon.w > 0.0);
    tint = desaturated(tint, s.air[5].x / (1.0 + density)) * s.air[4].rgb;
    let mask = select(1.0, s.air[5].y, dome);
    var keeps = mix(1.0, saturate(1.0 - hides), mask);
    var gives = tint * (saturate(adds) * mask);
    if s.air[10].x > 0.0 {
        gives += lamp_haze(dir, dist) * (s.air[10].x * density * s.air[3].w * mask);
    }
    // The distance tint, and the horizon softened.
    if outdoors && !dome {
        let away = smoothstep(s.air[7].x, 1.0, depth) * s.air[6].w * mask;
        let scale = mix(vec3(1.0), saturate(s.air[6].rgb), saturate(away));
        gives *= scale;
        let kept = keeps * scale;
        var softens = saturate(sqrt(smoothstep(s.air[7].y, 1.0, depth)) * s.air[7].z * saturate(exp(-at_y / (80000.0 * max(s.air[7].w, 1.0e-3)))));
        if edge {
            // The land's edge against the sky (`EdgeAA`).
            softens = 1.0 - (1.0 - softens) * (1.0 - s.air[5].w * saturate(dot(colour, vec3(0.2126, 0.7152, 0.0722))));
        }
        let out = colour * kept * (1.0 - softens) + mapped(mix(gives, s.horizon.rgb, softens));
        return max(mix(colour, out, s.air[4].w), vec3(0.0));
    }
    if classic && dome {
        let softens = saturate(s.air[7].z * saturate(exp(-at_y / (80000.0 * max(s.air[7].w, 1.0e-3)))));
        keeps *= 1.0 - softens;
        gives = mix(gives, s.horizon.rgb, softens);
    }
    return max(mix(colour, colour * keeps + mapped(gives), s.air[4].w), vec3(0.0));
}

fn hash43(q: vec3<f32>) -> vec4<f32> {
    var p = fract(q.xyzx * vec4(0.1031, 0.1030, 0.0973, 0.1099));
    p += dot(p, p.wzxy + 33.33);
    return fract((p.xxyz + p.yzzw) * p.zywx);
}

fn wave(x: vec3<f32>) -> vec3<f32> {
    let t = abs(fract(x) * 2.0 - 1.0) * 2.0 - 1.0;
    return t * (1.5 - 0.5 * t * t);
}

// Specks of dust seen where a lamp's light falls on them: a walk through 40-unit cells of the
// drifting air, one speck to a cell at most.
fn motes(dir: vec3<f32>, far: f32) -> vec3<f32> {
    let reach = val(vv::MOTES_FAR);
    let end = min(far, reach);
    let count = u32(s.motes.z);
    var a = end;
    var b = 24.0;
    for (var i = 0u; i < count; i += 1u) {
        let lamp = s.lamps[i];
        let along = dot(lamp.xyz, dir);
        let inside = along * along - (dot(lamp.xyz, lamp.xyz) - lamp.w * lamp.w);
        if inside > 0.0 {
            a = min(a, max(along - sqrt(inside), 24.0));
            b = max(b, min(along + sqrt(inside), end));
        }
    }
    // The sun is on them everywhere under the open sky (`SunShare`).
    let sunny = val(vv::MOTES_SUN) * s.sun.w;
    if sunny > 0.0 {
        a = min(a, 24.0);
        b = end;
    }
    if b <= a {
        return vec3(0.0);
    }
    let start = s.motes_eye.xyz + dir * a;
    var cell = floor(start / 40.0);
    let way = select(vec3(-1.0), vec3(1.0), dir >= vec3(0.0));
    let inverse = 1.0 / max(abs(dir), vec3(1.0e-5));
    var next = a + ((cell + max(way, vec3(0.0))) * 40.0 - start) * way * inverse;
    let stride = 40.0 * inverse;
    var best = 0.0;
    var at = vec3(0.0);
    var chosen = vec4(0.0);
    for (var k = 0; k < 80; k += 1) {
        let random = hash43(cell - 64.0 * floor(cell / 64.0));
        if random.w < s.motes.x {
            let wobble = wave(s.motes.y * (1.0 + floor(random.yzx * 3.0)) + fract(random.zxy * 7.31));
            let p = (cell + 0.2 + 0.6 * random.xyz + 0.13 * wobble) * 40.0 - s.motes_eye.xyz;
            let along = dot(p, dir);
            let across = p - dir * along;
            let pixel = max(along, 1.0) * s.motes.w;
            let size = val(vv::MOTES_SIZE) / pixel;
            let width = clamp(size, 0.8, 1.25) * pixel;
            let covers = min(size / 0.8, 1.0) * exp(-2.0 * dot(across, across) / (width * width));
            if along > 24.0 && along < end && covers > best {
                best = covers;
                at = p;
                chosen = random;
            }
        }
        let leaves = min(next.x, min(next.y, next.z));
        if leaves > b {
            break;
        }
        let move_on = select(vec3(0.0), vec3(1.0), next <= vec3(leaves));
        cell += move_on * way;
        next += move_on * stride;
    }
    if best < 1.0e-3 {
        return vec3(0.0);
    }
    // The share a speck sends on toward the eye: the light's angle, by how much they glint.
    let g = val(vv::MOTES_GLINT);
    var light = vec3(0.0);
    for (var i = 0u; i < count; i += 1u) {
        let from_lamp = at - s.lamps[i].xyz;
        let d = length(from_lamp);
        let x = saturate(d / max(s.lamps[i].w, 1.0));
        let c = dot(from_lamp / max(d, 1.0e-3), -dir);
        light += s.lamp_light[i].rgb * ((1.0 - x * x) * min((1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * c, 1.0e-4), 1.5), 8.0));
    }
    if sunny > 0.0 {
        let c = dot(dir, s.sun.xyz);
        let from_sky = open_sky(at + vec3(s.right.w, s.up.w, s.back.w));
        light += s.sun_light.rgb * (sunny * from_sky * min((1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * c, 1.0e-4), 1.5), 8.0));
    }
    let along = dot(at, dir);
    let twinkle = 0.55 + 1.2 * pow(0.5 + 0.5 * wave(vec3(s.motes.y * (2.0 + floor(fract(chosen.w * 91.3) * 4.0)) + fract(chosen.x * 53.1))).x, 6.0);
    return min(light, vec3(2.0)) * (select(1.0, s.horizon.w, s.horizon.w > 0.0) * 0.5 * val(vv::MOTES_LIGHT) * best * twinkle * smoothstep(24.0, 48.0, along) * (1.0 - smoothstep(0.7 * reach, reach, along)));
}

// Gun smoke: each puff a ball of billowing noise, read at three places along the view.
fn smoke(colour: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, far: f32) -> vec3<f32> {
    let ball = s.smoke_ball.xyz - eye;
    let middle = dot(ball, dir);
    if dot(ball, ball) - middle * middle > s.smoke_ball.w * s.smoke_ball.w || middle < -s.smoke_ball.w {
        return colour;
    }
    let facing = dot(dir, s.sun.xyz);
    let sunlit = s.sun_light.rgb * (s.sun.w * (0.28 + 0.78 * 3.2 * mix(phase(facing, -0.22), phase(facing, 0.62), 0.6)) * 0.8);
    let open = max(s.ambient.rgb, vec3(0.036, 0.039, 0.045)) * 0.85 + sunlit;
    var through = 1.0;
    var added = vec3(0.0);
    for (var i = 0u; i < u32(s.smoke.x); i += 1u) {
        let puff = s.puffs[i];
        let look = s.puff_look[i];
        let c = puff.xyz - eye;
        let along = dot(c, dir);
        let across2 = dot(c, c) - along * along;
        let reach = puff.w * 1.45;
        if across2 >= reach * reach || along < -reach {
            continue;
        }
        let half = sqrt(reach * reach - across2);
        let wisp = look.z > 0.5;
        let age = look.y;
        let scale = select(0.105, 0.11 - 0.045 * age, wisp) * 6.0;
        let rise = vec3(0.0, -s.proj.w * 0.24 - age * 0.35, 0.0) * 6.0;
        var thick = 0.0;
        for (var k = 0; k < 3; k += 1) {
            let t = along + half * (f32(k) - 1.0) * 0.6;
            let near = smoothstep(select(2.0, 1.0, wisp), select(8.5, 4.5, wisp), t);
            let p = eye + dir * max(t, 0.0);
            let off = length(p - puff.xyz) / reach;
            let n = billows(p * scale + rise);
            let edge = 0.92 + (n - 0.46) * (0.48 + select(0.22, 0.36, wisp) * age);
            let round = 1.0 - smoothstep(select(0.18, 0.10, wisp), max(edge, 0.25), off);
            let billow = smoothstep(0.22 + 0.14 * age, 0.78, n * 0.78 + round * 0.35);
            thick += round * billow * near * saturate((far + 0.25 - t) / max(puff.w * 0.45, 0.35));
        }
        let a = 1.0 - exp(-look.x * thick * (half / reach) * 1.1);
        if a > 0.001 {
            let glow = vec3(1.0, 0.54, 0.18) * (s.flash.w * 1.6 / (1.0 + 0.012 * dot(puff.xyz - s.flash.xyz, puff.xyz - s.flash.xyz)));
            let tint = select(mix(vec3(0.86, 0.87, 0.90), vec3(0.78, 0.81, 0.86), age), vec3(0.79, 0.84, 0.92), wisp);
            // White smoke, brighter than what it hangs before, as after Vegas Shaders' tone
            // mapping; the lamps near a puff light it too.
            let lit = open + look.w;
            let bright = mix(vec3(dot(lit, vec3(0.2126, 0.7152, 0.0722))), lit, 0.5) * 1.7;
            let air = bright / (1.0 + 0.7 * max(bright.r, max(bright.g, bright.b)));
            added += through * a * (tint * air + glow);
            through *= 1.0 - a;
        }
    }
    return colour * through + added;
}

// Smoke that has gathered in a room: thin billows, thicker with the distance.
fn room(colour: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, far: f32) -> vec3<f32> {
    let dist = min(far, 1200.0);
    let drift = vec3(0.0, -s.proj.w * 3.0, s.proj.w * 2.0);
    let n = 0.5 * billows((eye + dir * dist * 0.35 + drift) / 90.0) + 0.5 * billows((eye + dir * dist * 0.8 + drift) / 130.0);
    let a = 1.0 - exp(-s.smoke.y * dist / 1200.0 * 0.55 * smoothstep(0.15, 0.85, n));
    let light = max(s.ambient.rgb, vec3(0.036, 0.039, 0.045)) * 1.4;
    return mix(colour, light / (1.0 + 0.7 * max(light.r, max(light.g, light.b))), a);
}

// Where a place in the world stands on the picture; z its depth from the eye.
fn on_screen(at: vec3<f32>) -> vec3<f32> {
    let rel = at - vec3(s.right.w, s.up.w, s.back.w);
    let z = -dot(rel, s.back.xyz);
    let ndc = vec2(dot(rel, s.right.xyz) * s.proj.x, dot(rel, s.up.xyz) * s.proj.y) / max(z, 1.0e-3);
    return vec3(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, z);
}

// The air over a hot barrel, and the ripple a shot sends out: how far the picture is pushed.
fn shimmer(uv: vec2<f32>) -> vec2<f32> {
    let muzzle = on_screen(s.gun.xyz);
    if muzzle.z < 1.0 {
        return vec2(0.0);
    }
    let size = vec2<f32>(textureDimensions(picture));
    let scale = size.y / 1080.0;
    let pix = (uv - muzzle.xy) * size / scale;
    let time = s.proj.w;
    var push = vec2(0.0);
    if s.gun_air.x > 0.02 {
        let rear = on_screen(s.gun.xyz - s.gun_out.xyz * 14.0);
        let barrel = select((rear.xy - muzzle.xy) * size / scale, vec2(0.0), rear.z < 1.0);
        let rel = pix - barrel * saturate(dot(pix, barrel) / max(dot(barrel, barrel), 1.0));
        let rise = -rel.y / 95.0;
        let plume = smoothstep(0.0, 0.14, rise) * (1.0 - smoothstep(0.62, 1.0, rise)) * exp(-rel.x * rel.x / 784.0);
        let near = max(exp(-dot(rel, rel) / 784.0), plume);
        push += vec2(sin(rel.x * 0.10 + rise * 14.0 - time * 16.0), 0.42 * sin(rel.x * 0.16 - rise * 19.0 + time * 12.0)) * s.gun_air.x * near;
    }
    if s.gun_air.y > 0.02 {
        let d = length(pix);
        let reach = s.gun_air.z;
        let ring = exp(-(d - reach * 0.35) * (d - reach * 0.35) / (reach * reach * 0.32));
        push += pix / max(d, 1.0) * ((sin(d / reach * 12.0 - time * 44.0) + 0.45 * sin(d / reach * 21.0 + time * 28.0)) * s.gun_air.y * ring);
    }
    return push * scale / size;
}

// The barrel's own light as it heats: cherry, orange, yellow. `at` is a place on the gun, `c` its
// colour there: wood and leather stay cool.
fn barrel_glow(at: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let off = at - s.gun.xyz;
    let along = -dot(off, s.gun_out.xyz);
    let back = s.gun_out.w;
    let aside = length(off + s.gun_out.xyz * along);
    if along < -7.5 || along > back || aside > 5.0 {
        return vec3(0.0);
    }
    let lengthways = select(1.0 - smoothstep(back * 0.2, back, along), 1.0 - smoothstep(0.0, 7.5, -along), along < 0.0);
    let metal = select(1.0, 0.0, c.r > c.b * 2.1 + 0.002 && val(vv::GUN_METAL) > 0.5);
    let zone = mix(0.75, 1.18, 1.0 - smoothstep(0.0, back * 0.55, abs(along - back * 0.14)));
    let hot = saturate(s.gun.w * lengthways * (1.0 - smoothstep(1.0, 5.0, aside)) * metal * zone);
    let red = vec3(0.75, 0.018, 0.002) * smoothstep(0.0, 0.25, hot);
    let glow = mix(mix(red, vec3(2.35, 0.30, 0.014), smoothstep(0.20, 0.65, hot)), vec3(4.80, 1.65, 0.18), smoothstep(0.62, 1.0, hot));
    return glow * val(vv::GUN_GLOW_LIGHT);
}

// Burning grains of powder, streaked along their way.
fn sparks(eye: vec3<f32>, dir: vec3<f32>, far: f32) -> vec3<f32> {
    var sum = vec3(0.0);
    for (var i = 0u; i < u32(s.smoke.z); i += 1u) {
        let a = s.sparks[i];
        let b = s.spark_from[i];
        let pa = a.xyz - eye;
        let pb = b.xyz - eye;
        let along = dot(pa, dir);
        if along < 1.5 || along > far {
            continue;
        }
        let start = pa - dir * along;
        let way = (pb - dir * dot(pb, dir)) - start;
        let d = length(start + way * saturate(-dot(start, way) / max(dot(way, way), 1.0e-6)));
        if d < a.w {
            sum += mix(vec3(2.8, 0.45, 0.05), vec3(7.5, 3.1, 0.55), b.w) * ((1.0 - smoothstep(a.w * 0.25, a.w, d)) * b.w * 0.85);
        }
    }
    // Rolled off, as the picture is tone mapped already.
    return sum / (1.0 + 0.25 * max(sum.r, max(sum.g, sum.b)));
}

// The storm: billowing dust marched near the eye, an even haze beyond, and three sheets of
// streaks blown past.
fn storm(colour: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, far: f32, pixel: vec2<f32>) -> vec3<f32> {
    let sight = val(vv::STORM_SIGHT);
    let falloff = val(vv::STORM_HEIGHT);
    let density = 3.0 / sight * s.amount.x;
    let time = s.proj.w;
    let wind = s.wind.xyz;
    let speed = s.turn.z;
    var dist = min(far, sight * 6.0);
    // Fire and signs are drawn without a place of their own: what is this bright is taken for near.
    let bright = max(colour.r, max(colour.g, colour.b)) / select(1.0, max(s.horizon.w, 1.0e-6), s.horizon.w > 0.0);
    if bright > select(0.97, val(vv::STORM_BRIGHT), s.horizon.w > 0.0) {
        dist = min(dist, val(vv::STORM_THROUGH));
    }
    let dust = colour_of(vv::STORM_RED);
    let glow = phase(dot(dir, s.sun.xyz), 0.55) * 4.0 * PI;
    let ambient = dust * s.ambient.rgb;
    let sunlit = dust * s.sun_light.rgb * s.sun.w * mix(0.35, glow, 0.75) * val(vv::STORM_SUN);
    // Vegas Shaders tone maps after its storm; here the picture is mapped already, so the glow
    // toward the sun rolls off to white by itself.
    let glare = (ambient + sunlit) * val(vv::STORM_LIGHT);
    var light = glare / (1.0 + 0.85 * max(glare.r, max(glare.g, glare.b)));
    if s.horizon.w > 0.0 {
        light = mapped(glare);
    }
    let drift = wind * speed * time + vec3(0.0, -speed * 0.05 * time, 0.0);
    let jitter = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))) + time * 7.123);
    let march = min(dist, sight * 1.5);
    var through = 1.0;
    var scattered = vec3(0.0);
    let steps = clamp(val(vv::STORM_STEPS), 4.0, 12.0);
    let fine = val(vv::STORM_FINE);
    for (var i = 0; i < i32(steps); i += 1) {
        let a = (f32(i) + jitter) / steps;
        let b = min(f32(i) + 1.0 + jitter, steps) / steps;
        let t0 = march * a * a;
        let t1 = march * b * b;
        let p = eye + dir * (0.5 * (t0 + t1));
        let height = exp(-max(p.y - eye.y + 200.0, 0.0) / falloff);
        let q = (p - drift) / val(vv::STORM_SCALE);
        var clouds = value_noise(q) * 0.55 + 0.225;
        if fine > 1.5 { clouds += (value_noise(q * 2.03 + 17.1) - 0.5) * 0.3; }
        if fine > 2.5 { clouds += (value_noise(q * 4.01 + 41.7) - 0.5) * 0.15; }
        let absorbed = 1.0 - exp(-density * height * mix(1.0, saturate(clouds * 2.2 - 0.35) * 1.8, val(vv::STORM_BILLOW)) * (t1 - t0));
        scattered += through * absorbed * light * (0.8 + 0.4 * clouds);
        through *= 1.0 - absorbed;
    }
    let end_height = exp(-max(dir.y * march + 200.0, 0.0) / falloff);
    let haze = 1.0 - exp(-max(dist - march, 0.0) * density * mix(end_height, 1.0, 0.5));
    scattered += through * haze * light;
    through *= 1.0 - haze;
    let across = vec3(-wind.z, 0.0, wind.x);
    for (var k = 0; k < 3; k += 1) {
        let n = f32(k);
        let t = 50.0 + 120.0 * n + 30.0 * jitter;
        if t < dist {
            let p = eye + dir * t - wind * (speed * time * (2.5 + n));
            let q = vec3(dot(p, wind) / 240.0, dot(p, across) / 8.0, p.y / 6.0);
            let grain = smoothstep(0.74, 0.96, value_noise(q + n * 31.7)) * (1.0 - n * 0.25) * saturate((dist - t) / 60.0);
            scattered += grain * light * (s.amount.x * 0.25 * val(vv::STORM_STREAKS));
        }
    }
    // Lamps, fires and signs glow through the dust, the way the sun does.
    if s.motes_eye.w > 0.5 && val(vv::STORM_LAMPS) > 0.0 {
        var lamps = vec3(0.0);
        for (var i = 0u; i < u32(s.motes_eye.w); i += 1u) {
            let lamp = s.lamps[i];
            let t0 = clamp(dot(lamp.xyz, dir), 0.0, dist);
            let away = length(lamp.xyz - dir * t0);
            let near = saturate(1.0 - away / max(lamp.w, 1.0));
            lamps += s.lamp_light[i].rgb * (near * near * exp(-density * t0) * (1.0 - exp(-density * lamp.w)));
        }
        lamps *= dust * val(vv::STORM_LAMPS);
        scattered += lamps / select(1.0 + max(lamps.r, max(lamps.g, lamps.b)), 1.0, s.horizon.w > 0.0) * select(1.0, s.horizon.w, s.horizon.w > 0.0);
    }
    return colour * through + scattered;
}

// The muzzle flash on what is near it (`FlashBounce`), warm and gone at once.
fn flash_bounce(colour: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let d = distance(at, s.flash.xyz) / 60.0;
    let light = vec3(1.0, 0.62, 0.28) * (s.flash.w * 1.8 / (1.0 + 2.0 * d * d) * (1.0 - smoothstep(6.0, 10.0, d)));
    return colour * (1.0 + light) + light * 0.015 * select(1.0, s.horizon.w, s.horizon.w > 0.0);
}

// Rain and snow: layers on cylinders round the eye, each a grid of drops. `count` layers `step`
// units apart, the cylinder's height scaled by `tall`, falling at `fall` cells a second, swaying
// by `sway`; a layer adds nothing behind the picture's surface or under a roof.
fn layers(eye: vec3<f32>, dir: vec3<f32>, far: f32, count: i32, step: f32, tall: f32, fall: f32, amount: f32, snow: bool) -> f32 {
    let level = max(length(dir.xz), 1e-4);
    // Vegas Shaders' angle runs the game's way round: x east, y north.
    let uv = vec2(-atan2(-dir.z, dir.x) / PI * 0.5 + 0.5, tall * dir.y / level);
    var total = 0.0;
    for (var i = 1; i < count; i += 1) {
        let n = f32(i);
        if far <= step * n {
            break;
        }
        var at = uv * (1.0 + n * step);
        let lean = select(1.0, sin(s.proj.w * 0.5 + n), snow);
        at += vec2(at.y * lean * (fract(n * 107.238917) - 0.5), fall * s.proj.w);
        let cell = floor(at);
        let m = vec3(cell - 1024.0 * floor(cell / 1024.0), n);
        let r = fract(m / max(fract(30.323122 * (m.x + m.y + m.z)), 1.0 / 4096.0));
        var shape = abs((at - cell) + r.xy - 1.0);
        shape += 0.01 * abs(2.0 * fract(10.0 * at.yx) - 1.0);
        let d = 0.6 * max(shape.x - shape.y, shape.x + shape.y) + max(shape.x, shape.y) - 0.01;
        let edge = 0.005 + 0.05 * min(n, 4.0 * amount);
        let drop = (1.0 - smoothstep(-edge, edge, d)) * r.x;
        if drop > 0.0 {
            total += drop * open_sky(eye + dir * (step * n)) * select(1.0 / (1.0 + 0.2 * n), 1.0, snow);
        }
    }
    return total;
}

// Whether the sky shows right beside this bit of land.
fn near_edge(px: vec2<i32>, ray_len: f32, far: f32, up: f32) -> bool {
    var edge = false;
    let sky = sky_from(up);
    if s.air[5].w > 0.0 && far < sky {
        let last = vec2<i32>(textureDimensions(depth)) - 1;
        for (var i = 0; i < 4; i += 1) {
            let beside = textureLoad(depth, clamp(px + vec2(select(-1, 1, (i & 1) != 0), select(-1, 1, i > 1)), vec2(0), last), 0);
            edge = edge || s.amount.w * ray_len >= beside * sky;
        }
    }
    return edge;
}

// The fog alone, before Vegas Shaders' curve.
@if(EARLY) @fragment
fn vegas_screen(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let px = vec2<i32>(floor(in.position.xy));
    let src = textureLoad(picture, px, 0);
    let ndc = vec2(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let ray = s.right.xyz * (ndc.x / s.proj.x) + s.up.xyz * (ndc.y / s.proj.y) - s.back.xyz;
    let ray_len = length(ray);
    let d = textureLoad(depth, clamp(px, vec2(0), vec2<i32>(textureDimensions(depth)) - 1), 0);
    var far = 1.0e9;
    if d > 0.0 {
        far = s.amount.w / d * ray_len;
    }
    // (None lies before the weapon and the arms.)
    if far < s.amount.w * 1.03 * ray_len {
        return src;
    }
    let one = max(s.fog_sun.w, 1.0e-6);
    let eye = vec3(s.right.w, s.up.w, s.back.w);
    return vec4(fog(src.rgb / one, eye, ray / ray_len, far, near_edge(px, ray_len, far, ray.y / ray_len), floor(in.position.xy)) * one, src.a);
}

@if(!EARLY) @fragment
fn vegas_screen(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let px = vec2<i32>(floor(in.position.xy));
    let src = textureLoad(picture, px, 0);
    let ndc = vec2(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let ray = s.right.xyz * (ndc.x / s.proj.x) + s.up.xyz * (ndc.y / s.proj.y) - s.back.xyz;
    let ray_len = length(ray);
    let dir = ray / ray_len;
    let eye = vec3(s.right.w, s.up.w, s.back.w);
    let d = textureLoad(depth, clamp(px, vec2(0), vec2<i32>(textureDimensions(depth)) - 1), 0);
    var far = 1.0e9;
    if d > 0.0 {
        far = s.amount.w / d * ray_len;
    }
    // The weapon and arms are drawn with their depth squeezed to the front (heat_haze.wesl):
    // nothing falls or blows between them and the eye.
    let held = far < s.amount.w * 1.03 * ray_len;
    var colour = src.rgb;
    if s.gun_air.x + s.gun_air.y > 0.02 && !held {
        let push = shimmer(in.uv);
        if any(abs(push) > vec2(1.0e-5)) {
            colour = textureSampleLevel(picture, picture_sampler, in.uv + push, 0.0).rgb;
        }
    }
    if any(s.turn.xy != vec2(0.0)) {
        colour = turned(in.uv);
    }
    if held {
        let gun_far = s.amount.w / max(unsqueeze(d), 1.0e-6) * ray_len;
        if s.flash.w > 0.02 && val(vv::GUN_BOUNCE) > 0.5 {
            colour = flash_bounce(colour, eye + dir * gun_far);
        }
        if s.gun.w > 0.004 {
            let glow = barrel_glow(eye + dir * gun_far, src.rgb);
            colour += glow / (1.0 + 0.4 * max(glow.r, max(glow.g, glow.b)));
        }
        if s.smoke.z > 0.0 {
            colour += sparks(eye, dir, gun_far);
        }
        return vec4(colour, src.a);
    }
    if s.flash.w > 0.02 && val(vv::GUN_BOUNCE) > 0.5 && far < 700.0 {
        colour = flash_bounce(colour, eye + dir * far);
    }
    if s.fog.x > 0.0 && s.horizon.w <= 0.0 {
        colour = fog(colour, eye, dir, far, near_edge(px, ray_len, far, dir.y), floor(in.position.xy));
    }
    if s.motes.x > 0.0 && (s.motes.z > 0.0 || val(vv::MOTES_SUN) * s.sun.w > 0.0) {
        colour += motes(dir, far);
    }
    if s.smoke.y > 0.01 {
        colour = room(colour, eye, dir, far);
    }
    if s.smoke.x > 0.0 {
        colour = smoke(colour, eye, dir, far);
    }
    if s.smoke.z > 0.0 {
        colour += sparks(eye, dir, far);
    }
    if s.amount.x > 0.0 {
        colour = storm(colour, eye, dir, far, in.position.xy);
    }
    if s.amount.z > 0.0 {
        colour = mix(colour, s.snow.rgb, saturate(layers(eye, dir, far, 8, 50.0, 0.1, val(vv::SNOW_SPEED), s.amount.z * val(vv::SNOW_FLAKES), true)));
    }
    if s.amount.y > 0.0 {
        let rain = layers(eye, dir, far, 15, 100.0, 0.004 * val(vv::RAIN_TALL), val(vv::RAIN_SPEED), s.amount.y, false);
        if rain > 0.0 {
            let tint = mix(vec3(0.5), s.sun_light.rgb * 2.0, pow(saturate(dot(dir, s.sun.xyz)), 2.0));
            let behind = textureSampleLevel(picture, picture_sampler, in.uv + vec2(rain, -rain) * val(vv::RAIN_BEND), 0.0).rgb;
            // (Vegas Shaders adds its bloom picture to the drops; a share of what they show stands in.)
            colour = mix(colour, behind * (1.0 + 0.8 * val(vv::RAIN_BLOOM)) + tint * (0.02 * val(vv::RAIN_COLOUR)), saturate(rain * val(vv::RAIN_OPACITY)));
        }
    }
    return vec4(colour, src.a);
}
