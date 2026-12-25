// Vegas Shaders' bloom and tone mapping (UNOFFICIAL port of Bloom.glsl, Tonemapping.hlsl and
// ISHDRBLENDINSHADERCIN.pso; vegas_tone.rs, docs/design/vegas-shaders.md) on the picture's
// linear light, before the engine's own tone mapping, which then passes it through. One entry
// for five passes: METER (AvgLuma.fx.hlsl), DOWN (FIRST: from the whole picture), UP and TONE
// (with Exposure.frag). `val` gives the menu's values (nvf_assets vegas_values.rs).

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
    // z: what the picture's light is times to be in Vegas Shaders' units (vegas_level.rs); w: the
    // levels.
    levels: vec4<f32>,
    // The weather's own look: colour, how much of its contrast, its contrast, brightness.
    grade: vec4<f32>,
    tint: vec4<f32>,
    // x: the brightness its contrast turns about; y: where GlowBoost starts, in the picture's
    // light; z: the exposure.
    look: vec4<f32>,
    // The eye (`Exposure.Main` Mode 1): the light the weather sends, as XYZ by its weights; w: how
    // bright the sky is (a power of two).
    lights: vec4<f32>,
    // x: the brightness past which it does not adapt (a power of two); y: how much the sky counts;
    // z: how much of the exposure, w: of the light's colour.
    eye: vec4<f32>,
    // x: the light's tint off white's own line; y: the day's share of the colour tables.
    tables: vec4<f32>,
}
@group(0) @binding(4) var<uniform> tone: Tone;
@group(0) @binding(5) var<uniform> view: View;
// The picture's brightness as the eye has grown used to it.
@group(0) @binding(6) var metered: texture_2d<f32>;

// The colour tables, while they come before the curve.
@if(TABLES) @group(1) @binding(0) var night_table: texture_3d<f32>;
@if(TABLES) @group(1) @binding(1) var day_table: texture_3d<f32>;

fn val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

fn tap(uv: vec2<f32>) -> vec3<f32> {
    return clamp(textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb, vec3(0.0), vec3(65000.0));
}

// AvgLuma.fx.hlsl: the mean of 112 places, more of them round the middle, over a few frames, then
// followed at the pace of an eye.
@if(METER) const ROUND: array<vec2<f32>, 12> = array<vec2<f32>, 12>(
    vec2(-0.326212, -0.405810), vec2(-0.840144, -0.073580), vec2(-0.695914, 0.457137), vec2(-0.203345, 0.620716),
    vec2(0.962340, -0.194983), vec2(0.473434, -0.480026), vec2(0.519456, 0.767022), vec2(0.185461, -0.893124),
    vec2(0.507431, 0.064425), vec2(0.896420, 0.412458), vec2(-0.321940, -0.932615), vec2(-0.791559, -0.597710),
);
// The mean of the picture without its darkest and brightest places.
@if(METER) fn kept() -> f32 {
    const SIDE: i32 = 14;
    var lum = array<f32, 196>();
    for (var i = 0; i < SIDE * SIDE; i += 1) {
        lum[i] = luma(tap((vec2(f32(i % SIDE), f32(i / SIDE)) + 0.5) / f32(SIDE)));
    }
    let n = f32(SIDE * SIDE);
    let low = n * val(vv::METER_CUT_LOW) / 100.0;
    let high = max(n * (1.0 - val(vv::METER_CUT_HIGH) / 100.0), low + 1.0);
    var sum = 0.0;
    var count = 0.0;
    for (var i = 0; i < SIDE * SIDE; i += 1) {
        var under = 0.0;
        for (var k = 0; k < SIDE * SIDE; k += 1) {
            under += select(0.0, 1.0, lum[k] < lum[i] || (lum[k] == lum[i] && k < i));
        }
        if under >= low && under < high {
            sum += lum[i];
            count += 1.0;
        }
    }
    return sum / max(count, 1.0);
}

