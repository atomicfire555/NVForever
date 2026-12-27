// Vegas Shaders' camera and film effects over the finished picture (UNOFFICIAL port;
// vegas_finish.rs, docs/design/vegas-shaders.md), one entry `finish` for its passes: AIR, the
// near fog (VolumetricFog.glsl ApplyNearFog) and what of the sky casts god rays; RAYS, those
// drawn out from the sun by three passes, each finer than the one before it (GodRays.fx.hlsl);
// SUN, the rays laid over the picture and the sun's glare (SunGlare.fx.hlsl); LENS, depth of
// field, sharpening, water on the lens and low health (DepthOfField, Sharpening, WaterLens,
// LowHF.fx.hlsl); GRADE, Coloring, Cinema and ImageAdjust.fx.hlsl. `val` gives the menu's values
// (nvf_assets vegas_values.rs). The picture is linear light, already tone mapped; AIR hands RAYS
// and SUN its mask in the picture's alpha.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::globals::Globals;
import nvf_assets::first_person_depth::unsqueeze;
import nvf_assets::vegas_values as vv;

struct Finish {
    // x, y: the projection's scales; z: the near plane; w: seconds.
    proj: vec4<f32>,
    // The view's right, up and back; w: the eye.
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // The sun's direction; w: how low it stands (0 overhead, 1 at the horizon).
    sun: vec4<f32>,
    // Linear light: the sun's, w how much of a day it is; the near fog's, w its opacity.
    sun_light: vec4<f32>,
    fog: vec4<f32>,
    // The rays' colour and strength; the glare's.
    rays: vec4<f32>,
    glare: vec4<f32>,
    // x: how much water runs down, y: the distance to focus on (0: the middle of the picture),
    // z: the far distance's blur, w: 1 to leave the mask in alpha.
    lens: vec4<f32>,
    // Low health: grey, blur, dark edges, the least brightness.
    hurt: vec4<f32>,
    // x: how hot the air is (0: no haze); y: 1 under water; z: the water's surface there; w: how
    // bright the sun is.
    air: vec4<f32>,
    // The water's deep colour, w where its murk starts; its shallow colour, w where it is full.
    deep: vec4<f32>,
    shallow: vec4<f32>,
    // The flashlight: where it is from the eye, w its reach (0: off); where it points, w the
    // cone's edge (cosine); its colour, w the cone's core.
    torch: vec4<f32>,
    torch_way: vec4<f32>,
    torch_light: vec4<f32>,
    // x: how much of the day's colour table shows (the rest the night's); y: 1 indoors; z: what
    // Vegas Shaders' light is times before its curve (vegas_level.rs `exposed`), 0 while NVForever
    // tone maps; w: the shape of the picture between black bars (0: none).
    hour: vec4<f32>,
    // Depth of field in this view: sharp beyond, blur, bright spots, nothing nearer.
    focus: vec4<f32>,
    // Where the far blur starts and is full, how wide it is; w: 1 when there is any.
    focus_far: vec4<f32>,
    // The highlights' shape: sides, threshold, brightness, size (0: none).
    bokeh: vec4<f32>,
    // x: drops of blood on the lens; y: the highlights' turn, z: the most of them.
    blood: vec4<f32>,
    // The body camera's soft foreground: how much, nearer than what; w: Vegas Shaders' light in
    // the picture's units before its curve.
    near: vec4<f32>,
    // The sunset's own colour.
    sunset: vec4<f32>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
@group(0) @binding(2) var<uniform> f: Finish;
@if(MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_multisampled_2d;
@if(!MULTISAMPLED) @group(0) @binding(3) var depth: texture_depth_2d;
@group(0) @binding(4) var<uniform> globals: Globals;

// The two colour tables.
@if(GRADE) @group(1) @binding(0) var night_table: texture_3d<f32>;
@if(GRADE) @group(1) @binding(1) var day_table: texture_3d<f32>;

fn val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// From here on out it is the sky: its dome is a mesh with a depth of its own (sky.rs `SKY_DEPTH_FROM`).
@if(AIR || MASK || LENS || GRADE) const SKY_FROM: f32 = 157500.0;

// The depth at a place of the picture; 0 for the sky.
@if(AIR || MASK || LENS || GRADE) fn depth_at(uv: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth));
    let d = unsqueeze(textureLoad(depth, vec2<i32>(clamp(uv * size, vec2(0.0), size - 1.0)), 0));
    let away = f.proj.z * length(vec3((uv * 2.0 - 1.0) / f.proj.xy, 1.0));
    return select(d, 0.0, away >= SKY_FROM * d);
}

// The way a place of the picture looks, not of unit length: one unit deep.
@if(AIR || MASK || SUN) fn view_ray(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    return f.right.xyz * (ndc.x / f.proj.x) + f.up.xyz * (ndc.y / f.proj.y) - f.back.xyz;
}

@if(AIR || MASK) fn hash13(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

@if(AIR || MASK) fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let r = p - i;
    let w = r * r * (3.0 - 2.0 * r);
    return mix(
        mix(mix(hash13(i), hash13(i + vec3(1.0, 0.0, 0.0)), w.x), mix(hash13(i + vec3(0.0, 1.0, 0.0)), hash13(i + vec3(1.0, 1.0, 0.0)), w.x), w.y),
        mix(mix(hash13(i + vec3(0.0, 0.0, 1.0)), hash13(i + vec3(1.0, 0.0, 1.0)), w.x), mix(hash13(i + vec3(0.0, 1.0, 1.0)), hash13(i + vec3(1.0)), w.x), w.y),
        w.z,
    );
}

// HeatHaze.frag's noise, seamless all the way round.
@if(AIR) fn cell_noise(p: vec2<f32>, period: f32, seed: f32) -> f32 {
    let i = floor(p);
    let r = p - i;
    let w = r * r * (3.0 - 2.0 * r);
    let x0 = i.x % period;
    let x1 = (i.x + 1.0) % period;
    return mix(mix(hash13(vec3(x0, i.y, seed)), hash13(vec3(x1, i.y, seed)), w.x), mix(hash13(vec3(x0, i.y + 1.0, seed)), hash13(vec3(x1, i.y + 1.0, seed)), w.x), w.y);
}

