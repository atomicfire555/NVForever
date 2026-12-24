// Vegas Shaders' bloom and tone mapping (UNOFFICIAL port of Bloom.glsl, Tonemapping.hlsl and
// ISHDRBLENDINSHADERCIN.pso; vegas_tone.rs, docs/design/vegas-shaders.md) on the picture's
// linear light, before the engine's own tone mapping, which then passes it through. One entry
// for four passes: DOWN (FIRST: from the whole picture), UP and TONE. `val` gives the menu's
// values (nvf_assets vegas_values.rs).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::globals::Globals;
import bevy_render::view::View;
import nvf_assets::vegas_values as vv;

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;
// UP: the level this one is added to. TONE: the bloom.
@group(0) @binding(2) var other: texture_2d<f32>;
@group(0) @binding(3) var<uniform> globals: Globals;

struct Tone {
    // x: how much of its share each wider bloom level takes, y: one over the levels' sum;
    // z: the exposure.
    levels: vec4<f32>,
}
@group(0) @binding(4) var<uniform> tone: Tone;
@group(0) @binding(5) var<uniform> view: View;

fn val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

fn tap(uv: vec2<f32>) -> vec3<f32> {
    return clamp(textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb, vec3(0.0), vec3(65000.0));
}

// Bright lights count more (GlowBoost).
@if(FIRST) fn bright(uv: vec2<f32>) -> vec3<f32> {
    let c = tap(uv);
    let boost = val(vv::BLOOM_BOOST);
    if boost <= 0.0 {
        return c;
    }
    let peak = max(c.r, max(c.g, c.b));
    let sat = 1.0 - min(c.r, min(c.g, c.b)) / max(peak, 1.0e-4);
    let light = mix(luma(c), peak, sat);
    let least = val(vv::BLOOM_FROM);
    return c * (1.0 + boost * saturate((light - least) / least));
}

@if(FIRST) @fragment
fn tone_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(picture));
    let uv = in.uv;
    var inner = vec3(0.0);
    var outer = vec3(0.0);
    var cross_sum = vec3(0.0);
    for (var j = -1; j <= 1; j += 1) {
        for (var i = -1; i <= 1; i += 1) {
            let c = bright(uv + vec2(f32(i), f32(j)) * 2.0 * t);
            let away = abs(i) + abs(j);
            if away == 0 {
                inner += c * 0.125;
            } else if away == 1 {
                cross_sum += c * 0.0625;
            } else {
                outer += c * 0.03125;
            }
        }
    }
    let near = bright(uv + vec2(-t.x, t.y)) + bright(uv + t) + bright(uv - t) + bright(uv + vec2(t.x, -t.y));
    return vec4(inner + outer + cross_sum + near * 0.125, 1.0);
}

@if(DOWN && !FIRST) @fragment
fn tone_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(picture));
    let ring = tap(in.uv + vec2(-t.x, t.y)) + tap(in.uv + t) + tap(in.uv - t) + tap(in.uv + vec2(t.x, -t.y));
    return vec4(tap(in.uv) * 0.5 + ring * 0.125, 1.0);
}

@if(UP) @fragment
fn tone_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let o = 0.75 / vec2<f32>(textureDimensions(picture));
    let wide = (tap(in.uv + vec2(-o.x, o.y)) + tap(in.uv + o) + tap(in.uv - o) + tap(in.uv + vec2(o.x, -o.y))) * 0.25;
    let here = textureSampleLevel(other, picture_sampler, in.uv, 0.0).rgb;
    let share = val(vv::BLOOM_MIX);
    return vec4(select(wide * tone.levels.x + here, mix(here, wide, share), share > 0.0), 1.0);
}

@if(TONE) const TOP: f32 = 1.6e6;

@if(TONE) fn aces_film(c: vec3<f32>) -> vec3<f32> {
    return (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14);
}

@if(TONE) fn aces_fitted(c: vec3<f32>) -> vec3<f32> {
    let into = mat3x3<f32>(0.59719, 0.35458, 0.04823, 0.07600, 0.90834, 0.01566, 0.02840, 0.13383, 0.83777);
    let out = mat3x3<f32>(1.60475, -0.53108, -0.07367, -0.10208, 1.10813, -0.00605, -0.00327, -0.07276, 1.07602);
    let v = c * into;
    return saturate((v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.4329510) + 0.238081) * out);
}