@if(METER) fn xyz(c: vec3<f32>) -> vec3<f32> {
    return vec3(dot(c, vec3(0.4124564, 0.3575761, 0.1804375)), dot(c, vec3(0.2126729, 0.7151522, 0.0721750)), dot(c, vec3(0.0193339, 0.1191920, 0.9503041)));
}

// GT7Adaptation.hlsl: a quick stage (the pupil) within a slow one (the eye's own chemistry), and
// the colour temperature of the light. `was`: quick, slow, unused, temperature (a million over
// kelvin; under 50 nothing yet).
@if(METER) fn eye(was: vec4<f32>) -> vec4<f32> {
    let limit = tone.eye.x;
    var places = array<vec3<f32>, 100>();
    var total = 0.0;
    for (var i = 0; i < 100; i += 1) {
        places[i] = tap((vec2(f32(i % 10), f32(i / 10)) + 0.5) / 10.0) * tone.levels.z;
        total += log2(max(luma(places[i]), 1.0e-4));
    }
    let mean = total / 100.0;
    var measured = 0.0;
    var colour = vec3(0.0);
    for (var i = 0; i < 100; i += 1) {
        // What stands far off the rest counts no more than so.
        let y = max(luma(places[i]), 1.0e-4);
        let held = clamp(log2(y), mean - 3.0, mean + 1.5);
        measured += held / 100.0;
        colour += xyz(places[i] * (exp2(held) / y)) / 100.0;
    }
    measured = mix(measured, min(tone.lights.w, limit + 3.5) - 1.1, tone.eye.y);
    let dt = clamp(globals.delta_time, 0.0, 0.25);
    let dark = limit - 3.0;
    let begun = was.a > 50.0;
    let slow_to = clamp(measured, dark, limit);
    var slow = select(slow_to, was.g, begun);
    slow += (slow_to - slow) * (1.0 - exp(-dt / select(600.0, 90.0, slow_to > slow)));
    let quick_to = clamp(measured, max(slow - 2.0, dark), min(slow + 2.0, limit));
    var quick = select(slow, was.r, begun);
    quick += (quick_to - quick) * (1.0 - exp(-dt / select(1.5, 0.4, quick_to > quick)));
    let white = vec3(0.95045, 1.0, 1.08905) * 0.02;
    let sum = colour * 0.25 + tone.lights.xyz + white;
    let xy = mix(sum.xy / max(sum.x + sum.y + sum.z, 1.0e-6), vec2(0.31271, 0.32902), 0.30);
    let n = (xy.x - 0.3320) / (0.1858 - xy.y);
    let to = 1.0e6 / clamp(((449.0 * n + 3525.0) * n + 6823.3) * n + 5520.33, 2500.0, 10000.0);
    var warm = select(to, was.a, begun);
    warm += (to - warm) * (1.0 - exp(-dt / 3.0));
    // Steps finer than the picture's numbers still add up: rounded up or down by chance.
    let chance = fract(sin(vec4(0.0, 1.7, 0.0, 3.1) * 12.9898 + (globals.time + 0.37) * 78.233) * 43758.5453);
    let state = vec4(quick, slow, 0.0, warm);
    let grain = exp2(floor(log2(max(abs(state), vec4(6.104e-5)))) - 10.0);
    return floor(state / grain + chance) * grain;
}

