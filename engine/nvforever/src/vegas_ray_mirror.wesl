// Reflections by rays through the whole scene (UNOFFICIAL port of Vegas Shaders'
// `[Shaders.Reflections.RT]`: ReflectionsRTBody.glsl, ReflectionsRTResolve.frag, the reflections'
// own denoiser; vegas_ray_mirror.rs), in place of the screen's alone. TRACE: a ray for each
// half-size pixel whose surface is smooth enough, and what it meets: the picture's own colour
// where that is on screen, else lit where it stands. CLEAN: over frames, following what is
// reflected and not the floor. WIDEN: over what is round it, as wide as the surface blurs. The
// rest is the reflections' own (vegas_light.wesl, MIRROR with APPLY).
//
// With ROUND the same three for the surfaces' light (`[Shaders.AmbientOcclusion.RT]`:
// RtAOTrace.comp): how open a place is, by short rays all round, and the light that one long ray
// brings back from what it meets, on screen or not. What of the two is not traced stays as the
// screen has it (`gathered`).

import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import nvf_assets::vegas_values as vv;
import nvforever::vegas_light::{val, place_at, place, facing, from_eye, eye_at, on_screen, noise, depth_of, picture, picture_sampler, l, globals, FAR, PI};
@if(TRACE) import nvforever::vegas_light::{Shine, shine, way_of, march, elsewhere, surroundings, grid, grid_light, grid_colour};
@if(TRACE) import nvforever::vegas_grid::light_at;
@if(TRACE) import nvforever::vegas_rays::{rays, meet, look, light_on, Hit, Met, ALL, brightness};
@if(TRACE && ROUND) import nvforever::vegas_light::gathered;
@if(TRACE && ROUND) import nvforever::vegas_rays::{round_about, meet_whole};
@if(TRACE) enable wgpu_ray_query;

// (In a compute pass: Mesa's software rays read past a ray's end for a fragment's helper lanes.)
@if(TRACE) @group(3) @binding(0) var out_a: texture_storage_2d<rgba16float, write>;
@if(TRACE) @group(3) @binding(1) var out_b: texture_storage_2d<rgba16float, write>;

@if(!TRACE) @group(1) @binding(0) var t0: texture_2d<f32>;
@if(!TRACE) @group(1) @binding(1) var t1: texture_2d<f32>;
@if(!TRACE) @group(1) @binding(2) var h0: texture_2d<f32>;
@if(!TRACE) @group(1) @binding(3) var h1: texture_2d<f32>;

// a: rgb the light, times w how sure it is. b (TRACE): x how far the ray went (NOTHING: no ray;
// LATER: one of its neighbours' this frame), y the roughness, z and w the ray's way. b (CLEAN): x
// over how many frames, y the distance from the eye, z the roughness, w how far the ray went.
struct Out {
    @location(0) a: vec4<f32>,
    @location(1) b: vec4<f32>,
}

const NOTHING: f32 = -1.0;
const LATER: f32 = -2.0;
// Up to this roughness a surface is a mirror: its rays go through eight points of a pixel in turn.
const MIRROR_MOST: f32 = 0.08;

fn oct(v: vec3<f32>) -> vec2<f32> {
    let n = v / (abs(v.x) + abs(v.y) + abs(v.z));
    return select((1.0 - abs(n.yx)) * select(vec2(-1.0), vec2(1.0), n.xy >= vec2(0.0)), n.xy, n.z >= 0.0);
}

fn from_oct(e: vec2<f32>) -> vec3<f32> {
    var n = vec3(e, 1.0 - abs(e.x) - abs(e.y));
    if n.z < 0.0 {
        n = vec3((1.0 - abs(e.yx)) * select(vec2(-1.0), vec2(1.0), e >= vec2(0.0)), n.z);
    }
    return normalize(n);
}

// The pixel of a block of four that casts its ray this frame.
fn caster(px: vec2<i32>) -> vec2<i32> {
    let f = i32(l.proj.w) & 3;
    return (px & vec2(~1)) + vec2(f & 1, f >> 1u);
}

