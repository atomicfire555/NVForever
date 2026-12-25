// Vegas Shaders' camera looks over the graded picture (UNOFFICIAL port; vegas_look.rs,
// docs/design/vegas-shaders.md): local exposure (LocalExposure.fx.hlsl), lens smudges
// (Lens.fx.hlsl), the dream (Dream.fx.hlsl) and the body camera (Bodycam.frag). `val` gives the
// menu's values (nvf_assets vegas_values.rs), by the hour where they differ. Entries: `measure` (the picture at a sixteenth, and its log
// brightness), then `look`, once for the first three and once more (BODY_CAMERA) for the last.
// `look` also writes what its next frame looks back at. The picture holds linear light; the
// dream and the body camera work in display values, as they do there.

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
@if(!MEASURE) import bevy_render::globals::Globals;
@if(!MEASURE) import nvf_assets::vegas_values as vv;

struct Look {
    // Each 0 when off. x: local exposure, y: lens smudges, z: the dream, w: the body camera.
    on: vec4<f32>,
    // xy: the picture's size, z: the aspect, w: 1 while last frame's picture may be read.
    size: vec4<f32>,
    // Lens smudges: strength, exponent, smudginess.
    lens: vec4<f32>,
    // The dream. x: seconds, y: hue turn, z: warp, w: colour split.
    dream: vec4<f32>,
    // Tracers, the stare's tunnel, blocks that keep the old picture, blocks that go flat.
    trails: vec4<f32>,
    // The melt: how far, which set, zoom.
    melt: vec4<f32>,
    // Dark edges, dither, extra colour; w: how much of the exposure's lag shows.
    finish: vec4<f32>,
    // The dream's coarse pixels, and two seeds.
    grid: vec4<f32>,
    // The body camera. Exposure, contrast, saturation, lift.
    tone: vec4<f32>,
    // Cool, grain, low light, veiling glare.
    sensor: vec4<f32>,
    // The mount: offset, roll, zoom.
    mount: vec4<f32>,
    // The turn this frame, and the rolling shutter's lean (texture coordinates).
    turn: vec4<f32>,
    // A shot's flash and the dip after, how much is moving, the video frame's number.
    shot: vec4<f32>,
    // x: 1 to show the last video frame again; y: how far out of focus it hunts (pixels at 1080
    // lines), z: broken blocks, w: how fast the exposure follows this frame.
    video: vec4<f32>,
    // The date over the picture: how much, its pixels' size, its look, how many letters a line.
    osd: vec4<f32>,
    // Two lines of 32 letters, a byte each (vegas_look.rs `letters`).
    text: array<vec4<u32>, 4>,
}

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> u: Look;
@if(!MEASURE) @group(0) @binding(3) var small: texture_2d<f32>;
@if(!MEASURE) @group(0) @binding(4) var before: texture_2d<f32>;
@if(!MEASURE) @group(0) @binding(5) var<uniform> globals: Globals;

@if(!MEASURE) fn val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

struct Out {
    @location(0) colour: vec4<f32>,
    @location(1) kept: vec4<f32>,
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

@if(MEASURE) @fragment
fn measure(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    var light = vec3(0.0);
    var stops = 0.0;
    for (var j = 0; j < 4; j += 1) {
        for (var i = 0; i < 4; i += 1) {
            let at = in.uv + (vec2(f32(i), f32(j)) - 1.5) * 4.0 / u.size.xy;
            let c = clamp(textureSampleLevel(picture, linear_sampler, at, 0.0).rgb, vec3(0.0), vec3(65000.0));
            light += c / 16.0;
            stops += log2(max(luma(c), 1.0e-4)) / 16.0;
        }
    }
    return vec4(light, stops);
}

@if(!MEASURE) fn shown(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
}

@if(!MEASURE) fn now(at: vec2<f32>) -> vec3<f32> {
    return shown(textureSampleLevel(picture, linear_sampler, at, 0.0).rgb);
}

@if(!MEASURE) fn last(at: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(before, linear_sampler, at, 0.0).rgb;
}

@if(!MEASURE) fn hash(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@if(!MEASURE) fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0)), f.x), f.y);
}

