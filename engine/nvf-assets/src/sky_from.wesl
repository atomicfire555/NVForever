// Where the sky begins (nvforever sky.rs, `SKY_DEPTH_FROM` and `sky_from`, the Rust side). The sky's dome is a mesh
// with a depth of its own, twice as far off at the horizon as overhead, and the distant land's farthest mountains
// stand farther than its top. So how far off something is does not say whether it is the sky, but that and the way
// it is seen do.

// The dome's nearest point, overhead, less a tenth. The same value as sky.rs `SKY_DEPTH_FROM`.
const SKY_OVERHEAD: f32 = 157500.0;

// How far off the sky begins along a way that rises by `up` (its y, of length 1): on or inside a dome of any round or
// straight-sided form through those two points.
fn sky_from(up: f32) -> f32 {
    return 2.0 * SKY_OVERHEAD / (sqrt(max(1.0 - up * up, 0.0)) + 2.0 * abs(up));
}
