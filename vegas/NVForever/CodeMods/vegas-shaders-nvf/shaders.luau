-- SPDX-License-Identifier: GPL-3.0-or-later (with the additional terms in LICENSE-VegasShaders.md)
-- UNOFFICIAL port of Vegas Shaders 1.1.8 effects to NVForever's post shader API (WGSL).
-- Each shader below names the Vegas Shaders file its maths comes from.
-- main.luau fills u.params; the layout is written at the top of each shader.

VSNF_SHADERS = {}

-- 1. AIR: near fog (Compute/VolumetricFog.glsl ApplyNearFog) and the god ray light mask
--    (Effects/GodRays.fx.hlsl SkyMask + LightMask). The mask travels to pass 2 in alpha.
-- p0 sun direction xyz, w 1 = write the light mask
-- p1 fog opacity, start distance, 1 / range, height falloff
-- p2 fog sun scatter, noise strength, day factor, wind offset
-- p3 fog colour rgb (linear), w sun height ("low": 0 overhead, 1 at the horizon)
-- p4 sun colour rgb (linear), w Luminance threshold
-- p5 sunset colour rgb (linear), w RayIntensity
VSNF_SHADERS.air = [[
fn vs_hash(p: vec3f) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.zyx + 31.32);
    return fract((q.x + q.y) * q.z);
}

fn vs_noise(p: vec3f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = mix(vs_hash(i), vs_hash(i + vec3f(1.0, 0.0, 0.0)), w.x);
    let b = mix(vs_hash(i + vec3f(0.0, 1.0, 0.0)), vs_hash(i + vec3f(1.0, 1.0, 0.0)), w.x);
    let c = mix(vs_hash(i + vec3f(0.0, 0.0, 1.0)), vs_hash(i + vec3f(1.0, 0.0, 1.0)), w.x);
    let d = mix(vs_hash(i + vec3f(0.0, 1.0, 1.0)), vs_hash(i + vec3f(1.0, 1.0, 1.0)), w.x);
    return mix(mix(a, b, w.y), mix(c, d, w.y), w.z);
}

fn mod_post(uv: vec2f, scene: vec4f, u: ModPostUniforms) -> vec4f {
    if (mod_camera.up.w < 0.5) {
        return vec4f(scene.rgb, select(scene.a, 0.0, u.params[0].w > 0.5));
    }
    let sun = u.params[0].xyz;
    let ray = mod_view_ray(uv);
    let depth = mod_depth(uv);
    let is_sky = depth <= 0.0;
    var color = scene.rgb;
    var mask = 0.0;

    if (!is_sky && u.params[1].x > 0.0001) {
        let along = max(dot(ray, mod_camera.forward.xyz), 0.05);
        let dist = mod_camera.position.w / max(depth, 1.0e-7) / along;
        let t = max(dist - u.params[1].y, 0.0) * u.params[1].z;
        let build = (1.0 - exp(-2.5 * t)) * smoothstep(0.0, 0.08, t);
        let falloff = u.params[1].w;
        let height = max(ray.z * dist, 0.0);
        let height_scale = mix(1.0, exp(-height / mix(2600.0, 550.0, falloff)), falloff);
        let world = mod_camera.position.xyz + ray * min(dist, 6000.0);
        let n = vs_noise(world / 900.0 + vec3f(u.params[2].w, u.params[2].w * 0.6, 0.0));
        let noise_scale = mix(1.0, mix(0.65, 1.35, n), u.params[2].y);
        let alpha = clamp(u.params[1].x * build * height_scale * noise_scale, 0.0, 1.0);
        let g = 0.55;
        let hg = (1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * dot(ray, sun), 0.05), 1.5);
        let elevation = smoothstep(0.02, 0.25, sun.z);
        let lit = u.params[4].rgb * (0.14 * hg * elevation * u.params[2].z * u.params[2].x);
        color = mix(color, u.params[3].rgb + lit, alpha);
    }

    let low = u.params[3].w;
    if (is_sky && u.params[0].w > 0.5 && low < 1.0) {
        // The picture is already tone mapped here (Vegas Shaders reads it before): undo that
        // roughly, so the original's thresholds still pick the sun and bright sky.
        let c = clamp(scene.rgb, vec3f(0.0), vec3f(1.0));
        let hdr = c / (1.0 - 0.92 * c);
        let sunset = pow(low, 8.0);
        let glare = pow(max(dot(ray, sun), 0.0), 180.0) * mix(0.1, 8.0, sunset);
        let lum = dot(hdr + glare * (u.params[4].rgb + u.params[5].rgb * sunset), vec3f(0.2126, 0.7152, 0.0722));
        let threshold = mix(2.0, 0.0, sunset);
        let ramp = smoothstep(threshold, threshold + u.params[4].w * 15.0, lum);
        mask = clamp(ramp * lum * 100.0 * u.params[5].w, 0.0, 1.0) * smoothstep(0.0, 0.01, low);
    }
    return vec4f(color, select(scene.a, mask, u.params[0].w > 0.5));
}
]]