// Smudges and specks on the glass, 0 to 1.
@if(!MEASURE) fn dirt(at: vec2<f32>) -> f32 {
    let p = at * vec2(u.size.z, 1.0);
    let blotch = smoothstep(0.55, 0.85, noise(p * 3.0 + 11.0) * 0.65 + noise(p * 7.0 + 3.0) * 0.35);
    let cell = floor(p * 24.0);
    let speck = select(0.0, 1.0 - smoothstep(0.1, 0.35, length(fract(p * 24.0) - 0.5)), hash(cell + 41.0) > 0.93);
    return saturate(blotch * 0.7 + speck * 0.6);
}

// Each part of the picture brought toward the whole view's brightness: shade lifted by a share of
// the difference, bright parts calmed, less at the edge of something bright or dark.
@if(!MEASURE && !BODY_CAMERA) fn exposed(c: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    let texel = 16.0 / u.size.xy * (val(vv::EXPOSE_WIDE) / 4.0);
    var near = 0.0;
    var weights = 0.0;
    for (var j = -5; j <= 5; j += 1) {
        for (var i = -5; i <= 5; i += 1) {
            let o = vec2(f32(i), f32(j)) * 1.5;
            let w = exp(-0.03125 * dot(o, o));
            near += w * textureSampleLevel(small, linear_sampler, uv + o * texel, 0.0).a;
            weights += w;
        }
    }
    near /= weights;
    var whole = 0.0;
    for (var j = 0; j < 5; j += 1) {
        for (var i = 0; i < 5; i += 1) {
            whole += textureSampleLevel(small, linear_sampler, (vec2(f32(i), f32(j)) + 0.5) / 5.0, 0.0).a * 0.04;
        }
    }
    let stops = whole - near;
    let own = log2(max(luma(c), 1.0e-4)) - near;
    let shift = stops * select(val(vv::EXPOSE_BRIGHT), val(vv::EXPOSE_SHADE), stops > 0.0) * exp2(-max(abs(own) - 1.0, 0.0) * val(vv::EXPOSE_EDGE));
    return c * exp2(clamp(shift, -3.0, 3.0));
}

@if(!MEASURE) fn turned_hue(c: vec3<f32>, h: f32) -> vec3<f32> {
    let y = dot(c, vec3(0.299, 0.587, 0.114));
    let i = dot(c, vec3(0.596, -0.274, -0.322));
    let q = dot(c, vec3(0.211, -0.523, 0.312));
    let a = i * cos(h) - q * sin(h);
    let b = i * sin(h) + q * cos(h);
    return vec3(y + 0.956 * a + 0.621 * b, y - 0.272 * a - 0.647 * b, y - 1.106 * a + 1.703 * b);
}

@if(!MEASURE && !BODY_CAMERA) fn split_now(at: vec2<f32>, by: f32) -> vec3<f32> {
    let o = vec2(0.003 * by, 0.0);
    return vec3(now(at + o).r, now(at).g, now(at - o).b);
}