// The normal of one of the small facets a rough surface is made of, of those the eye can see
// (Heitz 2018).
@if(TRACE) fn facet(n: vec3<f32>, v: vec3<f32>, rough: f32, turn: vec2<f32>) -> vec3<f32> {
    let a = rough * rough;
    let t = normalize(cross(n, select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), abs(n.z) > 0.999)));
    let b = cross(n, t);
    let vh = normalize(vec3(a * dot(v, t), a * dot(v, b), max(dot(v, n), 1.0e-4)));
    let long = vh.x * vh.x + vh.y * vh.y;
    let t1 = select(vec3(1.0, 0.0, 0.0), vec3(-vh.y, vh.x, 0.0) / sqrt(max(long, 1.0e-12)), long > 1.0e-12);
    let t2 = cross(vh, t1);
    let r = sqrt(turn.x);
    let phi = 2.0 * PI * turn.y;
    let p1 = r * cos(phi);
    let s = 0.5 * (1.0 + vh.z);
    let p2 = (1.0 - s) * sqrt(max(0.0, 1.0 - p1 * p1)) + s * r * sin(phi);
    let nh = p1 * t1 + p2 * t2 + sqrt(max(0.0, 1.0 - p1 * p1 - p2 * p2)) * vh;
    return normalize(t * (a * nh.x) + b * (a * nh.y) + n * max(nh.z, 1.0e-6));
}

// What a met place shows: the picture there where it is what the screen has, else lit where it is.
@if(TRACE) fn shown(m: Met, way: vec3<f32>, rough: f32) -> vec3<f32> {
    let rel = m.at + rays.origin.xyz - eye_at();
    let v = vec3(dot(rel, l.right.xyz), dot(rel, l.up.xyz), -dot(rel, l.back.xyz));
    let at = on_screen(v);
    let in_view = v.z > l.proj.z && all(at > vec2(0.0)) && all(at < vec2(1.0));
    if in_view && dot(m.flat_n, -normalize(rel)) > -0.15 && abs(place_at(at).z - v.z) < max(v.z * val(vv::RAY_MIRROR_NEAR), 8.0) {
        return max(textureSampleLevel(picture, picture_sampler, at, 0.0).rgb, vec3(0.0));
    }
    if !in_view && val(vv::RAY_MIRROR_OWN) < 0.5 && l.cube.z > 0.5 {
        return surroundings(normalize(rel), rough);
    }
    var round = vec3(0.0);
    if val(vv::RAY_MIRROR_GRID) > 0.5 && grid.origin.w > 0.0 {
        round = light_at(grid, grid_light, grid_colour, picture_sampler, rel, m.n, val(vv::GRID_COLOUR));
    }
    let lamps = select(0u, 12u, val(vv::RAY_MIRROR_LAMPS) > 0.5);
    let light = light_on(m, round, val(vv::RAY_MIRROR_SUN) > 0.5, lamps, (rough < 0.25), (val(vv::RAY_MIRROR_TORCH) > 0.5));
    // (A glowing thing shines as the engine draws it at the setting's start, 3.)
    return m.colour * light * val(vv::RAY_MIRROR_LIGHT) + m.glow * val(vv::RAY_MIRROR_GLOW) / 3.0;
}

// The sky along a ray that met nothing.
@if(TRACE) fn open_sky(way: vec3<f32>, rough: f32) -> vec3<f32> {
    if val(vv::RAY_MIRROR_SKY) > 0.5 && l.cube.z > 0.5 {
        return surroundings(way, rough);
    }
    return mix(l.sky_low.rgb, l.sky_top.rgb, sqrt(saturate(way.y))) * l.sky_top.w;
}

@if(TRACE) @compute @workgroup_size(8, 8)
fn ray_pass(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out_a);
    if any(id.xy >= size) {
        return;
    }
    let out = ray_of(vec2<i32>(id.xy), 1.0 / vec2<f32>(size));
    textureStore(out_a, id.xy, out.a);
    textureStore(out_b, id.xy, out.b);
}

