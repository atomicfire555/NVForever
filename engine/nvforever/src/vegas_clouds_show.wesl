// Vegas Shaders' clouds on the sky (vegas_clouds.rs): the kept picture laid over the sky before
// anything else that is see-through, premultiplied: its light, and how much of the sky it hides.

import bevy_pbr::render::forward_io::VertexOutput;
import bevy_pbr::render::mesh_view_bindings::view;
import nvf_assets::tone_input::to_tonemap_input_each;

struct Show {
    // The light's way; w: the tone curve the sky's display values are turned through, below 0
    // for linear light (Physical lighting).
    sun: vec4<f32>,
    // x: brightness.
    look: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var clouds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clouds_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> show: Show;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    let c = textureSampleLevel(clouds, clouds_sampler, uv, 0.0);
    var light = max(c.rgb, vec3(0.0)) * show.look.x;
    if show.sun.w >= 0.0 {
        let hides = max(1.0 - c.a, 1.0e-3);
        light = to_tonemap_input_each(min(light / hides, vec3(1.0)), show.sun.w) * hides;
    }
    // The sun's disc is far brighter than the sky: thick cloud hides it whole.
    let disc = smoothstep(0.9990, 0.9996, dot(normalize(in.world_position.xyz - view.world_position.xyz), show.sun.xyz));
    let through = c.a * mix(1.0, smoothstep(0.02, 0.20, c.a), disc);
    return vec4(light, 1.0 - through);
}