@if(METER) @fragment
fn tone_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let was = textureLoad(metered, vec2(0), 0);
    if val(vv::METER_MODE) > 0.5 {
        return eye(was);
    }
    var now = 0.0;
    if val(vv::METER_COUNT) > 0.5 {
        now = min(kept() * tone.levels.z, 1000.0);
    } else {
        var sum = vec3(0.0);
        for (var y = 0; y < 10; y += 1) {
            for (var x = 0; x < 10; x += 1) {
                sum += tap((vec2(f32(x), f32(y)) + 0.5) / 10.0);
            }
        }
        var round = ROUND;
        for (var i = 0; i < 12; i += 1) {
            sum += tap(0.5 + round[i]);
        }
        now = min(luma(sum) / 112.0 * tone.levels.z, 1000.0);
    }
    // (Past 50 the eye wrote it.)
    if was.a < 0.5 || was.a > 50.0 {
        return vec4(now, now, 0.0, 1.0);
    }
    let mean = (now + 7.0 * was.r) / 8.0;
    let t = min(globals.delta_time, 0.1);
    return vec4(mean, was.g + clamp(mean - was.g, -val(vv::METER_DARK) * t, val(vv::METER_LIGHT) * t), 0.0, 1.0);
}

// The levels blur the picture's stored values, as Vegas Shaders' do unless LinearLight is on.
@if(FIRST) fn stored(c: vec3<f32>) -> vec3<f32> {
    return select(pow(c, vec3(1.0 / 2.2)), c, val(vv::BLOOM_LINEAR) > 0.5);
}

// Bright lights count more (GlowBoost).
@if(FIRST) fn bright(uv: vec2<f32>) -> vec3<f32> {
    let c = tap(uv);
    if val(vv::BLOOM_ON) < 0.5 {
        // The older one's bright pass, on the picture as it is stored (BloomLegacy.fx.hlsl).
        var old = pow(max(c * tone.levels.z, vec3(0.0)), vec3(1.0 / 2.2)) * val(vv::OLD_BLOOM_MIDDLE) / (val(vv::OLD_BLOOM_LUMA) + 0.001);
        let white = max(val(vv::OLD_BLOOM_WHITE), 0.01);
        old = old * (1.0 + old / (white * white)) - 5.0;
        return max(old / (10.0 + max(old, vec3(0.0))), vec3(0.0));
    }
    let boost = val(vv::BLOOM_BOOST);
    if boost <= 0.0 {
        return stored(c);
    }
    let peak = max(c.r, max(c.g, c.b));
    let sat = 1.0 - min(c.r, min(c.g, c.b)) / max(peak, 1.0e-4);
    let light = mix(luma(c), peak, sat);
    let least = tone.look.y;
    return stored(c * (1.0 + boost * saturate((light - least) / least)));
}

@if(FIRST) @fragment
fn tone_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let t = 1.0 / vec2<f32>(textureDimensions(picture));
    let uv = in.uv;
    // Five boxes of four: the corners' an eighth each, the near one half.
    var boxes: array<vec3<f32>, 5>;
    for (var j = -1; j <= 1; j += 1) {
        for (var i = -1; i <= 1; i += 1) {
            let c = bright(uv + vec2(f32(i), f32(j)) * 2.0 * t);
            for (var b = 0; b < 4; b += 1) {
                let corner = vec2((b % 2) * 2 - 1, (b / 2) * 2 - 1);
                if all(vec2(i, j) * corner >= vec2(0)) {
                    boxes[b] += c * 0.25;
                }
            }
        }
    }
    boxes[4] = (bright(uv + vec2(-t.x, t.y)) + bright(uv + t) + bright(uv - t) + bright(uv + vec2(t.x, -t.y))) * 0.25;
    var sum = vec3(0.0);
    var all_of_it = 0.0;
    for (var b = 0; b < 5; b += 1) {
        // AntiFlicker: a glint counts by its brightness (Karis).
        let w = select(0.125, 0.5, b == 4) / select(1.0, 1.0 + luma(boxes[b]), val(vv::BLOOM_STEADY) > 0.5);
        sum += boxes[b] * w;
        all_of_it += w;
    }
    return vec4(sum / max(all_of_it, 1.0e-6), 1.0);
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
    // (The older one is one narrow blur.)
    let share = select(0.35, val(vv::BLOOM_MIX), val(vv::BLOOM_ON) > 0.5);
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
        case 9: { return agx(c, select(1.0, contrast, val(vv::MAP_AGX) > 0.5)); }
        case 10: { return dice(c, contrast, light, white, shoulder); }
        case 11: { return gt7(c, val(vv::MAP_BRIGHT)); }
        default: { return c; }
    }
}

