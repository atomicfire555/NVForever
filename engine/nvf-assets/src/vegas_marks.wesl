// Vegas Shaders' surfaces with a past [UNOFFICIAL port; docs/design/vegas-shaders.md "Marks"]:
// weathering (WorldSurface.comp), footprints (its `SandPrints`), blood that pools, runs and
// sticks (BloodApply.comp) and blood on what is held (HandBlood.hlsl). Theirs change a buffer of
// surfaces before the light; here each surface takes them as it is shaded, before its light, so
// the sun, the lamps and the shadows fall on them alike.
//
// nvforever vegas_marks.rs fills `globals.vegas.marks` and `.ink` and says where each kind stands;
// the numbers below are its.

import bevy_pbr::render::pbr_types::PbrInput;
import bevy_pbr::render::mesh_view_bindings::{view, globals, lights};
import bevy_pbr::render::mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT;
import bevy_pbr::render::shadows::fetch_directional_shadow;
import nvf_assets::terrain_pbr::{wet_hash, vegas_val, vegas_snow_here};
import nvf_assets::vegas_values as vv;

const SAND: u32 = 16u;
const STEPS: u32 = 112u;
const SPLATS: u32 = 240u;
const POOLS: u32 = 368u;
const POOL_SIDE: i32 = 32;
const SOLES: u32 = 1024u;
const SOLE_SIDE: i32 = 32;
// A pool's cell and a sole's texel, in game units; the thickest a pool's cell says.
const POOL_CELL: f32 = 7.0;
const SOLE_TEXEL: f32 = 1.25;
const POOL_THICK: f32 = 0.12;

fn hash4(p: vec3<f32>) -> vec4<f32> {
    var q = fract(p.xyzx * vec4(0.1031, 0.1030, 0.0973, 0.1099));
    q += dot(q, q.wzxy + 33.33);
    return fract((q.xxyz + q.yzzw) * q.zywx);
}

// Four smooth noises at once, 0 to 1.
fn noise4(at: vec3<f32>) -> vec4<f32> {
    let c = floor(at);
    let f = at - c;
    let t = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = mix(mix(hash4(c), hash4(c + vec3(1.0, 0.0, 0.0)), t.x), mix(hash4(c + vec3(0.0, 1.0, 0.0)), hash4(c + vec3(1.0, 1.0, 0.0)), t.x), t.y);
    let b = mix(mix(hash4(c + vec3(0.0, 0.0, 1.0)), hash4(c + vec3(1.0, 0.0, 1.0)), t.x), mix(hash4(c + vec3(0.0, 1.0, 1.0)), hash4(c + vec3(1.0, 1.0, 1.0)), t.x), t.y);
    return saturate((mix(a, b, t.z) - 0.5) * 1.3 + 0.5);
}