// A pixel's ray; `texel`: a pixel's share of the picture.
@if(TRACE && !ROUND) fn ray_of(px: vec2<i32>, texel: vec2<f32>) -> Out {
    var out = Out(vec4(0.0), vec4(NOTHING, 1.0, 0.0, 0.0));
    var uv = (vec2<f32>(px) + 0.5) * texel;
    var p = place_at(uv);
    if p.z >= FAR {
        return out;
    }
    var s = shine(uv, p);
    if s.amount <= 0.001 {
        return out;
    }
    if s.rough < MIRROR_MOST && val(vv::RAY_MIRROR_EDGES) > 0.5 {
        // Eight points of the pixel, one a frame (Halton's).
        let k = u32(l.proj.w) % 8u + 1u;
        let x = f32(((k & 1u) << 3u) | ((k & 2u) << 1u) | ((k & 4u) >> 1u) | ((k & 8u) >> 3u)) / 16.0;
        let y = f32(k % 3u) / 3.0 + f32((k / 3u) % 3u) / 9.0;
        let moved = uv + (vec2(x, y) - 0.5) * texel;
        let there = place_at(moved);
        if abs(there.z - p.z) < 0.02 * p.z {
            uv = moved;
            p = there;
            s = shine(uv, p);
        }
    }
    let most = val(vv::RAY_MIRROR_ROUGH);
    let traced = (1.0 - smoothstep(0.75 * most, most, s.rough)) * select(0.0, 1.0, s.ray);
    out.b.y = s.rough;
    let quarter = val(vv::RAY_MIRROR_CLEAN) > 0.5 && val(vv::RAY_MIRROR_QUARTER) > 0.0 && s.rough > val(vv::RAY_MIRROR_QUARTER);
    if quarter && traced > 0.0 && any(px != caster(px)) {
        out.b.x = LATER;
        return out;
    }
    let turn = noise(vec2<f32>(px));
    let v = normalize(-p);
    var r = way_of(s, v, turn);
    if val(vv::RAY_MIRROR_SEEN) > 0.5 && s.rough > 0.02 {
        let bent = reflect(-v, facet(s.n, v, s.rough, turn));
        r = select(reflect(-v, s.n), bent, dot(bent, s.n) > 0.02);
    }
    let way = normalize(from_eye(r));
    var light = vec3(0.0);
    var sure = 0.0;
    if s.ray && val(vv::RAY_MIRROR_ONLY) < 0.5 {
        let found = march(p, s.n, r, turn.x);
        light = found.rgb * found.a;
        sure = found.a;
    }
    var far = 0.0;
    if traced > 0.0 && sure < 1.0 {
        let long = val(vv::RAY_MIRROR_FAR) * mix(1.0, select(1.0, val(vv::RAY_MIRROR_REACH), val(vv::RAY_MIRROR_REACH) > 0.0), saturate(s.rough));
        // Off the surface by the depth's own error.
        let to = from_eye(p);
        let half_way = way - normalize(to);
        let start = eye_at() + to - rays.origin.xyz + half_way * ((0.5 + p.z * 0.002) / max(length(half_way), 1.0e-3));
        let missing = (1.0 - sure) * traced;
        let h = meet(start, way, 1.0 + p.z * 0.0015, long, ALL);
        var found = vec3(0.0);
        if h.t > 0.0 {
            far = h.t;
            let plain = select(1.0e9, 0.0, val(vv::RAY_MIRROR_PICTURES) > 0.5);
            let wide = (length(to) + h.t) * rays.how.x + h.t * s.rough * s.rough * 0.5 + plain;
            let m = look(h, start, way, wide);
            if m.metal >= 0.75 && val(vv::RAY_MIRROR_METAL) > 0.0 && m.rough <= val(vv::RAY_MIRROR_METAL) {
                // Shining metal: what it reflects itself, once.
                let fresnel = pow(1.0 - saturate(dot(m.n, -way)), 5.0);
                let own = select(m.colour, vec3(0.9), m.rough < 0.1);
                let tint = own + (1.0 - own) * fresnel;
                var next = reflect(way, facet(m.n, -way, m.rough, turn.yx));
                next = select(reflect(way, m.flat_n), next, dot(next, m.flat_n) > 0.0);
                let off = m.at + m.flat_n * max(1.0, h.t * 0.001);
                let h2 = meet(off, next, 0.5, max(long - h.t, long * 0.25), ALL);
                if h2.t > 0.0 {
                    found = tint * shown(look(h2, off, next, wide + h2.t * (rays.how.x + m.rough * m.rough * 0.5) + plain), next, max(s.rough, m.rough));
                } else {
                    found = tint * open_sky(next, m.rough);
                }
            } else {
                found = shown(m, way, s.rough);
            }
            light += found * missing;
            sure += missing;
        } else {
            far = long;
            if rays.how.z < 0.5 {
                light += open_sky(way, s.rough) * missing;
                sure += missing;
            }
        }
    }
    if sure < 1.0 {
        let other = elsewhere(p, s.n, way, s.rough);
        light += other.rgb * other.a * (1.0 - sure);
        sure += other.a * (1.0 - sure);
    }
    let bright = max(light.r, max(light.g, light.b));
    light *= min(1.0, mix(8.0, 3.0, saturate(s.rough * 2.0)) / max(bright, 1.0e-4));
    // (What is no number would spread over the frames.)
    out.a = select(vec4(0.0), vec4(light, sure), all(vec4(light, sure) >= vec4(0.0)));
    out.b = vec4(far, s.rough, oct(way));
    return out;
}

