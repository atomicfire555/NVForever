use crate::{
    extract_resource::ExtractResource,
    render_resource::{ShaderType, UniformBuffer},
    renderer::{RenderDevice, RenderQueue},
    Extract, ExtractSchedule, GpuResourceAppExt, Render, RenderApp, RenderSystems,
};
use bevy_app::{App, Plugin};
use bevy_diagnostic::FrameCount;
use bevy_ecs::prelude::*;
use bevy_reflect::prelude::*;
use bevy_shader::load_shader_library;
use bevy_math::{UVec4, Vec4};
use bevy_time::Time;

pub struct GlobalsPlugin;

impl Plugin for GlobalsPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "globals.wesl");
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app
                .init_gpu_resource::<GlobalsBuffer>()
                .init_resource::<Time>()
                .add_systems(ExtractSchedule, (extract_frame_count, extract_time))
                .add_systems(
                    Render,
                    prepare_globals_buffer.in_set(RenderSystems::PrepareResources),
                );
        }
    }
}

fn extract_frame_count(mut commands: Commands, frame_count: Extract<Res<FrameCount>>) {
    commands.insert_resource(**frame_count);
}

fn extract_time(mut commands: Commands, time: Extract<Res<Time>>, weather: Extract<Option<Res<SurfaceWeather>>>, field: Extract<Option<Res<SurfaceField>>>, vegas: Extract<Option<Res<VegasFrame>>>) {
    match vegas.as_deref() {
        Some(v) => commands.insert_resource(*v),
        None => commands.remove_resource::<VegasFrame>(),
    }
    if let Some(active) = field.as_deref().filter(|f| f.params.w > 0.) {
        commands.insert_resource(*active);
    } else {
        commands.remove_resource::<SurfaceField>();
    }
    commands.insert_resource(weather.as_deref().copied().unwrap_or_default());
    commands.insert_resource(**time);
}

/// Contains global values useful when writing shaders.
/// NVForever uses the fourth word for per-frame surface weather.
#[derive(Default, Clone, Resource, ExtractResource, Reflect, ShaderType)]
#[reflect(Resource, Default, Clone)]
#[extract_app(RenderApp)]
pub struct GlobalsUniform {
    /// The time since startup in seconds.
    /// Wraps to 0 after 1 hour.
    time: f32,
    /// The delta time since the previous frame in seconds
    delta_time: f32,
    /// Frame count since the start of the app.
    /// It wraps to zero when it reaches `u32::MAX`.
    frame_count: u32,
    surface_weather: u32,
    weather_params: Vec4,
    weather_grid: Vec4,
    weather_cells: [[UVec4; 16]; 16],
    weather_impulses: [Vec4; 8],
    weather_radii: [Vec4; 2],
    /// NVForever: what Vegas Shaders' effects read each frame ([`VegasFrame`]).
    vegas: VegasFrame,
}

/// [design] Wetness and rainfall packed as two UNORM16 values. Zero for dry views.
#[derive(Resource, Clone, Copy, Default)]
pub struct SurfaceWeather(pub u32);

/// [design] A camera-local, world-anchored window. Rows of 16 have the same
/// uniform layout as 256 consecutive vec4<u32>s. All-zero disables the field.
#[derive(Resource, Clone, Copy, Default)]
pub struct SurfaceField {
    pub params: Vec4,
    pub grid: Vec4,
    pub cells: [[UVec4; 16]; 16],
    pub impulses: [Vec4; 8],
    pub radii: [Vec4; 2],
}

/// Cells of the rain cover along one side, and the `vec4<u32>`s that hold them (two
/// UNORM16 to a word).
pub const RAIN_COVER_SIDE: usize = 48;
pub const RAIN_COVER_WORDS: usize = RAIN_COVER_SIDE * RAIN_COVER_SIDE / 8;

/// The `vec4<f32>`s that hold the port's adjustable values (nvf_assets `vegas_values::FOURS`).
pub const VEGAS_FOURS: usize = 384;

/// The `vec4<f32>`s of what comes and goes: footprints, blood ([`VegasFrame::marks`]).
pub const VEGAS_MARKS: usize = 512;

/// The `vec4<u32>`s of the small height maps among them: pools of blood, the snow round the
/// player ([`VegasFrame::ink`]).
pub const VEGAS_INK: usize = 1536;