// Their noise picture's four channels at a texture coordinate: fine, broken, billowing, fine.
fn volume(uvw: vec3<f32>) -> vec4<f32> {
    let fine = noise4(uvw * 8.0);
    let broad = noise4(uvw * 4.0 + 17.3);
    return vec4(fine.x, 0.68 * broad.x + 0.32 * fine.z, 0.7 * (1.0 - abs(2.0 * broad.y - 1.0)) + 0.3 * fine.w, fine.y);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// The coat's colour with the surface's own light and dark showing through (`WSCoat`).
fn coat(colour: vec3<f32>, under: f32, keep: f32) -> vec3<f32> {
    return colour * mix(1.0, clamp(under / max(luma(colour), 0.05), 0.35, 1.85), keep);
}

fn byte(i: u32) -> f32 {
    let word = globals.vegas.ink[i / 16u][(i / 4u) % 4u];
    return f32((word >> (8u * (i % 4u))) & 255u) / 255.0;
}

// Weathering. `height`: the surface's relief as the colour texture's own light and dark tells it
// (0 low, 1 high; below 0 unknown).
fn vegas_weathered(given: PbrInput, land: bool, height: f32) -> PbrInput {
    var p = given;
    let world = p.world_position.xyz;
    let indoors = globals.vegas.snow.z > 0.5;
    let reach = vegas_val(vv::AGE_FAR);
    let range = distance(view.world_position, world);
    if range >= reach || (indoors && vegas_val(vv::AGE_ROOMS) < 0.5) {
        return p;
    }
    let near = 1.0 - smoothstep(reach * 0.65, reach, range);
    let much = vegas_val(vv::AGE_MUCH);
    let grain = vegas_val(vv::AGE_GRAIN) * much;
    let dust = vegas_val(vv::AGE_DUST_ON) * vegas_val(vv::AGE_DUST) * much;
    let rust = vegas_val(vv::AGE_RUST_ON) * vegas_val(vv::AGE_RUST) * much;
    let line = vegas_val(vv::AGE_WATER_ON) * vegas_val(vv::AGE_WATER) * much;
    let moss = vegas_val(vv::AGE_MOSS_ON) * vegas_val(vv::AGE_MOSS) * much;

    let under = p.material.base_color.rgb;
    let lit = luma(under);
    let metal_was = saturate(p.material.metallic);
    let face = normalize(p.world_normal);
    var c = under;
    var n = p.N;
    var metal = metal_was;
    var rough = p.material.perceptual_roughness;

    // Hollows and ridges: the shade things throw on each other close by, the normal map's own
    // steepness, and the texture's dark and light.
    let shade = 1.0 - min(p.diffuse_occlusion.x, min(p.diffuse_occlusion.y, p.diffuse_occlusion.z));
    let relief = select(0.5, height, height >= 0.0) - 0.5;
    let up = saturate(n.y * 1.25 + 0.10);
    let bumps = saturate((1.0 - dot(n, face)) * 5.0);
    let hollow = saturate(max(bumps, shade * 0.9) + saturate(-relief * 2.4) * 0.45);
    let ridge = saturate(saturate(relief * 2.2) * 0.35 + 0.0);

    // Game axes: north is -z, up is y.
    let w = vec3(world.x, -world.z, world.y);
    let w1 = vec3(0.80 * w.x - 0.60 * w.y, 0.60 * w.x + 0.80 * w.y, w.z);
    let w2 = vec3(0.60 * w.x + 0.48 * w.y - 0.64 * w.z, -0.80 * w.x + 0.36 * w.y - 0.48 * w.z, 0.80 * w.y + 0.60 * w.z);
    let w3 = vec3(-0.36 * w.x + 0.80 * w.y + 0.48 * w.z, 0.48 * w.x + 0.60 * w.y - 0.64 * w.z, -0.80 * w.x - 0.60 * w.z);
    let warp = volume(w1 * 0.00115);
    let broad = volume(w2 * 0.00240 + (warp.xyw - 0.5) * 0.16 + vec3(0.17, 0.43, 0.61));
    let middle = volume(w3 * 0.00950 + (broad.xwz - 0.5) * 0.12 + vec3(0.53, 0.11, 0.79));
    let coarse = broad.y * 0.65 + warp.y * 0.35;
    let billow = broad.z * 0.60 + middle.z * 0.40;
    let breaks = middle.y;
    let fine = middle.x * 0.45 + middle.y * 0.35 + middle.w * 0.20;
    let close_end = min(reach * 0.70, 1500.0);
    let close = (1.0 - smoothstep(close_end * 0.30, close_end, range)) * near;
    var micro = vec4(0.5);
    if close > 0.01 {
        // Finer than a pixel it is even.
        micro = mix(volume(w1 * 0.052 + (middle.xyw - 0.5) * 0.08 + vec3(0.29, 0.67, 0.41)), vec4(0.5), smoothstep(300.0, 1200.0, range) * 0.7);
    }
    let g0 = micro.y;
    let g1 = micro.w * 0.55 + micro.z * 0.45;

    // Their normals are in game axes: x east, y north, z up.
    let amount = saturate(grain) * close;
    if amount > 0.001 {
        let tilt = amount * select(mix(0.20, 0.045, metal), 0.08, land);
        n = normalize(n + vec3(g0 - 0.5, (fine - 0.5) * 0.6, 0.5 - g1) * tilt);
        rough = saturate(rough + (g0 - 0.5) * 0.11 * amount + (breaks - 0.5) * 0.06 * amount);
        c *= 1.0 + (g1 - 0.5) * mix(0.08, 0.025, metal) * amount;
    }

    // The band over standing water: wet, then mud, then green.
    var wet = 0.0;
    var mud = 0.0;
    var algae = 0.0;
    var splash = 0.0;
    let water = globals.vegas.marks[8];
    if line > 0.001 && water.y > 0.5 {
        let over = world.y - water.x + (coarse - 0.5) * 18.0 + (breaks - 0.5) * 7.0;
        if over > -25.0 && over < 95.0 {
            let share = saturate(line) * near;
            wet = smoothstep(-25.0, -2.0, over) * (1.0 - smoothstep(10.0, 34.0, over)) * share;
            splash = smoothstep(0.0, 18.0, over) * (1.0 - smoothstep(40.0, 85.0, over)) * share;
            mud = smoothstep(6.0, 18.0, over) * (1.0 - smoothstep(38.0, 62.0, over)) * share
                * smoothstep(0.32, 0.68, breaks * 0.50 + fine * 0.30 + hollow * 0.25) * (1.0 - ridge * 0.45);
            algae = smoothstep(14.0, 32.0, over) * (1.0 - smoothstep(65.0, 92.0, over)) * share
                * saturate(0.18 + 0.50 * up + 0.55 * hollow) * (1.0 - ridge * 0.65)
                * smoothstep(0.42, 0.78, coarse * 0.34 + billow * 0.36 + breaks * 0.30);
        }
    }

    var silt = 0.0;
    if dust > 0.001 {
        let place = select(mix(1.0, 0.35, saturate(globals.vegas.snow.x)) * select(0.90, 0.65, land), 0.45, indoors);
        let seat = select(select(max(hollow * 1.15, up * 0.70), hollow * 1.30 + up * 0.25, indoors), hollow * 0.95, land);
        let gaps = coarse * 0.38 + breaks * 0.30 + fine * 0.20 + g0 * 0.12;
        silt = saturate(dust * 0.72) * place * smoothstep(0.46, 0.78, gaps + seat * 0.34 - 0.16) * (1.0 - ridge * 0.65)
            * mix(1.0, saturate(0.20 + 0.80 * max(hollow, up)), metal) * near;
    }

    var tarnish = 0.0;
    var oxide = 0.0;
    if rust > 0.001 && !land && metal > 0.28 {
        let already = smoothstep(0.035, 0.14, under.r - under.b) * smoothstep(0.015, 0.09, under.r - under.g * 0.68);
        let seat = saturate(hollow * 0.78 + up * 0.24 + splash * 0.45);
        let zone = smoothstep(0.40, 0.76, coarse * 0.45 + billow * 0.25 + breaks * 0.30 + seat * 0.45 - 0.26);
        let flake = smoothstep(0.48, 0.68, zone * 0.72 + (fine * 0.44 + g0 * 0.36 + g1 * 0.20) * 0.46 - 0.18);
        let pit = smoothstep(0.64, 0.80, g0 * 0.55 + g1 * 0.45) * zone;
        let gate = smoothstep(0.28, 0.62, metal) * saturate(rust) * (1.0 - already * 0.85) * near;
        tarnish = gate * smoothstep(0.18, 0.65, zone);
        oxide = gate * saturate(flake * 0.85 + pit * 0.45);
    }

    var growth = 0.0;
    if moss > 0.001 && !indoors && !land {
        let seat = saturate(up * 0.60 + hollow * 0.90) * saturate(0.55 + 0.35 * n.z) * (1.0 - metal * 0.90) * (1.0 - ridge * 0.70);
        let gaps = smoothstep(0.48, 0.78, billow * 0.38 + coarse * 0.28 + breaks * 0.22 + g0 * 0.12 + seat * 0.25 - 0.22);
        growth = saturate(moss * (1.0 + 0.35 * globals.vegas.wet.x + 0.30 * wet)) * seat * gaps * near;
    }

    // One gives way to another, and together they cover no more than all.
    silt *= (1.0 - wet * 0.90) * (1.0 - growth * 0.85) * (1.0 - mud * 0.80) * (1.0 - algae * 0.85);
    growth *= (1.0 - wet * 0.50) * (1.0 - oxide * 0.65);
    oxide *= (1.0 - algae * 0.65) * (1.0 - mud * 0.70);
    let over_all = 1.0 / max(silt + oxide + growth + mud + algae, 1.0);
    silt *= over_all;
    oxide *= over_all;
    growth *= over_all;
    mud *= over_all;
    algae *= over_all;

    c *= mix(vec3(1.0), vec3(0.84, 0.80, 0.76), tarnish * 0.45);
    rough = mix(rough, max(rough, 0.62), tarnish * 0.55);
    metal *= 1.0 - tarnish * 0.30;

    let grit = select(mix(vec3(0.30, 0.23, 0.15), vec3(0.42, 0.33, 0.22), fine), vec3(0.22, 0.21, 0.19), indoors);
    c = mix(c, coat(grit, lit, 0.45), silt * 0.42);
    rough = mix(rough, 0.90, silt * 0.72);
    metal *= 1.0 - silt * 0.65;
    if !land {
        n = normalize(mix(n, face, silt * 0.25));
    }

    c = mix(c, coat(mix(vec3(0.075, 0.030, 0.014), vec3(0.175, 0.068, 0.024), saturate(g0 * 0.50 + fine * 0.50)), lit, 0.50), oxide * 0.48);
    rough = mix(rough, 0.88, oxide * 0.82);
    metal *= 1.0 - oxide * 0.78;
    n = normalize(n + vec3(g0 - 0.5, 0.0, 0.5 - g1) * (0.24 * oxide));

    c = mix(c, coat(vec3(0.055, 0.042, 0.026), lit, 0.40), mud * 0.68);
    rough = mix(rough, 0.58, mud * 0.65);
    metal *= 1.0 - mud * 0.80;

    c = mix(c, coat(vec3(0.075, 0.125, 0.042), lit, 0.45), algae * 0.60);
    rough = mix(rough, 0.78, algae * 0.70);
    metal *= 1.0 - algae * 0.80;

    c = mix(c, coat(mix(vec3(0.08, 0.125, 0.042), vec3(0.16, 0.20, 0.072), fine), lit, 0.45), growth * 0.72);
    rough = mix(rough, 0.88, growth * 0.85);
    metal *= 1.0 - growth * 0.90;
    n = normalize(n + vec3(fine - 0.5, 0.0, 0.5 - breaks) * (0.22 * growth));

    c *= mix(1.0, mix(0.48, 0.85, metal), wet * 0.90);
    rough = mix(rough, 0.09, wet * 0.90);
    n = normalize(mix(n, face, wet * 0.35));

    if vegas_val(vv::AGE_SHOW) > 0.5 {
        let red = saturate(oxide + tarnish * 0.25);
        let blue = saturate(max(wet, max(mud, algae)));
        c = mix(c * 0.25, vec3(red + silt * 0.85, growth + silt * 0.72, blue), saturate(max(max(red, growth), max(blue, silt))));
    }
    p.material.base_color = vec4(c, p.material.base_color.a);
    p.material.perceptual_roughness = clamp(rough, 0.02, 1.0);
    p.material.metallic = metal;
    p.N = n;
    return p;
}

// How a sole presses at `at` (units along the foot from the ankle, and to its left): x how hard,
// y how far outside its outline. `foot` 0 left, 1 right. A shape read off the boots you wear, or
// a drawn one.
fn sole(at: vec2<f32>, foot: u32, shaped: bool) -> vec2<f32> {
    if !shaped {
        let d = (length((at - vec2(4.5, 0.0)) / vec2(12.5, 4.6)) - 1.0) * 4.6;
        return vec2(1.0 - smoothstep(-1.2, 0.2, d), d);
    }
    let q = (at - vec2(-14.0, -20.0)) / SOLE_TEXEL - 0.5;
    let lo = vec2<i32>(floor(q));
    if any(lo < vec2(0)) || any(lo >= vec2(SOLE_SIDE - 1)) {
        return vec2(0.0, 8.0);
    }
    let f = q - floor(q);
    // Two bytes to a texel: how hard it presses, and the way to the outline.
    let i = SOLES * 16u + foot * u32(SOLE_SIDE * SOLE_SIDE) * 2u + u32(lo.y * SOLE_SIDE + lo.x) * 2u;
    let row = u32(SOLE_SIDE) * 2u;
    let a = mix(vec2(byte(i), byte(i + 1u)), vec2(byte(i + 2u), byte(i + 3u)), f.x);
    let b = mix(vec2(byte(i + row), byte(i + row + 1u)), vec2(byte(i + row + 2u), byte(i + row + 3u)), f.x);
    let t = mix(a, b, f.y);
    return vec2(t.x, (0.5 - t.y) * 16.0);
}

// The ground under a print: sunk by a sole, with a low rim of what it pushed aside.
fn sunk(at: vec2<f32>, foot: u32, shaped: bool) -> vec2<f32> {
    let s = sole(at, foot, shaped);
    return vec2(-s.x + 0.35 * smoothstep(0.0, 0.8, s.y) * (1.0 - smoothstep(0.8, 3.2, s.y)), s.x);
}

// Your prints in bare ground: the slope of the ground there and how pressed it is.
// Tracks in the snow (SnowAccumulation.cpp `PersistentFootprints`): the same steps as below, pressed
// into what lies here. `marks[6].w`: how hard, 0 for none.
fn vegas_tracks(given: PbrInput) -> PbrInput {
    var p = given;
    let hard = globals.vegas.marks[6].w * vegas_snow_here;
    let world = p.world_position.xyz;
    let round = globals.vegas.marks[1];
    let from_all = world.xz - round.xz;
    if hard <= 0.01 || dot(from_all, from_all) > round.w * round.w * 4.0 {
        return p;
    }
    let soles = globals.vegas.marks[6];
    let wide = vegas_val(vv::SNOW_TRACK_SIZE) / 10.0;
    var slope = vec2(0.0);
    var pressed = 0.0;
    let count = u32(globals.vegas.marks[0].x);
    for (var i = 0u; i < count; i += 1u) {
        let at = globals.vegas.marks[SAND + 2u * i];
        let how = globals.vegas.marks[SAND + 2u * i + 1u];
        let d = world.xz - at.xz;
        let size = max(how.z, 0.5) * wide;
        if dot(d, d) > 900.0 * size * size || abs(world.y - at.y) > 24.0 {
            continue;
        }
        let ahead = vec2(cos(at.w), -sin(at.w));
        let left = vec2(ahead.y, -ahead.x);
        let here = vec2(dot(d, ahead), dot(d, left)) / size;
        let foot = u32(how.x);
        let shaped = how.w > 0.5 && soles[foot] > 0.5;
        let h = sunk(here, foot, shaped);
        let e = 0.6;
        let along = (sunk(here + vec2(e, 0.0), foot, shaped).x - h.x) / (e * size);
        let across = (sunk(here + vec2(0.0, e), foot, shaped).x - h.x) / (e * size);
        slope += (ahead * along + left * across) * (2.5 * wide * how.y);
        pressed = max(pressed, h.y * saturate(how.y));
    }
    p.N = normalize(p.N - vec3(slope.x, 0.0, slope.y) * hard);
    // Trodden snow is denser, and a little blue in its own shade.
    p.material.base_color = vec4(p.material.base_color.rgb * mix(vec3(1.0), vec3(0.74, 0.79, 0.86), pressed * hard), p.material.base_color.a);
    return p;
}

fn vegas_prints(given: PbrInput) -> PbrInput {
    var p = given;
    if globals.vegas.marks[6].z < 0.5 {
        return p;
    }
    let world = p.world_position.xyz;
    let round = globals.vegas.marks[1];
    let from_all = world.xz - round.xz;
    if dot(from_all, from_all) > round.w * round.w {
        return p;
    }
    let c = p.material.base_color.rgb;
    // Not on grass: what is greener than red.
    let bare = 1.0 - smoothstep(0.0, 0.05, c.g - c.r);
    if bare < 0.01 {
        return p;
    }
    let soles = globals.vegas.marks[6];
    var slope = vec2(0.0);
    var pressed = 0.0;
    let count = u32(globals.vegas.marks[0].x);
    for (var i = 0u; i < count; i += 1u) {
        let at = globals.vegas.marks[SAND + 2u * i];
        let how = globals.vegas.marks[SAND + 2u * i + 1u];
        let d = world.xz - at.xz;
        let size = max(how.z, 0.5);
        if dot(d, d) > 900.0 * size * size || abs(world.y - at.y) > 24.0 {
            continue;
        }
        let ahead = vec2(cos(at.w), -sin(at.w));
        // To the left of the way the foot points, seen from above (north is -z).
        let left = vec2(ahead.y, -ahead.x);
        let here = vec2(dot(d, ahead), dot(d, left)) / size;
        let foot = u32(how.x);
        let shaped = how.w > 0.5 && soles[foot] > 0.5;
        let h = sunk(here, foot, shaped);
        let e = 0.6;
        let deep = 0.75 * how.y;
        let along = (sunk(here + vec2(e, 0.0), foot, shaped).x - h.x) / (e * size) * deep;
        let across = (sunk(here + vec2(0.0, e), foot, shaped).x - h.x) / (e * size) * deep;
        slope += ahead * along + left * across;
        pressed = max(pressed, h.y * saturate(how.y));
    }
    if pressed > 0.001 || dot(slope, slope) > 1.0e-8 {
        p.N = normalize(p.N - vec3(slope.x, 0.0, slope.y) * bare);
        p.material.base_color = vec4(c * (1.0 - 0.10 * pressed * bare), p.material.base_color.a);
    }
    return p;
}

// A dark colour in one number (vegas_marks.rs `one`).
fn three(v: f32) -> vec3<f32> {
    let n = u32(v);
    return vec3(f32(n & 255u), f32((n >> 8u) & 255u), f32((n >> 16u) & 255u)) * (0.25 / 255.0);
}

// A pool's thickness at a place in its cells.
fn pool_at(pool: u32, cell: vec2<i32>) -> f32 {
    let c = clamp(cell, vec2(0), vec2(POOL_SIDE - 1));
    let t = byte(pool * 1024u + u32(c.y * POOL_SIDE + c.x));
    return t * t * POOL_THICK;
}

fn pool_smooth(pool: u32, q: vec2<f32>) -> f32 {
    let lo = floor(q - 0.5);
    let f = q - 0.5 - lo;
    let t = f * f * (3.0 - 2.0 * f);
    let c = vec2<i32>(lo);
    return mix(
        mix(pool_at(pool, c), pool_at(pool, c + vec2(1, 0)), t.x),
        mix(pool_at(pool, c + vec2(0, 1)), pool_at(pool, c + vec2(1, 1)), t.x),
        t.y,
    );
}

// One blast's spatter in its own plane (`at` 1 at its rim): x solid, y mist. A torn middle, rays
// of long drops and round ones flung wide. Theirs is a picture; this is drawn.
fn spatter(at: vec2<f32>, seed: f32) -> vec2<f32> {
    let r = length(at);
    if r > 1.05 {
        return vec2(0.0);
    }
    let a = atan2(at.y, at.x);
    let torn = wet_hash(vec2(floor(a * 3.5 + seed * 7.0), seed)) * 0.25
        + 0.16 * sin(a * 3.0 + seed * 11.0) + 0.10 * sin(a * 7.0 + seed * 23.0) + 0.06 * sin(a * 13.0 + seed * 5.0);
    var solid = 1.0 - smoothstep(0.20, 0.27, r - torn * 0.35);
    var mist = (1.0 - smoothstep(0.25, 0.9, r)) * 0.8;
    // Rays: a narrow cone each, thick at the middle and broken toward the end.
    let rays = 17.0;
    let k = floor(a / 6.2831853 * rays + 0.5);
    let kk = k - rays * floor(k / rays);
    let h = wet_hash(vec2(kk, seed * 3.7 + 1.0));
    let far = 0.35 + 0.62 * h;
    let side = abs(a / 6.2831853 * rays - k) * r;
    let bead = 0.5 + 0.5 * sin(r * (22.0 + 20.0 * h) + h * 40.0);
    if r < far {
        let wide = 0.16 * (1.0 - r / far) + 0.035 + 0.05 * bead * step(0.4, r);
        solid = max(solid, 1.0 - smoothstep(wide * 0.6, wide, side));
    }
    // Drops on their own, bigger near the middle.
    for (var layer = 0; layer < 2; layer += 1) {
        let scale = select(15.0, 8.0, layer == 0);
        let g = at * scale + seed * 13.0;
        let cell = floor(g);
        let x = wet_hash(cell + 3.1);
        let y = wet_hash(cell + 19.7);
        let z = wet_hash(cell + 47.3);
        let from_mid = length((cell + 0.5 - seed * 13.0) / scale);
        if z < 0.62 * (1.0 - from_mid * 0.75) {
            let d = length(g - cell - (0.3 + 0.4 * vec2(x, y)));
            let size = 0.08 + 0.22 * z;
            solid = max(solid, 1.0 - smoothstep(size * 0.75, size, d));
        }
    }
    return vec2(solid, mist);
}

// Blood on the still world: what pools (nvforever vegas_blood.rs lets it flow), what was blown on
// walls and runs down them, and what boots carry off.
fn vegas_bloodied(given: PbrInput) -> PbrInput {
    var p = given;
    let head = globals.vegas.marks[0];
    let world = p.world_position.xyz;
    let round = globals.vegas.marks[3];
    let from_all = world - round.xyz;
    if dot(from_all, from_all) > round.w * round.w {
        return p;
    }
    let rules = globals.vegas.marks[8];
    let range = distance(view.world_position, world);
    let seen = (1.0 - smoothstep(rules.w * 0.65, rules.w, range)) * rules.z;
    if seen <= 0.001 {
        return p;
    }
    let looks = globals.vegas.marks[9];
    let face = normalize(p.world_normal);
    let dry_time = max(looks.w, 15.0);
    var cover = 0.0;
    var film = 0.0;
    var age = 0.0;
    var colour = vec3(0.0);
    var weight = 0.0;
    var tilt = vec3(0.0);
    let breaks = noise4(world * 0.19);

    if face.y > 0.30 {
        let pools = u32(head.w);
        for (var i = 0u; i < pools; i += 1u) {
            let at = globals.vegas.marks[POOLS + 2u * i];
            let say = globals.vegas.marks[POOLS + 2u * i + 1u];
            let q = (world.xz - at.xz) / POOL_CELL + (breaks.xy - 0.5) * 0.55;
            if any(q <= vec2(1.0)) || any(q >= vec2(f32(POOL_SIDE) - 1.0)) {
                continue;
            }
            // Its ground is a plane: where it lies and how it leans.
            let off = abs(world.y - (at.y + dot(world.xz - at.xz - 0.5 * POOL_CELL * f32(POOL_SIDE), say.xy)));
            let level = 1.0 - smoothstep(6.0, 16.0, off);
            if level <= 0.0 {
                continue;
            }
            let h = pool_smooth(i, q) * level * smoothstep(0.30, 0.60, face.y) * mix(0.84, 1.16, breaks.z);
            let solid = smoothstep(0.0011, 0.0022, h);
            if solid > 0.0 {
                // The rim stands up: a drop's edge.
                let hx = pool_smooth(i, q + vec2(0.35, 0.0)) - pool_smooth(i, q - vec2(0.35, 0.0));
                let hz = pool_smooth(i, q + vec2(0.0, 0.35)) - pool_smooth(i, q - vec2(0.0, 0.35));
                let edge = solid * (1.0 - smoothstep(0.002, 0.012, h));
                tilt -= vec3(hx, 0.0, hz) * (edge * looks.y * 26.0);
                let old = at.w;
                colour += three(say.z) * solid;
                age += old * solid;
                weight += solid;
                film = max(film, solid * smoothstep(0.0012, 0.004, h));
                cover = max(cover, solid);
            }
        }
    }

    let splats = u32(head.z);
    for (var i = 0u; i < splats; i += 1u) {
        let source = globals.vegas.marks[SPLATS + 4u * i];
        let way = globals.vegas.marks[SPLATS + 4u * i + 1u];
        let say = globals.vegas.marks[SPLATS + 4u * i + 2u];
        let d = world - source.xyz;
        let reach = way.w + source.w + max(say.w, 0.0);
        if dot(d, d) > reach * reach {
            continue;
        }
        var s = vec2(0.0);
        var run = 0.0;
        if say.w < 0.0 {
            // Flung on the ground.
            if face.y <= 0.40 || abs(d.y) > 20.0 {
                continue;
            }
            let grown = mix(0.26, 1.0, 1.0 - pow(1.0 - saturate(say.x / 0.65), 3.0));
            let ahead = normalize(way.xz + vec2(1.0e-5, 0.0));
            let f = dot(d.xz, ahead);
            let across = dot(d.xz, vec2(-ahead.y, ahead.x));
            let size = max(source.w, 3.0) * grown * 1.25;
            s = spatter(vec2(f / select(0.88, max(way.w, 1.0), f > 0.0), across) / size, say.y) * smoothstep(0.40, 0.68, face.y) * (1.0 - smoothstep(10.0, 20.0, abs(d.y)));
        } else {
            // Blown on what stands in its way.
            let facing = dot(face, -way.xyz);
            let ceiling = face.y < -0.35;
            let takes = max(facing * (1.0 - smoothstep(0.55, 0.78, face.y)), select(0.0, -face.y, ceiling));
            if takes <= 0.12 {
                continue;
            }
            let aside = normalize(cross(select(vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), abs(way.y) < 0.92), way.xyz));
            let upward = cross(way.xyz, aside);
            s = blown(d, source.w, way, aside, upward, say.y);
            // It runs: narrow lanes under what is solid, each at its own pace.
            let upright = (1.0 - smoothstep(0.35, 0.78, abs(face.y))) * smoothstep(0.08, 0.35, facing);
            if upright > 0.05 && say.w > 1.0 {
                let right = normalize(vec2(-face.z, face.x) + vec2(1.0e-5, 0.0));
                let u = dot(world.xz, right) * 0.30 + say.y * 19.3;
                let lane = wet_hash(vec2(floor(u), floor(say.y * 7.1)));
                let long = min(say.w, say.x * 16.0 * mix(1.0, 0.32, saturate(say.x / 40.0))) * (0.35 + 0.95 * lane);
                if lane > 0.32 && long > 1.5 {
                    let over = max(blown(d + vec3(0.0, long * 0.35, 0.0), source.w, way, aside, upward, say.y).x,
                        max(blown(d + vec3(0.0, long * 0.72, 0.0), source.w, way, aside, upward, say.y).x, blown(d + vec3(0.0, long, 0.0), source.w, way, aside, upward, say.y).x));
                    let wide = mix(0.28, 0.14, lane);
                    let side = fract(u) - 0.5;
                    run = over * (1.0 - smoothstep(wide * 0.6, wide, abs(side))) * upright;
                    tilt += vec3(right.x, 0.0, right.y) * (side * run * 2.0);
                }
            }
            s = vec2(max(s.x, run), s.y) * smoothstep(0.08, 0.38, takes) * select(1.0, 0.78, ceiling);
        }
        s *= say.z;
        let solid = max(smoothstep(0.30, 0.55, s.x * mix(0.8, 1.1, breaks.x)), s.y * smoothstep(0.55, 0.75, breaks.w) * 0.35);
        if solid > 0.001 {
            colour += globals.vegas.marks[SPLATS + 4u * i + 3u].rgb * solid;
            age += saturate(say.x / dry_time) * solid;
            weight += solid;
            film = max(film, saturate(s.x) * 0.6);
            cover = max(cover, solid);
        }
    }

    let steps = u32(head.y);
    if steps > 0u && face.y > 0.52 {
        let soles = globals.vegas.marks[6];
        for (var i = 0u; i < steps; i += 1u) {
            let at = globals.vegas.marks[STEPS + 2u * i];
            let how = globals.vegas.marks[STEPS + 2u * i + 1u];
            let d = world.xz - at.xz;
            let size = max(abs(how.w), 0.5);
            if dot(d, d) > 900.0 * size * size || abs(world.y - at.y) > 15.0 {
                continue;
            }
            let ahead = vec2(cos(at.w), -sin(at.w));
            let left = vec2(ahead.y, -ahead.x);
            let here = vec2(dot(d, ahead), dot(d, left)) / size;
            // How wet the boot was, below 0 for a right foot.
            let foot = select(0u, 1u, how.x < 0.0);
            let boot = abs(how.x);
            // `size` below 0: someone else's boots, in the drawn shape.
            let s = sole(here, foot, how.w > 0.0 && soles[foot] > 0.5).x;
            let tread = mix(smoothstep(-0.35, 0.25, sin(here.x * 2.6)), 1.0, boot * 0.42);
            let solid = saturate(s * tread * smoothstep(0.15, 0.65, s) * boot * 1.6) * smoothstep(0.52, 0.78, face.y) * smoothstep(0.15, 0.45, breaks.y + boot * 0.5);
            if solid > 0.001 {
                colour += three(how.z) * solid;
                age += saturate(how.y / max(dry_time * 0.75, 10.0)) * solid;
                weight += solid;
                cover = max(cover, solid);
            }
        }
    }
    if weight <= 0.0 {
        return p;
    }
    cover = saturate(cover * seen);
    // The game's own blood's colour, laid on as a decal is: mixed as the screen shows colours.
    let blood = pow(max(colour / weight, vec3(0.0)), vec3(1.0 / 2.2));
    let ground = pow(max(p.material.base_color.rgb, vec3(0.0)), vec3(1.0 / 2.2));
    p.material.base_color = vec4(pow(mix(ground, blood, cover), vec3(2.2)), p.material.base_color.a);
    // Wet blood is a film: smooth where it stands, dull as it dries.
    let wet = film * cover * (1.0 - 0.75 * saturate(age / weight)) * saturate(looks.x);
    p.material.metallic *= 1.0 - cover;
    p.material.perceptual_roughness = mix(mix(p.material.perceptual_roughness, 0.6, cover * 0.7), mix(0.22, 0.12, saturate(looks.x - 1.0)), wet);
    p.material.reflectance = mix(p.material.reflectance, vec3(0.35), wet);
    p.N = normalize(mix(p.N, face, 0.6 * cover) + tilt * cover);
    return p;
}