@if(AIR) fn ripple(p: vec2<f32>, period: f32, seed: f32) -> f32 {
    return (cell_noise(p, period, seed) * 0.65 + cell_noise(p * 2.0, period * 2.0, seed + 17.0) * 0.35) * 2.0 - 1.0;
}

// Where the hot air shows this place of the picture.
@if(AIR) fn hazed(uv: vec2<f32>, dir: vec3<f32>, deep_at: f32) -> vec2<f32> {
    let near = val(vv::HEAT_FROM);
    let size = vec2<f32>(textureDimensions(picture));
    let much = val(vv::HEAT_MUCH) * f.air.x / 1080.0 * smoothstep(near, max(val(vv::HEAT_FULL), near + 1.0), deep_at) * (1.0 - smoothstep(0.0, val(vv::HEAT_BAND), abs(dir.y)));
    if much <= 1.0e-6 {
        return uv;
    }
    let scale = val(vv::HEAT_SCALE);
    let period = max(1.0, floor(scale * 6.2831853));
    let p = vec2((atan2(dir.z, dir.x) / 6.2831853 + 0.5) * period, dir.y * scale * 3.0 - f.proj.w * val(vv::HEAT_SPEED) + 4096.0);
    let to = uv + vec2(ripple(p, period, 3.0) * 0.5 * size.y / size.x, ripple(p, period, 41.0)) * much;
    // Nothing near is smeared into the haze.
    let d = depth_at(to);
    return select(to, uv, d > 0.0 && f.proj.z / max(d, 1.0e-9) < near);
}

// The net of light the waves throw down (Underwater.glsl `getCaustics`, its picture made here):
// thin bright lines between cells, where two smooth fields cross.
@if(AIR) fn lines(p: vec2<f32>) -> f32 {
    let q = p * 6.2831853;
    let a = sin(q.x + 1.7 * sin(q.y * 1.3 + 0.7)) + sin(q.y * 1.1 + 1.9 * sin(q.x * 0.9 + 2.1));
    let b = sin(dot(q, vec2(0.7, 0.8)) + 1.5 * sin(dot(q, vec2(-0.9, 0.6))));
    return pow(1.0 - saturate(abs(a + b) * 0.45), 3.0);
}

@if(AIR) fn caustics(at: vec3<f32>) -> f32 {
    let down = f.air.z - at.y;
    let p = at.xz + f.sun.xz * (down / max(f.sun.y, 0.2));
    let pace = f.proj.w * 0.01 * val(vv::WATER_SPEED);
    let a = lines(p * 0.002 + pace * vec2(-0.433, 0.902));
    let b = lines(p * 0.0024 + pace * vec2(0.243, -0.970) + 0.37);
    return pow(min(a, b), 1.3) * 4.0;
}

// Underwater.glsl's own look: light on the bottom, the dark with depth, the murk, the rays.
@if(AIR) fn submerged(c_in: vec3<f32>, eye: vec3<f32>, dir: vec3<f32>, dist: f32, up_facing: f32, jitter: f32) -> vec3<f32> {
    let at = eye + dir * min(dist, 20000.0);
    let sun = f.sun_light.rgb;
    let bright = f.air.w;
    var c = c_in;
    c += c * pow(caustics(at), 2.0) * sun * (smoothstep(800.0, 0.0, f.air.z - at.y) * up_facing * saturate(1.0 - dist / 6000.0) * bright * val(vv::UNDER_CAUSTICS));
    let tint = vec3(val(vv::UNDER_RED), val(vv::UNDER_GREEN), val(vv::UNDER_BLUE));
    let sky = f.shallow.rgb + (f.fog.rgb + sun * pow(saturate(dot(dir, f.sun.xyz)), 12.0)) * 0.2;
    let fog = mix(f.deep.rgb, sky, saturate(dir.y * 0.75 + 0.5)) * bright * (0.4 + 0.6 * (dot(dir, f.sun.xyz) * 0.5 + 0.5)) * tint;
    c = mix(c, fog, pow(saturate(dist / 5000.0), 10.0));
    let sunk = saturate((f.air.z - eye.y) / 1000.0);
    c *= mix(vec3(1.0), f.deep.rgb, saturate(0.36 * (1.0 - exp(-dist * 0.00225)) * (1.0 + sunk)) * sqrt(saturate(val(vv::WATER_DARK) * 0.1 + sunk * 0.5)));
    let murk = val(vv::WATER_MURK);
    let thick = saturate((dist - f.deep.w) / max(f.shallow.w - f.deep.w, 1.0));
    c = mix(c, fog, clamp((1.0 - fog) * (val(vv::UNDER_THICK) * pow(thick, max(saturate(2.0 - sqrt(murk) * 2.0), 0.35)) * murk * 3.0 / (1.0 + 3.0 * murk)), vec3(0.0), vec3(1.0)));
    if val(vv::UNDER_RAYS) > 0.0 {
        var rays = 0.0;
        for (var i = 1; i < 17; i += 1) {
            let t = (f32(i) - jitter) * 62.5;
            if t > dist {
                break;
            }
            let p = eye + dir * t;
            let far = 1.0 - t / 1000.0;
            rays += caustics(p) * bright * 0.18 * smoothstep(800.0, 0.0, f.air.z - p.y) * far * far;
        }
        c += smoothstep(0.1, 0.4, rays) * sun * val(vv::UNDER_RAYS) * (c + fog * 0.5);
    }
    return c;
}

