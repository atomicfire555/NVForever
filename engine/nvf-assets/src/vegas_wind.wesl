// The gusts of Vegas Shaders' field wind [UNOFFICIAL port of GrassWind.hlsl and PlantWind.hlsl;
// docs/design/vegas-shaders.md "Wind"]: fronts that roll over the land along the wind, broken
// into patches. Grass, bushes and leaves take the same ones, so that a gust goes through all of
// them together. Nothing here reads a binding: the depth passes use it too.

// How hard a gust blows at a place (world x and z), 0 between fronts and 1 at a crest. `way`: the
// wind's; `per`: 2 pi over the distance between fronts; `clock`: 0 to 8 pi.
fn vegas_gust(at: vec2<f32>, way: vec2<f32>, per: f32, clock: f32) -> f32 {
    let k = way * per;
    let along = dot(at, k);
    let front = 0.5 + 0.5 * sin(clock * 0.25 - along);
    return front * front * (0.75 + 0.25 * sin(clock * 0.25 - 0.5 * (along + at.x * k.y - at.y * k.x)));
}

// How far a blade `high` over its root is moved: `swing` of the engine's own sway, a gust's lean and
// the tuft's own quiver, all of the sway's `size`. It bends and does not stretch.
fn vegas_field(at: vec2<f32>, way: vec2<f32>, per: f32, clock: f32, swing: f32, lean: f32, quiver: f32, seed: f32, size: f32, high: f32) -> vec3<f32> {
    let turn = 2.0 * clock + seed + (at.x + at.y) * 0.0078125;
    let on = (swing + lean * vegas_gust(at, way, per, clock) + quiver * sin(turn)) * size;
    let across = quiver * 0.5 * cos(turn) * size;
    let h = max(high, 1.0e-3);
    return vec3(way.x * on - way.y * across, -min((on * on + across * across) * 0.5 / h, h), way.y * on + way.x * across);
}
