// What the rays of vegas_rays.rs need of the engine's own memory (UNOFFICIAL port of the ray
// tracing core of Vegas Shaders: RtNormals.comp, RtTexCopy). `feed` writes nine words a triangle
// of a mesh from its vertices: what a ray's end is lit by; `copy` draws a texture into a layer of
// the rays' own pictures, each level of it from the texture's own levels.

struct Feed {
    // The place of the first vertex and a vertex's size, in words; where in it the normal, the
    // texture coordinate, the colour, the second coordinate and the tangent stand (NONE: none).
    vertices: u32,
    stride: u32,
    normal: u32,
    uv: u32,
    colour: u32,
    uv_b: u32,
    tangent: u32,
    // The first index and how the indices are kept: 0 none, 1 in 16 bits, 2 in 32.
    indices: u32,
    wide: u32,
    // The first triangle written and how many.
    first: u32,
    count: u32,
    // 1: land, whose corners carry how much of each layer lies there (terrain.wesl), 0 else.
    land: u32,
}

const NONE: u32 = 0xffffffffu;
const WORDS: u32 = 9u;

@group(0) @binding(0) var<uniform> f: Feed;
@group(0) @binding(1) var<storage, read> vertices: array<u32>;
@group(0) @binding(2) var<storage, read> indices: array<u32>;
@group(0) @binding(3) var<storage, read_write> triangles: array<u32>;

fn corner(i: u32) -> u32 {
    if f.wide == 0u {
        return f.vertices + i * f.stride;
    }
    let at = f.indices + i;
    if f.wide == 2u {
        return f.vertices + indices[at] * f.stride;
    }
    return f.vertices + ((indices[at / 2u] >> (16u * (at % 2u))) & 0xffffu) * f.stride;
}

fn one(at: u32, k: u32) -> f32 {
    return bitcast<f32>(vertices[at + k]);
}

fn three(at: u32) -> vec3<f32> {
    return vec3(one(at, 0u), one(at, 1u), one(at, 2u));
}

fn oct(v: vec3<f32>) -> u32 {
    let n = v / max(abs(v.x) + abs(v.y) + abs(v.z), 1.0e-20);
    var e = n.xy;
    if n.z < 0.0 {
        e = (1.0 - abs(n.yx)) * select(vec2(-1.0), vec2(1.0), n.xy >= vec2(0.0));
    }
    return pack2x16snorm(e);
}

// Six shares of 5 bits.
fn layers(v: u32) -> u32 {
    var w = array<f32, 6>();
    if f.colour != NONE {
        w[0] = one(v, f.colour + 3u);
    }
    if f.uv_b != NONE {
        w[1] = one(v, f.uv_b);
        w[2] = one(v, f.uv_b + 1u);
    }
    if f.tangent != NONE {
        w[3] = abs(one(v, f.tangent + 3u)) - 1.0;
    }
    if f.uv != NONE {
        w[4] = one(v, f.uv);
        w[5] = one(v, f.uv + 1u);
    }
    var bits = 0u;
    for (var k = 0u; k < 6u; k += 1u) {
        bits |= u32(round(clamp(w[k], 0.0, 1.0) * 31.0)) << (5u * k);
    }
    return bits;
}

