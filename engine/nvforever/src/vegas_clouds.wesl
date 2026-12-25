// Vegas Shaders' volumetric clouds (UNOFFICIAL port of VolumetricClouds.glsl, MarchRay.glsl,
// Temporal.frag and ShadowMap.frag; vegas_clouds.rs, docs/design/vegas-shaders.md): a layer of
// cloud round a curved Earth, marched for every fourth pixel each way (MARCH), one of four each
// frame filled into a picture of half the size (KEEP), and its shade on the ground, seen from
// above (SHADE). `val` gives the menu's values. Places are in metres, z up.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::globals::Globals;
import nvf_assets::vegas_values as vv;

struct Clouds {
    // x, y: the projection's scales; z: the frame's number; w: how much of a day it is.
    proj: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
    // The view the kept picture was made for, its projection's scales in right.w and up.w.
    was_right: vec4<f32>,
    was_up: vec4<f32>,
    was_back: vec4<f32>,
    // The eye in metres (z up); w: 1 while there is a kept picture.
    eye: vec4<f32>,
    // The light's way (z up), w how rainy it is; its colour, w how much of the sky is cloud.
    sun: vec4<f32>,
    sun_light: vec4<f32>,
    // The sky above, w the clouds' kind (-0.4 flat to 0.2 heaped); the sky at the horizon.
    top: vec4<f32>,
    low: vec4<f32>,
    // How far the wind has carried them (metres); w: how the light reaches the ground now.
    wind: vec4<f32>,
    // The weather's own colour of cloud, w its share.
    tint: vec4<f32>,
    // Which of the four pixels this frame fills; zw: how far the wind moved since the last.
    turn: vec4<f32>,
    // Towers: the ordinary clouds' share of the layer, how much they tower.
    tower: vec4<f32>,
}

@group(0) @binding(0) var<uniform> c: Clouds;
@group(0) @binding(1) var<uniform> globals: Globals;
@group(0) @binding(2) var weather_map: texture_2d<f32>;
@group(0) @binding(3) var shape_map: texture_3d<f32>;
@group(0) @binding(4) var detail_map: texture_3d<f32>;
@group(0) @binding(5) var noise_map: texture_3d<f32>;
@group(0) @binding(6) var wrap: sampler;
@group(0) @binding(7) var fresh_map: texture_2d<f32>;
@group(0) @binding(8) var kept_map: texture_2d<f32>;
@group(0) @binding(9) var clamped: sampler;

const EARTH: f32 = 6371000.0;
const EXTINCTION: f32 = 0.04;

fn val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

fn remap(v: f32, lo: f32, hi: f32) -> f32 {
    return (v - lo) / max(hi - lo, 1.0e-5);
}

// How far along `dz` a shell `above` metres over the eye is met.
fn shell(dz: f32, above: f32) -> f32 {
    return EARTH * (-dz + sqrt(dz * dz + 2.0 * above / EARTH));
}

fn way(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let d = normalize(c.right.xyz * (ndc.x / c.proj.x) + c.up.xyz * (ndc.y / c.proj.y) - c.back.xyz);
    return vec3(d.x, d.z, d.y);
}

fn heaps() -> f32 {
    return val(vv::CLOUD_HEAPS) * (1.0 - smoothstep(0.6, 0.9, c.sun_light.w));
}

fn deep() -> f32 {
    return max(val(vv::CLOUD_THICK), 10.0) / c.tower.x;
}

@if(MARCH || SHADE) fn profile(h: f32, hb: f32, kind: f32) -> f32 {
    let top = mix(0.3, 1.0, kind);
    let bottom = mix(0.08, 0.12, kind);
    return smoothstep(0.0, bottom, hb) * (1.0 - smoothstep(top * 0.6, top, h));
}