-- 2. SUN: god rays (Effects/GodRays.fx.hlsl Blur1-3 + Combine) and the sun's lens glare
--    (Effects/SunGlare.fx.hlsl). Reads pass 1's light mask from alpha and puts alpha back to 1.
-- p0 sun direction xyz, w ray strength (0 = no rays)
-- p1 ray colour rgb (linear), w RayLength
-- p2 sun height ("low"), TimeEnabled factor, glare strength, halo size
-- p3 halo strength, lines through the sun, spike length, spike width
-- p4 spike strength, streak length, streak width, streak strength
-- p5 chromatic, sun patch radius, cos / sin of the first line
-- p6 cos / sin of the step between lines
-- p7 glare colour rgb (linear)
VSNF_SHADERS.sun = [[
fn vs_ign(p: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
}

fn mod_post(uv: vec2f, scene: vec4f, u: ModPostUniforms) -> vec4f {
    let sun = u.params[0].xyz;
    let front = dot(sun, mod_camera.forward.xyz);
    let tan_y = max(mod_camera.forward.w, 0.05);
    let aspect = max(mod_camera.right.w, 0.1);
    if (mod_camera.up.w < 0.5 || front <= 0.05) {
        return vec4f(scene.rgb, 1.0);
    }
    let sun_ndc = vec2f(dot(sun, mod_camera.right.xyz) / aspect, dot(sun, mod_camera.up.xyz)) / (front * tan_y);
    let sun_uv = vec2f(sun_ndc.x * 0.5 + 0.5, 0.5 - sun_ndc.y * 0.5);
    let ease = smoothstep(0.05, 0.3, front);
    let c = min(scene.rgb, vec3f(1.0));
    let excess = scene.rgb - c;
    var hdr = c / (1.0 - 0.92 * c);

    if (u.params[0].w > 0.0) {
        let to_sun = (sun_uv - uv) * vec2f(aspect, 1.0);
        let reach = length(to_sun);
        let dir = to_sun / max(reach, 1.0e-6) / vec2f(aspect, 1.0);
        let step_len = 0.0225 * max(u.params[1].w, 0.01);
        let jitter = vs_ign(uv * u.resolution);
        // The march stops at the sun or at the picture's edge, worked out once instead of per tap.
        let safe_dir = select(dir, vec2f(1.0e-6), abs(dir) < vec2f(1.0e-6));
        let edge = (select(vec2f(0.0), vec2f(1.0), safe_dir > vec2f(0.0)) - uv) / safe_dir;
        let steps = clamp(min(reach, min(edge.x, edge.y)) / step_len - jitter, 0.0, 40.0);
        let stride = dir * step_len;
        let origin = uv + stride * jitter;
        var sum = 0.0;
        for (var i = 0u; i < 20u; i++) {
            let k = f32(i) * 2.0;
            sum += textureSampleLevel(scene_tex, scene_sampler, origin + stride * k, 0.0).a * step(k, steps)
                + textureSampleLevel(scene_tex, scene_sampler, origin + stride * (k + 1.0), 0.0).a * step(k + 1.0, steps);
        }
        let count = min(floor(steps) + 1.0, 40.0) + 1.0;
        let toward = pow(max(dot(sun, mod_view_ray(uv)), 0.0) * 0.5 + 0.5, 2.5);
        let rays = u.params[1].rgb * (sum / count * toward * u.params[2].y * u.params[0].w * ease);
        hdr += rays * 5.0 * hdr + rays * 0.2;
    }

    if (u.params[2].z > 0.0) {
        let d = (uv - sun_uv) * vec2f(aspect, 1.0);
        let r = length(d);
        let halo_size = u.params[2].w;
        let halo = u.params[3].x * (exp(-r / halo_size) + 0.12 * exp(-r / (halo_size * 5.0)));
        let streak_x = d.x / u.params[4].y;
        let streak = u.params[4].w * exp(-abs(d.y) / u.params[4].z) / (1.0 + streak_x * streak_x * 9.0);
        // How much of the sun shows: pass 1's mask round the sun (sky, and brighter than the sky's own level).
        var open = 0.0;
        var spin = vec2f(1.0, 0.0);
        for (var i = 0u; i < 8u; i++) {
            let at = sun_uv + spin * (u.params[5].y * sqrt((f32(i) + 0.5) / 8.0)) / vec2f(aspect, 1.0);
            open += textureSampleLevel(scene_tex, scene_sampler, at, 0.0).a;
            spin = vec2f(-0.7373688 * spin.x - 0.6754904 * spin.y, 0.6754904 * spin.x - 0.7373688 * spin.y);
        }
        // The sun off the screen cannot be measured: the glare fades out as it leaves.
        let border = min(sun_uv, 1.0 - sun_uv);
        let visible = open / 8.0 * clamp(min(border.x, border.y) / 0.04 + 1.0, 0.0, 1.0);
        var spikes = 0.0;
        var axis = u.params[5].zw;
        for (var k = 0u; k < 8u; k++) {
            let used = select(0.0, 1.0, f32(k) < u.params[3].y);
            let along = dot(d, axis);
            let across = d.x * axis.y - d.y * axis.x;
            let pattern = fract(f32(k) * 0.618034 + select(0.77, 0.31, along > 0.0));
            let len = u.params[3].z * (0.45 + 0.55 * pattern);
            let width = u.params[3].w * (1.0 + abs(along) / len);
            spikes += used * exp(-(across * across) / (width * width)) * exp(-abs(along) / len) / (1.0 + abs(along) / (len * 0.35));
            axis = vec2f(axis.x * u.params[6].x - axis.y * u.params[6].y, axis.x * u.params[6].y + axis.y * u.params[6].x);
        }
        let phase = r / u.params[3].z * 1.5;
        let spectrum = 1.0 + u.params[5].x * cos(6.2831853 * (phase + vec3f(0.0, 0.33, 0.67))) * min(r / halo_size, 1.0);
        hdr += u.params[7].rgb * (halo + (spikes * u.params[4].x + streak) * spectrum) * (u.params[2].z * visible * ease);
    }
    return vec4f(hdr / (1.0 + 0.92 * hdr) + excess, 1.0);
}
]]