// A way out from a surface that faces `n`, as light leaves it.
@if(TRACE && ROUND) fn outward(n: vec3<f32>, u: vec2<f32>) -> vec3<f32> {
    let t = normalize(cross(n, select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), abs(n.z) > 0.9)));
    let b = cross(n, t);
    let r = sqrt(u.x);
    let a = 2.0 * PI * u.y;
    return normalize(t * (r * cos(a)) + b * (r * sin(a)) + n * sqrt(max(1.0 - u.x, 0.0)));
}

@if(TRACE && ROUND) const ROUND_FAR: f32 = 8000.0;

@if(TRACE && ROUND) fn ray_of(px: vec2<i32>, texel: vec2<f32>) -> Out {
    // As the screen has it, for the half that is not traced.
    let seen = textureLoad(gathered, px, 0);
    var out = Out(seen, vec4(NOTHING, 1.0, 0.0, 0.0));
    let uv = (vec2<f32>(px) + 0.5) * texel;
    let p = place_at(uv);
    if p.z >= ROUND_FAR {
        return out;
    }
    let part = u32(max(val(vv::RAY_OPEN_PART), 1.0) + 0.5);
    if val(vv::RAY_ROUND_CLEAN) > 0.5 && part > 1u && any(px != caster(px)) && (part > 2u || any(px != (caster(px) ^ vec2(1)))) {
        out.b.x = LATER;
        return out;
    }
    let n = normalize(from_eye(facing(uv, p)));
    let at = eye_at() + from_eye(p) - rays.origin.xyz;
    let bias = 0.75 + p.z * 0.003;
    let start = at + n * bias;
    let turn = noise(vec2<f32>(px));
    // The traced share fades out before the rays end.
    let far = select(1.0, 1.0 - smoothstep(0.75 * ROUND_FAR, ROUND_FAR, p.z), val(vv::RAY_ROUND_FADE) > 0.5);
    var light = seen.rgb;
    var open = seen.a;
    var long = 0.0;
    if val(vv::RAY_OPEN_ON) > 0.5 {
        let count = clamp(i32(val(vv::RAY_OPEN_RAYS) + 0.5), 1, 16);
        let reach = val(vv::RAY_OPEN_FAR);
        let kind = val(vv::RAY_OPEN_CUTS);
        var shut = 0.0;
        for (var i = 0; i < count; i += 1) {
            let way = outward(n, fract(turn + f32(i) * vec2(0.7548777, 0.5698403)));
            // (Cut-outs: 0 left out, 1 whole, 2 by their holes.)
            var h: Hit;
            if kind > 1.5 {
                h = meet(start, way, 0.05 * bias, reach, 0xbfu);
            } else {
                h = meet_whole(start, way, 0.05 * bias, reach, select(0x09u, 0xbfu, kind > 0.5));
            }
            if h.t < 0.0 {
                long += reach;
                continue;
            }
            long += h.t;
            // (A ray that starts under a surface meets its back at once: no cover.)
            if h.behind && h.t < 4.0 * bias {
                continue;
            }
            shut += 1.0 - smoothstep(0.5 * reach, reach, h.t);
        }
        long /= f32(count);
        let much = max(l.shade.y, 0.0);
        let clear = 1.0 - shut / f32(count);
        open = mix(1.0, select(max(1.0 - (1.0 - clear) * much, 0.0), pow(clear, much), l.how.y > 1.5), far);
    }
    if val(vv::RAY_BOUNCE_ON) > 0.5 {
        let way = outward(n, noise(vec2<f32>(px) + vec2(47.0, 17.0)));
        let h = meet(start, way, 0.05 * bias, val(vv::RAY_BOUNCE_FAR), ALL);
        light = vec3(0.0);
        if h.t > 0.0 {
            long = h.t;
            if !(h.behind && h.t < 4.0 * bias) {
                let m = look(h, start, way, h.t * 0.5);
                light = sent_back(m, start);
            }
        } else if rays.how.z < 0.5 {
            light = round_about(way) * val(vv::RAY_BOUNCE_SKY) * smoothstep(-0.05, 0.05, way.y);
        }
        let bright = brightness(light);
        light *= min(1.0, val(vv::RAY_BOUNCE_MOST) / max(bright, 1.0e-5)) * far;
    }
    out.a = select(seen, vec4(light, open), all(vec4(light, open) >= vec4(0.0)));
    out.b = vec4(long, 1.0, 0.0, 0.0);
    return out;
}