@if(TONE) fn reinhard_jodie(c: vec3<f32>) -> vec3<f32> {
    let squeezed = c / (1.0 + c);
    return mix(c / (1.0 + luma(c)), squeezed, squeezed);
}

@if(TONE) fn reinhard(c: vec3<f32>, white: f32) -> vec3<f32> {
    let w = max(1.0, white * 3.0);
    let y = luma(c);
    return c * select(1.0, (1.0 + y / (w * w)) / (1.0 + y), y > 1.0e-8);
}

@if(TONE) fn uncharted_curve(c: vec3<f32>) -> vec3<f32> {
    return ((c * (0.15 * c + 0.05) + 0.002) / (c * (0.15 * c + 0.50) + 0.06)) - 0.01 / 0.30;
}

@if(TONE) fn uncharted(c: vec3<f32>, light: f32, white: f32) -> vec3<f32> {
    return uncharted_curve(c * max(0.1, light * 1.4)) / uncharted_curve(vec3(max(1.0, white * 3.0)));
}

@if(TONE) fn agx(c: vec3<f32>, contrast: f32) -> vec3<f32> {
    let into = mat3x3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051, 0.0784335999999992, 0.878468636469772, 0.0784336, 0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let out = mat3x3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438, -0.0980208811401368, 1.15190312990417, -0.0980434501171241, -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    var t = (clamp(log2(max(into * c, vec3(1.0e-6))), vec3(-12.47393), vec3(4.026069)) + 12.47393) / 16.499999;
    if contrast != 1.0 {
        t = saturate((t - 0.6060606) * contrast + 0.6060606);
    }
    let t2 = t * t;
    let t4 = t2 * t2;
    let shaped = 15.5 * t4 * t2 - 40.14 * t4 * t + 31.96 * t4 - 6.868 * t2 * t + 0.4298 * t2 + 0.1191 * t - 0.00232;
    return pow(max(out * shaped, vec3(0.0)), vec3(2.2));
}

@if(TONE) fn lottes_peak(c: vec3<f32>) -> vec2<f32> {
    let top = clamp(max(c.r, max(c.g, c.b)), 1.0e-6, TOP);
    var lifted = (top + min(top, max(0.0, min(c.r, min(c.g, c.b))))) * 0.5;
    lifted *= 1.0 + 1.666 * max(0.0, (lifted - dot(c, vec3(0.5, 0.4, 0.33))) / lifted);
    return vec2(top, lifted);
}

// The two terms that take the middle to its place and the white point to 1.
@if(TONE) fn lottes_fit(white: f32, a: f32, d: f32, m_in: f32, m_out: f32) -> vec2<f32> {
    let pad = pow(white, a * d);
    let pa = pow(white, a);
    let mad = pow(m_in, a * d);
    let ma = pow(m_in, a);
    let below = pad * m_out - mad * m_out;
    let over = pad * ma - pa * mad * m_out;
    return vec2(-((-ma + m_out * over / below) / (mad * m_out)), over / below);
}

@if(TONE) fn vt_lottes(c: vec3<f32>, contrast_in: f32, light: f32, middle: f32, white: f32, shoulder_in: f32, crosstalk: f32) -> vec3<f32> {
    let contrast = max(0.01, contrast_in * 1.35);
    let shoulder = clamp(shoulder_in * 0.993, 0.01, 1.0);
    let fit = lottes_fit(max(1.0, white * 100.0), contrast, shoulder, max(0.01, middle * 0.18), max(0.01, light * 0.18 / shoulder));
    let peak = lottes_peak(c);
    let zc = pow(peak.y, contrast);
    let top = zc / (pow(zc, shoulder) * fit.x + fit.y);
    let talk = max(1.0, crosstalk);
    let cross_sat = contrast * (64.0 / talk);
    var hue = pow(abs(min(c / peak.x, vec3(TOP)) + 0.11) * 0.90909, vec3(contrast / cross_sat));
    hue = mix(hue, vec3(1.0), pow(vec3(top), max(vec3(1.0), vec3(4.0, 3.0, 3.0) * talk) / max(top, 1.0e-6)));
    return top * pow(min(hue, vec3(1.0)), vec3(cross_sat));
}

