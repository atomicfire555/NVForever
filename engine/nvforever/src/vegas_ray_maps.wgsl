// Opacity micromaps for the cut-outs of the ray traced scene (UNOFFICIAL port of Vegas Shaders'
// RtOmm.comp; vegas_ray_maps.rs). Each triangle is split into 4^level small ones, each solid, open or
// not known, and the card stops at the solid and passes the open without asking a shader. One is only
// said to be solid or open where every texel that `stops` (vegas_rays.wesl) could read on it says the
// same, so the picture stays as it was.

struct Job {
    // The first of the triangles' words, how many triangles, how often each is split, the layer of the
    // cut-outs' pictures.
    first: u32,
    count: u32,
    level: u32,
    layer: u32,
    // How the thing turns its picture, and the share of alpha it is cut at.
    uv: vec4<f32>,
    shift: vec2<f32>,
    cut: f32,
    // What is said: 1 its holes are open (not where rays take cut-outs as whole), 2 the rest is solid
    // (not on leaves that let light through, which the shader has to weigh).
    says: u32,
    // Where in `work`, in words: the states, the triangles' list, their numbers, the counts.
    states: u32,
    list: u32,
    numbers: u32,
    counts: u32,
    // How many places `check` looks at, and from which it starts.
    looks: u32,
    seed: u32,
    spare: vec2<u32>,
}

@group(0) @binding(0) var<uniform> job: Job;
@group(0) @binding(1) var<storage, read> triangles: array<u32>;
@group(0) @binding(2) var cuts: texture_2d_array<f32>;
@group(0) @binding(3) var tiled: sampler;
@group(0) @binding(4) var<storage, read_write> work: array<atomic<u32>>;

const WORDS: u32 = 9u;
// As VkOpacityMicromapFormatEXT 4_STATE has them.
const OPEN: u32 = 0u;
const SOLID: u32 = 1u;
const UNKNOWN: u32 = 3u;
// The most texels one is judged by.
const TEXELS: i32 = 4096;

// Which small triangle a place on a triangle lies in, along Vulkan's own curve (the specification of
// VK_EXT_opacity_micromap, "BarycentricsToSpaceFillingCurveIndex").
fn number(at: vec2<f32>, level: u32) -> u32 {
    let u = clamp(at, vec2(0.0), vec2(1.0));
    let n = 1u << level;
    let f = u * f32(n);
    var i = vec2<u32>(f);
    let part = f - vec2<f32>(i);
    i = min(i, vec2(n - 1u));
    let both = i.x + i.y;
    if both >= n {
        i.x -= both - n + 1u;
    }
    var w = ~(i.x + i.y);
    if part.x + part.y >= 1.0 && both < n - 1u {
        w -= 1u;
    }
    var b0 = ~(i.x ^ w) & (n - 1u);
    let t = (i.x ^ i.y) & b0;
    var g = t;
    g ^= g >> 1u;
    g ^= g >> 2u;
    g ^= g >> 4u;
    g ^= g >> 8u;
    let b1 = ((g ^ i.x) & ~b0) | t;
    return spread(b0) | (spread(b1) << 1u);
}

fn spread(v: u32) -> u32 {
    var b = (v | (v << 8u)) & 0x00ff00ffu;
    b = (b | (b << 4u)) & 0x0f0f0f0fu;
    b = (b | (b << 2u)) & 0x33333333u;
    return (b | (b << 1u)) & 0x55555555u;
}

// The bits a triangle's states take: a whole byte for one alone.
fn bits_each(level: u32) -> u32 {
    return max(2u << (2u * level), 8u);
}

fn corners(t: u32) -> array<vec2<f32>, 3> {
    let w = (job.first + t) * WORDS;
    var out: array<vec2<f32>, 3>;
    for (var k = 0u; k < 3u; k += 1u) {
        let uv = unpack2x16float(triangles[w + k]);
        out[k] = job.uv.xy * uv.x + job.uv.zw * uv.y + job.shift;
    }
    return out;
}

fn wrapped(x: i32, n: i32) -> i32 {
    return ((x % n) + n) % n;
}

