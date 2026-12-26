// The shadows Vegas Shaders traces (vegas_ray_shade.wesl), as the engine's light loops read them
// (engine/vendor/README.md, bevy_pbr "Light loop hooks"; NVF_RT_VEGAS, vegas_ray_shade.rs): a
// lamp's in the place of its shadow map, the sun's in the place of its cascades. Where the pass has
// no answer (another surface, further than it goes) the maps stand.

struct RayShadows {
    // How large the traced picture is, how many of the screen's pixels one of its is wide, and how
    // deep a gap (a share of the distance) still counts as the same surface for the sun.
    size: vec4<f32>,
    // The sun: x 1 traced, y how far, z over how much of it the cascades take over, w how dark (0:
    // in place of the cascades; else beside them).
    sun: vec4<f32>,
    // The way to it; w that gap for the lamps.
    way: vec4<f32>,
}

@group(0) @binding(59) var<uniform> shadows: RayShadows;
// Four lamps a pixel, each its number in the engine's list and one, and as a fraction how much of
// it is seen; the last of them `REST`: all the others together.
@group(0) @binding(60) var lamps_seen: texture_2d<f32>;
// x how far the surface is, y how much of the sun is seen (below 0: not known).
@group(0) @binding(61) var sun_seen: texture_2d<f32>;

const REST: f32 = 60000.0;

struct RayShade {
    lamps: vec4<f32>,
    sun: f32,
}

fn ray_shade(frag: vec2<f32>, dist: f32) -> RayShade {
    var out = RayShade(vec4(0.0), -1.0);
    let size = vec2<i32>(shadows.size.xy);
    if size.x <= 0 {
        return out;
    }
    let at = frag / shadows.size.z - 0.5;
    let base = vec2<i32>(floor(at + 0.001));
    let part = at - vec2<f32>(base);
    let near = max(shadows.size.w * dist, 2.0);
    let near_lamps = max(shadows.way.w * dist, 2.0);
    var best = 0.0;
    var sun = 0.0;
    var weight = 0.0;
    // (Pixel for pixel, one answers; at half size the four round it, the nearest for the lamps.)
    let n = select(2, 1, shadows.size.z < 1.5);
    for (var y = 0; y < n; y += 1) {
        for (var x = 0; x < n; x += 1) {
            let px = clamp(base + vec2(x, y), vec2(0), size - 1);
            let s = textureLoad(sun_seen, px, 0).xy;
            let gap = abs(s.x - dist);
            if s.x <= 0.0 || gap > max(near, near_lamps) {
                continue;
            }
            let w = mix(1.0 - part.x, part.x, f32(x)) * mix(1.0 - part.y, part.y, f32(y)) + 1.0e-3;
            if w > best && gap <= near_lamps {
                best = w;
                out.lamps = textureLoad(lamps_seen, px, 0);
            }
            if s.y >= 0.0 && gap <= near {
                sun += s.y * w;
                weight += w;
            }
        }
    }
    if weight > 0.0 {
        out.sun = sun / weight;
    }
    return out;
}

// A lamp's shadow: `was` by its map (or 1).
fn ray_lamp(shade: RayShade, light: u32, was: f32) -> f32 {
    for (var k = 0; k < 4; k += 1) {
        if u32(shade.lamps[k]) == light + 1u {
            return min(fract(shade.lamps[k]) * 1.001, 1.0);
        }
    }
    if shade.lamps.w >= REST {
        return min(was, min(fract(shade.lamps.w) * 1.01, 1.0));
    }
    return was;
}

// The sun's shadow, `was` by its cascades; any other light's as it was.
fn ray_sun(shade: RayShade, light: vec3<f32>, dist: f32, was: f32) -> f32 {
    if shadows.sun.x < 0.5 || shade.sun < 0.0 || dot(light, shadows.way.xyz) < 0.99999 {
        return was;
    }
    let far = smoothstep(shadows.sun.y - shadows.sun.z, shadows.sun.y, dist);
    if shadows.sun.w > 0.0 {
        return min(was, mix(mix(1.0, shade.sun, shadows.sun.w), 1.0, far));
    }
    return mix(shade.sun, was, far);
}