// Where a blast's cone meets a wall.
fn blown(d: vec3<f32>, size: f32, way: vec4<f32>, aside: vec3<f32>, upward: vec3<f32>, seed: f32) -> vec2<f32> {
    let along = dot(d, way.xyz);
    if along < -12.0 || along > way.w {
        return vec2(0.0);
    }
    let across = d - way.xyz * along;
    let wide = max(size * (0.45 + 0.78 * saturate(along / max(way.w, 1.0))), 5.0) * 1.15;
    return spatter(vec2(dot(across, aside), dot(across, upward)) / wide, seed) * smoothstep(-12.0, 5.0, along) * (1.0 - smoothstep(way.w * 0.62, way.w, along));
}

// Blood on the gloves and the weapon in view.
struct Drop {
    cover: f32,
    slope: vec2<f32>,
}

fn hand_hash(p: vec2<f32>) -> f32 {
    var q = fract(p.xyx * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

// A drop and its run, as `HandBloodRunCell`: it slides down, stays about as wide, and gathers a
// bead at its foot.
fn hand_drop(p: vec2<f32>, i: f32, seed: f32, fill: f32, size: vec2<f32>, down: vec2<f32>, run: f32, pixel: f32, ragged: f32, much: f32) -> Drop {
    let across = vec2(-down.y, down.x);
    let cell = floor(p - down * i);
    let h0 = hand_hash(cell + seed);
    let h1 = hand_hash(cell + seed + 17.31);
    let h2 = hand_hash(cell + seed + 41.97);
    let h3 = hand_hash(cell + seed + 73.13);
    let h4 = hand_hash(cell + seed + 5.71);
    let h5 = hand_hash(cell + seed + 29.57);
    let shown = much * fill - h0;
    let r = mix(size.x, size.y, h1 * h1);
    let centre = cell + 0.5 + (vec2(h2, h3) - 0.5) * (1.0 - 2.0 * r);
    let d = p - centre;
    let a = atan2(d.y, d.x);
    let rr = r * (1.0 - ragged * (sin(a * 3.0 + h1 * 6.28) * 0.18 + sin(a * 7.0 + h2 * 6.28) * 0.08));
    var edge = rr - length(d);
    var slope = d / max(rr, 1.0e-3);
    let long = run * select(0.0, mix(0.2, 1.6, h5 * h5), h4 > 0.45) * (0.6 + r * 2.0);
    if long > 0.02 {
        let start = centre + down * r * 0.3 + across * (h3 - 0.5) * r * 0.5;
        let ds = p - start;
        let along = dot(ds, down);
        let s = clamp(along, 0.0, long);
        let wide = r * mix(0.7, 0.5, s / long) * (0.85 + 0.3 * h2);
        let lateral = dot(ds, across) - sin(s * 2.1 + h1 * 6.28) * 0.015 * (0.5 + h5);
        let streak = wide - length(vec2(along - s, lateral));
        let bead_r = r * mix(0.6, 0.85, h4);
        let to_bead = p - (start + down * long + across * (sin(long * 2.1 + h1 * 6.28) * 0.015 * (0.5 + h5)));
        let bead = bead_r - length(to_bead);
        let k = r * 0.35;
        let a1 = saturate((k - abs(streak - bead)) / k);
        let body = max(streak, bead) + a1 * a1 * k * 0.25;
        let a2 = saturate((k - abs(edge - body)) / k);
        let joined = max(edge, body) + a2 * a2 * k * 0.25;
        if joined > edge {
            slope = select(across * (lateral / max(wide, 1.0e-3)) * 0.8 + down * saturate((along - s) / max(wide, 1.0e-3)) * 0.5, to_bead / max(bead_r, 1.0e-3), bead > streak);
            edge = joined;
        }
    }
    let c = select(0.0, saturate(edge / max(pixel, 0.002) + 0.5) * saturate(shown * 8.0), shown > 0.0);
    return Drop(c, clamp(slope, vec2(-1.0), vec2(1.0)));
}

// `units`: game units to one of texture coordinates; `pixel`: texture coordinates to a pixel;
// `along_u`, `along_v`: the surface's directions along them; `down_uv`: the way down in them.
fn vegas_hands(given: PbrInput, uv: vec2<f32>, units: f32, pixel_uv: f32, along_u: vec3<f32>, along_v: vec3<f32>) -> PbrInput {
    var p = given;
    let how = globals.vegas.marks[4];
    let look = globals.vegas.marks[5];
    let tiles = exp2(round(log2(max(units, 1.0e-3) / max(how.z, 0.05))));
    let q = uv * tiles;
    let pixel = pixel_uv * 0.5 * tiles;
    let fall = -vec2(along_u.y, along_v.y);
    let steep_raw = length(fall);
    let down = select(vec2(0.0, 1.0), fall / max(steep_raw, 1.0e-6), steep_raw > 1.0e-3);
    let run = look.w * saturate(steep_raw * 1.4);
    let seed = how.w;
    // Mist: fine round spots.
    var mist = 0.0;
    {
        let g = q * 3.1 + 0.37;
        let cell = floor(g);
        let h1 = hand_hash(cell + seed + 17.31);
        let r = mix(0.04, 0.11, h1 * h1);
        let centre = 0.5 + (vec2(hand_hash(cell + seed + 41.97), hand_hash(cell + seed + 73.13)) - 0.5) * (1.0 - 2.6 * r);
        let shown = how.x * 0.75 - hand_hash(cell + seed);
        if shown > 0.0 {
            mist = saturate((r - length(g - cell - centre)) / max(pixel * 3.1, 0.002) + 0.5) * saturate(shown * 8.0);
        }
    }
    var best = Drop(0.0, vec2(0.0));
    for (var j = 0; j < 6; j += 1) {
        let big = j >= 3;
        let one = hand_drop(
            select(q, q * 0.4 + 0.71, big), f32(j % 3), seed + select(5.0, 9.0, big), select(0.55, 0.22 * how.x, big),
            select(vec2(0.07, 0.2), vec2(0.16, 0.3), big), down, select(run, run * 0.8, big), select(pixel, pixel * 0.4, big), select(0.3, 1.0, big), how.x,
        );
        if one.cover > best.cover {
            best = one;
        }
    }
    let cover = saturate(max(mist * 0.9, best.cover));
    if cover <= 0.0 {
        return p;
    }
    let wet = cover * how.y;
    let blood = look.rgb * mix(vec3(0.55, 0.5, 0.5), vec3(1.0), how.y);
    let under = pow(max(p.material.base_color.rgb, vec3(0.0)), vec3(1.0 / 2.2));
    p.material.base_color = vec4(pow(mix(under, blood, cover), vec3(2.2)), p.material.base_color.a);
    p.material.metallic *= 1.0 - cover;
    p.material.reflectance = mix(p.material.reflectance, vec3(0.5), cover);
    p.material.perceptual_roughness = mix(mix(p.material.perceptual_roughness, 0.55, cover), 0.08, wet);
    let slope = best.slope * (best.cover * (0.5 + 0.9 * how.y));
    p.N = normalize(p.N + along_u * slope.x + along_v * slope.y);
    return p;
}

// Leaves and blades glow when the sun is behind them (`[Shaders.Foliage.Main]`): light that comes
// through, gathered round the sun, gone as it sets.
fn vegas_leaf_glow(at: vec4<f32>, n: vec3<f32>, v: vec3<f32>, colour: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let much = vegas_val(vv::LEAF_GLOW);
    if much <= 0.0 || lights.n_directional_lights == 0u {
        return vec3(0.0);
    }
    let l = lights.directional_lights[0].direction_to_light;
    let gate = saturate(l.y * vegas_val(vv::LEAF_LOW));
    let toward = pow(saturate(-dot(v, l)), vegas_val(vv::LEAF_GATHER));
    if gate * toward <= 0.001 {
        return vec3(0.0);
    }
    var seen = 1.0;
    if (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
        let view_z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), at);
        seen = fetch_directional_shadow(0u, at + vec4(l * 6.0, 0.0), select(n, -n, dot(n, l) < 0.0), view_z, pixel);
    }
    return colour * lights.directional_lights[0].color.rgb * (much * gate * toward * seen * view.exposure / 3.14159265);
}

