// Vegas Shaders' light grid (UNOFFICIAL port of AmbientLight.glsl's; vegas_grid.rs, the passes in
// vegas_light.wesl `GRID`): 32 x 32 x 16 cells round the eye as one picture of 128 x 128, 16 layers
// in tiles of four, and a finer grid beside it. Each cell holds which way light leaves it and how
// much (spherical harmonics, two bands), and its colour apart. In the grid's own space the third
// axis is up.

const DIMS: vec3<f32> = vec3(32.0, 32.0, 16.0);
const LAMPS: u32 = 32u;

struct Grid {
    // The corner relative to the eye, w a cell's size (0: none); the finer one's.
    origin: vec4<f32>,
    origin1: vec4<f32>,
    // How many cells the corner has moved since the last frame, w 1 where there was one.
    shift: vec4<f32>,
    shift1: vec4<f32>,
    // How many lamps, how strongly they feed it; z how much of its light the picture gets.
    lamps_in: vec4<f32>,
    // Where they are relative to the eye, w their reach; their light.
    lamps: array<vec4<f32>, 32>,
    lamp_light: array<vec4<f32>, 32>,
}

// From the world's axes to the grid's and back.
fn across(v: vec3<f32>) -> vec3<f32> {
    return v.xzy;
}

fn cell_uv(c: vec3<f32>, level: f32) -> vec2<f32> {
    let tile = vec2(c.z % 4.0, floor(c.z / 4.0));
    return (tile * 32.0 + c.xy + 0.5 + vec2(level * 128.0, 0.0)) / vec2(256.0, 128.0);
}

fn atlas_cell(px: vec2<f32>) -> vec3<f32> {
    var t = floor(px);
    t.x -= select(0.0, 128.0, t.x >= 128.0);
    let tile = floor(t / 32.0);
    return vec3(t - tile * 32.0, tile.y * 4.0 + tile.x);
}

fn lobe(n: vec3<f32>) -> vec4<f32> {
    return vec4(0.886227, 1.023328 * n);
}

fn basis(d: vec3<f32>) -> vec4<f32> {
    return vec4(0.282095, 0.488603 * d);
}

struct Level {
    light: vec4<f32>,
    colour: vec4<f32>,
    fade: f32,
}

fn level_at(corner: vec4<f32>, light: texture_2d<f32>, colour: texture_2d<f32>, by: sampler, at: vec3<f32>, level: f32, edge: f32) -> Level {
    var out: Level;
    if corner.w <= 0.0 {
        return out;
    }
    var g = (at - corner.xyz) / corner.w - 0.5;
    let border = min(g + 0.5, DIMS - 0.5 - g);
    out.fade = saturate(min(min(border.x, border.y), border.z) / edge);
    if out.fade <= 0.0 {
        return out;
    }
    g = clamp(g, vec3(0.0), DIMS - 1.0);
    let low = floor(g.z);
    let a = cell_uv(vec3(g.xy, low), level);
    let b = cell_uv(vec3(g.xy, min(low + 1.0, DIMS.z - 1.0)), level);
    out.light = mix(textureSampleLevel(light, by, a, 0.0), textureSampleLevel(light, by, b, 0.0), g.z - low);
    out.colour = mix(textureSampleLevel(colour, by, a, 0.0), textureSampleLevel(colour, by, b, 0.0), g.z - low);
    return out;
}

// The light the grid sends on a surface (`GridBounce`).
fn light_at(grid: Grid, light: texture_2d<f32>, colour: texture_2d<f32>, by: sampler, from_eye: vec3<f32>, n: vec3<f32>, tint: f32) -> vec3<f32> {
    let normal = across(n);
    let at = across(from_eye);
    var got = level_at(grid.origin, light, colour, by, at + normal * (0.5 * grid.origin.w), 0.0, 2.0);
    let fine = level_at(grid.origin1, light, colour, by, at + normal * (0.5 * grid.origin1.w), 1.0, 4.0);
    got.light = mix(got.light, fine.light, fine.fade);
    got.colour = mix(got.colour, fine.colour, fine.fade);
    got.fade = max(got.fade, fine.fade);
    if got.fade <= 0.0 {
        return vec3(0.0);
    }
    let hue = select(vec3(1.0), mix(vec3(1.0), got.colour.rgb / max(got.colour.a, 1.0e-5), tint), got.colour.a > 1.0e-5);
    return max(dot(got.light, lobe(-normal)), 0.0) * 1.5 * got.fade * hue;
}

// The light that comes back along a way, from the cells a little way out (`GridAlong`): a how sure.
fn along(grid: Grid, light: texture_2d<f32>, colour: texture_2d<f32>, by: sampler, from_eye: vec3<f32>, way: vec3<f32>, tint: f32) -> vec4<f32> {
    let dir = across(way);
    let start = across(from_eye);
    let toward = basis(-dir);
    var sum = 0.0;
    var weight = 0.0;
    var inside = 0.0;
    var hue = vec4(0.0);
    for (var k = 0; k < 4; k += 1) {
        let t = grid.origin.w * select(exp2(f32(k)), 0.75, k == 0);
        let got = level_at(grid.origin, light, colour, by, start + dir * t, 0.0, 2.0);
        sum += max(dot(got.light, toward), 0.0) * got.fade;
        hue += got.colour * got.fade;
        weight += got.fade;
        inside = max(inside, got.fade);
    }
    if weight <= 0.0 {
        return vec4(0.0);
    }
    let shade = select(vec3(1.0), mix(vec3(1.0), hue.rgb / max(hue.a, 1.0e-5), tint), hue.a > 1.0e-5);
    return vec4(sum / weight * shade, inside);
}