// The light that a met place sends back: the picture's where that is asked for and has it, else
// the sun's and the lamps' on it, and its own glow.
@if(TRACE && ROUND) fn sent_back(m: Met, start: vec3<f32>) -> vec3<f32> {
    let glow = m.glow * val(vv::RAY_BOUNCE_GLOW);
    if val(vv::RAY_BOUNCE_SCREEN) > 0.5 {
        let rel = m.at + rays.origin.xyz - eye_at();
        let v = vec3(dot(rel, l.right.xyz), dot(rel, l.up.xyz), -dot(rel, l.back.xyz));
        let at = on_screen(v);
        if v.z > l.proj.z && all(at > vec2(0.0)) && all(at < vec2(1.0)) && dot(m.flat_n, -normalize(rel)) > -0.15 && abs(place_at(at).z - v.z) < max(v.z * 0.02, 8.0) {
            return max(textureSampleLevel(picture, picture_sampler, at, 0.0).rgb, vec3(0.0)) + glow;
        }
    }
    var round = vec3(0.0);
    if val(vv::RAY_BOUNCE_AGAIN) > 0.5 && grid.origin.w > 0.0 {
        // What has bounced already, from the light grid.
        round = light_at(grid, grid_light, grid_colour, picture_sampler, m.at + rays.origin.xyz - eye_at(), m.n, val(vv::GRID_COLOUR)) * val(vv::RAY_BOUNCE_AGAIN_MUCH);
    }
    let all_round = round_about(m.n);
    // (All the light there but what is round about, of which the asked share.)
    let light = max(light_on(m, round, true, select(0u, 12u, val(vv::RAY_BOUNCE_LAMPS) > 0.5), true, true) - all_round, vec3(0.0));
    return m.colour * (light * val(vv::RAY_BOUNCE_OFF) + all_round * val(vv::RAY_BOUNCE_AROUND)) + glow;
}