// Hold still and the view falls into itself: a swirl, then hexagons inside hexagons.
@if(!MEASURE && !BODY_CAMERA) fn tunnel(uv: vec2<f32>, stare: f32, t: f32) -> vec3<f32> {
    let aspect = vec2(u.size.z, 1.0);
    let c = (uv - 0.5) * aspect;
    let r = max(length(c), 1.0e-4);
    let a = atan2(c.y, c.x);
    let twist = stare * 1.6 * exp(-r * 2.5) + 0.05 * stare * sin(r * 14.0 - t * 2.0);
    let swirl = split_now(0.5 + vec2(cos(a + twist), sin(a + twist)) * r * (1.0 - 0.12 * stare * sin(t * 0.8 + r * 10.0)) / aspect, stare);
    let hex = max(max(abs(c.x) * 0.8660254 + abs(c.y) * 0.5, abs(c.y)), 1.0e-4);
    let deep = log2(hex / 0.62) + t * 0.15 * stare;
    let ring = floor(deep);
    let inside = deep - ring;
    let wedge = 1.0471833;
    var wa = a + ring * 0.5 + t * 0.05;
    wa = abs(wa - wedge * floor(wa / wedge) - wedge * 0.5) + 0.35;
    var dir = vec2(cos(wa), sin(wa));
    dir /= max(abs(dir.x) * 0.8660254 + abs(dir.y) * 0.5, abs(dir.y));
    var nested = turned_hue(split_now(0.5 + dir * 0.62 * exp2(inside - 1.0) / aspect, stare), ring * 0.9 + t * 0.2);
    nested = nested * (smoothstep(0.0, 0.05, inside) * (1.0 - smoothstep(0.95, 1.0, inside)) * 0.85 + 0.15);
    let d = turned_hue(mix(swirl, nested, smoothstep(0.45, 1.0, stare)), stare * 1.4 * sin(t * 0.3));
    return mix(vec3(dot(d, vec3(0.3, 0.59, 0.11))), d, 1.0 + 0.9 * stare);
}

// The dream's first half, which its next frame looks back at: tracers, the tunnel, stuck blocks.
@if(!MEASURE && !BODY_CAMERA) fn lingering(uv: vec2<f32>) -> vec3<f32> {
    let old = u.size.w;
    var c = mix(now(uv), last(uv), u.trails.x * old);
    if u.trails.y > 0.0 {
        c = mix(c, tunnel(uv, u.trails.y, u.dream.x), smoothstep(0.0, 0.25, u.trails.y));
    }
    let block = floor(uv * u.grid.xy / 8.0);
    if hash(block + u.grid.w) < u.trails.z * old {
        c = last(uv + vec2((hash(block * 1.7) - 0.5) * 0.04, 0.004));
    }
    return c;
}

@if(!MEASURE && !BODY_CAMERA) fn folded(at: vec2<f32>) -> vec2<f32> {
    return 1.0 - abs(at - 2.0 * floor(at * 0.5) - 1.0);
}

// Now and then everything slides into a Julia set and back.
@if(!MEASURE && !BODY_CAMERA) fn melted(uv: vec2<f32>) -> vec3<f32> {
    let t = u.dream.x;
    let f = u.melt.x;
    let aspect = vec2(u.size.z, 1.0) * 2.4;
    let a = t * 0.11 + u.melt.y * 1.7;
    var c = vec2(0.285, 0.01) + 0.02 * vec2(cos(a * 2.0), sin(a * 2.0));
    if u.melt.y < 1.5 {
        c = 0.7885 * vec2(cos(a), sin(a));
    } else if u.melt.y < 2.5 {
        c = vec2(-0.8, 0.156) + 0.05 * vec2(sin(a * 1.3), cos(a));
    } else if u.melt.y < 3.5 {
        c = vec2(-0.123, 0.745) + 0.03 * vec2(sin(a), cos(a * 0.7));
    }
    let m = vec2(1.0, 0.0) - 4.0 * c;
    let ml = length(m);
    let root = vec2(sqrt(0.5 * (ml + m.x)), sign(m.y) * sqrt(max(0.0, 0.5 * (ml - m.x))));
    let still = 0.5 * (vec2(1.0, 0.0) + root);
    var z = (uv - 0.5) * aspect / u.melt.z + still * (1.0 - 1.0 / u.melt.z);
    var steps = 0.0;
    var escaped = 0.0;
    for (var k = 0; k < 48; k += 1) {
        z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
        if dot(z, z) > 64.0 {
            escaped = 1.0;
            break;
        }
        steps += 1.0;
    }
    let even = steps + 1.0 - log2(max(0.5 * log2(max(dot(z, z), 1.0e-6)), 1.0e-3));
    let goal = select(0.5 + z / aspect, vec2(even / 10.0 + t * 0.03, 0.5 + atan2(z.y, z.x) / 6.2831), escaped > 0.5);
    let s = lingering(folded(mix(uv, goal, f)));
    let grey = dot(s, vec3(0.3, 0.59, 0.11));
    let palette = 0.5 + 0.5 * cos(6.2831 * (even / 24.0 + grey + vec3(0.0, 0.33, 0.67) + t * 0.05));
    return mix(s, s * 0.55 + palette * 0.6, f * f * f * (0.3 + 0.7 * escaped));
}