// The flashlight's beam in the air (FlashlightDeferred.comp), up to `dist` along `dir`.
@if(AIR) fn torch_beam(dir: vec3<f32>, dist: f32, jitter: f32) -> vec3<f32> {
    let reach = f.torch.w;
    let edge = f.torch_way.w;
    let core = max(f.torch_light.w, edge + 1.0e-4);
    let far = min(dist, reach + length(f.torch.xyz));
    let stride = far / 24.0;
    let soft = min(96.0, max(dist * 0.35, 16.0));
    let g = val(vv::TORCH_PHASE);
    var sum = 0.0;
    var left = 1.0;
    for (var i = 0; i < 24; i += 1) {
        let t = (f32(i) + jitter) * stride;
        let from_it = dir * t - f.torch.xyz;
        let d = length(from_it);
        let way = from_it / max(d, 0.001);
        let c = dot(way, f.torch_way.xyz);
        if c <= edge {
            continue;
        }
        let haze = saturate((c - edge) / (core - edge));
        let shape = pow(saturate((c - edge) / max(1.0 - edge, 1.0e-4)), 3.2) + haze * haze * 0.18;
        let s = saturate(d * d / (reach * reach));
        let fall = (1.0 - s) * (1.0 - s) / (1.0 + 4.5 * s) * smoothstep(3.0, 22.0, d);
        let phase = min((1.0 - g * g) / (12.5663706 * pow(max(1.0 + g * g - 2.0 * g * dot(dir, way), 0.001), 1.5)), 2.5);
        sum += left * shape * fall * phase * smoothstep(0.0, soft, dist - t) * stride;
        left *= exp(-0.00025 * stride);
    }
    let raw = f.torch_light.rgb * (sum * val(vv::TORCH_BEAM) * 0.00075 * max(saturate((length(f.torch.xyz) - 25.0) / 55.0), 0.3));
    return raw / (1.0 + 2.6 * luma(raw));
}

// The near fog (VolumetricFog.glsl `ApplyNearFog`) before what stands `dist` away toward `dir`; w: how much of it.
@if(AIR || MASK) fn near_fog(eye: vec3<f32>, dir: vec3<f32>, dist: f32) -> vec4<f32> {
    let t = max(dist - val(vv::NEAR_FOG_FROM), 0.0) / val(vv::NEAR_FOG_RANGE);
    let build = (1.0 - exp(-2.5 * t)) * smoothstep(0.0, 0.08, t);
    let falloff = val(vv::NEAR_FOG_HEIGHT);
    let low = mix(1.0, exp(-max(dir.y * dist, 0.0) / mix(2600.0, 550.0, falloff)), falloff);
    let drift = vec3(1.0, 0.0, -0.6) * (f.proj.w * 0.02);
    let wisps = mix(1.0, mix(0.65, 1.35, noise((eye + dir * min(dist, 6000.0)) / 900.0 + drift)), val(vv::NEAR_FOG_NOISE));
    let toward = 0.6975 / pow(max(1.3025 - 1.1 * dot(dir, f.sun.xyz), 0.05), 1.5);
    let lit = f.sun_light.rgb * (0.14 * toward * smoothstep(0.02, 0.25, f.sun.y) * smoothstep(0.1, 0.6, f.sun_light.w) * val(vv::NEAR_FOG_SUN));
    return vec4(f.fog.rgb + lit, saturate(f.fog.w * build * low * wisps));
}

@if(AIR) @fragment
fn finish(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let eye = vec3(f.right.w, f.up.w, f.back.w);
    let sunk = f.air.y > 0.5;
    var uv = in.uv;
    if sunk {
        let t = f.proj.w * val(vv::WATER_SPEED) * 4.5;
        uv += vec2(sin(t + uv.x * 60.0), cos(t + uv.y * 60.0)) * 0.001;
    } else if f.air.x > 0.0 {
        let d = depth_at(uv);
        uv = hazed(uv, normalize(view_ray(uv)), select(f.proj.z / max(d, 1.0e-9), 1.0e9, d <= 0.0));
    }
    var scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    if any(uv != in.uv) {
        scene = textureSampleLevel(picture, picture_sampler, uv, 0.0);
    }
    let ray = view_ray(uv);
    let len = length(ray);
    let dir = ray / len;
    let d = depth_at(uv);
    var colour = scene.rgb;
    var mask = 0.0;
    let reach = select(f.proj.z / max(d, 1.0e-9) * len, 1.0e6, d <= 0.0);
    let jitter = fract(52.9829189 * fract(dot(in.position.xy, vec2(0.06711056, 0.00583715))));
    if sunk && eye.y + dir.y * reach < f.air.z + 4.0 {
        // How much the bottom faces up, from the depth beside it.
        let px = 1.0 / vec2<f32>(textureDimensions(depth));
        let at = dir * reach;
        let r = view_ray(uv + vec2(px.x, 0.0)) * (f.proj.z / max(depth_at(uv + vec2(px.x, 0.0)), 1.0e-9)) - at;
        let u = view_ray(uv - vec2(0.0, px.y)) * (f.proj.z / max(depth_at(uv - vec2(0.0, px.y)), 1.0e-9)) - at;
        let n = normalize(cross(r, u) + vec3(0.0, 1.0e-6, 0.0));
        colour = submerged(colour, eye, dir, reach, smoothstep(0.4, 1.0, abs(n.y)), jitter);
    }
    if f.torch.w > 0.0 {
        colour += torch_beam(dir, reach, jitter);
    }
    if d > 0.0 {
        if f.fog.w > 0.0001 && f.hour.z <= 0.0 {
            let near = near_fog(eye, dir, f.proj.z / d * len);
            colour = mix(colour, near.rgb, near.a);
        }
    } else if f.lens.w > 0.5 && f.sun.w < 1.0 {
        // The picture is tone mapped (Vegas Shaders reads it before): that is roughly undone, so
        // its thresholds still pick the sun and the bright sky.
        let c = saturate(scene.rgb);
        mask = casts(c / (1.0 - 0.92 * c), dir);
    }
    return vec4(colour, select(scene.a, mask, f.lens.w > 0.5));
}

// How much the sky's light `c` toward `dir` casts rays (GodRays.fx.hlsl, its sky and light masks).
@if(AIR || MASK) fn casts(c: vec3<f32>, dir: vec3<f32>) -> f32 {
    let sunset = pow(f.sun.w, 8.0);
    let near_sun = pow(max(dot(dir, f.sun.xyz), 0.0), 180.0) * mix(0.1, 8.0, sunset);
    let lum = luma(c + near_sun * (f.sun_light.rgb + f.sunset.rgb * sunset));
    let least = mix(2.0, 0.0, sunset);
    let bright = smoothstep(least, least + val(vv::RAYS_FROM) * 15.0, lum);
    return saturate(bright * lum * 100.0 * val(vv::RAYS_MUCH)) * smoothstep(0.0, 0.01, f.sun.w);
}

