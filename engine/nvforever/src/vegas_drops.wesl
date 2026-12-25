// Vegas Shaders' rain and snow as single drops and flakes in the world (UNOFFICIAL port of
// GpuParticlesSim.comp and GpuParticles.vert/.frag; vegas_drops.rs, docs/design/vegas-
// shaders.md). Every drop's place follows from its number and the time alone: it falls through a
// box round the eye and starts again at the top, and where it meets the highest thing under it
// (`globals.vegas.cover`, vegas_weather.rs) it is gone: a splash for a moment, or a flake lying.

import bevy_pbr::render::mesh_view_bindings::{view, globals};

struct Drops {
    // Their light; w how many of them fall (0 to 1).
    colour: vec4<f32>,
    // x, z: the wind; y: 1 for snow; w: how many there are.
    fall: vec4<f32>,
    look: vec4<f32>,
    how: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> drops: Drops;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    // x: how much it shows; y: 0 a streak, 1 a flake, 2 a ring.
    @location(1) look: vec2<f32>,
}

fn hash(n: f32) -> vec4<f32> {
    var p = fract(vec4(n) * vec4(0.1031, 0.1030, 0.0973, 0.1099));
    p += dot(p, p.wzxy + 33.33);
    return fract((p.xxyz + p.yzzw) * p.zywx);
}

// The highest thing at a place, a long way down where nothing is known.
fn landing(at: vec2<f32>) -> f32 {
    let cell = vec2<i32>(floor(at / 48.0));
    let from_corner = cell - vec2<i32>(globals.vegas.cover_at.xy);
    if globals.vegas.cover_at.w < 0.5 || any(from_corner < vec2(0)) || any(from_corner > vec2(47)) {
        return -1.0e9;
    }
    let c = ((cell % 48) + 48) % 48;
    let i = u32(c.x + 48 * c.y);
    let pair = unpack2x16unorm(globals.vegas.cover[i / 8u][(i / 2u) % 4u]);
    return select(pair.x, pair.y, (i & 1u) != 0u) * 8192.0 - 4096.0 + globals.vegas.cover_at.z;
}

// `drops.look`: how far from the eye they are, their size, how solid they are, whether they splash;
// `drops.how`: their pace, how far gusts carry them.
@vertex
fn vertex(@location(0) corner: vec3<f32>) -> Out {
    var out: Out;
    out.position = vec4(2.0, 2.0, 2.0, 1.0);
    out.at = corner.xy;
    let r = hash(corner.z + 1.0);
    let r2 = hash(corner.z * 1.37 + 7.0);
    if r2.w > drops.colour.w {
        return out;
    }
    let snow = drops.fall.y > 0.5;
    let radius = drops.look.x;
    let box = vec3(2.0 * radius, 1.5 * radius, 2.0 * radius);
    let pace = select(650.0, 70.0, snow) * drops.how.x * (0.8 + 0.4 * r2.x);
    let way = vec3(drops.fall.x, -pace, drops.fall.z);
    let eye = view.world_position.xyz;
    let t = globals.time;
    var p = r.xyz * box + way * t;
    if snow {
        p += vec3(sin(t * (0.6 + r2.y) + r.x * 40.0), 0.0, cos(t * (0.5 + r2.z) + r.z * 40.0)) * 14.0;
        if drops.how.y > 0.0 {
            p += vec3(drops.fall.x, 0.0, drops.fall.z) * (0.4 * drops.how.y * (sin(t * 0.8 + p.x * 0.004) + 0.5 * sin(t * 2.1 + p.z * 0.01)));
        }
    }
    // Into the box round the eye.
    let low = eye - vec3(radius, 0.75 * radius, radius);
    p = low + fract((p - low) / box) * box;
    let far = distance(p, eye);
    let fade = (1.0 - smoothstep(radius * 0.7, radius, far)) * smoothstep(20.0, 60.0, far);
    let ground = landing(p.xz);
    let size = drops.look.y;
    // The smallest width that still shows: thinner, it fades instead.
    let pixel = 2.0 * far / (view.clip_from_view[1][1] * view.viewport.w);
    var where_to = p;
    var shows = fade * drops.look.z;
    var kind = 0.0;
    if p.y < ground {
        // Landed: a ring that spreads, or a flake that lies a while.
        let since = (ground - p.y) / pace;
        let lasts = select(0.4, 4.0, snow);
        if drops.look.w < 0.5 || since > lasts || ground > eye.y + 0.75 * radius {
            return out;
        }
        let share = since / lasts;
        let wide = select(size * (1.5 + 6.0 * share), size * 1.2, snow);
        where_to = vec3(p.x + way.x / pace * (p.y - ground), ground + 1.5, p.z + way.z / pace * (p.y - ground)) + vec3(corner.x, 0.0, corner.y) * wide;
        shows *= 1.0 - share;
        kind = select(2.0, 1.0, snow);
    } else if snow {
        let wide = max(size * (0.8 + 0.8 * r2.y), pixel);
        shows *= saturate(size * 1.6 / wide);
        where_to = p + (view.world_from_view[0].xyz * corner.x + view.world_from_view[1].xyz * corner.y) * wide;
        kind = 1.0;
    } else {
        let along = normalize(way);
        let side = normalize(cross(along, p - eye));
        let wide = max(size * 0.35, pixel * 0.75);
        shows *= saturate(size * 0.35 / wide) * 0.6;
        where_to = p + side * (corner.x * wide) + along * (corner.y * pace * 0.022);
    }
    out.position = view.clip_from_world * vec4(where_to, 1.0);
    out.look = vec2(shows, kind);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let r = length(in.at);
    var a = (1.0 - abs(in.at.x)) * (1.0 - in.at.y * in.at.y);
    if in.look.y > 1.5 {
        a = smoothstep(0.55, 0.8, r) * (1.0 - smoothstep(0.8, 1.0, r)) * 0.6;
    } else if in.look.y > 0.5 {
        a = 1.0 - smoothstep(0.3, 1.0, r);
    }
    return vec4(drops.colour.rgb, a * in.look.x);
}