@if(!MEASURE && !BODY_CAMERA) fn dreamt(at: vec2<f32>) -> vec3<f32> {
    let t = u.dream.x;
    let warp = u.dream.z;
    let c = at - 0.5;
    let r = length(c);
    let turn = warp * 0.35 * sin(t * 0.4) * (1.0 - smoothstep(0.0, 0.6, r));
    var uv = 0.5 + vec2(c.x * cos(turn) + c.y * sin(turn), c.y * cos(turn) - c.x * sin(turn));
    uv += warp * 0.006 * vec2(sin(uv.y * 40.0 + t * 2.0), cos(uv.x * 34.0 + t * 1.6));
    let block = floor(uv * u.grid.xy / 8.0);
    let roll = hash(block + u.grid.z);
    let flat = roll < u.trails.w;
    if flat {
        uv = (block + 0.5) * 8.0 / u.grid.xy;
    }
    let o = vec2(u.dream.w, 0.0);
    var col = vec3(lingering(uv + o).r, lingering(uv).g, lingering(uv - o).b);
    if flat {
        col = floor(col * 4.0) / 4.0 + select(vec3(0.0), vec3(-0.15, 0.2, -0.15), roll < u.trails.w * 0.2727);
    }
    if u.melt.x > 0.001 {
        col = melted(uv);
    }
    col = turned_hue(col, u.dream.y);
    col = mix(vec3(dot(col, vec3(0.299, 0.587, 0.114))), col, 1.0 + u.finish.z);
    col *= 1.0 - u.finish.x * smoothstep(0.35, 0.85, r);
    // 31 steps of colour, dithered on the coarse pixels.
    let g = floor(uv * u.grid.xy);
    let fine = floor(0.5 * g);
    let threshold = fract(fine.x * 0.5 + fine.y * fine.y * 0.75) * 0.25 + fract(g.x * 0.5 + g.y * g.y * 0.75) - 0.5;
    return max(mix(col, floor(col * 31.0 + 0.5 + threshold) / 31.0, u.finish.y), vec3(0.0));
}

@if(!MEASURE && !BODY_CAMERA) @fragment
fn look(in: FullscreenVertexOutput) -> Out {
    var out: Out;
    let uv = in.uv;
    let src = textureSampleLevel(picture, linear_sampler, uv, 0.0);
    var c = src.rgb;
    out.kept = vec4(shown(c), 1.0);
    if u.on.z > 0.0 {
        out.kept = vec4(lingering(uv), 1.0);
        c = pow(dreamt(uv), vec3(2.2));
    }
    if u.on.x > 0.0 {
        c = exposed(c, uv);
    }
    if u.on.y > 0.0 {
        // What is bright near here lights the smudges on the glass.
        var glow = vec3(0.0);
        for (var i = 0; i < 12; i += 1) {
            let a = f32(i) * 2.39996;
            let at = uv + vec2(cos(a), sin(a) * u.size.z) * 0.02 * sqrt(f32(i) + 0.5);
            glow += max(textureSampleLevel(small, linear_sampler, at, 0.0).rgb - 0.7, vec3(0.0)) / 12.0;
        }
        let l = max(luma(glow), 1.0e-6);
        c += pow(dirt(uv), max(3.0 - u.lens.z, 0.0)) * (glow / l) * pow(l, u.lens.y) * u.lens.x * step(1.0e-5, l);
    }
    out.colour = vec4(c, src.a);
    return out;
}