@if(CLEAN) fn ray_at(px: vec2<i32>) -> vec4<f32> {
    let b = textureLoad(t1, px, 0);
    if b.x != LATER {
        return b;
    }
    let c = textureLoad(t1, caster(px), 0);
    return select(vec4(NOTHING, b.y, 0.0, 0.0), c, c.x >= 0.0 && abs(c.y - b.y) < 0.15);
}

// The reflection there last frame, where it was the same surface's: w below 0 where it was not.
@if(CLEAN) struct Old {
    light: vec4<f32>,
    how: vec4<f32>,
    good: bool,
}

@if(CLEAN) fn last(place_then: vec3<f32>, here: f32, rough: f32, loose: f32) -> Old {
    var out: Old;
    let was = l.before * vec4(place_then, 1.0);
    let at = was.xy / max(was.w, 1.0e-3) * vec2(0.5, -0.5) + 0.5;
    if was.w <= 0.0 || any(at < vec2(0.0)) || any(at > vec2(1.0)) {
        return out;
    }
    let size = vec2<f32>(textureDimensions(h1));
    out.how = textureLoad(h1, vec2<i32>(min(at * size, size - 1.0)), 0);
    out.good = out.how.x > 0.0 && abs(out.how.y - here) < loose * here && abs(out.how.z - rough) < 0.15;
    out.light = textureSampleLevel(h0, picture_sampler, at, 0.0);
    return out;
}

@if(CLEAN) @fragment
fn ray_pass(in: FullscreenVertexOutput) -> Out {
    let px = vec2<i32>(in.position.xy);
    let p = place_at(in.uv);
    let size = vec2<i32>(textureDimensions(t0));
    var now = textureLoad(t0, px, 0);
    var b = textureLoad(t1, px, 0);
    if p.z >= FAR || b.x == NOTHING {
        return Out(now, vec4(0.0, p.z, b.y, 0.0));
    }
    let borrowed = b.x == LATER;
    if borrowed {
        b = ray_at(px);
        now = textureLoad(t0, caster(px), 0);
        if b.x == NOTHING {
            now = vec4(0.0);
        }
    }
    let rough = b.y;
    // What the rays round here see now.
    var mean = vec4(0.0);
    var square = vec4(0.0);
    var n = 0.0;
    for (var y = -2; y <= 2; y += 1) {
        for (var x = -2; x <= 2; x += 1) {
            let q = clamp(px + vec2(x, y), vec2(0), size - 1);
            let bq = textureLoad(t1, q, 0);
            if bq.x >= 0.0 && abs(bq.y - rough) < 0.15 {
                let c = textureLoad(t0, q, 0);
                mean += c;
                square += c * c;
                n += 1.0;
            }
        }
    }
    if n < 0.5 {
        return Out(now, vec4(0.0, p.z, rough, b.x));
    }
    mean /= n;
    let spread = sqrt(max(square / n - mean * mean, vec4(0.0)));
    @if(!ROUND) if val(vv::RAY_MIRROR_SHARE) > 0.5 && rough >= val(vv::RAY_MIRROR_SHARE_FROM) {
        now = mix(now, mean, 0.5);
    }
    // Where the thing reflected was: straight behind a mirror, on the surface itself when rough.
    let to = from_eye(p);
    let behind = normalize(to) * (length(to) + max(b.x, 0.0));
    let image = 1.0 - smoothstep(0.05, 0.5, rough);
    let a = last(to, p.z, rough, 0.05);
    let v = last(behind, p.z, rough, 0.15);
    var old = a;
    if v.good && (image > 0.5 || !a.good) {
        old = v;
    }
    if a.good && v.good {
        old.light = mix(a.light, v.light, image);
        old.how.x = mix(a.how.x, v.how.x, image);
    }
    if !old.good {
        return Out(now, vec4(1.0, p.z, rough, b.x));
    }
    // (The settings are frames at 60 a second.)
    let pace = clamp(1.0 / (60.0 * max(globals.delta_time, 1.0e-3)), 0.25, 4.0);
    @if(ROUND) var most = 32.0;
    @if(!ROUND) var most = mix(val(vv::RAY_MIRROR_KEEP_SMOOTH), val(vv::RAY_MIRROR_KEEP), smoothstep(0.0, 0.25, rough));
    @if(!ROUND) if rough < MIRROR_MOST && val(vv::RAY_MIRROR_EDGES) > 0.5 {
        most = max(most, val(vv::RAY_MIRROR_EDGES_KEEP));
    }
    var frames = min(old.how.x, max(most * pace, 1.0));
    // Old light far from what the rays see now is let go.
    @if(ROUND) let lag = max(val(vv::RAY_BOUNCE_LAG), 0.5);
    @if(!ROUND) let lag = val(vv::RAY_MIRROR_LAG);
    let reach = spread * lag + 0.02 * mean + vec4(1.0e-4);
    let held = clamp(old.light, mean - reach, mean + reach);
    let gone = length(held.rgb - old.light.rgb) / (length(old.light.rgb) + 1.0e-3);
    frames *= 1.0 - 0.75 * saturate(gone * 2.0);
    let share = select(1.0 / (frames + 1.0), 0.5 / (frames + 1.0), borrowed);
    return Out(max(mix(held, now, share), vec4(0.0)), vec4(frames + 1.0, p.z, rough, b.x));
}

