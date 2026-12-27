// Landscape anti-tiling's surface set-up, shared by the folded terrain draw (nvforever
// terrain.wesl) and the terrain's own NifMaterial draws (nif_material.wesl), both only with
// TERRAIN_ANTI_TILING, in the main pass (nvf-assets terrain_sampling.rs; nvforever
// terrain.rs "Anti-tiling") [design, #2551]. The reads themselves are terrain_sampling.wesl's.
//
// Bevy's pbr_input_from_standard_material reads the base texture and normal map once at the
// plain coordinate; anti-tiling reads them at the taps instead, so instead of calling it and
// overwriting its result (wasted reads, and the SSAO multibounce taken from the plain
// colour) this starts from pbr_input_from_vertex_output and fills in what the landscape's
// StandardMaterial holds (nvforever terrain.rs `TerrainCtx::surface`): its colour, diffuse
// texture, normal map and scalar values. No other texture (emissive, metallic-roughness,
// occlusion, parallax, transmission, clearcoat, anisotropy, specular) and no lightmap is
// read: the landscape's materials have none (the contract test in terrain_sampling.rs).
// A future change to that material's contract has to change this file too.

import bevy_pbr::{
    render::forward_io::VertexOutput,
    render::pbr_fragment::pbr_input_from_vertex_output,
    render::pbr_types::{PbrInput, StandardMaterial, STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT, STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT, STANDARD_MATERIAL_FLAGS_TWO_COMPONENT_NORMAL_MAP, STANDARD_MATERIAL_FLAGS_FLIP_NORMAL_MAP_Y, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS, STANDARD_MATERIAL_FLAGS_ALPHA_MODE_BLEND},
    render::pbr_functions::{winding_corrected_front_facing, calculate_tbn_mikktspace},
    render::pbr_lighting::perceptualRoughnessToRoughness,
    render::mesh_view_bindings::{view, globals, lights},
    render::mesh_bindings::mesh,
};
@if(DISTANCE_FOG) import bevy_pbr::render::mesh_view_bindings::fog;
@if(SCREEN_SPACE_AMBIENT_OCCLUSION) import bevy_pbr::render::mesh_view_bindings::screen_space_ambient_occlusion_texture;
@if(SCREEN_SPACE_AMBIENT_OCCLUSION) import bevy_pbr::ssao::utils::ssao_multibounce;
@if(BINDLESS) import bevy_render::bindless::{bindless_textures_2d, bindless_samplers_filtering};
@if(BINDLESS) import bevy_pbr::render::pbr_bindings::{material_indices, material_array};
@if(!BINDLESS) import bevy_pbr::render::pbr_bindings;
import nvf_assets::terrain_sampling::{TerrainFootprint, TerrainTaps, terrain_hex3, terrain_sample_diffuse, terrain_sample_normal, terrain_normal_tap, terrain_unit_normal, terrain_world_normal, terrain_world_uv};
@if(NVF_VEGAS_FRAME) import nvf_assets::vegas_values as vv;

// The fragment's footprint: its texture coordinate from where it is (u = game x / repeat,
// v = game y / repeat, as the meshes carry it) through the material's coordinate transform,
// and that coordinate's change across a view pixel, scaled by the view's mip bias (set by
// the upscalers; a gradient read takes no bias of its own). Call it where every fragment of
// the quad still runs (before any discard or branch): screen derivatives.
fn terrain_footprint(world: vec4<f32>, repeat: f32, uv_transform: mat3x3<f32>) -> TerrainFootprint {
    let uv = (uv_transform * vec3(terrain_world_uv(world.xyz, repeat), 1.0)).xy;
    let mip_scale = exp2(view.mip_bias);
    return TerrainFootprint(uv, dpdx(uv) * mip_scale, dpdy(uv) * mip_scale);
}

// The same footprint for a caller that has the position's screen derivatives `dp_dx`, `dp_dy`
// already (nif_material.wesl, #8261's siblings: of the camera-relative rebuild, not of the
// absolute f32 position, whose steps at Mojave coordinates are a large share of a close-up
// pixel's footprint). The coordinate is affine in the position, so its change across a pixel
// is the same map's linear part (`terrain_world_uv` has no offset; the transform with w = 0)
// applied to the position's change; the coordinate itself is still made from the absolute
// position. Takes no derivative of its own, so it may be called anywhere.
fn terrain_footprint_from_derivatives(world: vec4<f32>, dp_dx: vec3<f32>, dp_dy: vec3<f32>, repeat: f32, uv_transform: mat3x3<f32>) -> TerrainFootprint {
    let uv = (uv_transform * vec3(terrain_world_uv(world.xyz, repeat), 1.0)).xy;
    let mip_scale = exp2(view.mip_bias);
    let duv_dx = (uv_transform * vec3(terrain_world_uv(dp_dx, repeat), 0.0)).xy;
    let duv_dy = (uv_transform * vec3(terrain_world_uv(dp_dy, repeat), 0.0)).xy;
    return TerrainFootprint(uv, duv_dx * mip_scale, duv_dy * mip_scale);
}

// Hex3 reads, shared by every texture the fragment reads [design, #2551].
fn terrain_taps(uv: vec2<f32>) -> TerrainTaps {
    return terrain_hex3(uv);
}

// The material's slot in the bindless tables.
fn terrain_slot(instance_index: u32) -> u32 {
    return mesh[instance_index].material_and_lightmap_bind_group_slot & 0xffffu;
}

// A bindless texture `t` read with sampler `s` at every kept tap (terrain_sample_diffuse's
// rule). The table is indexed here, where it is read, so the index keeps its non-uniform
// marking.
@if(BINDLESS) fn terrain_bindless_diffuse(t: u32, s: u32, taps: TerrainTaps, fp: TerrainFootprint) -> vec4<f32> {
    var ts = taps;
    var sum = vec4(0.0);
    for (var j = 0u; j < ts.count; j += 1u) {
        let tap = ts.taps[j];
        if tap.weight > 0.0 {
            sum += tap.weight * textureSampleGrad(bindless_textures_2d[t], bindless_samplers_filtering[s], tap.uv, tap.rotation * fp.dx, tap.rotation * fp.dy);
        }
    }
    return sum;
}

// A bindless normal map (terrain_sample_normal's rule).
@if(BINDLESS) fn terrain_bindless_normal(t: u32, s: u32, taps: TerrainTaps, fp: TerrainFootprint, two_component: bool, flip_y: bool) -> vec3<f32> {
    var ts = taps;
    var sum = vec3(0.0);
    for (var j = 0u; j < ts.count; j += 1u) {
        let tap = ts.taps[j];
        if tap.weight > 0.0 {
            let encoded = textureSampleGrad(bindless_textures_2d[t], bindless_samplers_filtering[s], tap.uv, tap.rotation * fp.dx, tap.rotation * fp.dy).rgb;
            sum += tap.weight * terrain_normal_tap(encoded, two_component, flip_y, tap.rotation);
        }
    }
    return terrain_unit_normal(sum);
}