// What every texel read on the small triangle between these places says.
fn told(uv: array<vec2<f32>, 3>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> u32 {
    let p0 = uv[0] * (1.0 - a.x - a.y) + uv[1] * a.x + uv[2] * a.y;
    let p1 = uv[0] * (1.0 - b.x - b.y) + uv[1] * b.x + uv[2] * b.y;
    let p2 = uv[0] * (1.0 - c.x - c.y) + uv[1] * c.x + uv[2] * c.y;
    // A little wider: a place the card puts in it may lie a rounding outside.
    let span = abs(uv[1] - uv[0]) + abs(uv[2] - uv[0]) + abs(uv[2] - uv[1]);
    let far = max(abs(uv[0]), max(abs(uv[1]), abs(uv[2])));
    let pad = span * 1.0e-5 + (far + 1.0) * 4.0e-6;
    let low = min(p0, min(p1, p2)) - pad;
    let high = max(p0, max(p1, p2)) + pad;
    // (What is no number is not known either.)
    if !(all(high - low < vec2(1.0e5)) && all(abs(low) < vec2(1.0e6))) {
        return UNKNOWN;
    }
    let size = vec2<i32>(textureDimensions(cuts));
    var from_ = vec2<i32>(floor(low * vec2<f32>(size) - 0.5 - 1.0 / 64.0));
    var to = vec2<i32>(floor(high * vec2<f32>(size) - 0.5 + 1.0 / 64.0)) + 1;
    if to.x - from_.x + 1 >= size.x {
        from_.x = 0;
        to.x = size.x - 1;
    }
    if to.y - from_.y + 1 >= size.y {
        from_.y = 0;
        to.y = size.y - 1;
    }
    if (to.x - from_.x + 1) * (to.y - from_.y + 1) > TEXELS {
        return UNKNOWN;
    }
    var least = 2.0;
    var most = -1.0;
    for (var y = from_.y; y <= to.y; y += 1) {
        for (var x = from_.x; x <= to.x; x += 1) {
            let v = textureLoad(cuts, vec2(wrapped(x, size.x), wrapped(y, size.y)), job.layer, 0).r;
            least = min(least, v);
            most = max(most, v);
        }
        if least < job.cut && most >= job.cut {
            return UNKNOWN;
        }
    }
    // A mix of texels is a little off by the sampler's own rounding.
    let slack = select(4.0e-3, 5.0e-4, least == most);
    if least - slack >= job.cut {
        return select(UNKNOWN, SOLID, (job.says & 2u) != 0u);
    }
    if (job.says & 1u) != 0u && most + slack < job.cut {
        return OPEN;
    }
    return UNKNOWN;
}

// The triangles' list: where each one's states are, and how they are kept.
@compute @workgroup_size(64)
fn list(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= job.count {
        return;
    }
    atomicStore(&work[job.list + 2u * id.x], id.x * bits_each(job.level) / 8u);
    // (4_STATE is 2.)
    atomicStore(&work[job.list + 2u * id.x + 1u], job.level | (2u << 16u));
    atomicStore(&work[job.numbers + id.x], id.x);
}

// One small triangle: `work`'s states are 0, open, to start with.
@compute @workgroup_size(64)
fn states(@builtin(global_invocation_id) id: vec3<u32>) {
    let n = 1u << job.level;
    let cells = n * n;
    let t = id.x / (2u * cells);
    if t >= job.count {
        return;
    }
    let k = id.x % (2u * cells);
    let cell = vec2((k >> 1u) % n, (k >> 1u) / n);
    let turned = (k & 1u) == 1u;
    if cell.x + cell.y + select(1u, 2u, turned) > n {
        return;
    }
    let c = vec2<f32>(cell);
    let one = 1.0 / f32(n);
    let a = select(c, c + vec2(1.0, 0.0), turned) * one;
    let b = select(c + vec2(1.0, 0.0), c + vec2(0.0, 1.0), turned) * one;
    let d = select(c + vec2(0.0, 1.0), c + vec2(1.0, 1.0), turned) * one;
    let middle = (c + select(1.0 / 3.0, 2.0 / 3.0, turned)) * one;
    let state = told(corners(t), a, b, d);
    let bit = t * bits_each(job.level) + 2u * number(middle, job.level);
    atomicOr(&work[job.states + (bit >> 5u)], state << (bit & 31u));
    if state != UNKNOWN {
        atomicAdd(&work[job.counts + select(1u, 0u, state == SOLID)], 1u);
    }
}

fn turn(s: ptr<function, u32>) -> f32 {
    *s = *s * 747796405u + 2891336453u;
    let w = ((*s >> ((*s >> 28u) + 4u)) ^ *s) * 277803737u;
    return f32(((w >> 22u) ^ w) >> 8u) / 16777216.0;
}

// Some places on the triangles, a part of them on the small ones' edges: where a state is said to be
// known, the test the rays make says the same. Counts: how many were looked at, and how many were not so.
@compute @workgroup_size(64)
fn check(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= job.looks || job.count == 0u {
        return;
    }
    var s = id.x * 9781u + job.seed * 6271u + 17u;
    let first = turn(&s);
    let t = min(u32(first * f32(job.count)), job.count - 1u);
    var at = vec2(turn(&s), turn(&s));
    if at.x + at.y > 1.0 {
        at = 1.0 - at;
    }
    let n = f32(1u << job.level);
    let nudge = (turn(&s) - 0.5) * 4.0e-6 / n;
    let kind = id.x & 3u;
    if kind == 1u {
        at.x = round(at.x * n) / n + nudge;
    } else if kind == 2u {
        at.y = round(at.y * n) / n + nudge;
    }
    at = clamp(at, vec2(0.0), vec2(1.0));
    if at.x + at.y > 1.0 {
        at /= at.x + at.y;
    }
    let bit = t * bits_each(job.level) + 2u * number(at, job.level);
    let state = (atomicLoad(&work[job.states + (bit >> 5u)]) >> (bit & 31u)) & 3u;
    atomicAdd(&work[job.counts + 2u], 1u);
    if state == UNKNOWN {
        return;
    }
    let uv = corners(t);
    let place = uv[0] * (1.0 - at.x - at.y) + uv[1] * at.x + uv[2] * at.y;
    let solid = textureSampleLevel(cuts, tiled, place, job.layer, 0.0).r >= job.cut;
    if solid != (state == SOLID) {
        atomicAdd(&work[job.counts + 3u], 1u);
    }
}