// How thick the cloud is at `p` (carried by the wind), `h_in` of the way up the layer.
@if(MARCH || SHADE) fn thickness(p: vec3<f32>, h_in: f32, lod: f32, cheap: bool) -> f32 {
    if h_in <= 0.0 || h_in >= 1.0 {
        return 0.0;
    }
    var h = h_in;
    let much = c.tower.y;
    let grow = 1.0 / c.tower.x;
    let weather = textureSampleLevel(weather_map, wrap, p.xy / max(val(vv::CLOUD_WEATHER_SIZE), 1.0), 0.0);
    let local = saturate(remap(weather.r, 1.0 - c.sun_light.w, 1.0));
    var kind = saturate(weather.g + c.top.w);
    let heap = heaps();
    var tower = 0.0;
    var hb = h;
    var storm = 0.0;
    if much > 0.0 {
        tower = saturate(local * kind * 4.0 - 0.6) * much;
        hb = h * grow;
        let spacing = 1.5 * max(val(vv::CLOUD_WEATHER_SIZE), 1.0);
        let cell = floor(p.xy / spacing);
        let r = textureSampleLevel(noise_map, wrap, vec3((cell + 0.5) / 64.0, 0.5 / 64.0), 0.0);
        let middle = (cell + 0.3 + 0.4 * r.gb) * spacing;
        let radius = 0.55 * deep() * (0.75 + 0.5 * r.r);
        var flare = smoothstep(0.72, 0.97, h);
        flare *= flare * val(vv::CLOUD_ANVIL);
        let wide = radius * mix(1.0 - 0.1 * h, 2.2, flare);
        var d = length(p.xy - middle - (r.bg - 0.5) * (2.0 * radius * flare)) / wide;
        if d < 1.6 {
            let n = textureSampleLevel(noise_map, wrap, p / (2.0 * wide), 0.0);
            d += (0.5 - n.b) * 0.6 + (0.5 - n.g) * 0.4;
        }
        storm = saturate((1.0 - d) * 3.0) * saturate((0.75 * much - r.a) * 8.0) * smoothstep(0.0, 0.03, hb);
    }
    if local <= 0.0 && storm <= 0.0 {
        return 0.0;
    }
    if much > 0.0 {
        h = hb / (1.0 + tower * min(grow - 1.0, 1.5));
        if h >= 1.0 && storm <= 0.0 {
            return 0.0;
        }
        kind += tower * (1.0 - kind);
    }
    let turbulence = val(vv::CLOUD_TURBULENCE);
    var s = p / max(val(vv::CLOUD_SHAPE_SIZE), 1.0);
    s += (textureSampleLevel(noise_map, wrap, s * 0.5, lod).rga - 0.5) * (0.15 * turbulence * mix(1.0, 0.4, heap));
    let shape = textureSampleLevel(shape_map, wrap, s, lod + val(vv::CLOUD_SMOOTH)).r;
    var base = saturate(remap(shape * profile(h, hb, kind), 1.0 - local, 1.0)) * local;
    let rise = saturate(h / mix(0.45, 1.0, kind));
    var core = saturate(remap(shape, mix(1.0 - local, 1.0, 0.9 * rise * (1.0 - 0.5 * tower)), 1.0));
    core *= smoothstep(0.0, 0.03, hb) * (1.0 - smoothstep(0.85, 1.0, rise));
    core = saturate(remap(core, 0.1, 1.0)) * local;
    base = mix(base, core, heap);
    if much > 0.0 {
        base = max(base, saturate((storm - 0.5 * (1.0 - shape)) * 2.0));
    }
    if base <= 0.0 {
        return 0.0;
    }
    if !cheap {
        var q = (p + vec3(0.0, 0.0, c.wind.z)) / max(val(vv::CLOUD_DETAIL_SIZE), 1.0);
        let warp = textureSampleLevel(noise_map, wrap, q * 0.125, lod);
        q += (warp.rga - 0.5) * turbulence * mix(1.0, 0.5, heap);
        var detail = mix(textureSampleLevel(detail_map, wrap, q, lod).r, warp.g, val(vv::CLOUD_DETAIL_SMOOTH));
        let fine = val(vv::CLOUD_FINE);
        if fine > 0.0 {
            let f = (p + vec3(0.0, 0.0, 1.7 * c.wind.z)) / max(val(vv::CLOUD_FINE_SIZE), 1.0) + (warp.gar - 0.5) * turbulence;
            detail = mix(detail, detail * 0.65 + textureSampleLevel(detail_map, wrap, f, lod).r * 0.35, fine);
        }
        let wisps = mix(mix(detail, 1.0 - detail, saturate(hb * 6.0)), 1.0 - detail, heap);
        let eaten = val(vv::CLOUD_EROSION) * mix(1.0, mix(0.35, 1.0, smoothstep(0.0, 0.2, hb)), heap);
        base = saturate(remap(base, wisps * eaten, 1.0));
    }
    base = saturate(base * max(val(vv::CLOUD_EDGE), 1.0) * (1.0 + 0.5 * heap));
    return base * val(vv::CLOUD_DENSITY) * mix(0.6, 1.0, weather.b);
}

