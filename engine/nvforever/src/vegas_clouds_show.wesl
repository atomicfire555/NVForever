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
    // The camera the picture was made by: its right and up (w: the projection's scales) and its
    // back; w how much of it other views see (the water's mirror: `WaterReflections`).
    right: vec4<f32>,
    up: vec4<f32>,
    back: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(0) var clouds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clouds_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var<uniform> show: Show;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let here = (in.position.xy - view.viewport.xy) / view.viewport.zw;
    // Where the way looked along lies on that camera's picture: here, but in another view.
    let way = in.world_position.xyz - view.world_position.xyz;
    let ahead = -dot(way, show.back.xyz);
    let there = vec2(dot(way, show.right.xyz) * show.right.w, -dot(way, show.up.xyz) * show.up.w) / max(ahead, 1.0e-4) * 0.5 + 0.5;
    let own = ahead > 0.0 && all(abs(there - here) < vec2(0.004));
    let uv = select(there, here, own);
    var c = textureSampleLevel(clouds, clouds_sampler, uv, 0.0);
    if !own {
        let border = min(uv, 1.0 - uv);
        let seen = select(0.0, saturate(min(border.x, border.y) * 8.0), ahead > 0.0) * show.back.w;
        c = mix(vec4(0.0, 0.0, 0.0, 1.0), c, seen);
    }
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