/// NVForever: what the ported Vegas Shaders effects read each frame (`vegas_grass.rs`,
/// `vegas_weather.rs`). All zero: nothing bends and nothing is wet.
#[derive(Resource, Clone, Copy, Reflect, ShaderType)]
pub struct VegasFrame {
    /// Grass pushed aside by the player, this frame and the last: xyz the centre (world
    /// space), w the push per unit of height above the plant's foot.
    pub bend: Vec4,
    pub bend_before: Vec4,
    /// x: how wet the rain has made things; y: the puddles' water level; z: how hard it rains;
    /// w: how wet objects are for the drops on them.
    pub wet: Vec4,
    /// x: how deep snow lies on open ground, 0 to 1; y: how much of a night it is; z: 1 indoors;
    /// w: 1 while the menu changes how materials look (terrain_pbr.wesl `vegas_tuned`).
    pub snow: Vec4,
    /// x: how hard a sandstorm blows, 0 to 1; y: what the sun on things is times for
    /// grass (the image space's Grass Dimmer in place of its Sunlight Dimmer); z: what it is times for
    /// the effects that take the weather's own sunlight; w: as y for the leaves of trees (Tree Dimmer).
    pub air: Vec4,
    /// What the port's other effects need by the frame (nvforever vegas_*.rs say which).
    pub more: [Vec4; 4],
    /// The rain cover: x, y the window's lowest cell (world x and z, in cells), z the height the
    /// cells are relative to, w 1 with a map.
    pub cover_at: Vec4,
    /// The highest surface over each cell, at (cell x mod side) + side * (cell z mod side): a
    /// share of 8192 units, from 4096 under `cover_at.z`. 0: nothing there.
    pub cover: [UVec4; RAIN_COVER_WORDS],
    /// The effects' adjustable values, four to a vector (nvf_assets `vegas_values`).
    pub values: [Vec4; VEGAS_FOURS],
    /// What comes and goes in the world: where each kind stands is nvforever vegas_marks.rs's to
    /// say.
    pub marks: [Vec4; VEGAS_MARKS],
    /// Small height maps, sixteen UNORM8 cells to a vector (vegas_marks.rs).
    pub ink: [UVec4; VEGAS_INK],
}

impl Default for VegasFrame {
    fn default() -> Self {
        Self { bend: Vec4::ZERO, bend_before: Vec4::ZERO, wet: Vec4::ZERO, snow: Vec4::ZERO, air: Vec4::new(0.0, 1.0, 1.0, 1.0), more: [Vec4::ZERO; 4], cover_at: Vec4::ZERO, cover: [UVec4::ZERO; RAIN_COVER_WORDS], values: [Vec4::ZERO; VEGAS_FOURS], marks: [Vec4::ZERO; VEGAS_MARKS], ink: [UVec4::ZERO; VEGAS_INK] }
    }
}

/// The buffer containing the [`GlobalsUniform`]
#[derive(Resource, Default)]
pub struct GlobalsBuffer {
    pub buffer: UniformBuffer<GlobalsUniform>,
}

fn prepare_globals_buffer(
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    mut globals_buffer: ResMut<GlobalsBuffer>,
    time: Res<Time>,
    frame_count: Res<FrameCount>,
    weather: Res<SurfaceWeather>,
    field: Option<Res<SurfaceField>>,
    vegas: Option<Res<VegasFrame>>,
) {
    let buffer = globals_buffer.buffer.get_mut();
    buffer.time = time.elapsed_secs_wrapped();
    buffer.delta_time = time.delta_secs();
    buffer.frame_count = frame_count.0;
    buffer.surface_weather = weather.0;
    // [design] On dry frames only the original four words change. Allocate
    // once through encase, and clear the full tail once after deactivation.
    // NVForever with Vegas Shaders: its values follow the field and are written with the whole.
    if field.is_none() && buffer.weather_params.w == 0. && vegas.is_none() {
        let header = [buffer.time.to_bits(), buffer.delta_time.to_bits(),
            buffer.frame_count, buffer.surface_weather];
        if let Some(gpu) = globals_buffer.buffer.buffer() {
            render_queue.write_buffer(gpu, 0, bytemuck::cast_slice(&header));
            return;
        }
    }
    let buffer = globals_buffer.buffer.get_mut();
    let field = field.as_deref().copied().unwrap_or_default();
    buffer.weather_params = field.params;
    buffer.weather_grid = field.grid;
    buffer.weather_cells = field.cells;
    buffer.weather_impulses = field.impulses;
    buffer.weather_radii = field.radii;
    buffer.vegas = vegas.as_deref().copied().unwrap_or_default();

    globals_buffer
        .buffer
        .write_buffer(&render_device, &render_queue);
}