@if(WIDEN) @fragment
fn ray_pass(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let px = vec2<i32>(in.position.xy);
    let here = textureLoad(t0, px, 0);
    let how = textureLoad(t1, px, 0);
    @if(ROUND) let widest = select(8.0, 14.0, val(vv::RAY_ROUND_WIDE) > 4.0);
    @if(!ROUND) let widest = val(vv::RAY_MIRROR_BLUR);
    if how.x <= 0.0 || how.z < 0.02 || widest <= 0.0 {
        return here;
    }
    let p = place_at(in.uv);
    let size = vec2<f32>(textureDimensions(t0));
    // As wide as the surface blurs what is that far off: sharp where they touch.
    let touch = mix(val(vv::RAY_MIRROR_TOUCH), 1.0, saturate(how.w / (how.w + p.z * val(vv::RAY_MIRROR_TOUCH_BY))));
    let wide = how.w * how.z * how.z * p.z / (p.z + how.w);
    let pixel = 2.0 * p.z / (l.proj.y * size.y);
    let settled = mix(1.0, 0.35, saturate(how.x / 32.0));
    @if(ROUND) let reach = widest * settled;
    @if(!ROUND) let reach = min(wide / pixel, widest) * touch * settled;
    if reach < 0.5 {
        return here;
    }
    let n = facing(in.uv, p);
    let turn = noise(in.position.xy).x * 2.0 * PI;
    var sum = here;
    var weights = 1.0;
    for (var i = 0; i < 12; i += 1) {
        let a = turn + f32(i) * 2.39996323;
        let at = in.position.xy + vec2(cos(a), sin(a)) * reach * sqrt((f32(i) + 0.5) / 12.0);
        if any(at < vec2(0.0)) || any(at >= size) {
            continue;
        }
        let q = vec2<i32>(at);
        let hq = textureLoad(t1, q, 0);
        if hq.x <= 0.0 {
            continue;
        }
        let away = abs(dot(n, place_at((vec2<f32>(q) + 0.5) / size) - p));
        let w = saturate(1.0 - away / (0.02 * p.z + 1.0)) * saturate(1.0 - abs(hq.z - how.z) * 5.0) * (0.25 + 0.75 * saturate(1.0 - abs(hq.w - how.w) / (max(hq.w, how.w) + 1.0)));
        sum += textureLoad(t0, q, 0) * w;
        weights += w;
    }
    return sum / weights;
}