// The sun's highlight and the sky's reflection on every surface outdoors (Specular.hlsl), over what
// the surface's own material gives. `marks[13]` and `[14]`: the sky low down and overhead, in the
// picture's own linear light.
fn vegas_sheen(at: vec4<f32>, n: vec3<f32>, v: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
    let range = distance(view.world_position, at.xyz);
    let fade = 1.0 - smoothstep(0.7, 1.0, range / vegas_val(vv::SHEEN_FAR));
    if fade <= 0.0 {
        return vec3(0.0);
    }
    let bent = dpdx(n);
    let bend = dpdy(n);
    let rough = vegas_val(vv::SHEEN_ROUGH);
    // Where the shape turns within a pixel the highlight is as wide as the turn.
    let calm = min(0.5 * (dot(bent, bent) + dot(bend, bend)), 0.18) * vegas_val(vv::SHEEN_CALM);
    let a2 = clamp(rough * rough * rough * rough + calm, 1e-4, 1.0);
    let f0 = vegas_val(vv::SHEEN_BASE);
    let cos_v = max(dot(n, v), 0.02);
    var out = vec3(0.0);
    if lights.n_directional_lights > 0u {
        let l = lights.directional_lights[0].direction_to_light;
        let cos_l = dot(n, l);
        if cos_l > 0.0 {
            let h = normalize(l + v);
            let cos_h = saturate(dot(n, h));
            let d = cos_h * cos_h * (a2 - 1.0) + 1.0;
            let vis = 0.5 / max(cos_l * sqrt(cos_v * cos_v * (1.0 - a2) + a2) + cos_v * sqrt(cos_l * cos_l * (1.0 - a2) + a2), 1e-4);
            let fresnel = f0 + (1.0 - f0) * pow(1.0 - saturate(dot(h, v)), 5.0);
            var seen = 1.0;
            if (lights.directional_lights[0].flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) != 0u {
                let view_z = dot(vec4(view.view_from_world[0].z, view.view_from_world[1].z, view.view_from_world[2].z, view.view_from_world[3].z), at);
                seen = fetch_directional_shadow(0u, at, n, view_z, pixel);
            }
            out = lights.directional_lights[0].color.rgb * (view.exposure * a2 / (3.14159265 * d * d) * vis * fresnel * cos_l * seen * vegas_val(vv::SHEEN_SUN) * globals.vegas.air.z);
        }
    }
    // The sky by the split sum (Karis' fit).
    let r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
    let a004 = min(r.x * r.x, exp2(-9.28 * cos_v)) * r.x + r.y;
    let share = f0 * (-1.04 * a004 + r.z) + 1.04 * a004 + r.w;
    let toward = reflect(-v, n).y;
    let sky = mix(globals.vegas.marks[13].rgb, globals.vegas.marks[14].rgb, saturate(toward)) * smoothstep(-0.25, 0.15, toward);
    return (out + sky * (max(share, 0.0) * vegas_val(vv::SHEEN_SKY))) * fade;
}