fn luma(v: vec3<f32>) -> f32 {
    return dot(v, vec3(0.2126, 0.7152, 0.0722));
}

@if(MARCH) fn phase(cos_t: f32, g: f32) -> f32 {
    return (1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * cos_t, 1.0e-4), 1.5);
}

// The clouds along `dir`: their light, and in alpha how much shows through them.
@if(MARCH) fn march(dir: vec3<f32>, jitter: f32) -> vec4<f32> {
    let bottom = val(vv::CLOUD_BASE);
    let thick = deep();
    let above = max(bottom - c.eye.z, 50.0);
    let most = val(vv::CLOUD_FAR);
    let start = shell(dir.z, above);
    if dir.z < -0.15 || start > most {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    let end = min(shell(dir.z, above + thick), start + 4.0 * thick + 8000.0);
    var steps = max(val(vv::CLOUD_STEPS), 4.0);
    if c.tower.y > 0.0 {
        steps = max(steps, 64.0);
    }
    let dt = (end - start) / steps;
    let light = c.sun.xyz;
    let cos_t = dot(dir, light);
    let rain = c.sun.w;
    let sun = c.sun_light.rgb * val(vv::CLOUD_SUN) * mix(0.15, 1.0, c.proj.w) * (1.0 - 0.6 * rain);
    let ambient_top = c.top.rgb * val(vv::CLOUD_AMBIENT) * (1.0 - 0.4 * rain);
    let ambient_low = mix(c.low.rgb, c.top.rgb, 0.5) * val(vv::CLOUD_AMBIENT) * 0.5 * (1.0 - 0.6 * rain);
    let light_step = thick * c.tower.x / 12.0;
    let light_rise = max(light.z, 0.1);
    let forward = val(vv::CLOUD_FORWARD);
    let ph0 = 0.5 * (phase(cos_t, forward) + phase(cos_t, -0.3));
    let ph1 = 0.25 * (phase(cos_t, forward * 0.5) + phase(cos_t, -0.15));
    let ph2 = 0.125 * (phase(cos_t, forward * 0.25) + phase(cos_t, -0.075));
    let heap = heaps();
    let carried = vec3(c.wind.xy, 0.0);
    var light_sum = vec3(0.0);
    var left = 1.0;
    var far_sum = 0.0;
    var far_weight = 0.0;
    for (var i = 0.0; i < steps; i += 1.0) {
        if left < 0.01 {
            break;
        }
        let t = start + (i + jitter) * dt;
        let altitude = c.eye.z + t * dir.z + t * t / (2.0 * EARTH);
        let h = (altitude - bottom) / thick;
        let p = vec3(c.eye.xy + dir.xy * t, altitude) + carried;
        let lod = saturate(t / 40000.0) * 2.0 * (1.0 - 0.5 * saturate(val(vv::CLOUD_SHARP)));
        let there = thickness(p, h, lod, false);
        if there <= 0.0 {
            continue;
        }
        var toward = 0.0;
        var reach = 0.0;
        var stride = light_step * 0.5;
        for (var j = 0; j < 6; j += 1) {
            reach += stride;
            toward += thickness(p + light * reach, h + reach * light_rise / thick, lod + 1.0, j > 2) * stride;
            stride *= 2.0;
        }
        let hb = h / c.tower.x;
        toward *= 1.0 - 0.8 * c.tower.y * saturate((hb - 0.5) / 1.5);
        let e2 = exp(-EXTINCTION * toward * 0.0625);
        let e1 = pow(e2, 4.0);
        let e0 = pow(e1, 4.0);
        let powder = 1.0 - exp(-2.0 * EXTINCTION * there * 40.0);
        var ambient = mix(ambient_low, ambient_top, saturate(hb));
        ambient = mix(ambient, vec3(luma(ambient) * 1.15), 0.7 * c.tower.y * saturate((hb - 0.5) / 1.5));
        let low = mix(1.0, mix(0.75, 1.0, smoothstep(0.0, 0.2, hb)), heap);
        let shine = (sun * (e0 * ph0 + e1 * ph1 + e2 * ph2) * mix(0.5, 1.0, powder) + ambient) * low;
        let through = exp(-EXTINCTION * there * dt);
        light_sum += left * shine * (1.0 - through);
        far_sum += t * left * (1.0 - through);
        far_weight += left * (1.0 - through);
        left *= through;
    }
    light_sum *= mix(vec3(1.0), c.tint.rgb, c.tint.w);
    var dist = start;
    if far_weight > 0.0 {
        dist = far_sum / far_weight;
    }
    let haze_at = max(val(vv::CLOUD_HAZE), 1.0);
    let haze = exp(-(dist * dist) / (haze_at * haze_at)) * saturate((most - dist) / (0.4 * most));
    return vec4(light_sum * haze, mix(1.0, left, haze));
}

@if(MARCH) @fragment
fn clouds_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    // This frame's one of the four pixels of the kept picture.
    let size = vec2<f32>(textureDimensions(kept_map));
    let px = floor(in.position.xy);
    let uv = (px * 2.0 + c.turn.xy + 0.5) / size;
    let jitter = fract(52.9829189 * fract(dot(px + 5.588238 * (c.proj.z % 64.0), vec2(0.06711056, 0.00583715))));
    return march(way(uv), jitter);
}