@compute @workgroup_size(64)
fn feed(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= f.count {
        return;
    }
    let v = array<u32, 3>(corner(3u * id.x), corner(3u * id.x + 1u), corner(3u * id.x + 2u));
    let p = array<vec3<f32>, 3>(three(v[0]), three(v[1]), three(v[2]));
    let out = (f.first + id.x) * WORDS;
    let across = cross(p[1] - p[0], p[2] - p[0]);
    let flat_n = select(vec3(0.0, 1.0, 0.0), across, dot(across, across) > 0.0);
    var uv = array<vec2<f32>, 3>();
    var colour = vec4(0.0);
    for (var k = 0u; k < 3u; k += 1u) {
        if f.land == 1u {
            triangles[out + k] = layers(v[k]);
        } else {
            if f.uv != NONE {
                uv[k] = vec2(one(v[k], f.uv), one(v[k], f.uv + 1u));
            }
        }
        var n = flat_n;
        if f.normal != NONE {
            n = three(v[k] + f.normal);
        }
        triangles[out + 3u + k] = oct(n);
        if f.colour != NONE {
            colour += vec4(three(v[k] + f.colour), one(v[k], f.colour + 3u)) / 3.0;
        } else {
            colour += vec4(1.0 / 3.0);
        }
    }
    if f.land != 1u {
        // (Half floats run short of texels far from 0: whole turns of the picture change nothing.)
        let base = floor(uv[0]);
        for (var k = 0u; k < 3u; k += 1u) {
            triangles[out + k] = pack2x16float(uv[k] - base);
        }
    } else {
        colour.a = 1.0;
    }
    triangles[out + 6u] = oct(flat_n);
    triangles[out + 7u] = pack4x8unorm(clamp(colour, vec4(0.0), vec4(1.0)));
    // How much of the picture one unit of the triangle spans.
    let e1 = uv[1] - uv[0];
    let e2 = uv[2] - uv[0];
    triangles[out + 8u] = bitcast<u32>(sqrt(abs(e1.x * e2.y - e1.y * e2.x) / max(length(across), 1.0e-12)));
}

// One corner of someone as they stand, twelve words: the place, the normal, the texture's place and
// the colour. Here `f` says other things: `uv_b` and `tangent` where a corner keeps its joints and
// how much of each; `indices` the first of the joints' rows, three each, in `indices` as floats;
// `wide` how many joints there are; `first` and `count` the corners written.
@compute @workgroup_size(64)
fn pose(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= f.count {
        return;
    }
    let v = f.vertices + id.x * f.stride;
    let which = array<u32, 4>(vertices[v + f.uv_b] & 0xffffu, vertices[v + f.uv_b] >> 16u, vertices[v + f.uv_b + 1u] & 0xffffu, vertices[v + f.uv_b + 1u] >> 16u);
    var rows = array<vec4<f32>, 3>();
    for (var k = 0u; k < 4u; k += 1u) {
        let share = one(v, f.tangent + k);
        let at = f.indices * 12u + min(which[k], f.wide - 1u) * 12u;
        for (var r = 0u; r < 3u; r += 1u) {
            let i = at + 4u * r;
            rows[r] += share * bitcast<vec4<f32>>(vec4(indices[i], indices[i + 1u], indices[i + 2u], indices[i + 3u]));
        }
    }
    let out = (f.first + id.x) * 12u;
    let p = vec4(three(v), 1.0);
    var n = vec3(0.0, 1.0, 0.0);
    if f.normal != NONE {
        n = three(v + f.normal);
    }
    let posed = vec3(dot(rows[0], p), dot(rows[1], p), dot(rows[2], p));
    let turned = vec3(dot(rows[0].xyz, n), dot(rows[1].xyz, n), dot(rows[2].xyz, n));
    for (var k = 0u; k < 3u; k += 1u) {
        triangles[out + k] = bitcast<u32>(posed[k]);
        triangles[out + 3u + k] = bitcast<u32>(turned[k]);
    }
    for (var k = 0u; k < 2u; k += 1u) {
        triangles[out + 6u + k] = 0u;
        if f.uv != NONE {
            triangles[out + 6u + k] = vertices[v + f.uv + k];
        }
    }
    for (var k = 0u; k < 4u; k += 1u) {
        triangles[out + 8u + k] = bitcast<u32>(1.0);
        if f.colour != NONE {
            triangles[out + 8u + k] = vertices[v + f.colour + k];
        }
    }
}

@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct Corner {
    @builtin(position) at: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn whole(@builtin(vertex_index) i: u32) -> Corner {
    let uv = vec2(f32((i << 1u) & 2u), f32(i & 2u));
    return Corner(vec4(uv * vec2(2.0, -2.0) + vec2(-1.0, 1.0), 0.0, 1.0), uv);
}

@fragment
fn copy(in: Corner) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, in.uv);
}

// The cut-outs' picture keeps the alpha alone.
@fragment
fn copy_cut(in: Corner) -> @location(0) vec4<f32> {
    return textureSample(source, source_sampler, in.uv).aaaa;
}