// Where the wide lens shows a place of the screen from, after the mount's sway and roll.
@if(!MEASURE && BODY_CAMERA) fn bent(at: vec2<f32>) -> vec2<f32> {
    let aspect = vec2(u.size.z, 1.0);
    var p = (at * 2.0 - 1.0) * aspect;
    let s = sin(u.mount.z);
    let c = cos(u.mount.z);
    p = vec2(p.x * c - p.y * s, p.x * s + p.y * c) / max(u.mount.w, 1.0) + u.mount.xy * 2.0 * aspect;
    let k = val(vv::BODY_BEND) * 0.25;
    p *= (1.0 + k * dot(p, p)) / (1.0 + val(vv::BODY_FIT) * k * (u.size.z * u.size.z + 1.0));
    return p / aspect * 0.5 + 0.5;
}

@if(!MEASURE && BODY_CAMERA) fn smeared(at: vec2<f32>) -> vec3<f32> {
    if length(u.turn.xy * u.size.xy) < 0.75 {
        return now(at);
    }
    var c = vec3(0.0);
    for (var i = 0; i < 7; i += 1) {
        c += now(at + u.turn.xy * (f32(i) / 6.0 - 0.5));
    }
    return c / 7.0;
}

@if(!MEASURE && BODY_CAMERA) fn chroma(c: vec3<f32>) -> vec2<f32> {
    let y = luma(c);
    return vec2((c.b - y) * 0.5389, (c.r - y) * 0.6350);
}

// The bright end rolled over, black and white kept.
@if(!MEASURE && BODY_CAMERA) fn to_white(c: vec3<f32>) -> vec3<f32> {
    let m = max(c.r, max(c.g, c.b));
    let l = min(luma(c), 1.0);
    return select(c, mix(c, vec3(l), saturate((m - 1.0) / max(m - l, 1.0e-4))), m > 1.0);
}

// The letters, three pixels by five, from the top left: 0 to 9, A to Z, then : / - . and *.
@if(!MEASURE && BODY_CAMERA) const FONT: array<u32, 42> = array<u32, 42>(31599u, 11415u, 29671u, 29647u, 23497u, 31183u, 31215u, 29330u, 31727u, 31695u, 31725u, 27566u, 31015u, 27502u, 31143u, 31140u, 31087u, 23533u, 29847u, 4719u, 23469u, 18727u, 24557u, 27501u, 31599u, 31716u, 31609u, 31661u, 31183u, 29842u, 23407u, 23402u, 23549u, 23213u, 23186u, 29351u, 1040u, 4772u, 448u, 2u, 0u, 4088u);

// How much of a letter's pixel lies here, `at` in pixels of the text from its first letter.
@if(!MEASURE && BODY_CAMERA) fn letter(at: vec2<f32>) -> f32 {
    let line = floor(at.y / 8.0);
    let column = floor(at.x / 4.0);
    if line < 0.0 || line > 1.0 || column < 0.0 || column > 31.0 {
        return 0.0;
    }
    let i = u32(line * 32.0 + column);
    let code = (u.text[i / 16u][(i / 4u) % 4u] >> (8u * (i % 4u))) & 255u;
    let p = vec2<u32>(floor(vec2(at.x - column * 4.0, at.y - line * 8.0)));
    if code >= 42u || p.x > 2u || p.y > 4u {
        return 0.0;
    }
    var glyphs = FONT;
    return f32((glyphs[code] >> (14u - (p.y * 3u + p.x))) & 1u);
}