// Exposure.frag: a picture brighter than its middle is darkened, a darker one lifted.
@if(TONE) fn adapted() -> f32 {
    if val(vv::METER_ON) < 0.5 {
        return 1.0;
    }
    if val(vv::METER_MODE) > 0.5 {
        let state = textureLoad(metered, vec2(0), 0);
        return select(1.0, exp2(max(tone.eye.x - state.r, 0.0) * tone.eye.z), state.a > 50.0);
    }
    let mean = max(textureLoad(metered, vec2(0), 0).g, max(val(vv::METER_FLOOR), 1.0e-6));
    let middle = max(val(vv::METER_MIDDLE), 1.0e-6);
    let factor = (max(log(mean / middle), 0.0) + 1.0) / (max(log(middle / mean), 0.0) + 1.0);
    return mix(1.0, 1.0 / factor, val(vv::METER_MUCH));
}

// The light's own colour taken for white (GT7Adaptation.hlsl `GT7WhiteBalance`): from its
// temperature and its tint to daylight's, as the eye's three cones see them.
@if(TONE) fn planck(t: f32) -> vec2<f32> {
    return vec2(
        (0.860117757 + 1.54118254e-4 * t + 1.28641212e-7 * t * t) / (1.0 + 8.42420235e-4 * t + 7.08145163e-7 * t * t),
        (0.317398726 + 4.22806245e-5 * t + 4.20481691e-8 * t * t) / (1.0 - 2.89741816e-5 * t + 1.61456053e-7 * t * t),
    );
}

@if(TONE) fn cones(xy: vec2<f32>) -> vec3<f32> {
    let c = vec3(xy.x / xy.y, 1.0, (1.0 - xy.x - xy.y) / xy.y);
    return vec3(dot(c, vec3(0.8951, 0.2664, -0.1614)), dot(c, vec3(-0.7502, 1.7135, 0.0367)), dot(c, vec3(0.0389, -0.0685, 1.0296)));
}

@if(TONE) fn balanced(c: vec3<f32>) -> vec3<f32> {
    let much = tone.eye.w;
    if val(vv::METER_ON) < 0.5 || val(vv::METER_MODE) < 0.5 || much <= 0.0 {
        return c;
    }
    let warm = textureLoad(metered, vec2(0), 0).a;
    if warm <= 50.0 {
        return c;
    }
    let t = 1.0e6 / warm;
    let along = planck(t * 1.01) - planck(t * 0.99);
    var off = normalize(vec2(-along.y, along.x));
    off = select(off, -off, off.y < 0.0);
    let uv = planck(t) + tone.tables.x * off;
    let d = 2.0 * uv.x - 8.0 * uv.y + 4.0;
    let day = vec2(0.31271, 0.32902);
    let ratio = cones(day) / cones(mix(day, vec2(3.0 * uv.x, 2.0 * uv.y) / d, much));
    let from_rgb = mat3x3(vec3(0.4124564, 0.2126729, 0.0193339), vec3(0.3575761, 0.7151522, 0.1191920), vec3(0.1804375, 0.0721750, 0.9503041));
    let to_rgb = mat3x3(vec3(3.2404542, -0.9692660, 0.0556434), vec3(-1.5371385, 1.8760108, -0.2040259), vec3(-0.4985314, 0.0415560, 1.0572252));
    let to_cones = mat3x3(vec3(0.8951, -0.7502, 0.0389), vec3(0.2664, 1.7135, -0.0685), vec3(-0.1614, 0.0367, 1.0296));
    let from_cones = mat3x3(vec3(0.9869929, 0.4323053, -0.0085287), vec3(-0.1470543, 0.5183603, 0.0400428), vec3(0.1599627, 0.0492912, 0.9684867));
    return max(to_rgb * (from_cones * ((to_cones * (from_rgb * c)) * ratio)), vec3(0.0));
}

