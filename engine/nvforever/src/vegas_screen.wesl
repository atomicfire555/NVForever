// Vegas Shaders' weather and camera effects that draw over the finished picture (UNOFFICIAL
// port; vegas_screen.rs, docs/design/vegas-shaders.md): motion blur when the view turns
// (MotionBlur.fx.hlsl), fog (VolumetricFog.fx.hlsl), dust motes (DustMotes.fx.hlsl), the
// sandstorm (SandstormReference.frag), gun smoke (GunSmokeHalf.comp), falling snow
// (Snow.fx.hlsl) and rain (Precipitations.fx.hlsl). Their numbers are Vegas Shaders' defaults. The picture
// here is linear light, already tone mapped.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::globals::Globals;

struct Screen {
    // x: the storm, y: the rain, z: the snow, each 0..1; w: the near plane.
    amount: vec4<f32>,
    // x, y: the projection's x and y scale; z: distance beyond which the depth is the sky
    // dome's; w: seconds.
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
    // Fog. x: its density by the hour, y: the thickening at sunrise and sunset, z: how much of the
    // sky it covers (overcast), w: how much of a day it is for the far tint. No fog: x and y 0.
    fog: vec4<f32>,
    // Linear light: the fog's colour, and the sky's at the horizon.
    fog_colour: vec4<f32>,
    horizon: vec4<f32>,
    // Dust motes. x: the chance a cell holds one (0: none), y: a clock that wraps at 1, z: the
    // lamps, w: how much a pixel spans at distance 1.
    motes: vec4<f32>,
    // The eye among the drifting cells (whole cells wrap at 64).
    motes_eye: vec4<f32>,
    // Gun smoke. x: puffs, y, z: unused; then a ball round them all, and the last muzzle flash
    // (w its strength).
    smoke: vec4<f32>,
    smoke_ball: vec4<f32>,
    flash: vec4<f32>,
    // The nearest lamps, from the eye: w their reach; and their light.
    lamps: array<vec4<f32>, 8>,
    lamp_light: array<vec4<f32>, 8>,
    // Puffs: centre and radius; density, age (0 new, 1 gone), 1 for a wisp.
    puffs: array<vec4<f32>, 32>,
    puff_look: array<vec4<f32>, 32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> s: Screen;
@if(MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var<uniform> globals: Globals;

const PI: f32 = 3.14159265;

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
        let w = exp((f * f - 121.0) / 180.0);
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

// Fog (`ModernFogTerms`): drifting patches in the air, thicker at sunrise and sunset, bright
// round a low sun, and the horizon softened into the sky. On top of the weather's own fog, which
// the engine draws.
fn fog(colour: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, far: f32) -> vec3<f32> {
    let end = s.proj.z;
    let dome = far >= end;
    let dist = min(far, end);
    let depth = dist / end;
    var patches = 0.5;
    if !dome {
        let reach = min(dist, 12000.0);
        let near = min(300.0, reach);
        // Vegas Shaders' wind: 45 degrees, 0.3.
        let drift = vec3(0.7071, 0.0, -0.7071) * (0.6 * s.proj.w);
        patches = 0.0;
        for (var i = 0; i < 4; i += 1) {
            patches += billows((eye + dir * mix(near, reach, (f32(i) + 0.5) / 4.0) + drift * 20.0) / 1500.0) * 0.25;
        }
        patches = saturate((patches - 0.5) * 1.8 + 0.5);
    }
    let density = s.fog.x * mix(1.0, patches, select(0.7, 0.0, dome)) + s.fog.y;
    // The height curve hardly bends over the Mojave (a scale of some 330,000 units).
    let height = exp(-max(eye.y + dir.y * dist * 0.5 + 7000.0, 0.0) * 3.0e-6);
    let thick = density * height * dist * 1.0e-5;
    let hides = 1.0 - exp(-3.0 * thick);
    let adds = 1.0 - exp(-1.6 * thick);
    // Toward a low sun it glows; rolled off, as the picture is tone mapped already.
    let toward = dot(dir, s.sun.xyz) * 0.5 + 0.5;
    let low = 1.0 - saturate(s.sun.y);
    let glow = s.sun_light.rgb * s.sun.w * (pow(toward, 3.8 + 8.0 * depth) * low * low * 25.0) * select(1.0, 0.0, dome);
    var tint = s.fog_colour.rgb + glow / (1.0 + max(glow.r, max(glow.g, glow.b)));
    let grey = dot(tint, vec3(0.2126, 0.7152, 0.0722));
    tint = max(mix(vec3(grey), tint, 1.7 / (1.0 + density)), vec3(0.0));
    // Amount 0.4; over the sky only under an overcast.
    let amount = 0.4 * select(1.0, s.fog.z, dome);
    var out = mix(colour, colour * (1.0 - hides) + tint * adds, amount);
    if !dome {
        let away = smoothstep(0.3, 1.0, depth) * 0.5 * s.fog.w;
        out *= mix(vec3(1.0), saturate(s.ambient.rgb * 2.0), away * 0.5);
        out = mix(out, s.horizon.rgb, sqrt(smoothstep(0.9, 1.0, depth)) * 0.3 * saturate(exp(-(eye.y + dir.y * dist) / 24000.0)));
    }
    return out;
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
    let end = min(far, 250.0);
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
    for (var k = 0; k < 24; k += 1) {
        let random = hash43(cell - 64.0 * floor(cell / 64.0));
        if random.w < s.motes.x {
            let wobble = wave(s.motes.y * (1.0 + floor(random.yzx * 3.0)) + fract(random.zxy * 7.31));
            let p = (cell + 0.2 + 0.6 * random.xyz + 0.13 * wobble) * 40.0 - s.motes_eye.xyz;
            let along = dot(p, dir);
            let across = p - dir * along;
            let pixel = max(along, 1.0) * s.motes.w;
            let size = 0.15 / pixel;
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
    var light = vec3(0.0);
    for (var i = 0u; i < count; i += 1u) {
        let from_lamp = at - s.lamps[i].xyz;
        let d = length(from_lamp);
        let x = saturate(d / max(s.lamps[i].w, 1.0));
        let c = dot(from_lamp / max(d, 1.0e-3), -dir);
        light += s.lamp_light[i].rgb * ((1.0 - x * x) * min(0.7975 / pow(max(1.2025 - 0.9 * c, 1.0e-4), 1.5), 8.0));
    }
    let along = dot(at, dir);
    let twinkle = 0.55 + 1.2 * pow(0.5 + 0.5 * wave(vec3(s.motes.y * (2.0 + floor(fract(chosen.w * 91.3) * 4.0)) + fract(chosen.x * 53.1))).x, 6.0);
    return min(light, vec3(2.0)) * (0.5 * best * twinkle * smoothstep(24.0, 48.0, along) * (1.0 - smoothstep(175.0, 250.0, along)));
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

// The storm: billowing dust marched near the eye, an even haze beyond, and three sheets of
// streaks blown past.
fn storm(colour: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, far: f32, pixel: vec2<f32>) -> vec3<f32> {
    let sight = 2200.0;
    let falloff = 2500.0;
    let density = 3.0 / sight * s.amount.x;
    let time = s.proj.w;
    let wind = s.wind.xyz;
    let speed = s.turn.z;
    let dist = min(far, sight * 6.0);
    let dust = vec3(0.7175, 0.4279, 0.1987);
    let glow = phase(dot(dir, s.sun.xyz), 0.55) * 4.0 * PI;
    let ambient = dust * s.ambient.rgb;
    let sunlit = dust * s.sun_light.rgb * s.sun.w * mix(0.35, glow, 0.75) * 1.5;
    // Vegas Shaders tone maps after its storm; here the picture is mapped already, so the glow
    // toward the sun rolls off to white by itself.
    let glare = ambient + sunlit;
    let light = glare / (1.0 + 0.85 * max(glare.r, max(glare.g, glare.b)));
    let drift = wind * speed * time + vec3(0.0, -speed * 0.05 * time, 0.0);
    let jitter = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))) + time * 7.123);
    let march = min(dist, sight * 1.5);
    var through = 1.0;
    var scattered = vec3(0.0);
    for (var i = 0; i < 12; i += 1) {
        let a = (f32(i) + jitter) / 12.0;
        let b = min(f32(i) + 1.0 + jitter, 12.0) / 12.0;
        let t0 = march * a * a;
        let t1 = march * b * b;
        let p = eye + dir * (0.5 * (t0 + t1));
        let height = exp(-max(p.y - eye.y + 200.0, 0.0) / falloff);
        let clouds = billows((p - drift) / 900.0);
        let absorbed = 1.0 - exp(-density * height * mix(1.0, saturate(clouds * 2.2 - 0.35) * 1.8, 0.7) * (t1 - t0));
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
            scattered += grain * light * (s.amount.x * 0.25);
        }
    }
    return colour * through + scattered;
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

@fragment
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
    if any(s.turn.xy != vec2(0.0)) {
        colour = turned(in.uv);
    }
    if held {
        return vec4(colour, src.a);
    }
    if s.fog.x + s.fog.y > 0.0 {
        colour = fog(colour, eye, dir, far);
    }
    if s.motes.x > 0.0 && s.motes.z > 0.0 {
        colour += motes(dir, far);
    }
    if s.smoke.x > 0.0 {
        colour = smoke(colour, eye, dir, far);
    }
    if s.amount.x > 0.0 {
        colour = storm(colour, eye, dir, far, in.position.xy);
    }
    if s.amount.z > 0.0 {
        colour = mix(colour, s.snow.rgb, saturate(layers(eye, dir, far, 8, 50.0, 0.1, 1.4, s.amount.z * 0.5, true)));
    }
    if s.amount.y > 0.0 {
        let rain = layers(eye, dir, far, 15, 100.0, 0.0064, 3.0, s.amount.y, false);
        if rain > 0.0 {
            let tint = mix(vec3(0.5), s.sun_light.rgb * 2.0, pow(saturate(dot(dir, s.sun.xyz)), 2.0));
            let behind = textureSampleLevel(picture, picture_sampler, in.uv + vec2(rain, -rain), 0.0).rgb;
            // (Vegas Shaders adds its bloom picture to the drops; 0.4 of what they show stands in.)
            colour = mix(colour, behind * 1.4 + tint * 0.022, saturate(rain));
        }
    }
    return vec4(colour, src.a);
}