// Whether the StandardMaterial has a diffuse texture (without one its raw colour is white).
fn terrain_base_textured(flags: u32) -> bool {
    return (flags & STANDARD_MATERIAL_FLAGS_BASE_COLOR_TEXTURE_BIT) != 0u;
}

// Whether normal maps under these StandardMaterial flags hold only x and y, and whether
// their green points down the image.
fn terrain_two_component(flags: u32) -> bool {
    return (flags & STANDARD_MATERIAL_FLAGS_TWO_COMPONENT_NORMAL_MAP) != 0u;
}
fn terrain_flip_y(flags: u32) -> bool {
    return (flags & STANDARD_MATERIAL_FLAGS_FLIP_NORMAL_MAP_Y) != 0u;
}

// The StandardMaterial's diffuse texture, untinted (linear colour, its alpha), anti-tiled;
// white without one. Read with the material's base-colour sampler, as Bevy reads it.
fn terrain_base_diffuse(instance_index: u32, flags: u32, taps: TerrainTaps, fp: TerrainFootprint) -> vec4<f32> {
    if !terrain_base_textured(flags) {
        return vec4(1.0);
    }
    @if(BINDLESS) {
        let i = material_indices[terrain_slot(instance_index)];
        return terrain_bindless_diffuse(i.base_color_texture, i.base_color_sampler, taps, fp);
    }
    @if(!BINDLESS) {
        return terrain_sample_diffuse(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, taps, fp);
    }
}

// The StandardMaterial's normal map, anti-tiled, as a tangent-space normal (decoded by the
// material's flags, turned back per tap, blended, unit length). Read with the material's
// normal-map sampler, as Bevy reads it. Only where the pipeline has STANDARD_MATERIAL_NORMAL_MAP.
fn terrain_base_normal(instance_index: u32, flags: u32, taps: TerrainTaps, fp: TerrainFootprint) -> vec3<f32> {
    @if(BINDLESS) {
        let i = material_indices[terrain_slot(instance_index)];
        return terrain_bindless_normal(i.normal_map_texture, i.normal_map_sampler, taps, fp, terrain_two_component(flags), terrain_flip_y(flags));
    }
    @if(!BINDLESS) {
        return terrain_sample_normal(pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, taps, fp, terrain_two_component(flags), terrain_flip_y(flags));
    }
}

// The normal map's alpha at the anti-tiling taps: the highlight mask of a landscape draw of its
// own under Vegas Shaders' materials (nif_material.wesl `NVF_VEGAS_MATERIALS`).
fn terrain_base_gloss(instance_index: u32, fp: TerrainFootprint) -> f32 {
    let taps = terrain_taps(fp.uv);
    @if(BINDLESS) {
        let i = material_indices[terrain_slot(instance_index)];
        return terrain_bindless_diffuse(i.normal_map_texture, i.normal_map_sampler, taps, fp).a;
    }
    @if(!BINDLESS) {
        return terrain_sample_diffuse(pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, taps, fp).a;
    }
}