@if(KEEP) @fragment
fn clouds_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let px = floor(in.position.xy);
    let block = vec2<i32>(px * 0.5);
    let most = vec2<i32>(textureDimensions(fresh_map)) - 1;
    let now = textureLoad(fresh_map, clamp(block, vec2(0), most), 0);
    var lo = now;
    var hi = now;
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let n = textureLoad(fresh_map, clamp(block + vec2(x, y), vec2(0), most), 0);
            lo = min(lo, n);
            hi = max(hi, n);
        }
    }
    let size = vec2<f32>(textureDimensions(kept_map));
    let dir = way((px + 0.5) / size);
    // Where this stretch of cloud was in the last picture: turned with the view, and carried by
    // the wind.
    let at = dir * shell(dir.z, max(val(vv::CLOUD_BASE) + 0.4 * val(vv::CLOUD_THICK) - c.eye.z, 50.0)) + vec3(c.turn.zw, 0.0);
    let was = vec3(at.x, at.z, at.y);
    let front = -dot(was, c.was_back.xyz);
    if front <= 0.0 || c.eye.w < 0.5 {
        return now;
    }
    let uv = vec2(dot(was, c.was_right.xyz) * c.was_right.w, -dot(was, c.was_up.xyz) * c.was_up.w) / front * 0.5 + 0.5;
    if any(uv < vec2(0.0)) || any(uv > vec2(1.0)) {
        return now;
    }
    let kept = clamp(textureSampleLevel(kept_map, clamped, uv, 0.0), lo, hi);
    let fresh = all(px - floor(px * 0.5) * 2.0 == c.turn.xy);
    return select(kept, mix(now, kept, val(vv::CLOUD_HISTORY)), fresh);
}

// How much of the sun comes through to each place of the ground round the eye.
@if(SHADE) @fragment
fn clouds_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let range = val(vv::CLOUD_SHADE_RANGE);
    // It moves with the eye by whole pixels, so that the shade does not crawl.
    let texel = range * fwidth(in.uv.x);
    let at = floor(c.eye.xy / texel) * texel + (in.uv - 0.5) * range;
    let light = normalize(vec3(c.sun.xy, max(c.sun.z, 0.25)));
    let thick = deep();
    let stride = thick / light.z / 8.0;
    let bottom = val(vv::CLOUD_BASE);
    var sum = 0.0;
    for (var i = 0; i < 8; i += 1) {
        let p = vec3(at, bottom) + light * ((f32(i) + 0.5) * stride);
        // Smooth (`ShadowPrefilter`): from the large shapes alone, blurred so far.
        let even = val(vv::CLOUD_SHADE_EVEN) > 0.5;
        sum += thickness(p + vec3(c.wind.xy, 0.0), (p.z - bottom) / thick, select(1.0, 1.0 + val(vv::CLOUD_SHADE_SOFT), even), false) * stride;
    }
    return vec4(exp(-EXTINCTION * sum), 0.0, 0.0, 1.0);
}
