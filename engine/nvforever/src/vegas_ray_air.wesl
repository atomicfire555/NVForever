// The light in the air by rays through the whole scene (UNOFFICIAL port of Vegas Shaders'
// RtFogVisibility.comp and `SunVisibility` of VolumetricLight.glsl; vegas_ray_air.rs): in place of
// the first pass of vegas_light.wesl's SHAFTS, what that writes: r the air the sun lights, g all of
// it. The original asks a grid of the air, one column for 16 by 16 pixels and 64 deep, a ray or
// two a cell; here each half-size pixel casts as many, at depths taken where the most of the air
// that is seen lies, and the smoothing that follows evens them out.

import nvf_assets::vegas_values as vv;
import nvforever::vegas_light::{val, l, depth, depth_of, place, noise, eye_at, sun_of, lit_at, cloud_over};
import nvforever::vegas_rays::{rays, clear_way, SHADES};
enable wgpu_ray_query;

@group(3) @binding(0) var out: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn ray_pass(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out);
    if any(id.xy >= size) {
        return;
    }
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let deep = min(depth_of(vec2<i32>(uv * vec2<f32>(textureDimensions(depth)))), l.air.w);
    let one = place(uv, 1.0);
    let ray = l.right.xyz * one.x + l.up.xyz * one.y - l.back.xyz;
    let long = length(ray);
    let eye = eye_at();
    let sigma = l.air.z * long;
    // The dust thins upward (the wide look).
    let thins = max(sigma + max(ray.y, 0.0) * l.wide.x, 1.0e-9);
    // All that is seen of the air there, up to `deep`.
    let seen = 1.0 - exp(-thins * deep);
    let light = sun_of();
    // The wide look is traced all the way.
    let wide = l.wide.z > 0.0;
    let range = select(val(vv::RAY_AIR_FAR), l.air.w * long, wide);
    let fade = select(max(val(vv::RAY_AIR_FADE), 1.0), 1.0, wide);
    let count = clamp(i32(val(vv::RAY_AIR_RAYS) + 0.5), 1, 8);
    let turn = noise(vec2<f32>(id.xy)).x;
    var lit = 0.0;
    for (var i = 0; i < count; i += 1) {
        let share = (f32(i) + turn) / f32(count);
        // (Thin air is seen evenly along the way: no logarithm of what is nearly 1.)
        let t = select(-log(max(1.0 - share * seen, 1.0e-6)) / thins, share * deep, seen < 1.0e-3);
        let at = eye + ray * t;
        let by_rays = saturate((range - t * long) / fade);
        var clear = 0.0;
        if by_rays > 0.0 && l.sun.y > 0.0 {
            clear += by_rays * select(0.0, 1.0, clear_way(at - rays.origin.xyz, l.sun.xyz, 0.0, val(vv::RAY_AIR_LONG), SHADES));
        }
        if by_rays < 1.0 {
            clear += (1.0 - by_rays) * select(1.0, lit_at(u32(max(light, 0)), at, t), light >= 0);
        }
        lit += clear * cloud_over(eye, ray, t);
    }
    let all = seen * sigma / thins;
    textureStore(out, id.xy, vec4(all * lit / f32(count), all, 0.0, 1.0));
}