// The same before Vegas Shaders' curve, on the picture's own light.
@if(MASK) @fragment
fn finish(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var light = textureLoad(picture, vec2<i32>(in.position.xy), 0).rgb;
    let ray = view_ray(in.uv);
    let len = length(ray);
    let dir = ray / len;
    let d = depth_at(in.uv);
    var mask = 0.0;
    if d > 0.0 {
        if f.fog.w > 0.0001 {
            let near = near_fog(vec3(f.right.w, f.up.w, f.back.w), dir, f.proj.z / d * len);
            light = mix(light, near.rgb * f.near.w, near.a);
        }
    } else if f.sun.w < 1.0 {
        mask = casts(max(light, vec3(0.0)) / max(f.near.w, 1.0e-6), dir);
    }
    // (With no pass after this to take the mask out, the picture is whole.)
    return vec4(light, select(1.0, mask, f.rays.w > 0.0 || f.glare.w > 0.0));
}

@if(SUN) @group(1) @binding(0) var drawn_rays: texture_2d<f32>;

// The sun's rays drawn out of the mask (GodRays.fx.hlsl `GRBlur`): ten steps toward the sun, over one more than those on
// this side of it and in the picture.
@if(RAYS) @fragment
fn finish(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let sun = f.sun.xyz;
    let front = -dot(sun, f.back.xyz);
    if front <= 0.05 {
        return vec4(0.0);
    }
    let sun_uv = vec2(0.5, 0.5) + vec2(0.5, -0.5) * vec2(dot(sun, f.right.xyz) * f.proj.x, dot(sun, f.up.xyz) * f.proj.y) / front;
    let shape = vec2(f.proj.y / f.proj.x, 1.0);
    let to_sun = (sun_uv - in.uv) * shape;
    let reach = length(to_sun);
    let way = to_sun / max(reach, 1.0e-6) / shape;
    var step_len = 0.001;
    @if(FROM_MASK) { step_len = 0.1; }
    @if(FINER) { step_len = 0.01; }
    step_len *= val(vv::RAYS_LONG);
    var sum = 0.0;
    var count = 1.0;
    for (var i = 0; i < 10; i += 1) {
        let along = step_len * f32(i);
        let at = in.uv + way * along;
        if along <= reach && all(at > vec2(0.0)) && all(at < vec2(1.0)) {
            let c = textureSampleLevel(picture, picture_sampler, at, 0.0);
            @if(FROM_MASK) { sum += c.a; }
            @if(!FROM_MASK) { sum += c.r; }
            count += 1.0;
        }
    }
    return vec4(sum / count, 0.0, 0.0, 1.0);
}

@if(SUN) @fragment
fn finish(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let uv = in.uv;
    let sun = f.sun.xyz;
    let front = -dot(sun, f.back.xyz);
    if front <= 0.05 {
        return vec4(scene.rgb, 1.0);
    }
    let size = vec2<f32>(textureDimensions(picture));
    let aspect = size.x / size.y;
    let sun_ndc = vec2(dot(sun, f.right.xyz) * f.proj.x, dot(sun, f.up.xyz) * f.proj.y) / front;
    let sun_uv = vec2(sun_ndc.x * 0.5 + 0.5, 0.5 - sun_ndc.y * 0.5);
    let ease = smoothstep(0.05, 0.3, front);
    @if(!EARLY) let c = min(scene.rgb, vec3(1.0));
    @if(!EARLY) var hdr = c / (1.0 - 0.92 * c);
    @if(EARLY) var hdr = scene.rgb;
    // What a unit of Vegas Shaders' light is here.
    @if(!EARLY) let one = 1.0;
    @if(EARLY) let one = f.near.w;
    if f.rays.w > 0.0 {
        let toward = pow(max(dot(sun, normalize(view_ray(uv))), 0.0) * 0.5 + 0.5, 2.5);
        let rays = f.rays.rgb * (textureSampleLevel(drawn_rays, picture_sampler, uv, 0.0).r * toward * f.rays.w * ease);
        hdr += rays * 5.0 * hdr + rays * (0.2 * one);
    }
    if f.glare.w > 0.0 {
        let d = (uv - sun_uv) * vec2(aspect, 1.0);
        let r = length(d);
        let halo_size = val(vv::GLARE_HALO_SIZE);
        let halo = val(vv::GLARE_HALO) * (exp(-r / halo_size) + 0.12 * exp(-r / (halo_size * 5.0)));
        let streak_x = d.x / val(vv::GLARE_STREAK_LONG);
        let streak = val(vv::GLARE_STREAK) * exp(-abs(d.y) / val(vv::GLARE_STREAK_WIDE)) / (1.0 + streak_x * streak_x * 9.0);
        // How much of the sun shows: the mask round its middle.
        var open = 0.0;
        for (var i = 0; i < 8; i += 1) {
            let a = f32(i) * 2.39996;
            open += textureSampleLevel(picture, picture_sampler, sun_uv + vec2(cos(a), sin(a)) * (val(vv::GLARE_SUN) * sqrt((f32(i) + 0.5) / 8.0)) / vec2(aspect, 1.0), 0.0).a;
        }
        // Behind a cloud its patch is no brighter than the sky round it (`CloudContrastLow`, `High`).
        var disc = 0.0;
        var ring = 0.0;
        for (var i = 0; i < 8; i += 1) {
            let a = f32(i) * 0.785398;
            let way = vec2(cos(a), sin(a)) / vec2(aspect, 1.0);
            disc += luma(textureSampleLevel(picture, picture_sampler, sun_uv + way * 0.4 * val(vv::GLARE_SUN), 0.0).rgb);
            ring += luma(textureSampleLevel(picture, picture_sampler, sun_uv + way * (6.0 * val(vv::GLARE_SUN) + 0.05), 0.0).rgb);
        }
        let stands_out = disc / max(ring, 1.0e-4);
        open *= mix(1.0, smoothstep(val(vv::GLARE_CLOUD), max(val(vv::GLARE_CLEAR), val(vv::GLARE_CLOUD) + 0.01), stands_out), select(0.0, 1.0, f.hour.z > 0.0));
        // Off the picture it cannot be measured: the glare fades as the sun leaves.
        let border = min(sun_uv, 1.0 - sun_uv);
        let visible = open / 8.0 * saturate(min(border.x, border.y) / 0.04 + 1.0);
        let lines = i32(floor(val(vv::GLARE_SPIKES) * 0.5 + 0.5));
        var spikes = 0.0;
        for (var k = 0; k < min(lines, 8); k += 1) {
            let a = radians(val(vv::GLARE_TURN)) + f32(k) * 3.14159265 / f32(lines);
            let axis = vec2(cos(a), sin(a));
            let along = dot(d, axis);
            let across = d.x * axis.y - d.y * axis.x;
            let long = val(vv::GLARE_SPIKE_LONG) * (0.45 + 0.55 * fract(f32(k) * 0.618034 + select(0.77, 0.31, along > 0.0)));
            let wide = val(vv::GLARE_SPIKE_WIDE) * (1.0 + abs(along) / long);
            spikes += exp(-(across * across) / (wide * wide)) * exp(-abs(along) / long) / (1.0 + abs(along) / (long * 0.35));
        }
        let phase = r / val(vv::GLARE_SPIKE_LONG) * 1.5;
        let rainbow = 1.0 + val(vv::GLARE_RAINBOW) * cos(6.2831853 * (phase + vec3(0.0, 0.33, 0.67))) * min(r / halo_size, 1.0);
        hdr += f.glare.rgb * (halo + (spikes * val(vv::GLARE_SPIKE) + streak) * rainbow) * (f.glare.w * visible * ease * one);
    }
    @if(!EARLY) return vec4(hdr / (1.0 + 0.92 * hdr) + scene.rgb - c, 1.0);
    @if(EARLY) return vec4(hdr, 1.0);
}

