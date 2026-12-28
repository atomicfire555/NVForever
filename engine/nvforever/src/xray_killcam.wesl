// The picture of a wound (xray_killcam.rs): bones and organs in their body, the way a round took
// through them, and the body round them as a dim shell. Drawn by a camera of its own into a
// picture laid over the view; the picture's alpha is the round window it is seen through.

import bevy_pbr::{
    render::mesh_view_bindings::view,
    render::forward_io::VertexOutput,
};

struct XRay {
    // The window's middle (world) and radius.
    window: vec4<f32>,
    // x: what is drawn: 0 the body's far side, 1 its near side's rim, 2 bones and organs, 3
    // things that lie about whole (the round, splinters, blood); y: how much of the picture
    // shows; z: how many wounds there are.
    how: vec4<f32>,
    // Each wound: where it starts and its radius.
    start: array<vec4<f32>, 4>,
    // Which way it runs, and how far along it is open by now.
    way: array<vec4<f32>, 4>,
    // A cut's wide direction and how many times wider it is there; w 1 for a round hole.
    side: array<vec4<f32>, 4>,
    // How deep it goes at most; y: how far round it bone cracks, in radii; z: 1 when it only
    // breaks and does not pierce.
    more: array<vec4<f32>, 4>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> xray: XRay;

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3(1.0, 0.0, 0.0)), w.x), mix(hash(i + vec3(0.0, 1.0, 0.0)), hash(i + vec3(1.0, 1.0, 0.0)), w.x), w.y);
    let b = mix(mix(hash(i + vec3(0.0, 0.0, 1.0)), hash(i + vec3(1.0, 0.0, 1.0)), w.x), mix(hash(i + vec3(0.0, 1.0, 1.0)), hash(i + vec3(1.0, 1.0, 1.0)), w.x), w.y);
    return mix(a, b, w.z);
}

// How far `p` is from the edges of cells about one unit wide: 0 on an edge.
fn cracks(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    var near = 9.0;
    var next = 9.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            for (var z = -1; z <= 1; z++) {
                let c = vec3(f32(x), f32(y), f32(z));
                let h = i + c;
                let o = c + vec3(hash(h), hash(h + 17.3), hash(h + 41.7)) - f;
                let d = dot(o, o);
                if d < near {
                    next = near;
                    near = d;
                } else if d < next {
                    next = d;
                }
            }
        }
    }
    return sqrt(next) - sqrt(near);
}

// The window at a point: by how near the line of sight to it passes the window's middle, so that
// all that is seen through one spot of the picture has the same edge.
fn seen(p: vec3<f32>) -> f32 {
    let eye = view.world_position.xyz;
    let sight = normalize(p - eye);
    let m = xray.window.xyz - eye;
    let d = length(m - sight * dot(m, sight));
    return (1.0 - smoothstep(xray.window.w * 0.72, xray.window.w, d)) * xray.how.y;
}

struct Drawn {
    @location(0) colour: vec4<f32>,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> Drawn {
    // The body's far side lies behind every bone, also a near arm's before the chest.
    let far = xray.how.x < 0.5;
    return Drawn(shade(in, front), in.position.z * select(1.0, 0.2, far));
}

fn shade(in: VertexOutput, front: bool) -> vec4<f32> {
    let p = in.world_position.xyz;
    let mask = seen(p);
    if mask <= 0.004 {
        discard;
    }
    let to_eye = normalize(view.world_position.xyz - p);
    var n = normalize(in.world_normal);
    if dot(n, to_eye) < 0.0 {
        n = -n;
    }
    let facing = clamp(dot(n, to_eye), 0.0, 1.0);
    let what = u32(xray.how.x + 0.5);
    if what == 0u {
        let deep = mix(vec3(0.004, 0.012, 0.028), vec3(0.012, 0.045, 0.095), pow(1.0 - facing, 1.5));
        return vec4(deep, mask);
    }
    if what == 1u {
        // Added to what is behind it.
        return vec4(vec3(0.16, 0.42, 0.62) * pow(1.0 - facing, 3.5) * mask, 0.0);
    }
    var colour = vec3(0.8, 0.78, 0.7);
    var bone = false;
    var at = p;
    @if(VERTEX_COLORS) {
        colour = in.color.rgb;
        bone = in.color.a > 0.75;
    }
    // Its place on its own bone, so that what is drawn on it stays on it.
    @if(VERTEX_UVS_A && VERTEX_UVS_B) {
        at = vec3(in.uv, in.uv_b.x);
    }
    let light = 0.24 + 0.62 * facing + 0.2 * clamp(n.y, 0.0, 1.0);
    let glow = pow(1.0 - facing, 3.0);
    if what == 3u {
        return vec4(colour * light + vec3(0.12) * pow(facing, 40.0), mask);
    }
    var wet = 0.0;
    var dark = 0.0;
    let rough = noise(at * 1.9) * 0.6 + noise(at * 4.7) * 0.4;
    let count = u32(xray.how.z + 0.5);
    for (var i = 0u; i < min(count, 4u); i++) {
        let r = xray.start[i].w;
        let way = xray.way[i].xyz;
        let q = p - xray.start[i].xyz;
        let along = dot(q, way);
        let open = min(xray.way[i].w, xray.more[i].x);
        if along > open || along < -6.0 {
            continue;
        }
        var across = q - way * along;
        let wide = xray.side[i];
        if wide.w > 1.0 {
            across -= wide.xyz * dot(across, wide.xyz) * (1.0 - 1.0 / wide.w);
        }
        // The hole's ragged edge, wider in soft tissue the deeper it is.
        let grown = select(1.0 + 0.5 * smoothstep(0.0, 12.0, along), 1.0, bone);
        let d = length(across) / (r * grown);
        let edge = 0.62 + 0.76 * rough;
        // Just opened: the bone nearest the front still stands.
        let lately = smoothstep(0.0, 3.0, open - along);
        if xray.more[i].z < 0.5 && d < edge * lately {
            discard;
        }
        if bone {
            let reach = xray.more[i].y;
            let c = 1.0 - smoothstep(1.0, reach, d);
            if c > 0.0 {
                let line = cracks(at * (0.75 / max(r, 0.5)) + rough * 0.35);
                dark = max(dark, c * (1.0 - smoothstep(0.02, 0.11, line)) * lately);
                // A blunt blow leaves the pieces apart.
                if xray.more[i].z > 0.5 && line < 0.075 * c * lately {
                    discard;
                }
            }
        }
        wet = max(wet, (1.0 - smoothstep(edge, edge + 1.3, d)) * lately);
    }
    if !front {
        // Inside a broken bone or a torn organ.
        colour = select(colour * vec3(0.55, 0.3, 0.3), vec3(0.42, 0.13, 0.1), bone);
    }
    colour *= select(0.86 + 0.28 * rough, 0.93 + 0.14 * rough, bone);
    colour = mix(colour, vec3(0.33, 0.012, 0.01), wet * 0.85);
    colour = mix(colour, vec3(0.06, 0.012, 0.012), dark * 0.9);
    let lit = colour * light + vec3(0.18, 0.4, 0.55) * glow * select(0.2, 0.5, bone);
    // Wet tissue shines.
    let shine = pow(facing, 30.0) * select(0.22, 0.05, bone) + wet * pow(facing, 16.0) * 0.2;
    return vec4(lit + vec3(shine), mask);
}