// The camera's own writing: the date and the time, white with a dark edge, and a red dot.
@if(!MEASURE && BODY_CAMERA) fn written(c: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if u.osd.x <= 0.0 {
        return c;
    }
    let size = max(u.osd.y * u.size.y / 1080.0, 1.0);
    let wide = u.osd.w * 4.0;
    // Top right; in the lower left as a third look.
    let corner = select(vec2(u.size.x / size - wide - 10.0, 10.0), vec2(10.0, u.size.y / size - 26.0), u.osd.z > 1.5 && u.osd.z < 2.5);
    let at = uv * u.size.xy / size - corner;
    let on = letter(at);
    let edge = max(max(letter(at + vec2(1.0, 0.0)), letter(at - vec2(1.0, 0.0))), max(letter(at + vec2(0.0, 1.0)), letter(at - vec2(0.0, 1.0))));
    var out = mix(c, vec3(0.0), 0.6 * edge * (1.0 - on) * u.osd.x);
    out = mix(out, vec3(0.95), on * u.osd.x);
    if u.osd.z > 0.5 && u.osd.z < 1.5 {
        let dot_at = at - vec2(-6.0, 2.0);
        out = mix(out, vec3(0.9, 0.08, 0.05), (1.0 - smoothstep(1.8, 2.4, length(dot_at))) * u.osd.x * step(0.5, fract(u.shot.w / 30.0)));
    }
    return out;
}