@if(TABLES) fn tabled(c: vec3<f32>) -> vec3<f32> {
    let a = f32(textureDimensions(night_table).x);
    let b = f32(textureDimensions(day_table).x);
    return mix(
        textureSampleLevel(night_table, picture_sampler, (c * (a - 1.0) + 0.5) / a, 0.0).rgb,
        textureSampleLevel(day_table, picture_sampler, (c * (b - 1.0) + 0.5) / b, 0.0).rgb,
        tone.tables.y,
    );
}

@if(TONE) @fragment
fn tone_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let scene = textureLoad(picture, vec2<i32>(in.position.xy), 0);
    let mapping = val(vv::MAP_ON) > 0.5;
    // In Vegas Shaders' units while its curve is on.
    let unit = adapted() * select(1.0, tone.levels.z, mapping);
    let deeper = val(vv::MAP_IN) / 2.2;
    var c = clamp(balanced(scene.rgb) * unit, vec3(0.0), vec3(65000.0));
    @if(TABLES) if val(vv::LUT_ON) > 0.5 && val(vv::LUT_BEFORE) > 0.5 {
        // LUT.fx.hlsl on the light itself, in display values as the game's picture holds it.
        let seen = pow(c, vec3(1.0 / 2.2));
        let over = select(1.0, max(1.0, max(seen.r, max(seen.g, seen.b))), val(vv::LUT_BRIGHT) > 0.5);
        c = pow(mix(seen, tabled(saturate(seen / over)) * over, val(vv::LUT_MUCH)), vec3(2.2));
    }
    if mapping {
        // Linearization, then the weather's own colour and tint.
        if deeper != 1.0 {
            c = pow(c, vec3(deeper));
        }
        c = max(mix(vec3(luma(c)), c, tone.grade.x), vec3(0.0));
        c = mix(c, tone.tint.rgb * luma(c), tone.tint.a);
    }
    if val(vv::BLOOM_ON) > 0.5 {
        var bloom = clamp(textureSampleLevel(other, picture_sampler, in.uv, 0.0).rgb * tone.levels.y, vec3(0.0), vec3(65000.0));
        if val(vv::BLOOM_LINEAR) < 0.5 {
            bloom = pow(bloom, vec3(2.2));
        }
        c = mix(c, bloom * unit * val(vv::BLOOM_MUCH), saturate(val(vv::BLOOM_BLEND)));
    }
    if val(vv::BLOOM_ON) < 0.5 && val(vv::OLD_BLOOM_ON) > 0.5 {
        let glow = saturate(textureSampleLevel(other, picture_sampler, in.uv, 0.0).rgb);
        let lit = max(mix(vec3(luma(glow)), glow, val(vv::OLD_BLOOM_COLOUR)), vec3(0.0)) * val(vv::OLD_BLOOM_MUCH);
        let stored = pow(c, vec3(1.0 / 2.2));
        var under = max(mix(vec3(luma(stored)), stored, val(vv::OLD_BLOOM_SCENE_COLOUR)), vec3(0.0)) * val(vv::OLD_BLOOM_SCENE);
        // Darker where it glows, against the brightest there is.
        under *= max(max(under, vec3(1.0)) - lit, vec3(0.0));
        c = pow(under + lit, vec3(2.2));
    }
    if !mapping {
        return vec4(c, scene.a);
    }
    // (An eye adaptation of the engine's would be in the view; it rests while this draws.)
    c *= tone.grade.w * tone.look.z * exp2(view.color_grading.exposure);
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
    c = max(mix(c, (c - tone.look.x) * tone.grade.z + tone.look.x, tone.grade.y), vec3(0.0));
    let paler = 2.2 / val(vv::MAP_OUT);
    if paler != 1.0 {
        c = pow(c, vec3(paler));
    }
    return vec4(min(c, vec3(1.0)), scene.a);
}