@if(TONE) fn lottes(c: vec3<f32>, contrast: f32, mid_out: f32, mid_in: f32, white: f32, shoulder: f32) -> vec3<f32> {
    let a = max(0.01, contrast * 1.25);
    let d = clamp(shoulder * 0.993, 0.01, 1.0);
    let fit = lottes_fit(max(1.0, white * 50.0), a, d, max(0.01, mid_in * 0.18), max(0.01, mid_out * 0.1818));
    let peak = lottes_peak(c);
    let v = pow(peak.y, a);
    let top = v / (pow(v, d) * fit.x + fit.y);
    let cross_sat = a * 64.0;
    var hue = pow(abs(min(c / peak.x, vec3(TOP)) + 0.11) * 0.90909, vec3(a / cross_sat));
    hue = mix(hue, vec3(1.0), pow(vec3(abs(top)), vec3(4.0, 1.5, 1.5) / max(top, 1.0e-6)));
    return top * pow(min(hue, vec3(1.0)), vec3(cross_sat));
}

@if(TONE) fn uchimura_one(v: f32, most: f32, slope: f32, start: f32, len: f32, toe_pow: f32) -> f32 {
    let out_len = (most - start) * len / slope;
    let end_out = start + slope * out_len;
    let rate = slope * most / (most - end_out);
    let line = start + slope * (v - start);
    let toe = start * pow(abs(v / start), toe_pow);
    let shoulder = most - (most - end_out) * exp(-rate * (v - start - out_len) / most);
    let toe_w = 1.0 - smoothstep(0.0, start, v);
    let sh_w = select(1.0, 0.0, v < start + out_len);
    return toe * toe_w + line * (1.0 - toe_w - sh_w) + shoulder * sh_w;
}

@if(TONE) fn uchimura(c: vec3<f32>, contrast: f32, light: f32, middle: f32, white: f32, shoulder: f32) -> vec3<f32> {
    let start = 0.22 * middle;
    let len = min(0.4 * white, 0.99);
    let toe = 1.0 + 0.333 * shoulder;
    return vec3(uchimura_one(c.r, light, contrast, start, len, toe), uchimura_one(c.g, light, contrast, start, len, toe), uchimura_one(c.b, light, contrast, start, len, toe));
}

@if(TONE) fn dice(c: vec3<f32>, contrast: f32, light: f32, white: f32, shoulder: f32) -> vec3<f32> {
    let y = luma(c);
    let top = white / light;
    let knee = min(shoulder * 0.01, 0.99) * top;
    let rolled = knee + (top - knee) * (1.0 - pow(exp(-max(y - knee, 0.0) / (top - knee)), contrast));
    return c * select(1.0, select(rolled, y, y <= knee) / y, y > 1.0e-8);
}

// Gran Turismo 7's (Polyphony Digital, SIGGRAPH 2025), its screen-range form in ICtCp.
@if(TONE) const GT7_PEAK: f32 = 2.5;

@if(TONE) fn gt7_curve(x_in: vec3<f32>) -> vec3<f32> {
    let x = max(x_in, vec3(0.0));
    let k = (0.444 - 1.0) / (0.25 - 1.0);
    let toe = 0.538 * pow(x / 0.538, vec3(1.280));
    let shoulder = GT7_PEAK * (0.444 + k) - GT7_PEAK * k * exp(0.444 / k) * exp(-x / (k * GT7_PEAK));
    return select(shoulder, mix(toe, x, smoothstep(vec3(0.0), vec3(0.538), x)), x < vec3(0.444 * GT7_PEAK));
}

@if(TONE) fn pq(v: vec3<f32>) -> vec3<f32> {
    let y = pow(max(v * 0.01, vec3(0.0)), vec3(0.1593017578125));
    return pow((0.8359375 + 18.8515625 * y) / (1.0 + 18.6875 * y), vec3(78.84375));
}

@if(TONE) fn from_pq(n: vec3<f32>) -> vec3<f32> {
    let p = pow(saturate(n), vec3(1.0 / 78.84375));
    return pow(max(p - 0.8359375, vec3(0.0)) / (18.8515625 - 18.6875 * p), vec3(1.0 / 0.1593017578125)) * 100.0;
}

@if(TONE) fn to_ictcp(c: vec3<f32>) -> vec3<f32> {
    let lms = pq(c * mat3x3<f32>(0.412109375, 0.523925781, 0.0639648438, 0.166748047, 0.720458984, 0.112792969, 0.0241699219, 0.0754394531, 0.900390625));
    return lms * mat3x3<f32>(0.5, 0.5, 0.0, 1.61376953, -3.32348633, 1.70971680, 4.37817383, -4.24560547, -0.132568359);
}