@if(LENS || GRADE) fn shown(c_in: vec3<f32>) -> vec3<f32> {
    let c = max(c_in, vec3(0.0));
    return select(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3(0.0031308));
}

@if(LENS || GRADE) fn light_of(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

@if(LENS) fn show(uv: vec2<f32>) -> vec3<f32> {
    return shown(textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb);
}

@if(LENS) fn far_at(uv: vec2<f32>) -> f32 {
    let d = depth_at(uv);
    return select(f.proj.z / max(d, 1.0e-7), 200000.0, d <= 0.0);
}

@if(LENS) fn wave(p: vec2<f32>) -> vec2<f32> {
    let a = sin(p * 9.0 + 2.1 * sin(p.yx * 5.0));
    let b = sin(p.yx * 17.0 + 1.7 * sin(p * 11.0 + 1.3));
    return a * 0.6 + b * 0.4;
}

@if(LENS) fn sharpened(centre: vec3<f32>, uv: vec2<f32>, px: vec2<f32>, fade: f32) -> vec3<f32> {
    let a = show(uv + px * vec2(-1.0, -1.0));
    let b = show(uv + px * vec2(0.0, -1.0));
    let c = show(uv + px * vec2(1.0, -1.0));
    let d = show(uv + px * vec2(-1.0, 0.0));
    let e = show(uv + px * vec2(1.0, 0.0));
    let g = show(uv + px * vec2(-1.0, 1.0));
    let h = show(uv + px * vec2(0.0, 1.0));
    let i = show(uv + px * vec2(1.0, 1.0));
    let much = val(vv::SHARP_MUCH);
    if val(vv::SHARP_CAS) > 0.5 {
        // AMD FidelityFX CAS, MIT, Copyright (c) 2017-2019 Advanced Micro Devices, Inc.
        let one = vec3(1.0);
        let m2 = min(centre, one) * min(centre, one);
        let b2 = min(b, one) * min(b, one);
        let d2 = min(d, one) * min(d, one);
        let e2 = min(e, one) * min(e, one);
        let h2 = min(h, one) * min(h, one);
        let cross_min = min(min(min(d2, m2), min(e2, b2)), h2);
        let cross_max = max(max(max(d2, m2), max(e2, b2)), h2);
        let lo = cross_min + min(min(min(cross_min, a * a), min(c * c, g * g)), i * i);
        let hi = cross_max + max(max(max(cross_max, min(a * a, one)), max(min(c * c, one), min(g * g, one))), min(i * i, one));
        let amp = sqrt(clamp(min(lo, 2.0 - hi) / max(hi, vec3(1.0e-5)), vec3(0.0), one));
        let w = amp * (-1.0 / mix(8.0, 5.0, saturate(much)));
        return mix(centre, sqrt(clamp(((b2 + d2 + e2 + h2) * w + m2) / (1.0 + 4.0 * w), vec3(0.0), one)), fade);
    }
    let average = (centre + (b + d + e + h) * (2.0 / 3.0) + (a + c + g + i) * (1.0 / 3.0)) / 5.0;
    let lum = luma(centre);
    let contrast = dot(abs(centre - average), vec3(lum / (lum + 0.05)));
    return centre + (centre - average) * (saturate(contrast * much * 2.0) * fade);
}

// How much of the body camera's soft foreground is here, 0 to 1.
@if(LENS) fn soft_near(uv: vec2<f32>) -> f32 {
    let d = depth_at(uv);
    return select(0.0, 1.0 - smoothstep(f.near.y * 0.35, f.near.y, f.proj.z / max(d, 1.0e-9)), d > 0.0);
}

// How far out of focus a distance is, 0 to 1, as below.
@if(LENS) fn out_of_focus(dist: f32, hyper: f32, focus: f32, much: f32) -> f32 {
    let near_cut = max(min(hyper, f.focus.w), 1.0);
    let near_plane = focus * hyper / (hyper + focus);
    let far_plane = focus * hyper / max(hyper - focus, 0.001);
    let near_blur = saturate((near_plane - dist) / max(near_plane, 1.0)) * saturate((dist - near_cut * 0.5) / (near_cut * 0.5));
    let distant = saturate((dist - f.focus_far.x) / max(f.focus_far.y - f.focus_far.x, 1.0)) * min(much, 1.0);
    return max(max(near_blur, saturate((dist - far_plane) / max(far_plane, 1.0)) * 0.8), distant);
}

// Bright lights out of focus in the shape of the lens's opening (Bokeh.comp draws a sprite for
// each; here each place gathers the lights whose shape reaches it).
@if(LENS) fn highlights(uv: vec2<f32>, px: vec2<f32>, size: vec2<f32>, hyper: f32, focus: f32, much: f32) -> vec3<f32> {
    let wide = f.bokeh.w * size.y / 1080.0;
    let taps = i32(clamp(sqrt(f.blood.z) * 1.5 * size.y / 1080.0, 32.0, 220.0));
    let sides = f.bokeh.x;
    let wedge = 6.2831853 / max(sides, 3.0);
    var sum = vec3(0.0);
    for (var k = 0; k < taps; k += 1) {
        let a = f32(k) * 2.3999632;
        let r = sqrt((f32(k) + 0.5) / f32(taps));
        let at = uv + px * wide * r * vec2(cos(a), sin(a));
        let s = show(at);
        let lum = max(s.r, max(s.g, s.b));
        if lum <= f.bokeh.y {
            continue;
        }
        var edge = 1.0;
        if sides >= 3.0 {
            let w = a + f.blood.y;
            edge = cos(wedge * 0.5) / cos(w - wedge * floor(w / wedge) - wedge * 0.5);
        }
        let blur = out_of_focus(far_at(at), hyper, focus, much);
        // It stands out of what is round it, and its own shape reaches here.
        let round_it = luma(show(at + px * vec2(5.0, 3.0)) + show(at + px * vec2(-5.0, -3.0))) * 0.5;
        let reach = blur * edge;
        sum += s * (smoothstep(f.bokeh.y, min(f.bokeh.y + 0.15, 1.0), lum) * smoothstep(0.02, 0.15, lum - round_it) * (1.0 - smoothstep(reach - 0.08, reach, r)) * step(0.05, blur) * (0.7 + 0.5 * r));
    }
    return sum * (f.bokeh.z * 6.0 / f32(taps));
}

// Drops of blood on the camera (BloodJets.comp's lens pass): each clings, runs a little, thins
// and dries; the picture bends in it and shows through at its rim. nvforever vegas_marks.rs `LENS`.
@if(LENS) fn splashed(seen: vec3<f32>, uv: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let aspect = size.x / size.y;
    var colour = seen;
    for (var i = 0u; i < u32(f.blood.x); i += 1u) {
        let at = globals.vegas.marks[401u + 2u * i];
        let how = globals.vegas.marks[402u + 2u * i];
        let age = saturate(how.x);
        // It runs fast at first and then hangs.
        let run = how.y * (1.0 - exp(-age * 3.5));
        let d = vec2((uv.x - at.x) * aspect, uv.y - at.y);
        let wander = 0.0012 * sin(uv.y * 160.0 + at.w * 9.0);
        let along = clamp(d.y, 0.0, run);
        let thin = mix(1.0, 0.42, saturate(1.0 - along / max(run, 1.0e-4)) * step(1.0e-4, run));
        let ragged = 1.0 + 0.12 * sin(atan2(d.y - run, d.x) * 3.0 + at.w * 7.0);
        let body = length(vec2(d.x - wander, d.y - run)) / (at.z * ragged);
        let trail = length(vec2(d.x - wander, d.y - along)) / (at.z * thin * 0.8);
        let r = min(body, trail);
        if r > 1.15 {
            continue;
        }
        let gone = 1.0 - smoothstep(0.65, 1.0, age);
        let cover = (1.0 - smoothstep(0.86, 1.08, r)) * gone;
        let n = how.z;
        let blood = shown(vec3(f32(u32(n) & 255u), f32((u32(n) >> 8u) & 255u), f32((u32(n) >> 16u) & 255u)) * (0.25 / 255.0));
        // The middle is thick; the rim lets the bent picture through, reddened.
        let bent = show(uv - vec2(d.x / aspect, d.y - run) * 0.9);
        let thick = saturate(1.25 - r * r * 0.75) * mix(0.93, 0.70, age);
        let red = bent * normalize(blood + 0.02) * 0.9;
        var drop = mix(red, blood * (0.75 + 0.35 * (1.0 - r)), thick);
        // A glint high on it while it is wet.
        let shine = length((vec2(d.x, d.y - run) / at.z) - vec2(-0.32, -0.38));
        drop += vec3(0.55, 0.45, 0.45) * (1.0 - smoothstep(0.05, 0.22, shine)) * (1.0 - age) * step(body, 1.0);
        colour = mix(colour, drop, cover);
    }
    return colour;
}

@if(LENS) @fragment
fn finish(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let px = 1.0 / size;
    var uv = in.uv;
    var glint = 0.0;
    if f.lens.x > 0.0 {
        let ta = f.proj.w * val(vv::DRIP_PACE_A);
        let ripple = wave(uv * 0.5 + vec2(0.05 * sin(ta), 0.05 * ta)) * val(vv::DRIP_THICK);
        let dir = normalize(vec3(ripple, 0.6 + 0.4 * wave(uv + vec2(0.0, f.proj.w * val(vv::DRIP_PACE_B))).x));
        uv += dir.xy * (0.2 * f.lens.x);
        let bend = dir.xy * f.lens.x;
        let bend6 = pow(bend * bend, vec2(3.0));
        glint = min(bend6.x, 1.0) + min(bend6.y, 1.0);
    }
    let dist = far_at(uv);
    let centre = show(uv);
    var colour = centre;
    let reach = val(vv::SHARP_FAR) * 1000.0;
    if val(vv::SHARP_ON) > 0.5 && dist < reach {
        colour = sharpened(centre, uv, px, pow(saturate((reach - dist) / reach), 4.0));
    }
    if f.focus_far.w > 0.5 {
        let hyper = max(f.focus.x, 1.0);
        let focus = select(min(far_at(vec2(0.5)), hyper), f.lens.y, f.lens.y > 0.0);
        let near_cut = max(min(hyper, f.focus.w), 1.0);
        let near_plane = focus * hyper / (hyper + focus);
        let far_plane = focus * hyper / max(hyper - focus, 0.001);
        let near_blur = saturate((near_plane - dist) / max(near_plane, 1.0)) * saturate((dist - near_cut * 0.5) / (near_cut * 0.5));
        let focused = max(near_blur, saturate((dist - far_plane) / max(far_plane, 1.0)) * 0.8);
        let much = f.lens.z;
        let distant = saturate((dist - f.focus_far.x) / max(f.focus_far.y - f.focus_far.x, 1.0)) * min(much, 1.0);
        let amount = saturate(max(focused, distant));
        if amount > 0.0 {
            let radius = max(focused * f.focus.y * 6.0, distant * f.focus_far.z * max(much, 1.0) * 1.5) * size.y / 1080.0;
            var sum = centre;
            var bright = centre;
            var weight = 1.0;
            for (var k = 0; k < 11; k += 1) {
                let a = f32(k) * 2.3999632;
                let tap = uv + px * radius * sqrt((f32(k) + 0.7) / 11.0) * vec2(cos(a), sin(a));
                // What is sharp in front must not smear into the blur behind it.
                let ahead = saturate(1.5 - max(dist - far_at(tap), 0.0) / (0.15 * dist));
                let s = show(tap);
                sum += s * ahead;
                weight += ahead;
                bright = select(bright, s, ahead > 0.5 && luma(s) > luma(bright));
            }
            sum /= weight;
            colour = mix(colour, mix(sum, bright, select(0.0, 0.6 * focused, luma(bright) > f.focus.z)), amount);
        }
        if f.bokeh.w > 0.0 {
            colour += highlights(uv, px, size, hyper, focus, much);
        }
    }
    if any(f.hurt.xyz > vec3(0.0)) {
        let o = f.hurt.y;
        if o > 0.0 {
            colour = (colour + show(uv + o) + show(uv + o * 2.0) + show(uv - o) + show(uv - o * 2.0)) / 5.0;
        }
        colour = mix(colour, vec3(luma(colour)), f.hurt.x);
        if f.hurt.z > 0.0 {
            let q = in.uv - 0.5;
            colour *= saturate(pow(1.0 - dot(q, q), f.hurt.z) + f.hurt.w);
        }
    }
    // The body camera is focused far off: hands and gun are soft (`NearBlur`). (`depth_at`
    // gives what is held its own distance back.)
    if f.near.x > 0.0 {
        let own = soft_near(in.uv);
        if own > 0.01 {
            let wide = own * f.near.x * 5.0 * size.y / 1080.0;
            var sum = vec4(colour, 1.0);
            for (var i = 0; i < 10; i += 1) {
                let a = f32(i) * 2.39996;
                let at = in.uv + vec2(cos(a), sin(a)) * (wide * sqrt((f32(i) + 0.5) / 10.0)) * px;
                let w = soft_near(at) + 0.05;
                sum += vec4(show(at) * w, w);
            }
            colour = mix(colour, sum.rgb / sum.w, saturate(own * 2.0));
        }
    }
    if f.blood.x > 0.0 {
        colour = splashed(colour, in.uv, size);
    }
    colour = max(colour + glint * vec3(0.85, 0.85, 1.0), vec3(0.0));
    return vec4(light_of(colour), textureSampleLevel(picture, picture_sampler, in.uv, 0.0).a);
}

@if(GRADE) fn powers(c: vec3<f32>, e: vec3<f32>) -> vec3<f32> {
    return pow(abs(c), e) * sign(c);
}

@if(GRADE) fn curve(x: vec3<f32>, k_in: vec3<f32>) -> vec3<f32> {
    let plain = abs(k_in) < vec3(1.0e-4);
    let k = select(k_in, vec3(1.0), plain);
    let y0 = 1.0 / (1.0 + exp(k * 0.5));
    return select((1.0 / (1.0 + exp(-k * (x - 0.5))) - y0) / (1.0 - 2.0 * y0), x, plain);
}

@if(GRADE) fn soft_light(c: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    return (2.0 * l - 1.0) * select(sqrt(max(c, vec3(0.0))) - c, c - c * c, l < vec3(0.5)) + c;
}

@if(GRADE) fn coloured(c_in: vec3<f32>) -> vec3<f32> {
    let strength = val(vv::TONE_MUCH);
    let fade = val(vv::TONE_FADE);
    let sat = val(vv::TONE_COLOUR);
    let linearize = val(vv::TONE_LINEAR);
    let lum = saturate(luma(c_in));
    let bleached = mix(2.0 * c_in * lum, 1.0 - 2.0 * (1.0 - lum) * (1.0 - c_in), saturate(10.0 * (lum - 0.45)));
    var c = mix(c_in, bleached, val(vv::TONE_BLEACH_LUMA));
    c = mix(vec3(0.01), powers(c, vec3(linearize)), val(vv::TONE_CONTRAST));
    var l = curve(vec3(luma(c)), vec3(val(vv::TONE_CURVE_R), val(vv::TONE_CURVE_G), val(vv::TONE_CURVE_B)));
    l = pow(max(l, vec3(0.0)), vec3(1.0 / val(vv::TONE_GAMMA)));
    l = pow(abs(mix(l, 1.0 - l, val(vv::TONE_BLEACH))), 1.0 / vec3(val(vv::TONE_GAMMA_R), val(vv::TONE_GAMMA_G), val(vv::TONE_GAMMA_B)));
    c = powers(c, vec3(1.0 / val(vv::TONE_BASE)));
    let m = curve(mix(c, soft_light(c, l), strength), vec3(val(vv::TONE_CURVE)));
    let mixed = vec3(dot(m, vec3(1.0 - sat, sat, sat)), dot(m, vec3(sat, 1.0 - fade - sat, fade + sat)), dot(m, vec3(sat, fade + sat, 1.0 - fade - sat)));
    return mix(c, powers(soft_light(mixed, vec3(luma(mixed))), vec3(1.0 / linearize)), strength);
}

@if(GRADE) fn overlay(base: vec3<f32>, blend: vec3<f32>) -> vec3<f32> {
    return select(1.0 - 2.0 * (1.0 - base) * (1.0 - blend), 2.0 * base * blend, base <= vec3(0.5));
}

@if(GRADE) fn random(p: vec2<f32>) -> f32 {
    var q = fract(vec3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@if(GRADE) fn tabled(c: vec3<f32>) -> vec3<f32> {
    let a = f32(textureDimensions(night_table).x);
    let b = f32(textureDimensions(day_table).x);
    return mix(
        textureSampleLevel(night_table, picture_sampler, (c * (a - 1.0) + 0.5) / a, 0.0).rgb,
        textureSampleLevel(day_table, picture_sampler, (c * (b - 1.0) + 0.5) / b, 0.0).rgb,
        f.hour.x,
    );
}

// Stepped edges blended along themselves and lone pixels brought to what is round them
// (DitherBuster.fx.hlsl).
@if(GRADE) fn steadied(c: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(picture));
    let up = shown(textureSampleLevel(picture, picture_sampler, uv - vec2(0.0, px.y), 0.0).rgb);
    let down = shown(textureSampleLevel(picture, picture_sampler, uv + vec2(0.0, px.y), 0.0).rgb);
    let left = shown(textureSampleLevel(picture, picture_sampler, uv - vec2(px.x, 0.0), 0.0).rgb);
    let right = shown(textureSampleLevel(picture, picture_sampler, uv + vec2(px.x, 0.0), 0.0).rgb);
    let round = vec4(luma(up), luma(down), luma(left), luma(right));
    let own = luma(c);
    let slope = vec2(round.w - round.z, round.y - round.x);
    let steep = length(slope);
    var out = c;
    let least = pow(0.002, val(vv::STEADY_MASK));
    if steep > least {
        let along = vec2(-slope.y, slope.x) / steep * px * val(vv::STEADY_WIDE);
        let near = shown(textureSampleLevel(picture, picture_sampler, uv + along * 0.5, 0.0).rgb) + shown(textureSampleLevel(picture, picture_sampler, uv - along * 0.5, 0.0).rgb);
        let far = shown(textureSampleLevel(picture, picture_sampler, uv + along, 0.0).rgb) + shown(textureSampleLevel(picture, picture_sampler, uv - along, 0.0).rgb);
        out = mix(c, (c + near + far * 0.5) / 4.0, saturate((steep - least) / max(least * 2.0, 1.0e-3)));
    }
    let threshold = val(vv::STEADY_DOTS);
    if threshold > 0.0 {
        let above = min(min(own - round.x, own - round.y), min(own - round.z, own - round.w));
        let below = min(min(round.x - own, round.y - own), min(round.z - own, round.w - own));
        let lone = max(above, below);
        let soft = val(vv::STEADY_SOFT) * threshold;
        out = mix(out, (up + down + left + right) * 0.25, smoothstep(threshold - soft - 1.0e-4, threshold + soft, lone));
    }
    return mix(c, out, val(vv::STEADY_MUCH));
}

@if(GRADE) @fragment
fn finish(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    var c = shown(scene.rgb);
    let from_middle = in.uv * 2.0 - 1.0;
    let film = val(vv::FILM_ON) > 0.5;
    if film && val(vv::FILM_FRINGE) > 0.0 {
        let split = from_middle * val(vv::FILM_FRINGE) / vec2<f32>(textureDimensions(picture));
        c.r = shown(textureSampleLevel(picture, picture_sampler, in.uv - split, 0.0).rgb).r;
        c.b = shown(textureSampleLevel(picture, picture_sampler, in.uv + split, 0.0).rgb).b;
    }
    if val(vv::STEADY_ON) > 0.5 {
        c = steadied(c, in.uv);
    }
    if val(vv::LUT_ON) > 0.5 && val(vv::LUT_BEFORE) < 0.5 {
        // LUT.frag; what is over-bright keeps by how much.
        let over = select(1.0, max(1.0, max(c.r, max(c.g, c.b))), val(vv::LUT_BRIGHT) > 0.5);
        c = mix(c, tabled(saturate(c / over)) * over, val(vv::LUT_MUCH));
    }
    if val(vv::TONE_ON) > 0.5 {
        c = coloured(c);
    }
    if film {
        let pixel = floor(in.position.xy);
        let frame = floor(fract(f.proj.w / 40.0) * 1000.0);
        let grain = random(pixel + frame * 1.7) * random(pixel.yx + frame * 2.3 + 71.0) * 4.0 - 1.0;
        c = overlay(vec3(0.5 + val(vv::FILM_GRAIN) * 0.01 * grain), c);
        c = mix(c, overlay(c, c), val(vv::FILM_OVER));
        let t = saturate((1.0 - length(from_middle) * 0.5) / max(val(vv::FILM_RADIUS), 0.0001));
        c *= max(1.0 - val(vv::FILM_DARK) * (1.0 - t * t * (3.0 - 2.0 * t)), 0.0);
    }
    if val(vv::ADJUST_ON) > 0.5 {
        let much = val(vv::ADJUST_MUCH);
        c = mix(vec3(luma(c)), c, mix(1.0, val(vv::ADJUST_COLOUR), much));
        let lin = powers(c, vec3(2.2));
        let light = smoothstep(vec3(0.0), vec3(1.0), lin);
        let shade_tint = pow(vec3(val(vv::ADJUST_DARK_R), val(vv::ADJUST_DARK_G), val(vv::ADJUST_DARK_B)), vec3(2.2));
        let light_tint = pow(vec3(val(vv::ADJUST_LIGHT_R), val(vv::ADJUST_LIGHT_G), val(vv::ADJUST_LIGHT_B)), vec3(2.2));
        let toned = lin * mix(shade_tint, light_tint, light);
        let bright = powers(mix(lin, max(toned * val(vv::ADJUST_LIGHT), vec3(0.0)), much), vec3(1.0 / 2.2));
        c = mix(bright, (bright - 0.5) * val(vv::ADJUST_CONTRAST) + 0.5, much);
    }
    if f.hour.w > 0.0 {
        // Letterbox: over what is farther than LetterBoxDepth.
        let size = vec2<f32>(textureDimensions(picture));
        let bar = (1.0 - size.x / size.y / f.hour.w) * 0.5;
        let near = depth_at(in.uv) > 0.0 && f.proj.z / max(depth_at(in.uv), 1.0e-9) <= val(vv::FILM_BARS_FAR);
        if (in.uv.y < bar || in.uv.y > 1.0 - bar) && !near {
            return vec4(vec3(0.0), scene.a);
        }
    }
    if val(vv::DITHER_ON) > 0.5 && (val(vv::DITHER_SKY) < 0.5 || val(vv::DITHER_ALL) > 0.5 || depth_at(in.uv) <= 0.0) {
        let p = floor(in.position.xy) + select(floor(fract(f.proj.w * 7.0) * 64.0), 0.0, val(vv::DITHER_STILL) > 0.5) * vec2(5.588238, 3.235);
        let way = vec2(0.06711056, 0.00583715);
        c += (fract(52.9829189 * fract(dot(p, way))) + fract(52.9829189 * fract(dot(p.yx + vec2(47.0, 17.0), way))) - 1.0) * val(vv::DITHER_MUCH) / 255.0;
    }
    return vec4(light_of(max(c, vec3(0.0))), scene.a);
}