// The surface before any texture is read: Bevy's set-up from the vertex (mesh flags, view
// vector, position, world normal; N the prepass normal with LOAD_PREPASS_NORMALS, else the
// world normal), the StandardMaterial's values copied whole (flags, roughness, reflectance,
// alpha mode and cutoff, uv transform, the rest), and the colour vertex colour x material
// colour, once; the caller multiplies its texture in and sets N.
fn terrain_pbr_begin(in: VertexOutput, is_front: bool, standard: StandardMaterial) -> PbrInput {
    let double_sided = (standard.flags & STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u;
    var p = pbr_input_from_vertex_output(in, is_front, double_sided);
    // White without vertex colours (pbr_input_new's).
    let vertex_colour = p.material.base_color;
    p.material = standard;
    p.material.base_color = vertex_colour * standard.base_color;
    p.clearcoat_N = normalize(p.world_normal);
    return p;
}

// The StandardMaterial of the draw (either binding).
fn terrain_standard_material(instance_index: u32) -> StandardMaterial {
    @if(BINDLESS) return material_array[material_indices[terrain_slot(instance_index)].material];
    @if(!BINDLESS) return pbr_bindings::material;
}

// Whether the back of a double-sided surface is in view (its tangent-space normals are
// turned round, as in Bevy's apply_normal_mapping).
fn terrain_back_face(p: PbrInput, is_front: bool) -> bool {
    let double_sided = (p.material.flags & STANDARD_MATERIAL_FLAGS_DOUBLE_SIDED_BIT) != 0u;
    return double_sided && !winding_corrected_front_facing(p.flags, is_front);
}

// Diffuse and specular occlusion once the surface colour is final: Bevy's SSAO multibounce
// on that colour and its specular occlusion (Lagarde and Rousiers 2014), with the
// view-vector term taken from `n_pre`, the normal before any normal map (as Bevy takes it);
// none without SSAO (the landscape's materials have no occlusion texture).
fn terrain_pbr_occlusion(p_in: PbrInput, n_pre: vec3<f32>) -> PbrInput {
    var p = p_in;
    var diffuse_occlusion = vec3(1.0);
    var specular_occlusion = 1.0;
    @if(SCREEN_SPACE_AMBIENT_OCCLUSION) {
        let ssao = textureLoad(screen_space_ambient_occlusion_texture, vec2<i32>(p.frag_coord.xy - view.viewport.xy), 0i).r;
        diffuse_occlusion = min(diffuse_occlusion, ssao_multibounce(ssao, p.material.base_color.rgb));
        let roughness = perceptualRoughnessToRoughness(p.material.perceptual_roughness);
        let NdotV = max(dot(n_pre, p.V), 0.0001);
        specular_occlusion = saturate(pow(NdotV + ssao, exp2(-16.0 * roughness - 1.0)) - 1.0 + ssao);
    }
    p.diffuse_occlusion = diffuse_occlusion;
    p.specular_occlusion = specular_occlusion;
    return p;
}

// A landscape draw of its own (nif_material.wesl with TERRAIN_SEPARATE: a quadrant's base
// that has no folded layers, a layer drawn blended over it, every layer where the GPU has
// no bindless textures): the surface as Bevy's pbr_input_from_standard_material would set
// it up for the landscape's material, with the diffuse texture and normal map read
// anti-tiled. Colour: vertex colour x material colour x texture; alpha: a layer's opacity
// (the vertex colour's alpha) x the material's, never the texture's (#3789). A blended layer
// whose coverage is exactly 0 adds nothing: it reads nothing. The caller's alpha_discard
// makes an opaque base opaque.
fn terrain_pbr_standard(in: VertexOutput, is_front: bool, fp: TerrainFootprint) -> PbrInput {
    let standard = terrain_standard_material(in.instance_index);
    var p = terrain_pbr_begin(in, is_front, standard);
    let n_pre = p.N;
    p.N = normalize(p.world_normal);
    let blended = (standard.flags & STANDARD_MATERIAL_FLAGS_ALPHA_MODE_RESERVED_BITS) == STANDARD_MATERIAL_FLAGS_ALPHA_MODE_BLEND;
    if blended && p.material.base_color.a == 0.0 {
        return terrain_pbr_occlusion(p, n_pre);
    }
    let taps = terrain_taps(fp.uv);
    p.material.base_color = vec4(p.material.base_color.rgb * terrain_base_diffuse(in.instance_index, standard.flags, taps, fp).rgb, p.material.base_color.a);
    @if(VERTEX_TANGENTS && STANDARD_MATERIAL_NORMAL_MAP) {
        let tbn = calculate_tbn_mikktspace(p.world_normal, in.world_tangent);
        p.N = terrain_world_normal(tbn, terrain_base_normal(in.instance_index, standard.flags, taps, fp), terrain_back_face(p, is_front));
    }
    return terrain_pbr_occlusion(p, n_pre);
}

// [design] Stable ground-space basins. The water line moves, the noise field
// does not. Both LAND and road meshes use the same XZ domain at their seams.
fn wet_hash(cell: vec2<f32>) -> f32 {
    let p = fract(vec3(cell.xyx) * vec3(0.1031, 0.1030, 0.0973));
    let q = p + dot(p, p.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn wet_noise(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let f = fract(at);
    let t = f * f * (3.0 - 2.0 * f);
    let lo = mix(wet_hash(cell), wet_hash(cell + vec2(1.0, 0.0)), t.x);
    let hi = mix(wet_hash(cell + vec2(0.0, 1.0)), wet_hash(cell + vec2(1.0)), t.x);
    return mix(lo, hi, t.y);
}

// Keep the entire impact inside its cell. Zero slope at the centre and a
// smooth fade at both ends of the life cycle avoid seams and phase resets.
fn rain_slope(at: vec2<f32>, phase: f32) -> vec2<f32> {
    let cell = floor(at);
    let seed = wet_hash(cell);
    let centre = vec2(seed, wet_hash(cell + 19.0)) * 0.32 + 0.34;
    let delta = fract(at) - centre;
    let r = length(delta);
    let age = fract(phase + seed);
    let wave = r - 0.28 * age;
    let envelope = smoothstep(0.0, 0.12, age) * (1.0 - smoothstep(0.55, 1.0, age))
        * (1.0 - smoothstep(0.27, 0.33, r)) * exp(-350.0 * wave * wave);
    return delta / max(r, 0.02) * sin(115.0 * wave) * envelope;
}

// [design] Decode before filtering. The grid origin is a cell centre.
@if(NVF_SURFACE_WEATHER) struct WeatherSample {
    water: vec4<f32>,
    deposits: vec4<f32>,
    soil: vec4<f32>,
    ground: f32,
}

@if(NVF_SURFACE_WEATHER) fn weather_cell(at: vec2<u32>) -> WeatherSample {
    let cell = globals.weather_cells[at.y * 16u + at.x];
    return WeatherSample(unpack4x8unorm(cell.x), unpack4x8unorm(cell.y),
        unpack4x8unorm(cell.z), bitcast<f32>(cell.w));
}

@if(NVF_SURFACE_WEATHER) fn weather_mix(a: WeatherSample, b: WeatherSample, t: f32) -> WeatherSample {
    return WeatherSample(mix(a.water, b.water, t), mix(a.deposits, b.deposits, t),
        mix(a.soil, b.soil, t), mix(a.ground, b.ground, t));
}

@if(NVF_SURFACE_WEATHER) fn weather_at(pos: vec2<f32>) -> WeatherSample {
    let low = vec2<u32>(floor(clamp(pos, vec2(0.0), vec2(14.99999))));
    let f = fract(pos);
    return weather_mix(
        weather_mix(weather_cell(low), weather_cell(low + vec2(1u, 0u)), f.x),
        weather_mix(weather_cell(low + vec2(0u, 1u)), weather_cell(low + vec2(1u)), f.x), f.y);
}

@if(NVF_SURFACE_WEATHER) fn weather_weight(pos: vec2<f32>) -> f32 {
    if globals.weather_grid.z > 0.0 && all(pos > vec2(0.0)) && all(pos < vec2(15.0)) {
        return 1.0 - smoothstep(6.5, 7.5, max(abs(pos.x - 7.5), abs(pos.y - 7.5)));
    }
    return 0.0;
}

// [design] Stored moisture persists under cover. Keep the weave and metal hardware.
@if(NVF_SURFACE_WEATHER) fn wet_clothing(dry: PbrInput) -> PbrInput {
    var cloth = dry;
    let grid = globals.weather_grid;
    let pos = (dry.world_position.xz - grid.xy) * grid.z;
    let weight = weather_weight(pos);
    var moisture = saturate(grid.w);
    if weight > 0.0 {
        let cell = weather_at(pos);
        // Local rain is already exposure-weighted. Ground contact only wets hems.
        let hem = 1.0 - smoothstep(3.0, 28.0, abs(dry.world_position.y - cell.ground));
        moisture = max(moisture, weight * max(cell.water.z, hem * max(cell.water.y, cell.soil.w)));
    }
    let amount = moisture * (1.0 - saturate(dry.material.metallic));
    cloth.material.base_color = vec4(dry.material.base_color.rgb * (1.0 - 0.28 * amount), dry.material.base_color.a);
    cloth.material.perceptual_roughness *= 1.0 - 0.22 * amount;
    return cloth;
}

@if(NVF_SURFACE_WEATHER) fn impulse_slope(xz: vec2<f32>) -> vec2<f32> {
    var slope = vec2(0.0);
    for (var i = 0u; i < 8u; i += 1u) {
        let hit = globals.weather_impulses[i];
        if hit.w > 0.0 && hit.z >= 0.0 && hit.z < 1.5 {
            let delta = xz - hit.xy;
            let radius = length(delta);
            let wave = radius - globals.weather_radii[i / 4u][i % 4u] * (hit.z / 1.5);
            let fade = smoothstep(0.0, 0.08, hit.z) * (1.0 - smoothstep(0.3, 1.5, hit.z));
            slope += delta / max(radius, 1.0) * sin(wave * 0.8) * exp(-0.025 * wave * wave)
                * (0.12 * saturate(hit.w) * fade);
        }
    }
    return slope;
}

// [design] Relief is signed depth around mid-height and mapped coverage.
// Unmapped terrain may supply signed local colour depth relative to its reference.
@if(NVF_SURFACE_WEATHER) fn wet_ground(dry: PbrInput, sky_weight: f32, relief: vec2<f32>, colour_depth: f32) -> PbrInput {
    var pbr_input = dry;
    let normal_len = dot(dry.world_normal, dry.world_normal);
    if !(normal_len > 1e-10 && normal_len < 1e10 && all(abs(dry.world_position.xyz) < vec3(1e10))) { return dry; }
    let up_y = normalize(dry.world_normal).y;
    let params = globals.weather_params;
    let grid = globals.weather_grid;
    let xz = dry.world_position.xz;
    // [design] A producer without a field still supplies the original packed pair.
    let legacy = unpack2x16unorm(globals.surface_weather);
    var fill = (legacy.x - 0.25) / 0.75;
    var rain = legacy.y;
    let pos = (xz - grid.xy) * grid.z;
    let weight = weather_weight(pos);
    var ground = 0.0;
    if params.w > 0.0 && weight > 0.0 {
        let sample_data = weather_at(pos);
        let separation = abs(dry.world_position.y - sample_data.ground);
        if separation < 64.0 { ground = weight * (1.0 - smoothstep(16.0, 64.0, separation)); }
        let soil = sample_data.soil;
        let water_data = sample_data.water;
        let deposits = sample_data.deposits;
        let up = smoothstep(0.35, 0.95, up_y) * ground;
        let track = deposits.w;
        let cover = up * (1.0 - 0.8 * track);
        let film = up * water_data.x * (1.0 - 0.35 * soil.x);
        var color = dry.material.base_color.rgb;
        color = mix(color, color * vec3(0.55, 0.39, 0.26), deposits.x * up);
        color = mix(color, vec3(0.48, 0.36, 0.22), 0.38 * deposits.z * cover);
        color *= 1.0 - 0.18 * film - 0.16 * track * up;
        let snow = deposits.y * cover;
        color = mix(color, vec3(0.76, 0.81, 0.86), snow);
        pbr_input.material.base_color = vec4(color, dry.material.base_color.a);
        pbr_input.material.perceptual_roughness = mix(dry.material.perceptual_roughness * (1.0 - 0.32 * film), 0.88, snow);
        // [design] Keep #8327 outside the field and on exposed ground. A roof
        // stops incoming rain but does not erase collected runoff or floods.
        let exposed = saturate(fill) * water_data.w;
        let stored = max(water_data.y * (1.0 - 0.3 * soil.z), soil.w);
        let multiplier = select(1.0, params.z, params.z >= 0.0 && params.z < 1e6);
        let local_fill = saturate(max(exposed, stored) * multiplier) * soil.y * (1.0 - snow);
        fill = mix(saturate(fill), local_fill, ground);
        rain = mix(legacy.y, max(legacy.y * water_data.w, water_data.z), ground);
    }
    // [design] Only pool on level ground. Fade to the dry distant LOD
    // before sub-pixel basins turn into a bright sheet at grazing angles.
    let range = distance(view.world_position, pbr_input.world_position.xyz);
    let level_ground = smoothstep(0.85, 0.995, up_y);
    let flat = level_ground * level_ground * (1.0 - smoothstep(650.0, 1950.0, range));
    if flat > 0.0 && fill > 0.0 {
        let basin = 0.60 * wet_noise(xz / 190.0) + 0.29 * wet_noise(xz / 73.0 + 11.0)
            + 0.11 * wet_noise(xz / 25.0 - 17.0);
        var level = 0.10 + fill * 0.34;
        if ground > 0.0 && all(abs(relief) <= vec2(2.0)) && abs(colour_depth) < 1e5
            && all(abs(params.xy) < vec2(1e5)) {
            let proxy = clamp(colour_depth, -0.25, 0.25);
            let detail = proxy * saturate(1.0 - relief.y) * saturate(params.y) * 0.2;
            level += ground * (relief.x * saturate(params.x) * 0.32 + detail);
        }
        let water = flat * smoothstep(0.0, 0.25, fill) * (1.0 - smoothstep(level - 0.065, level + 0.065, basin));
        if water > 0.0 {
            var slope = vec2(0.0);
            let near_rain = rain * (1.0 - smoothstep(450.0, 1500.0, range));
            if near_rain > 0.0 {
                slope = 0.072 * near_rain * (rain_slope(xz / 46.0, globals.time * 1.25)
                    + rain_slope(xz / 33.0 + 5.0, globals.time * 1.5));
            }
            if ground > 0.0 { slope += ground * impulse_slope(xz); }
            let tilted = mix(pbr_input.N, vec3(slope.x, 1.0, slope.y), 0.96 * water);
            if !(dot(tilted, tilted) > 1e-10 && all(abs(tilted) < vec3(1e5))) { return pbr_input; }
            pbr_input.N = normalize(tilted);
            pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.075, water);
            pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3(0.36), water);
            pbr_input.material.metallic *= 1.0 - water;
            pbr_input.material.base_color = vec4(pbr_input.material.base_color.rgb * (1.0 - 0.32 * water), pbr_input.material.base_color.a);
            // [design] Stock views without an environment cube use the scene's
            // horizon and ambient light. Fade the sky reflection at normal incidence.
            @if(!ENVIRONMENT_MAP) {
                let ndv = saturate(dot(pbr_input.N, pbr_input.V));
                let fresnel = 0.021 + 0.979 * pow(1.0 - ndv, 5.0);
                let reflected = reflect(-pbr_input.V, pbr_input.N);
                let zenith = max(lights.ambient_color.rgb * view.exposure, vec3(0.0));
                @if(DISTANCE_FOG) let horizon = max(fog.base_color.rgb, vec3(0.0));
                @if(!DISTANCE_FOG) let horizon = zenith;
                let sky = mix(horizon, zenith, smoothstep(0.0, 0.8, reflected.y));
                let gain = mix(1.0, view.exposure, pbr_input.material.emissive.a);
                let reflection = min(sky, vec3(0.6)) * water * (0.32 * fresnel) / max(gain, 0.0001);
                pbr_input.material.emissive = vec4(pbr_input.material.emissive.rgb + reflection, pbr_input.material.emissive.a);
            }
            pbr_input.specular_occlusion = mix(pbr_input.specular_occlusion, sky_weight, water);
        }
    }
    return pbr_input;
}

// Vegas Shaders' rain wetness [UNOFFICIAL port of its Wetness.hlsl `GetWetness` with Puddles,
// and HudRain.hlsl; docs/design/vegas-shaders.md]. Rain darkens what is open to the sky and
// leaves a glossy film; puddles fill the ground's low spots, with a soaked rim round them, and
// outlast the rain. `globals.vegas` holds the weather's side (nvforever vegas_weather.rs) and the
// menu's values (vegas_values.rs), which start as Vegas Shaders' defaults.
@if(NVF_VEGAS_FRAME) fn vegas_val(i: u32) -> f32 {
    return globals.vegas.values[i / 4u][i % 4u];
}

// Three values in a row as a colour, from display values to linear light.
@if(NVF_VEGAS_FRAME) fn vegas_colour(i: u32) -> vec3<f32> {
    return pow(vec3(vegas_val(i), vegas_val(i + 1u), vegas_val(i + 2u)), vec3(2.2));
}

// 1 where a point is open to the sky, 0 well under something. A roof is over a point when the
// highest surface there is at least a man's height above it: the cells are 48 units wide, so a
// slope alone must not count.
@if(NVF_VEGAS_FRAME) fn vegas_cover_cell(cell: vec2<i32>, y: f32) -> f32 {
    let c = ((cell % 48) + 48) % 48;
    let i = u32(c.x + 48 * c.y);
    let word = globals.vegas.cover[i / 8u][(i / 2u) % 4u];
    let pair = unpack2x16unorm(word);
    let top = select(pair.x, pair.y, (i & 1u) != 0u) * 8192.0 - 4096.0 + globals.vegas.cover_at.z;
    return 1.0 - saturate((top - y - 60.0) / 40.0);
}

@if(NVF_VEGAS_FRAME) fn vegas_open_sky(at: vec3<f32>, normal: vec3<f32>) -> f32 {
    if globals.vegas.cover_at.w < 0.5 {
        return 1.0;
    }
    // A steep face looks up from up to 40 units out, so the eave right over a wall is no cover.
    let p = at + normal * mix(2.0, 40.0, saturate(1.0 - abs(normal.y) * 1.5));
    let g = p.xz / 48.0 - 0.5;
    let lo = vec2<i32>(floor(g));
    let from_corner = lo - vec2<i32>(globals.vegas.cover_at.xy);
    if any(from_corner < vec2(0)) || any(from_corner > vec2(46)) {
        return 1.0;
    }
    let f = g - floor(g);
    return mix(
        mix(vegas_cover_cell(lo, p.y), vegas_cover_cell(lo + vec2(1, 0), p.y), f.x),
        mix(vegas_cover_cell(lo + vec2(0, 1), p.y), vegas_cover_cell(lo + vec2(1, 1), p.y), f.x),
        f.y,
    );
}

// Rings where drops land (`WetRainDrops`): the surface's slope along world x and z.
@if(NVF_VEGAS_FRAME) fn vegas_ripples(xz: vec2<f32>, raining: f32) -> vec2<f32> {
    let at = xz / vegas_val(vv::RINGS_GRID);
    let grid = floor(at);
    let f = at - grid;
    let chance = vegas_val(vv::RINGS_CHANCE) * raining * raining;
    let every = vegas_val(vv::RINGS_EVERY);
    let wide = vegas_val(vv::RINGS_WIDE);
    let thick = vegas_val(vv::RINGS_THICK);
    var slope = vec2(0.0);
    for (var i = -1; i <= 1; i += 1) {
        for (var j = -1; j <= 1; j += 1) {
            let near = vec2<f32>(f32(i), f32(j));
            let cell = grid + near;
            let life = globals.time / every + wet_hash(cell);
            let step = floor(life);
            // Half a second of each second's life, to start with.
            let t = (life - step) * every / vegas_val(vv::RINGS_LAST);
            let seed = cell + step * vec2(0.731, 1.137);
            if t < 1.0 && wet_hash(seed + 3.7) < chance {
                let centre = near + vec2(wet_hash(seed + 11.3), wet_hash(seed + 29.1)) - f;
                let r = mix(0.7, 1.3, wet_hash(seed + 53.1)) * t * wide;
                let d = length(centre);
                let band = (d - (r - thick)) / thick;
                if d < r && band > 0.0 && band < 1.0 {
                    let b = band * 2.0;
                    let up = select(-6.0 * (2.0 - b) * (b - 1.0), 6.0 * b * (1.0 - b), b < 1.0);
                    slope += centre / max(d, 1e-4) * (up * (1.0 - t * t));
                }
            }
        }
    }
    return slope;
}

// The menu's own say over a surface (Vegas Shaders' `[Shaders.PBR]` and `[Shaders.Terrain]` scales,
// as nvforever vegas_settings.rs `packed` hands them over, Terrain.Macro and PBR.Dust):
// `globals.vegas.snow.w` is 0 while nothing of it changes anything. `land`: the landscape.
@if(NVF_VEGAS_FRAME) fn vegas_tuned(given: PbrInput, land: bool) -> PbrInput {
    var p = given;
    let world = p.world_position.xyz;
    let indoors = globals.vegas.snow.z;
    var c = max(p.material.base_color.rgb, vec3(0.0));
    c = max(mix(vec3(dot(c, vec3(0.2126, 0.7152, 0.0722))), c, vegas_val(select(vv::COLOUR_SCALE, vv::LAND_COLOUR, land))), vec3(0.0));
    p.material.perceptual_roughness = clamp(p.material.perceptual_roughness * vegas_val(select(vv::ROUGH_SCALE, vv::LAND_ROUGH, land)), 0.02, 1.0);
    if !land {
        p.material.metallic = saturate(p.material.metallic * vegas_val(vv::METAL_SCALE));
        p.material.reflectance *= sqrt(mix(vegas_val(vv::SHINE_OUT), vegas_val(vv::SHINE_IN), indoors));
    } else {
        p.material.metallic = max(p.material.metallic, vegas_val(vv::LAND_METAL));
    }
    if land && vegas_val(vv::LAND_MACRO) > 0.5 {
        let at = world.xz / vegas_val(vv::LAND_MACRO_SIZE);
        let light = (0.65 * wet_noise(at) + 0.35 * wet_noise(at * 2.7 + 9.1)) * 2.0 - 1.0;
        let warm = (wet_noise(at * 0.8 + 31.7) * 2.0 - 1.0) * vegas_val(vv::LAND_MACRO_TINT) * 0.5;
        c *= exp2((vec3(warm, 0.0, -warm) + light * vegas_val(vv::LAND_MACRO_LIGHT)) * vegas_val(vv::LAND_MACRO_MUCH));
    }
    if vegas_val(vv::DUST_ON) * mix(vegas_val(vv::DUST_OUT), vegas_val(vv::DUST_IN), indoors) > 0.5 {
        let least = vegas_val(vv::DUST_FROM);
        let up = smoothstep(least, max(vegas_val(vv::DUST_FULL), least + 0.01), p.N.y);
        let at = world.xz / vegas_val(vv::DUST_SIZE);
        let gaps = smoothstep(0.3, 0.7, 0.7 * wet_noise(at) + 0.3 * wet_noise(at * 5.3 + 3.9));
        // Some places have more of it than others (`Variation`).
        let place = mix(1.0, 0.35 + 1.3 * wet_noise(world.xz / (vegas_val(vv::DUST_SIZE) * 6.0) + 21.7), vegas_val(vv::DUST_VARY));
        let coat = saturate(vegas_val(vv::DUST_AMOUNT) * place) * up * mix(1.0, gaps, vegas_val(vv::DUST_PATCHES)) * (1.0 - 0.7 * globals.vegas.wet.x);
        c = mix(c, vegas_colour(vv::DUST_RED), coat);
        p.material.perceptual_roughness = mix(p.material.perceptual_roughness, 0.95, coat);
        p.material.metallic *= 1.0 - coat;
    }
    // The sun and the lamps by the surface's colour, the ambient light by its share.
    let direct = vegas_val(select(vv::LIGHT_SCALE, vv::LAND_LIGHT, land));
    let ambient = vegas_val(select(vv::AMBIENT_SCALE, vv::LAND_AMBIENT, land));
    p.material.base_color = vec4(c * direct, p.material.base_color.a);
    p.diffuse_occlusion *= ambient / max(direct, 0.05);
    p.specular_occlusion *= ambient;
    return p;
}

// `height`: the surface's own relief here (0 low, 1 high, 0.5 its average; below 0 none known).
// `ground`: it may hold standing water. `skin`: a water film on skin instead of on a material.
@if(NVF_VEGAS_FRAME) fn vegas_wet(dry: PbrInput, sky_weight: f32, height: f32, ground: bool, skin: bool) -> PbrInput {
    var p = dry;
    let wet = globals.vegas.wet;
    let world = p.world_position.xyz;
    let face = normalize(p.world_normal);
    let range = distance(view.world_position, world);
    let open = saturate(vegas_open_sky(world, face) * 2.0) * (1.0 - smoothstep(0.0, 10240.0, range));
    if open <= 0.0 {
        return p;
    }
    if skin {
        // Skin.hlsl `SkinSetup`: smoother and a stronger highlight, at RainWetness 0.5.
        let film = saturate(wet.x * vegas_val(vv::WET_MOST) * vegas_val(vv::SKIN_RAIN) * 2.0) * open;
        p.material.perceptual_roughness *= mix(1.0, 0.55, film);
        p.material.reflectance *= sqrt(1.0 + film);
        return p;
    }
    // Upward faces get all the rain, walls and undersides 0.65 of it; on the ground the bumps
    // count half.
    let relief = ground && height >= 0.0;
    let up = select(face.y, mix(face.y, p.N.y, vegas_val(vv::WET_BUMPS)), relief);
    // Water runs off what stands out and gathers in what lies low (`HeightAwareness`).
    let low = select(1.0, 1.0 + (0.5 - height) * vegas_val(vv::WET_HEIGHTS), relief);
    let rain = saturate(wet.x * max(vegas_val(vv::WET_LEAST), up) * vegas_val(vv::WET_MOST) * low) * open;
    var film = rain;
    var darkening = rain * rain * 0.7;
    var film_roughness = mix(1.0, 0.22, rain);
    var standing = 0.0;
    var deep = 0.0;
    let kind = vegas_val(vv::PUDDLE_KIND);
    // Plain puddles (`Puddles` Quality 0): round patches on the flattest ground.
    if ground && kind < 0.5 && wet.x > vegas_val(vv::OWN_PUDDLE_FROM) && face.y > vegas_val(vv::OWN_PUDDLE_FLAT) {
        let q = world.xz / (160.0 * vegas_val(vv::OWN_PUDDLE_SIZE));
        let field = 0.65 * wet_noise(q) + 0.35 * wet_noise(q * 2.7 + 11.3);
        let full = saturate((wet.x - vegas_val(vv::OWN_PUDDLE_FROM)) / max(1.0 - vegas_val(vv::OWN_PUDDLE_FROM), 0.01)) * vegas_val(vv::OWN_PUDDLES) / 1.5;
        standing = smoothstep(0.0, 0.12, field - (1.0 - 0.5 * full)) * open;
        darkening = mix(darkening, 1.0, standing);
    }
    // Cracks and hollows of the relief fill first (`CreviceFill`, from Quality 2 on).
    if relief && kind > 1.5 && wet.y > 0.001 && face.y > 0.6 {
        let fills = smoothstep(0.0, 0.12, vegas_val(vv::WET_CREVICES) * wet.y * 0.8 - height) * smoothstep(0.6, 0.85, face.y) * open;
        standing = max(standing, fills * 0.8);
        darkening = max(darkening, fills);
    }
    if ground && kind > 0.5 && wet.y > 0.001 && face.y > vegas_val(vv::PUDDLE_SLOPE) - 0.15 {
        let before = standing;
        let q = world.xz / vegas_val(vv::PUDDLE_SIZE);
        var field = smoothstep(0.2, 0.8, 0.62 * wet_noise(q) + 0.38 * wet_noise(q * 2.31 + 17.7));
        if height >= 0.0 {
            field += vegas_val(vv::PUDDLE_CAVITY) * (0.5 - height);
        }
        let shore_line = 1.0 - wet.y * vegas_val(vv::PUDDLE_COVER);
        let wander = wet_noise(q * 3.7 + 5.1);
        let soft = vegas_val(vv::PUDDLE_EDGE) * (0.5 + wander);
        let over = field - shore_line;
        let level = vegas_val(vv::PUDDLE_SLOPE);
        standing = max(before, smoothstep(0.0, 1.0, over / soft) * smoothstep(level, max(vegas_val(vv::PUDDLE_FLAT), level + 1.0e-3), face.y) * open);
        deep = saturate(over / (soft * 5.0)) * standing;
        let rim = max(vegas_val(vv::PUDDLE_RING), 1.0e-3) * (0.35 + 1.3 * wander);
        var ring = saturate((over + rim) / rim) * smoothstep(level - 0.15, level, face.y) * open * saturate(wet.y * 4.0);
        ring *= ring;
        film = max(rain, ring);
        darkening = mix(max(darkening, ring * 0.85), 1.0 + deep, standing);
        film_roughness = mix(film_roughness, 0.12, ring);
    }
    let gloss = saturate(max(film, standing));
    if gloss <= 0.0 {
        return p;
    }
    // Water soaks into what is porous (`WetAlbedo`), and deep water takes light (`PuddleWaterAbsorption`).
    let porous = 1.0 - saturate(sqrt(p.material.metallic));
    let colour = max(p.material.base_color.rgb, vec3(0.0));
    var wet_colour = mix(colour, pow(colour, vec3(1.0 + porous * darkening)), 0.5);
    wet_colour *= mix(vec3(1.0), exp(-deep * vegas_val(vv::PUDDLE_DARK) * vec3(0.483, 0.598, 0.782)) * 0.88, standing);
    p.material.base_color = vec4(wet_colour, p.material.base_color.a);
    // The film over the material: its gloss where there is film, a mirror where water stands.
    var roughness = p.material.perceptual_roughness;
    roughness = mix(roughness, min(roughness, max(film_roughness, 0.05)), film);
    p.material.perceptual_roughness = mix(roughness, vegas_val(vv::PUDDLE_ROUGH), standing);
    p.material.metallic *= 1.0 - standing;
    // 0.354: water's own 0.02; `Mirror`: more than that.
    p.material.reflectance = mix(p.material.reflectance, vec3(mix(0.354, 1.6, vegas_val(vv::PUDDLE_MIRROR))), standing);
    // Standing water lies flat over the bumps; rings where the rain lands on it.
    var n = normalize(mix(p.N, face, standing));
    let seen = vegas_val(vv::RINGS_FAR);
    if wet.z > 0.0 && ground && face.y > 0.0 && range < seen && vegas_val(vv::RINGS_ALL) * vegas_val(vv::RINGS_ON) > 0.5 {
        let strength = saturate(max(standing * 2.0, smoothstep(0.85, 1.0, film) * 0.5));
        if strength > 0.0 && open > 0.5 {
            let slope = vegas_ripples(world.xz, wet.z) * (0.175 * vegas_val(vv::PUDDLE_RIPPLE) * vegas_val(vv::RINGS_MUCH) * strength * (1.0 - smoothstep(0.7 * seen, seen, range)));
            n = normalize(n + vec3(slope.x, 0.0, slope.y));
        }
    }
    p.N = n;
    p.specular_occlusion = mix(p.specular_occlusion, sky_weight, standing);
    return p;
}

// How much snow lies at a spot: the same all over, or by the map that keeps it spot by spot
// (vegas_weather.rs `Drifts`: `marks[7]`, a byte for each cell from `ink[1280]`).
@if(NVF_VEGAS_FRAME) fn vegas_snow_cell(cell: vec2<i32>) -> f32 {
    let c = clamp(cell, vec2(0), vec2(63));
    let i = u32(c.x + 64 * c.y);
    return f32((globals.vegas.ink[1280u + i / 16u][(i / 4u) % 4u] >> (8u * (i % 4u))) & 255u) / 255.0;
}

@if(NVF_VEGAS_FRAME) fn vegas_snow_amount(world: vec3<f32>) -> f32 {
    let map = globals.vegas.marks[7];
    if map.w < 0.5 {
        return globals.vegas.snow.x;
    }
    let g = world.xz * map.z - 0.5 - map.xy;
    let edge = saturate((31.0 - max(abs(g.x - 31.5), abs(g.y - 31.5))) / 4.0);
    if edge <= 0.0 {
        return map.w - 1.0;
    }
    let lo = vec2<i32>(floor(g));
    let f = g - floor(g);
    let here = mix(mix(vegas_snow_cell(lo), vegas_snow_cell(lo + vec2(1, 0)), f.x), mix(vegas_snow_cell(lo + vec2(0, 1)), vegas_snow_cell(lo + vec2(1, 1)), f.x), f.y);
    return mix(map.w - 1.0, here, edge);
}

// How much of it `vegas_snow` laid here, for the tracks in it (vegas_marks.wesl `vegas_tracks`).
@if(NVF_VEGAS_FRAME) var<private> vegas_snow_here: f32 = 0.0;

// Snow lying on what faces the sky (SnowAccumulation.fx.hlsl, its colour and pace; the shape
// is this port's own): the low and level spots first, nothing under a roof.
@if(NVF_VEGAS_FRAME) fn vegas_snow(bare: PbrInput, height: f32) -> PbrInput {
    var p = bare;
    let face = normalize(p.world_normal);
    let up = smoothstep(0.55, 0.85, mix(face.y, p.N.y, 0.35));
    if up <= 0.0 {
        return p;
    }
    let world = p.world_position.xyz;
    var patchy = 0.55 * wet_noise(world.xz / 95.0) + 0.3 * wet_noise(world.xz / 27.0 + 7.0) + 0.15 * select(height, 0.5, height < 0.0);
    patchy = select(0.1, patchy, vegas_val(vv::SNOW_LOOK) > 0.5);
    let cover = smoothstep(0.0, 0.22, vegas_snow_amount(world) * 1.25 - patchy) * up * vegas_open_sky(world, face);
    vegas_snow_here = cover;
    p.material.base_color = vec4(mix(p.material.base_color.rgb, min(vegas_colour(vv::SNOW_RED) * vegas_val(vv::SNOW_SUN), vec3(1.5)), cover), p.material.base_color.a);
    p.material.perceptual_roughness = mix(p.material.perceptual_roughness, 0.85, cover);
    p.material.metallic *= 1.0 - cover;
    p.material.reflectance = mix(p.material.reflectance, vec3(0.4), cover);
    p.N = normalize(mix(p.N, face, 0.75 * cover));
    return p;
}

// Drops on objects, people and what is held (`HudRain`). Its drop texture is another mod's, so
// each drop here is a dome in its own cell, about as big. `units` is how many game units one unit
// of texture coordinates covers, `pixel` how much of it a pixel does, `along_u` and `along_v` the
// surface's directions along them.
@if(NVF_VEGAS_FRAME) fn vegas_drop_layer(at: vec2<f32>, speed: f32, threshold: f32) -> vec3<f32> {
    let cell = floor(at);
    let a = wet_hash(cell + 5.3);
    let b = wet_hash(cell + 37.9);
    let c = wet_hash(cell + 71.7);
    let d = (at - cell - (0.32 + 0.36 * vec2(a, b))) / (0.12 + 0.18 * c);
    let life = 1.0 - fract(c * 7.31 + a + globals.time * 1.5 * speed * vegas_val(vv::DROPS_SPEED));
    let strength = saturate(life * saturate(1.0 - dot(d, d)) - threshold);
    return vec3(d * strength, strength);
}

@if(NVF_VEGAS_FRAME) fn vegas_drops(dry: PbrInput, uv: vec2<f32>, units: f32, pixel: f32, along_u: vec3<f32>, along_v: vec3<f32>) -> PbrInput {
    var p = dry;
    let face = normalize(p.world_normal);
    // Cells of about 0.4 units (a twentieth of DropSize), a whole power of two to the texture's
    // own size.
    let cells = exp2(round(log2(max(units, 1e-3) / (0.05 * vegas_val(vv::DROPS_SIZE)))));
    let near = 1.0 - smoothstep(0.2, 0.6, pixel * cells);
    let up = saturate(face.y + 0.2);
    if near * up * vegas_val(vv::DROPS_ON) <= 0.0 {
        return p;
    }
    let wet = globals.vegas.wet.w * vegas_open_sky(p.world_position.xyz, face);
    if wet <= 0.0 {
        return p;
    }
    let threshold = mix(1.0, 0.95 - 1.2 * vegas_val(vv::DROPS_MANY), saturate(wet * 1.5));
    var drops = vegas_drop_layer(uv * cells, 0.2, threshold) + vegas_drop_layer((uv * cells + vec2(0.23, 0.46)) * 1.87, 0.1, threshold);
    drops *= near * up * saturate(wet * 2.0);
    let slope = clamp(drops.xy, vec2(-1.0), vec2(1.0)) * vegas_val(vv::DROPS_BEND);
    let tilt = along_u * slope.x + along_v * slope.y;
    if dot(tilt, tilt) > 0.0 {
        p.N = normalize(p.N + tilt);
    }
    p.material.perceptual_roughness = mix(p.material.perceptual_roughness, 0.06, saturate(wet * vegas_val(vv::DROPS_FILM) * near + drops.z * vegas_val(vv::DROPS_GLOSS)));
    p.material.base_color = vec4(p.material.base_color.rgb * (1.0 - vegas_val(vv::DROPS_DARK) * saturate(drops.z * 2.0)), p.material.base_color.a);
    return p;
}

// How far the drops above shift what is seen through them (`Refraction`): each is a small lens.
@if(NVF_VEGAS_FRAME) fn vegas_drop_lens(uv: vec2<f32>, units: f32, pixel: f32, face: vec3<f32>, at: vec3<f32>) -> vec2<f32> {
    let much = vegas_val(vv::DROPS_LENS) * vegas_val(vv::DROPS_ON);
    let cells = exp2(round(log2(max(units, 1e-3) / (0.05 * vegas_val(vv::DROPS_SIZE)))));
    let near = 1.0 - smoothstep(0.2, 0.6, pixel * cells);
    let wet = globals.vegas.wet.w * vegas_open_sky(at, face);
    if much * near * wet <= 0.0 {
        return vec2(0.0);
    }
    let threshold = mix(1.0, 0.95 - 1.2 * vegas_val(vv::DROPS_MANY), saturate(wet * 1.5));
    let drops = vegas_drop_layer(uv * cells, 0.2, threshold) + vegas_drop_layer((uv * cells + vec2(0.23, 0.46)) * 1.87, 0.1, threshold);
    return -drops.xy * (much * near * 0.35 / cells);
}

// Pearl on metal (PBR.hlsl `ApplyPearlescence`): its hue turns with the angle, and grey metal shows
// the colours of a thin film.
@if(NVF_VEGAS_FRAME) fn vegas_pearl(colour: vec3<f32>, cos_v: f32, much: f32, metal: f32) -> vec3<f32> {
    let c = saturate(colour);
    let most = max(c.r, max(c.g, c.b));
    let least = min(c.r, min(c.g, c.b));
    let vivid = saturate(((most - least) / max(most, 1.0e-4) - 0.10) * 3.3333);
    let away = 1.0 - cos_v;
    let turn = -0.95 * much * (0.20 + 0.80 * away);
    let k = vec3(0.57735027);
    let turned = c * cos(turn) + cross(k, c) * sin(turn) + k * dot(k, c) * (1.0 - cos(turn));
    let film = 0.5 + 0.5 * cos(vec3(away * 5.2) + vec3(0.0, 2.094395, 4.18879));
    let light = max(dot(c, vec3(0.2126, 0.7152, 0.0722)), 0.14);
    let thin = mix(c, light * (0.35 + 1.15 * film), saturate(0.22 + 0.78 * away));
    return mix(colour, saturate(mix(thin, turned, vivid)), much * saturate((metal - 0.05) * 2.857));
}

// Gullies in the shading of far slopes (TerrainErosion.hlsl `ErosionLayer`): ridges that run
// downhill, xy their slope and z their height.
@if(NVF_VEGAS_FRAME) fn vegas_gully(at: vec2<f32>, slope: vec2<f32>, spacing: f32) -> vec3<f32> {
    let down = slope / max(length(slope), 1e-5);
    let across = vec2(-down.y, down.x);
    let place = at / spacing;
    let cell = floor(place);
    let inside = place - cell;
    var sum = vec4(0.0);
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let offset = vec2(f32(x), f32(y));
            let point = inside - offset - vec2(wet_hash(cell + offset), wet_hash(cell + offset + 57.3));
            let weight = exp(-2.0 * dot(point, point));
            let phase = 6.2831853 * dot(point, across);
            sum += vec4(-sin(phase) * 6.2831853 * across, cos(phase), 1.0) * weight;
        }
    }
    return vec3(sum.xy / spacing, sum.z) / sum.w;
}