-- 3. LENS: depth of field (Effects/DepthOfField.fx.hlsl), sharpening (Effects/Sharpening.fx.hlsl, both
--    filters), water lens (Effects/WaterLens.fx.hlsl) and low health (Effects/LowHF.fx.hlsl).
-- p0 water lens time A, time B, viscosity, strength
-- p1 low health grey, blur, vignette power, brightness floor
-- p2 sharpening strength, fade distance (0 = off), 1 = CAS
-- p3 focus distance (0 = the middle of the picture), hyperfocal distance, near cut, 1 = autofocus on
-- p4 distant blur start, end, strength, distant radius
-- p5 bokeh threshold, bokeh radius
VSNF_SHADERS.lens = [[
fn vs_show(uv: vec2f) -> vec3f {
    let c = max(textureSampleLevel(scene_tex, scene_sampler, uv, 0.0).rgb, vec3f(0.0));
    return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

fn vs_far(uv: vec2f) -> f32 {
    let d = mod_depth(uv);
    return select(mod_camera.position.w / max(d, 1.0e-7), 200000.0, d <= 0.0);
}

fn vs_wave(p: vec2f) -> vec2f {
    let a = sin(p * 9.0 + 2.1 * sin(p.yx * 5.0));
    let b = sin(p.yx * 17.0 + 1.7 * sin(p * 11.0 + 1.3));
    return a * 0.6 + b * 0.4;
}

fn vs_luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn mod_post(uv_in: vec2f, scene: vec4f, u: ModPostUniforms) -> vec4f {
    let px = 1.0 / max(u.resolution, vec2f(1.0));
    var uv = uv_in;
    var glint = 0.0;
    if (u.params[0].w > 0.0) {
        let ta = u.params[0].x;
        let ripple = vs_wave(uv * 0.5 + vec2f(0.05 * sin(ta), 0.05 * ta)) * u.params[0].z;
        let dir = normalize(vec3f(ripple, 0.6 + 0.4 * vs_wave(uv + vec2f(0.0, u.params[0].y)).x));
        uv += dir.xy * (0.2 * u.params[0].w);
        let bend = dir.xy * u.params[0].w;
        let bend6 = pow(bend * bend, vec2f(3.0));
        glint = min(bend6.x, 1.0) + min(bend6.y, 1.0);
    }

    let dist = vs_far(uv);
    var color = vs_show(uv);
    let center = color;

    if (mod_camera.up.w > 0.5 && u.params[2].y > 0.0 && dist < u.params[2].y) {
        let fade = pow(clamp((u.params[2].y - dist) / u.params[2].y, 0.0, 1.0), 4.0);
        let a = vs_show(uv + px * vec2f(-1.0, -1.0));
        let b = vs_show(uv + px * vec2f(0.0, -1.0));
        let c = vs_show(uv + px * vec2f(1.0, -1.0));
        let d = vs_show(uv + px * vec2f(-1.0, 0.0));
        let f = vs_show(uv + px * vec2f(1.0, 0.0));
        let g = vs_show(uv + px * vec2f(-1.0, 1.0));
        let h = vs_show(uv + px * vec2f(0.0, 1.0));
        let i = vs_show(uv + px * vec2f(1.0, 1.0));
        if (u.params[2].z > 0.5) {
            // AMD FidelityFX CAS, MIT, Copyright (c) 2017-2019 Advanced Micro Devices, Inc.
            let one = vec3f(1.0);
            let e2 = min(center, one) * min(center, one);
            let b2 = min(b, one) * min(b, one);
            let d2 = min(d, one) * min(d, one);
            let f2 = min(f, one) * min(f, one);
            let h2 = min(h, one) * min(h, one);
            let cross_min = min(min(min(d2, e2), min(f2, b2)), h2);
            let cross_max = max(max(max(d2, e2), max(f2, b2)), h2);
            let lo = cross_min + min(min(min(cross_min, a * a), min(c * c, g * g)), i * i);
            let hi = cross_max + max(max(max(cross_max, min(a * a, one)), max(min(c * c, one), min(g * g, one))), min(i * i, one));
            let amp = sqrt(clamp(min(lo, 2.0 - hi) / max(hi, vec3f(1.0e-5)), vec3f(0.0), one));
            let w = amp * (-1.0 / mix(8.0, 5.0, clamp(u.params[2].x, 0.0, 1.0)));
            let sharp = sqrt(clamp(((b2 + d2 + f2 + h2) * w + e2) / (1.0 + 4.0 * w), vec3f(0.0), one));
            color = mix(color, sharp, fade);
        } else {
            let average = (center + (b + d + f + h) * (2.0 / 3.0) + (a + c + g + i) * (1.0 / 3.0)) / 5.0;
            let lum = vs_luma(center);
            let contrast = dot(abs(center - average), vec3f(lum / (lum + 0.05)));
            color += (center - average) * (clamp(contrast * u.params[2].x * 2.0, 0.0, 1.0) * fade);
        }
    }

    if (mod_camera.up.w > 0.5 && (u.params[3].w > 0.5 || u.params[4].z > 0.0)) {
        let hyper = max(u.params[3].y, 1.0);
        let focus = select(min(vs_far(vec2f(0.5)), hyper), u.params[3].x, u.params[3].x > 0.0);
        let near_cut = min(hyper, u.params[3].z);
        let near_plane = focus * hyper / (hyper + focus);
        let far_plane = focus * hyper / max(hyper - focus, 0.001);
        var near_blur = clamp((near_plane - dist) / max(near_plane, 1.0), 0.0, 1.0);
        near_blur *= clamp((dist - near_cut * 0.5) / max(near_cut * 0.5, 1.0), 0.0, 1.0);
        let far_blur = clamp((dist - far_plane) / max(far_plane, 1.0), 0.0, 1.0) * 0.8;
        let world_z = mod_camera.position.z + mod_view_ray(uv).z * dist;
        let ramp = clamp((dist - u.params[4].x) / max(u.params[4].y - u.params[4].x, 1.0), 0.0, 1.0);
        let distant = ramp * min(u.params[4].z, 1.0) * clamp((100000.0 - world_z) / 95000.0, 0.0, 1.0);
        let focused = max(near_blur, far_blur) * u.params[3].w;
        let amount = clamp(max(focused, distant), 0.0, 1.0);
        if (amount > 0.0) {
            let scale = u.resolution.y / 1080.0;
            let radius = max(focused * u.params[5].y * 6.0, distant * u.params[4].w * max(u.params[4].z, 1.0) * 1.5) * scale;
            // Same eleven golden-angle taps. Precompute their unit offsets once instead of
            // evaluating sin, cos and sqrt per pixel per tap. Angle = k * 2.3999632,
            // radius = sqrt((k + 0.7) / 11). Keep the engine's default shader budget.
            const disk = array<vec2f, 11>(
                vec2f(0.2522624731, 0.0000000000),
                vec2f(-0.2898764312, 0.2655506134),
                vec2f(0.0433135629, -0.4935367107),
                vec2f(0.3528756797, 0.4602633715),
                vec2f(-0.6436688304, -0.1138557270),
                vec2f(0.6073758602, -0.3863629699),
                vec2f(-0.2026055157, 0.7536855340),
                vec2f(-0.3856231272, -0.7424922585),
                vec2f(0.8353674412, 0.3050741851),
                vec2f(-0.8680081367, 0.3583016992),
                vec2f(0.4180259407, -0.8932980895)
            );
            let stride = px * radius;
            var sum = center;
            var bright = center;
            var weight = 1.0;
            for (var k = 0u; k < 11u; k++) {
                let tap = uv + stride * disk[k];
                // Something sharp in front must not smear into the blur behind it.
                let near_edge = clamp(1.5 - max(dist - vs_far(tap), 0.0) / (0.15 * dist), 0.0, 1.0);
                let s = vs_show(tap);
                sum += s * near_edge;
                weight += near_edge;
                bright = select(bright, s, near_edge > 0.5 && dot(s, vec3f(0.2126, 0.7152, 0.0722)) > dot(bright, vec3f(0.2126, 0.7152, 0.0722)));
            }
            sum /= weight;
            let bokeh = select(0.0, 0.6 * focused, vs_luma(bright) > u.params[5].x);
            color = mix(color, mix(sum, bright, bokeh), amount);
        }
    }

    if (any(u.params[1].xyz > vec3f(0.0))) {
        if (u.params[1].y > 0.0) {
            let o = u.params[1].y;
            color = (color + vs_show(uv + o) + vs_show(uv + o * 2.0) + vs_show(uv - o) + vs_show(uv - o * 2.0)) / 5.0;
        }
        color = mix(color, vec3f(dot(color, vec3f(0.2125, 0.7154, 0.0721))), u.params[1].x);
        if (u.params[1].z > 0.0) {
            let q = uv_in - 0.5;
            color *= clamp(pow(1.0 - dot(q, q), u.params[1].z) + u.params[1].w, 0.0, 1.0);
        }
    }
    color = max(color + glint * vec3f(0.85, 0.85, 1.0), vec3f(0.0));
    let linear = select(pow((color + 0.055) / 1.055, vec3f(2.4)), color / 12.92, color <= vec3f(0.04045));
    return vec4f(linear, scene.a);
}
]]

-- 4. GRADE: Coloring (Effects/Coloring.fx.hlsl), Cinema's lens colour split, grain, overlay and vignette
--    (Effects/Cinema.fx.hlsl), then ImageAdjust (Effects/ImageAdjust.fx.hlsl), in that order.
-- p0 brightness, contrast, saturation, strength
-- p1 dark tint rgb, vignette radius       p2 light tint rgb, vignette darkness
-- p3 overlay, grain, chromatic aberration, 1 = Coloring on
-- p4 ColorCurve, R, G, B                  p5 EffectGamma, R, G, B
-- p6 Strength, BaseGamma, Fade, Contrast  p7 Saturation, Bleach, BleachLuma, Linearization
VSNF_SHADERS.grade = [[
fn vs_show(c_in: vec3f) -> vec3f {
    let c = max(c_in, vec3f(0.0));
    return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

fn vs_pows(c: vec3f, e: vec3f) -> vec3f {
    return pow(abs(c), e) * sign(c);
}

fn vs_curve(x: vec3f, k_in: vec3f) -> vec3f {
    let flat_curve = abs(k_in) < vec3f(1.0e-4);
    let k = select(k_in, vec3f(1.0), flat_curve);
    let y0 = 1.0 / (1.0 + exp(k * 0.5));
    let y = (1.0 / (1.0 + exp(-k * (x - 0.5))) - y0) / (1.0 - 2.0 * y0);
    return select(y, x, flat_curve);
}

fn vs_soft(c: vec3f, l: vec3f) -> vec3f {
    let dark = c - c * c;
    let light = sqrt(max(c, vec3f(0.0))) - c;
    return (2.0 * l - 1.0) * select(light, dark, l < vec3f(0.5)) + c;
}

fn vs_coloring(c_in: vec3f, u: ModPostUniforms) -> vec3f {
    let strength = u.params[6].x;
    let fade = u.params[6].z;
    let sat = u.params[7].x;
    let lum = clamp(dot(c_in, vec3f(0.2126, 0.7152, 0.0722)), 0.0, 1.0);
    let bleached = mix(2.0 * c_in * lum, 1.0 - 2.0 * (1.0 - lum) * (1.0 - c_in), clamp(10.0 * (lum - 0.45), 0.0, 1.0));
    var c = mix(c_in, bleached, u.params[7].z);
    c = mix(vec3f(0.01), vs_pows(c, vec3f(u.params[7].w)), u.params[6].w);
    var l = vs_curve(vec3f(dot(c, vec3f(0.212671, 0.715160, 0.072169))), u.params[4].yzw);
    l = pow(max(l, vec3f(0.0)), vec3f(1.0 / u.params[5].x));
    l = pow(abs(mix(l, 1.0 - l, u.params[7].y)), 1.0 / u.params[5].yzw);
    c = vs_pows(c, vec3f(1.0 / u.params[6].y));
    let m = vs_curve(mix(c, vs_soft(c, l), strength), vec3f(u.params[4].x));
    let mixed = vec3f(
        dot(m, vec3f(1.0 - sat, sat, sat)),
        dot(m, vec3f(sat, 1.0 - fade - sat, fade + sat)),
        dot(m, vec3f(sat, fade + sat, 1.0 - fade - sat)));
    let graded = vs_soft(mixed, vec3f(dot(mixed, vec3f(0.212671, 0.715160, 0.072169))));
    return mix(c, vs_pows(graded, vec3f(1.0 / u.params[7].w)), strength);
}

fn vs_overlay(base: vec3f, blend: vec3f) -> vec3f {
    return select(1.0 - 2.0 * (1.0 - base) * (1.0 - blend), 2.0 * base * blend, base <= vec3f(0.5));
}

fn vs_rand(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn mod_post(uv: vec2f, scene: vec4f, u: ModPostUniforms) -> vec4f {
    var c = vs_show(scene.rgb);
    let from_center = uv * 2.0 - 1.0;
    let split = from_center * u.params[3].z / max(u.resolution, vec2f(1.0));
    if (u.params[3].z > 0.0) {
        c.r = vs_show(textureSampleLevel(scene_tex, scene_sampler, uv - split, 0.0).rgb).r;
        c.b = vs_show(textureSampleLevel(scene_tex, scene_sampler, uv + split, 0.0).rgb).b;
    }
    if (u.params[3].w > 0.5) {
        c = vs_coloring(c, u);
    }
    if (u.params[3].y > 0.0) {
        let pixel = floor(uv * u.resolution);
        let frame = floor(fract(u.time / 40.0) * 1000.0);
        let grain = vs_rand(pixel + frame * 1.7) * vs_rand(pixel.yx + frame * 2.3 + 71.0) * 4.0 - 1.0;
        c = vs_overlay(vec3f(0.5 + u.params[3].y * 0.01 * grain), c);
    }
    c = mix(c, vs_overlay(c, c), u.params[3].x);
    let t = clamp((1.0 - length(from_center) * 0.5) / max(u.params[1].w, 0.0001), 0.0, 1.0);
    let vignette = t * t * (3.0 - 2.0 * t);
    c *= vignette * u.params[2].w + (1.0 - u.params[2].w);

    let grey = dot(c, vec3f(0.2126, 0.7152, 0.0722));
    c = mix(vec3f(grey), c, mix(1.0, u.params[0].z, u.params[0].w));
    let lin = vs_pows(c, vec3f(2.2));
    let light = smoothstep(vec3f(0.0), vec3f(1.0), lin);
    let toned = lin * (1.0 - light) * pow(u.params[1].rgb, vec3f(2.2)) + lin * light * pow(u.params[2].rgb, vec3f(2.2));
    let bright = mix(lin, max(toned * u.params[0].x, vec3f(0.0)), u.params[0].w);
    let shown = vs_pows(bright, vec3f(1.0 / 2.2));
    c = max(mix(shown, (shown - 0.5) * u.params[0].y + 0.5, u.params[0].w), vec3f(0.0));
    return vec4f(select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)), scene.a);
}
]]