@if(!MEASURE && BODY_CAMERA) @fragment
fn look(in: FullscreenVertexOutput) -> Out {
    var out: Out;
    let uv = in.uv;
    let alpha = textureSampleLevel(picture, linear_sampler, uv, 0.0).a;
    // Between video frames the last one shows again.
    if u.video.x * u.size.w > 0.5 {
        let held = last(uv);
        out.colour = vec4(pow(held, vec3(2.2)), alpha);
        out.kept = vec4(held, textureSampleLevel(before, linear_sampler, uv, 0.0).a);
        return out;
    }
    let px = 1.0 / u.size.xy;
    let scale = u.size.y / 1080.0;
    let shutter = u.turn.zw * (uv.y - 0.5);
    let at = bent(uv) + shutter;
    let edge = length((uv * 2.0 - 1.0) * vec2(u.size.z, 1.0));
    // Colour fringes toward the edges, and the shutter's smear.
    let fringe = val(vv::BODY_FRINGE) * scale * px.y * edge * edge * 0.5;
    let away = normalize(at - 0.5 + 1.0e-5) * fringe + vec2(val(vv::BODY_SPLIT) * scale * px.x, 0.0);
    var c = vec3(smeared(at + away).r, smeared(at).g, smeared(at - away).b);
    // A cheap lens: soft, softer toward the edges.
    // And out of focus while it hunts for it.
    let radius = (val(vv::BODY_EDGES) * edge * edge * 2.0 + val(vv::BODY_SOFT) * 2.5 + u.video.y) * scale;
    let turn = fract(52.9829189 * fract(dot(uv * u.size.xy, vec2(0.06711056, 0.00583715)))) * 1.570796;
    var ring = vec3(0.0);
    for (var i = 0; i < 4; i += 1) {
        let a = f32(i) * 1.570796 + turn;
        ring += now(at + px * radius * 0.5 * vec2(cos(a), sin(a))) + now(at + px * radius * vec2(cos(a + 0.785398), sin(a + 0.785398)));
    }
    c = mix(c, c * 0.2 + ring * 0.1, saturate(radius * 4.0));
    // Oversharpened by the camera.
    let e = px * 1.25;
    let around = (now(at + vec2(e.x, 0.0)) + now(at - vec2(e.x, 0.0)) + now(at + vec2(0.0, e.y)) + now(at - vec2(0.0, e.y))) * 0.25;
    c += (c - around) * val(vv::BODY_SHARP);
    // Colour at half the picture's resolution, as video keeps it.
    let cell = px * max(2.0 * scale, 2.0);
    let soft = now(bent((floor(uv / cell) + 0.5) * cell) + shutter);
    let y = luma(c);
    let k = mix(chroma(c), chroma(soft), val(vv::BODY_CHROMA));
    c = vec3(y + k.y * 1.5748, y - k.x * 0.187324 - k.y * 0.468124, y + k.x * 1.8556);
    // Bright areas bleed over what is near them, and wash out the shade.
    var glow = vec3(0.0);
    var veil = vec3(0.0);
    for (var i = 0; i < 8; i += 1) {
        let a = f32(i) * 0.785398;
        let way = vec2(cos(a) / u.size.z, sin(a));
        glow += max(now(at + way * 0.012) - 0.65, vec3(0.0)) * 0.65 + max(now(at + way * 0.035) - 0.65, vec3(0.0)) * 0.35;
        veil += max(shown(textureSampleLevel(small, linear_sampler, at + way * select(0.09, 0.2, (i & 1) == 1), 0.0).rgb) - 0.55, vec3(0.0)) * 0.125;
    }
    c += glow * (0.25 * val(vv::BODY_GLOW) + 0.5 * u.shot.x);
    c += veil * (0.12 + 0.10 * (1.0 - saturate(luma(c)))) * u.sensor.w;
    // Very bright lights bleed into streaks up and down the sensor's columns.
    if val(vv::BODY_SMEAR) > 0.0 {
        var streak = vec3(0.0);
        for (var i = 1; i <= 6; i += 1) {
            let o = vec2(0.0, (f32(i) - 0.5 + turn / 1.570796) * 0.045);
            streak += (max(now(at + o) - 0.85, vec3(0.0)) + max(now(at - o) - 0.85, vec3(0.0))) * (1.0 - f32(i) / 7.0);
        }
        c += streak * (0.35 * val(vv::BODY_SMEAR) * (1.0 + u.sensor.z));
    }
    // Video blocks in the dark and flat parts, and everywhere while the view turns fast.
    let block = now(bent((floor(uv * u.size.xy / 8.0) + 0.5) * 8.0 * px) + shutter);
    let flat = 1.0 - saturate(length(c - around) * 8.0);
    let dark = 1.0 - saturate(luma(block) * 2.5);
    // Ringing in the blocks that hold a hard edge (`MosquitoNoise`).
    let cell8 = floor(uv * u.size.xy / 8.0);
    let hard = smoothstep(0.08, 0.3, length(c - block)) * (1.0 - smoothstep(0.05, 0.25, length(c - around)));
    c += (hash(floor(uv * u.size.xy / 2.0) + floor(u.shot.w / 2.0) * 9.7) - 0.5) * hard * 0.22 * val(vv::BODY_RING);
    // A burst of broken blocks (`Hiccups`): squares of the picture from somewhere else.
    if u.video.z > 0.0 {
        let big = floor(uv * u.size.xy / 32.0);
        let row = hash(vec2(big.y, floor(u.shot.w / 3.0)));
        if row < u.video.z * 0.35 && hash(big + floor(u.shot.w / 3.0) * 3.1) < 0.7 {
            c = now(at + vec2(hash(big.yx + 5.0) - 0.5, 0.0) * 0.12) * vec3(0.92, 1.05, 0.95);
        }
    }
    c = mix(c, block, saturate(val(vv::BODY_BLOCKS) * flat * dark + u.shot.z * 0.1 * 0.35 * (0.4 + 0.6 * flat)));
    c += dirt(uv) * (luma(glow) * 0.125 + 0.2 * luma(c) * luma(c)) * val(vv::BODY_DIRT);
    // The camera's own colour: overexposed, hard contrast, washed out, a green cast.
    // Its exposure lags behind the light (`AutoExposure`): what it is set for is kept in the last
    // picture's alpha, 0 to 1 for 16 stops.
    var seen = 0.0;
    for (var j = 0; j < 5; j += 1) {
        for (var i = 0; i < 5; i += 1) {
            seen += textureSampleLevel(small, linear_sampler, (vec2(f32(i), f32(j)) + 0.5) / 5.0, 0.0).a * 0.04;
        }
    }
    let was_set = textureSampleLevel(before, linear_sampler, vec2(0.5), 0.0).a;
    // (The first frame looks back at the picture itself, which is opaque: nothing is set yet.)
    let set_for = select(seen, mix(was_set * 16.0 - 12.0, seen, u.video.w), u.size.w > 0.5 && was_set > 0.01 && was_set < 0.98);
    // (What is measured is light, what is multiplied its stored colour.)
    c *= clamp(exp2((seen - set_for) * u.finish.w / 2.2), 0.2, 5.0);
    c *= u.tone.x * (1.0 + u.shot.x * 1.5) * (1.0 - u.shot.y * 0.4);
    c = pow(max(to_white(c), vec3(0.0)), vec3(1.0 / (1.0 + u.tone.w)));
    c = max(to_white((c - 0.5) * u.tone.y + 0.5), vec3(0.0));
    c *= mix(vec3<f32>(1.0), vec3<f32>(0.9495, 1.0005, 1.1434), u.sensor.x);
    c = mix(vec3(luma(c)), c, u.tone.z) * mix(vec3(1.0), vec3<f32>(0.94, 1.0, 0.95), val(vv::BODY_TINT));
    c = mix(c, vec3(0.96, 1.0, 0.97) * pow(max(luma(c), 0.0), 0.85), u.sensor.z * 0.9);
    c = saturate((1.0 - exp(-max(to_white(c), vec3(0.0)) * 1.15)) / (1.0 - exp(-1.15)));
    // Sensor noise, a new pattern each video frame.
    let q = floor(uv * u.size.xy);
    let f = u.shot.w;
    let speckle = vec3(hash(q * 1.3 + f * 3.7), hash(q * 0.7 + f * 5.1), hash(q * 1.9 + f * 7.3)) - 0.5;
    c += (hash(q + f * 17.31) - 0.5 + speckle * 0.4) * (u.sensor.y * 0.06 * mix(1.0, 0.35, saturate(luma(c) * 1.5)) * (1.0 + u.sensor.z * 1.5));
    // The sensor's own columns and rows, in deep shade.
    let columns = (hash(vec2(q.x, 19.3)) - 0.5) * 0.75 + (hash(vec2(floor(q.x * 0.5), 73.1)) - 0.5) * 0.25 + (hash(vec2(q.y, 47.7)) - 0.5) * 0.35;
    c += columns * pow(1.0 - saturate(luma(c) * 3.2), 2.0) * val(vv::BODY_COLUMNS) * 0.038 * (1.0 + u.sensor.z * 1.4);
    // Dark corners and the frame's edge.
    c *= 1.0 - val(vv::BODY_DARK) * smoothstep(0.6, 1.9, edge);
    let b = abs(uv * 2.0 - 1.0);
    let hood = pow(pow(b.x, 4.0) + pow(b.y, 4.0), 0.25) * 1.18;
    let shape = val(vv::BODY_SHAPE);
    let start = 1.6 - 0.85 * val(vv::BODY_BORDER);
    c *= 1.0 - smoothstep(start, start + mix(0.35, 0.22, shape), mix(length(b), hood, shape));
    c *= select(0.0, 1.0, all(at >= vec2(0.0)) && all(at <= vec2(1.0)));
    c = saturate(c);
    // A little of the last frame trails behind what moves.
    if u.size.w > 0.5 {
        let old = last(uv);
        let moves = saturate(u.shot.z * 0.65 + saturate(length(c - old) * 2.5) * 0.45);
        c = mix(c, old, min(val(vv::BODY_TRAILS) * moves * mix(1.15, 0.65, saturate(luma(c))) * 0.26, 0.3));
    }
    c = written(c, uv);
    out.colour = vec4(pow(c, vec3(2.2)), alpha);
    out.kept = vec4(c, clamp((set_for + 12.0) / 16.0, 0.02, 0.97));
    return out;
}