// The far land by the menu: gullies on its slopes (`Terrain.Erosion`), patches (`Terrain.LOD`) and
// its brightness and gamma (`Terrain.LODBlending`).
@if(NVF_VEGAS_FRAME) fn vegas_far_land(given: PbrInput, pixel: f32) -> PbrInput {
    var p = given;
    let world = p.world_position.xyz;
    var c = max(p.material.base_color.rgb, vec3(0.0));
    if vegas_val(vv::FAR_ON) > 0.5 {
        c = pow(c * pow(vegas_val(vv::FAR_LIGHT), 2.2), vec3(vegas_val(vv::FAR_GAMMA)));
    }
    let patches = vegas_val(vv::FAR_NOISE) - 0.7;
    if abs(patches) > 0.001 || abs(vegas_val(vv::FAR_NOISE_SIZE) - 2.7) > 0.001 {
        // 0.7 at 2.7 is the far land as it was made; more or less stands out or fades.
        let at = world.xz * vegas_val(vv::FAR_NOISE_SIZE) / 5400.0;
        c *= 1.0 + (0.6 * wet_noise(at) + 0.4 * wet_noise(at * 3.1 + 5.7) - 0.5) * vegas_val(vv::FAR_NOISE);
    }
    if vegas_val(vv::GULLY_ON) * vegas_val(vv::GULLY_DEEP) > 0.0 {
        let n = normalize(p.N);
        let slope = -n.xz / max(n.y, 0.1);
        let far = smoothstep(vegas_val(vv::GULLY_NEAR), max(vegas_val(vv::GULLY_FAR), vegas_val(vv::GULLY_NEAR) + 1.0), distance(view.world_position, world));
        let fine = vegas_val(vv::GULLY_FINE);
        let layers = mix(1.0, mix(4.0, 6.0, fine), far);
        let least = mix(4.0, mix(4.0, 2.0, fine), far);
        let kept = mix(vegas_val(vv::GULLY_LEAST), 1.0, far);
        var turned = slope;
        var spacing = vegas_val(vv::GULLY_WIDE);
        var strength = vegas_val(vv::GULLY_DEEP) * 0.12 * spacing * kept * saturate(length(slope) * 2.5);
        var sum = vec2(0.0);
        for (var i = 0; i < 6; i += 1) {
            let fade = saturate(spacing / max(least * pixel, 1e-3) - 1.0) * saturate(layers - f32(i));
            if fade <= 0.0 {
                break;
            }
            let layer = vegas_gully(world.xz, turned, spacing);
            turned += layer.xy * (strength * fade);
            sum += vec2(layer.z, 1.0) * (strength * fade);
            spacing *= 0.5;
            strength *= 0.5;
        }
        if sum.y > 0.0 {
            c *= 1.0 - saturate(-sum.x / sum.y) * kept * vegas_val(vv::GULLY_DARK);
            p.N = normalize(vec3(-turned.x, 1.0, -turned.y));
        }
    }
    p.material.base_color = vec4(c, p.material.base_color.a);
    return p;
}