@if(TONE) fn from_ictcp(c: vec3<f32>) -> vec3<f32> {
    let lms = from_pq(c * mat3x3<f32>(1.0, 0.00860904, 0.11103, 1.0, -0.00860904, -0.11103, 1.0, 0.560031, -0.320627));
    return max(lms * mat3x3<f32>(3.43661, -2.50645, 0.0698454, -0.79133, 1.9836, -0.192271, -0.0259499, -0.0989137, 1.12486), vec3(0.0));
}

@if(TONE) fn gt7(c: vec3<f32>, highlights: f32) -> vec3<f32> {
    let rgb = c * mat3x3<f32>(0.6274040, 0.3292820, 0.0433136, 0.0690970, 0.9195400, 0.0113612, 0.0163916, 0.0880132, 0.8955952);
    let ucs = to_ictcp(rgb);
    let skewed = gt7_curve(rgb);
    let fade = max(highlights, 0.05);
    let chroma = 1.0 - smoothstep(0.98 * fade, 1.16 * fade, ucs.x / to_ictcp(vec3(GT7_PEAK)).x);
    let kept = from_ictcp(vec3(to_ictcp(skewed).x, ucs.yz * chroma));
    let sdr = min(mix(skewed, kept, 0.6), vec3(GT7_PEAK)) / GT7_PEAK;
    return max(sdr * mat3x3<f32>(1.6604910, -0.5876411, -0.0728499, -0.1245505, 1.1328999, -0.0083494, -0.0181508, -0.1005789, 1.1187297), vec3(0.0));
}

@if(TONE) fn mapped(c: vec3<f32>) -> vec3<f32> {
    let contrast = val(vv::MAP_CONTRAST);
    let light = val(vv::MAP_LIGHT);
    let middle = val(vv::MAP_MIDDLE);
    let shoulder = val(vv::MAP_SHOULDER);
    let white = val(vv::MAP_WHITE);
    switch i32(val(vv::MAP_CURVE) + 0.5) {
        case 1: { return vt_lottes(c, contrast, light, middle, white, shoulder, val(vv::MAP_BRIGHT)); }
        case 2: { return lottes(c, contrast, light, middle, white, shoulder); }
        case 3: { return reinhard(c, white); }
        case 4: { return reinhard_jodie(c); }
        case 5: { return aces_film(c); }
        case 6: { return aces_fitted(c); }
        case 7: { return uncharted(c, light, white); }
        case 8: { return uchimura(c, contrast, light, middle, white, shoulder); }
        case 9: { return agx(c, contrast); }
        case 10: { return dice(c, contrast, light, white, shoulder); }
        case 11: { return gt7(c, val(vv::MAP_BRIGHT)); }
        default: { return c; }
    }
}

@if(TONE) @fragment
fn tone_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    var c = clamp(scene.rgb, vec3(0.0), vec3(65000.0));
    if val(vv::BLOOM_ON) > 0.5 {
        let bloom = clamp(textureSampleLevel(other, picture_sampler, in.uv, 0.0).rgb, vec3(0.0), vec3(65000.0)) * tone.levels.y;
        c = mix(c, bloom * val(vv::BLOOM_MUCH), saturate(val(vv::BLOOM_BLEND)));
    }
    if val(vv::MAP_ON) < 0.5 {
        return vec4(c, scene.a);
    }
    // (The eye adaptation's exposure is the view's.)
    c = max(mix(vec3(luma(c)), c, val(vv::MAP_COLOUR)), vec3(0.0)) * (tone.levels.z * exp2(view.color_grading.exposure));
    if val(vv::MAP_NIGHT_ON) * val(vv::MAP_NIGHT) > 0.0 {
        // In the dark the eye sees with its rods: less colour, and bluer.
        let below = val(vv::MAP_NIGHT_BELOW);
        let dark = 1.0 - smoothstep(below * 0.1, below, luma(c));
        c = mix(c, dot(c, vec3(0.04, 0.56, 0.40)) * vec3(0.847, 1.010, 1.357), val(vv::MAP_NIGHT) * dark);
    }
    c = max(mapped(min(c, vec3(TOP))), vec3(0.0));
    let peak = max(c.r, max(c.g, c.b));
    if val(vv::MAP_HUE) > 0.5 && peak > 1.0 {
        let grey = saturate(luma(c));
        c = grey + (c - grey) * saturate((1.0 - grey) / max(peak - grey, 1.0e-4));
    }
    return vec4(min(c, vec3(1.0)), scene.a);
}