// Weather on the arms and the gun (GearWeather.hlsl): `q` a place on the surface in game units,
// `bare` how much of the dry layers bare skin takes. marks[450]: how wet, frosted, dusty and
// muddy; marks[451]: a clock, snow and sand blowing now.
fn gear_hash3(at: vec3<f32>) -> vec3<f32> {
    var p = fract(at * vec3(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yxx) * p.zyx);
}

fn gear_noise(at: vec3<f32>) -> f32 {
    return noise4(at).x;
}

// Round spots in cells: how far to a spot's side (xy) and how much of one is here (z). `x` of the
// chance picks the cells that hold one, `y` the least and the most of its size.
fn gear_spots(p: vec3<f32>, threshold: f32, size: vec2<f32>, warp: f32) -> vec3<f32> {
    let cell = floor(p);
    let h = gear_hash3(cell);
    let delta = p - cell - (0.22 + 0.56 * h);
    let r = mix(size.x, size.y, h.y) * (0.72 + 0.56 * warp) * step(threshold, h.x);
    let mask = 1.0 - smoothstep(max(r - max(r * 0.28, 0.012), 0.0), max(r, 1.0e-4), length(delta));
    return vec3(delta.xy / max(r, 0.01) * mask, mask * step(threshold, h.x));
}

fn gear_flakes(p: vec3<f32>, t: f32, speed: f32, supply: f32, breakup: f32) -> vec3<f32> {
    let cell = floor(p);
    let h = gear_hash3(cell);
    let life = 1.0 - fract(h.z + t * speed);
    let alive = saturate(life * (0.45 + 0.55 * h.x) - mix(0.97, 0.34, supply));
    let r = (0.09 + 0.08 * h.y) * (0.78 + 0.44 * breakup) * saturate(alive * 2.4);
    let delta = p - cell - (0.22 + 0.56 * h);
    let mask = (1.0 - smoothstep(max(r - max(r * 0.32, 0.012), 0.0), max(r, 1.0e-4), length(delta))) * step(0.01, alive);
    return vec3(delta.xy / max(r, 0.01) * mask, mask);
}

