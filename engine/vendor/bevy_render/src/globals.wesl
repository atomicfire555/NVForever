@if(NVF_VEGAS_FRAME)
struct VegasFrame {
    bend: vec4<f32>,
    bend_before: vec4<f32>,
    wet: vec4<f32>,
    snow: vec4<f32>,
    air: vec4<f32>,
    more: array<vec4<f32>, 4>,
    cover_at: vec4<f32>,
    cover: array<vec4<u32>, 288>,
    // The effects' adjustable values (nvf_assets vegas_values.wesl names them).
    values: array<vec4<f32>, 384>,
    // What comes and goes in the world (nvforever vegas_marks.rs).
    marks: array<vec4<f32>, 512>,
    ink: array<vec4<u32>, 1536>,
}

struct Globals {
    /// The time since startup in seconds
    /// Wraps to 0 after 1 hour.
    time: f32,
    /// The delta time since the previous frame in seconds
    delta_time: f32,
    /// Frame count since the start of the app.
    /// It wraps to zero when it reaches the maximum value of a u32.
    frame_count: u32,
    @if(!NVF_SURFACE_WEATHER && (SIXTEEN_BYTE_ALIGNMENT || NVF_VEGAS_FRAME))
    _webgl2_padding: f32,
    @if(NVF_SURFACE_WEATHER)
    // NVForever surface wetness and rain, packed as two UNORM16 values.
    surface_weather: u32,
    @if(NVF_SURFACE_WEATHER || NVF_VEGAS_FRAME) weather_params: vec4<f32>,
    @if(NVF_SURFACE_WEATHER || NVF_VEGAS_FRAME) weather_grid: vec4<f32>,
    @if(NVF_SURFACE_WEATHER || NVF_VEGAS_FRAME) weather_cells: array<vec4<u32>, 256>,
    @if(NVF_SURFACE_WEATHER || NVF_VEGAS_FRAME) weather_impulses: array<vec4<f32>, 8>,
    @if(NVF_SURFACE_WEATHER || NVF_VEGAS_FRAME) weather_radii: array<vec4<f32>, 2>,
    // After the weather field, which stands here whenever these do (Rust writes both).
    // NVForever: what the ported Vegas Shaders effects read (globals.rs `VegasFrame`).
    @if(NVF_VEGAS_FRAME)
    vegas: VegasFrame,
};