fn vegas_gear(given: PbrInput, q: vec2<f32>, bare: f32) -> PbrInput {
    var p = given;
    let level = globals.vegas.marks[450];
    let now = globals.vegas.marks[451];
    let at = vec3(q, 0.37);
    let scaled = at / max(vegas_val(vv::GEAR_SIZE), 0.1);
    let field = vec3(gear_noise(scaled * 1.15), gear_noise(scaled * 4.7 + 17.3), gear_noise(scaled * 15.5 + 41.7));
    let flat_n = normalize(p.world_normal);
    var n = p.N;
    let up = saturate(n.y * 1.25 + 0.15);
    let crevice = saturate((1.0 - dot(n, flat_n)) * 6.0);
    let edge = 1.0 - saturate(dot(flat_n, p.V));
    let side = normalize(cross(select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(flat_n.y) > 0.9), flat_n));
    let across = cross(flat_n, side);
    var a = p.material.base_color.rgb;
    var rough = p.material.perceptual_roughness;
    var metal = p.material.metallic;
    if level.w > 0.001 {
        let m = vec3(at.x * 0.8 - at.y * 0.6, at.x * 0.6 + at.y * 0.8, at.z);
        let zone = saturate(max(saturate(0.42 - 0.62 * n.y), crevice * 0.85));
        let smear = smoothstep(0.18, 0.42, level.w * 0.9 * zone + (field.x * 0.55 + field.y * 0.45 - 0.56) + (field.z - 0.5) * 0.22);
        let s0 = gear_spots(m * 1.9, mix(0.96, 0.54, level.w), vec2(0.1, 0.24), field.z);
        let s1 = gear_spots(m * 4.4 + 13.7, mix(0.95, 0.42, level.w), vec2(0.1, 0.24), field.y);
        let allow = saturate(0.55 - 0.25 * n.y);
        let splat = saturate(max(s0.z, s1.z * 0.9) * allow);
        let mud = bare * saturate(max(smear, splat));
        a = mix(a, mix(vec3(0.038, 0.026, 0.016), vec3(0.075, 0.052, 0.032), field.z), mud * 0.92);
        rough = mix(rough, mix(0.84, 0.44, saturate(splat * 1.2)), mud);
        metal *= 1.0 - mud * 0.94;
        n = normalize(mix(n, flat_n, mud * 0.5) + (side * (s0.x + s1.x * 0.8) + across * (s0.y + s1.y * 0.8)) * (0.32 * allow));
    }
    if level.z > 0.001 || now.z > 0.001 {
        let much = max(level.z, now.z * 0.45);
        let carrier = smoothstep(0.36, 0.68, field.x * 0.62 + field.y * 0.38 + (field.z - 0.5) * 0.22 + crevice * 0.28 - 0.06);
        let seat = max(up * 0.85, crevice * 1.15);
        let dust = much * (0.25 + 0.85 * seat) + (field.x * 0.4 + field.y * 0.38 + field.z * 0.35 - 0.58) * 1.05 - 0.3;
        let sand = bare * saturate(smoothstep(0.05, 0.45, dust) * mix(0.55, 1.0, field.z) * carrier);
        a = mix(a, mix(vec3(0.32, 0.24, 0.16), vec3(0.46, 0.37, 0.25), field.z), sand * 0.6);
        rough = mix(rough, 0.9, sand * 0.78);
        metal *= 1.0 - sand * 0.68;
        n = normalize(mix(n, flat_n, sand * 0.45));
        let act = saturate(much * 1.35);
        let g0 = gear_spots(at * 12.0, mix(0.95, 0.42, act), vec2(0.11, 0.2), 0.5);
        let g1 = gear_spots(at * 26.0 + 7.1, mix(0.92, 0.3, act), vec2(0.11, 0.2), 0.5);
        let h = gear_hash3(floor(at * 52.0 + field.yzx * 1.3));
        let micro = step(mix(0.96, 0.62, act), h.x);
        let lies = saturate(0.28 + 0.72 * max(up, crevice)) * mix(0.18, 1.0, carrier) * bare;
        let grains = saturate(max(max(g0.z, g1.z * 0.85), micro * 0.75) * lies);
        let glint = saturate(step(0.92, h.y) * micro * lies);
        a = mix(a, saturate(vec3(0.45, 0.35, 0.23) + (h.z - 0.5) * 0.14 * micro), grains * 0.92);
        metal *= 1.0 - grains * 0.92;
        rough = mix(rough, mix(0.92, 0.18, glint), grains);
        n = normalize(n + side * (g0.x * 0.24 + g1.x * 0.2 + (h.y - 0.5) * 0.28 * micro) * lies);
    }
    if level.y > 0.001 || now.y > 0.001 {
        let ice0 = gear_noise(at * 14.0);
        let ice1 = gear_noise(at * 30.0 + vec3(ice0, field.y, field.z) * 1.4 + 9.2);
        let vein = 1.0 - abs(ice0 * 2.0 - 1.0);
        let lean = 0.25 + 0.3 * edge + 0.3 * metal + 0.25 * crevice + 0.15 * up;
        let warp = (field.y - 0.5) * 0.3 + (ice0 - 0.5) * 0.22 + (ice1 - 0.5) * 0.14;
        let core = field.x + warp - mix(0.86, 0.46, saturate(level.y * (0.45 + 0.65 * lean)));
        let glaze = bare * smoothstep(0.0, 0.12, level.y) * smoothstep(0.01, 0.15, core);
        let rim = smoothstep(0.0, 0.045, core) * (1.0 - smoothstep(0.045, 0.13, core));
        let cloud = saturate(rim * 0.75 + vein * vein * vein * 0.45 + ice1 * 0.2);
        n = normalize(n + (side * (ice0 - 0.5) + across * (ice1 - 0.5)) * (0.42 * glaze));
        let glance = pow(1.0 - saturate(dot(n, p.V)), 3.6);
        a = mix(a, mix(vec3(0.62, 0.76, 0.88), vec3(0.86, 0.93, 0.98), saturate(cloud * 0.5 + glance)), glaze * saturate(mix(0.05, 0.34, cloud) + glance * 0.38));
        rough = mix(rough, mix(0.06, 0.24, cloud), glaze);
        metal *= 1.0 - glaze * mix(0.45, 0.85, saturate(cloud + glance));
        let rime = bare * saturate(level.y * 1.25) * smoothstep(0.18, 0.68, crevice) * smoothstep(0.42, 0.74, ice0 * 0.55 + field.z * 0.45);
        a = mix(a, vec3(0.82, 0.88, 0.94), rime * 0.62);
        rough = mix(rough, 0.62, rime * 0.85);
        metal *= 1.0 - rime * 0.85;
        let spark = step(0.955, gear_hash3(floor(at * 42.0)).x) * saturate(glaze + rime);
        a = mix(a, vec3(0.94, 0.97, 1.0), spark * 0.75);
        rough = mix(rough, 0.08, spark);
        let supply = saturate(max(now.y, level.y * 0.65));
        if supply > 0.01 {
            let falls = saturate(n.y * 1.35 + 0.35) * bare;
            let f0 = gear_flakes(at * 3.2, now.x, 0.085, supply, field.z);
            let f1 = gear_flakes(at * 5.8 + 19.3, now.x, 0.12, supply, field.y);
            let f = (f0 + f1 * 0.85) * falls;
            let flakes = saturate(f.z);
            a = mix(a, vec3(0.86, 0.9, 0.95), flakes * 0.88);
            metal *= 1.0 - flakes;
            rough = mix(rough, mix(0.32, 0.18, saturate((0.15 - now.y) / 0.15) * saturate(level.y * 4.0)), flakes);
            n = normalize(n + (side * f.x + across * f.y) * 0.28);
        }
    }
    let wet = saturate(level.x * (0.45 + 0.75 * field.x) * saturate(0.35 + 0.85 * field.y + 0.35 * (field.z - 0.5)));
    a *= mix(1.0, mix(0.55, 0.95, metal), wet * bare);
    rough = mix(rough, 0.07, wet * 0.85 * bare);
    p.material.base_color = vec4(a, p.material.base_color.a);
    p.material.perceptual_roughness = clamp(rough, 0.03, 1.0);
    p.material.metallic = saturate(metal);
    p.N = normalize(mix(n, flat_n, wet * 0.35));
    return p;
}
