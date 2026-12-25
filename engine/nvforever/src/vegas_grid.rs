//! Vegas Shaders' light grid (UNOFFICIAL port of AmbientLight.cpp `RenderGrid` and its
//! `AmbientLightScreen`, `Inject` and `Propagate` passes; vegas_grid.wesl, the passes in
//! vegas_light.wesl `GRID`; docs/design/vegas-shaders.md): 32 x 32 x 16 cells round the eye that
//! remember what light the surfaces seen in them send out and where their walls are, take the
//! lamps' light on those walls, and pass it on from cell to cell; a finer grid a quarter the
//! size beside it. The light lies on the picture before the occlusion, and the reflections read it
//! where a ray finds nothing on screen. The original feeds it by day from a map of what the sun
//! lights; here it is what the screen has shown, by day as by night. Off with `GridBounce` 0.
use crate::fly::FlyCam;
use crate::vegas_light::{LightPipelines, VegasLight};
use bevy::asset::{load_internal_asset, uuid_handle};
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::diagnostic::FrameCount;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin};
use bevy::render::globals::GlobalsBuffer;
use bevy::render::render_resource::binding_types::{texture_2d, uniform_buffer};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d, LoadOp, Operations, PipelineCache, RenderPassColorAttachment,
    RenderPassDescriptor, RenderPipeline, ShaderStages, ShaderType, StoreOp, TextureDescriptor, TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::texture::{CachedTexture, FallbackImageZero, TextureCache};
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;

const SHADER: Handle<Shader> = uuid_handle!("5b8f0c2e-6d53-4f0b-9b0e-7d3a5f1c9a44");
const CELLS: Vec3 = Vec3::new(32.0, 32.0, 16.0);
const LAMPS: usize = 32;
const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const PASSES: [&[&str]; 5] = [&["SCREEN"], &["INJECT"], &["SPREAD", "FIRST"], &["SPREAD"], &["APPLY"]];

/// vegas_grid.wesl `Grid`.
#[derive(Component, ExtractComponent, Clone, Copy, Debug, ShaderType)]
#[extract_app(bevy::render::RenderApp)]
pub struct Grid {
    origin: Vec4,
    origin1: Vec4,
    shift: Vec4,
    shift1: Vec4,
    lamps_in: Vec4,
    lamps: [Vec4; LAMPS],
    lamp_light: [Vec4; LAMPS],
}

impl Default for Grid {
    fn default() -> Self {
        Grid { origin: Vec4::ZERO, origin1: Vec4::ZERO, shift: Vec4::ZERO, shift1: Vec4::ZERO, lamps_in: Vec4::ZERO, lamps: [Vec4::ZERO; LAMPS], lamp_light: [Vec4::ZERO; LAMPS] }
    }
}

/// Whether the grid is on: part of Ambient Light.
pub fn wanted() -> bool {
    P::AmbientOn.on() && P::GridMuch.v() > 0.0 && nvf_assets::authored::physical_pbr()
}

/// The corner of the grid with cells of `size` round an eye, in whole cells of the world (the
/// grid's own axes: x, z, up).
fn corner(eye: Vec3, size: f32) -> Vec3 {
    (Vec3::new(eye.x, eye.z, eye.y) / size).floor() - (CELLS * 0.5)
}

/// Where the grids were last frame: the frame, each one's corner and cell size.
#[derive(Default)]
struct Was(Option<(u32, [(Vec3, f32); 2])>);

#[allow(clippy::type_complexity)]
fn follow(
    mut commands: Commands,
    mut was: Local<Was>,
    frames: Res<FrameCount>,
    sky: Option<Res<crate::sky::SkyState>>,
    points: Query<(&GlobalTransform, &PointLight, Option<&InheritedVisibility>)>,
    mut cams: Query<(Entity, &GlobalTransform, Option<&mut Grid>), (With<FlyCam>, With<VegasLight>)>,
    off: Query<Entity, (With<Grid>, Without<VegasLight>)>,
) {
    for e in &off {
        commands.entity(e).remove::<Grid>();
    }
    for (e, gt, grid) in &mut cams {
        if !wanted() {
            if grid.is_some() {
                commands.entity(e).remove::<Grid>();
            }
            continue;
        }
        let eye = gt.translation();
        let at = Vec3::new(eye.x, eye.z, eye.y);
        let size = P::GridCell.v().max(50.0);
        let sizes = [size, if P::GridFine.on() { size * 0.25 } else { 0.0 }];
        let corners = sizes.map(|s| if s > 0.0 { (corner(eye, s), s) } else { (Vec3::ZERO, 0.0) });
        let old = was.0.filter(|(f, _)| f.wrapping_add(1) == frames.0).map(|(_, c)| c);
        was.0 = Some((frames.0, corners));
        let origin = |i: usize| (corners[i].0 * corners[i].1 - at).extend(corners[i].1);
        let shift = |i: usize| match old {
            Some(old) if old[i].1 == corners[i].1 => (corners[i].0 - old[i].0).extend(1.0),
            _ => Vec4::ZERO,
        };
        let mut now = Grid { origin: origin(0), origin1: origin(1), shift: shift(0), shift1: shift(1), ..default() };
        // The lamps nearest the eye that reach into it, indoors and by night.
        let dark = sky.as_deref().is_some_and(|s| s.interior.is_some() || fnv_world::sky::day_factor(&s.climate, s.hour) < 0.5);
        if dark && P::GridWalls.on() && P::GridLamps.v() > 0.0 {
            let far = size * 16.0;
            let mut near: Vec<(Vec3, f32, Vec3)> = points
                .iter()
                .filter(|(_, l, seen)| l.intensity > 0.0 && seen.is_none_or(|v| v.get()))
                .map(|(g, l, _)| {
                    let c = l.color.to_linear();
                    (g.translation() - eye, l.range, Vec3::new(c.red, c.green, c.blue))
                })
                .filter(|(at, reach, _)| *reach > 0.0 && at.length() - reach < far)
                .collect();
            near.sort_by(|a, b| a.0.length_squared().total_cmp(&b.0.length_squared()));
            near.truncate(LAMPS);
            for (i, (at, reach, light)) in near.iter().enumerate() {
                now.lamps[i] = at.extend(*reach);
                now.lamp_light[i] = (*light / light.max_element().max(1e-4)).extend(0.0);
            }
            now.lamps_in = Vec4::new(near.len() as f32, P::GridLamps.v(), 0.0, 0.0);
        }
        now.lamps_in.z = P::GridMuch.v();
        match grid {
            Some(mut g) => *g = now,
            None => {
                commands.entity(e).insert(now);
            }
        }
    }
}

/// The world camera's grid as the shaders read it, or one that is off (`origin.w` 0).
#[derive(Resource, Default)]
pub struct GridUniform(pub UniformBuffer<Grid>);

#[derive(Resource)]
struct GridPipelines {
    layout: BindGroupLayoutDescriptor,
    ids: HashMap<bool, [CachedRenderPipelineId; 5]>,
}

/// The grid's pictures: what the screen has shown (light, colour, walls; last frame's and this
/// one's), the walls that stop light, and the light on its way and all of it, with their colours,
/// by turns.
#[derive(Component)]
pub struct GridView {
    pipelines: [CachedRenderPipelineId; 5],
    seen: [[CachedTexture; 3]; 2],
    walls: CachedTexture,
    light: [[CachedTexture; 4]; 2],
    /// Which of `light` holds the end of it.
    last: usize,
}

impl GridView {
    pub fn light(&self) -> &TextureView {
        &self.light[self.last][1].default_view
    }

    pub fn colour(&self) -> &TextureView {
        &self.light[self.last][3].default_view
    }
}

fn steps() -> usize {
    P::GridSteps.v().clamp(1.0, 16.0) as usize
}

fn init(mut commands: Commands) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let layout = BindGroupLayoutDescriptor::new(
        "vegas_grid_layout",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (uniform_buffer::<Grid>(false), picture(), picture(), picture(), picture(), picture())),
    );
    commands.insert_resource(GridPipelines { layout, ids: HashMap::default() });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn prepare(
    mut commands: Commands,
    (cache, device, queue): (Res<PipelineCache>, Res<RenderDevice>, Res<RenderQueue>),
    light: Res<LightPipelines>,
    mut pipelines: ResMut<GridPipelines>,
    mut uniform: ResMut<GridUniform>,
    mut textures: ResMut<TextureCache>,
    frames: Res<FrameCount>,
    views: Query<(Entity, &Grid, &Msaa), With<ViewTarget>>,
    stale: Query<Entity, (With<GridView>, Without<Grid>)>,
) {
    for e in &stale {
        commands.entity(e).remove::<GridView>();
    }
    uniform.0.set(views.iter().next().map_or_else(Grid::default, |(_, g, _)| *g));
    uniform.0.write_buffer(&device, &queue);
    for (entity, _, msaa) in &views {
        let multi = msaa.samples() > 1;
        let ids = match pipelines.ids.get(&multi) {
            Some(ids) => *ids,
            None => {
                let (layouts, base, _) = light.shared();
                let ids = PASSES.map(|defs| {
                    let mut d = base.clone();
                    d.label = Some("vegas_grid_pipeline".into());
                    d.layout = vec![layouts[multi as usize].clone(), pipelines.layout.clone()];
                    if let Some(f) = d.fragment.as_mut() {
                        f.shader_defs.push("GRID".into());
                        f.shader_defs.extend(defs.iter().map(|d| (*d).into()));
                        if multi {
                            f.shader_defs.push("MULTISAMPLED".into());
                        }
                        let count = match defs[0] {
                            "SCREEN" => 3,
                            "APPLY" => 1,
                            _ => 4,
                        };
                        f.targets = vec![Some(ColorTargetState { format: FORMAT, blend: None, write_mask: ColorWrites::ALL }); count];
                    }
                    cache.queue_render_pipeline(d)
                });
                pipelines.ids.insert(multi, ids);
                ids
            }
        };
        let mut cells = |label| {
            textures.get(
                &device,
                TextureDescriptor {
                    label: Some(label),
                    size: Extent3d { width: 256, height: 128, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: FORMAT,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            )
        };
        let one = ["vegas_grid_seen_a0", "vegas_grid_seen_a1", "vegas_grid_seen_a2"].map(&mut cells);
        let two = ["vegas_grid_seen_b0", "vegas_grid_seen_b1", "vegas_grid_seen_b2"].map(&mut cells);
        let seen = if frames.0 & 1 == 0 { [one, two] } else { [two, one] };
        let light = [
            ["vegas_grid_a0", "vegas_grid_a1", "vegas_grid_a2", "vegas_grid_a3"].map(&mut cells),
            ["vegas_grid_b0", "vegas_grid_b1", "vegas_grid_b2", "vegas_grid_b3"].map(&mut cells),
        ];
        commands.entity(entity).insert(GridView { pipelines: ids, seen, walls: cells("vegas_grid_walls"), light, last: steps() & 1 });
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn grid_pass(
    view: ViewQuery<(&ViewTarget, &DynamicUniformIndex<VegasLight>, &GridView, &ViewPrepassTextures, &Msaa)>,
    pipelines: Res<GridPipelines>,
    light: Res<LightPipelines>,
    cache: Res<PipelineCache>,
    (uniforms, uniform): (Res<ComponentUniforms<VegasLight>>, Res<GridUniform>),
    (globals, black): (Res<GlobalsBuffer>, Res<FallbackImageZero>),
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (target, index, gv, prepass, msaa) = view.into_inner();
    let multi = msaa.samples() > 1;
    if target.main_texture_format() != FORMAT || crate::ssao::depth_multisampled(prepass) != Some(multi) {
        return;
    }
    let ready = gv.pipelines.map(|id| cache.get_render_pipeline(id));
    let [Some(screen), Some(inject), Some(first), Some(spread), Some(apply)] = ready else { return };
    let (Some(depth), Some(binding), Some(globals), Some(grid)) = (prepass.depth_only_view(), uniforms.uniforms().binding(), globals.buffer.binding(), uniform.0.binding()) else { return };
    let (layouts, _, sampler) = light.shared();
    let (shared, own) = (cache.get_bind_group_layout(&layouts[multi as usize]), cache.get_bind_group_layout(&pipelines.layout));
    let black = &black.texture_view;
    let mut draw = |pipeline: &RenderPipeline, picture: &TextureView, reads: [&TextureView; 5], to: &[&TextureView]| {
        let group = device.create_bind_group("vegas_grid_shared", &shared, &BindGroupEntries::sequential((picture, sampler, black, depth, globals.clone(), binding.clone())));
        let cells = device.create_bind_group("vegas_grid", &own, &BindGroupEntries::sequential((grid.clone(), reads[0], reads[1], reads[2], reads[3], reads[4])));
        let ops = Operations { load: LoadOp::Clear(LinearRgba::NONE.into()), store: StoreOp::Store };
        let to: Vec<_> = to.iter().map(|view| Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops })).collect();
        let mut pass = ctx.command_encoder().begin_render_pass(&RenderPassDescriptor {
            label: Some("vegas_grid_pass"),
            color_attachments: &to,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[index.index()]);
        pass.set_bind_group(1, &cells, &[]);
        pass.draw(0..3, 0..1);
    };
    fn all<const N: usize>(t: &[CachedTexture; N]) -> [&TextureView; N] {
        std::array::from_fn(|i| &t[i].default_view)
    }
    let (old, new) = (all(&gv.seen[0]), all(&gv.seen[1]));
    let light = [all(&gv.light[0]), all(&gv.light[1])];
    let walls = &gv.walls.default_view;
    draw(screen, target.main_texture_view(), [old[0], old[1], old[2], black, black], &new);
    // (The walls in the place of all the light there is, which the first step starts anew.)
    draw(inject, black, [new[0], new[1], new[2], black, black], &[light[0][0], walls, light[0][2], light[0][3]]);
    for i in 0..steps() {
        let (from, to) = (light[i & 1], light[1 - (i & 1)]);
        draw(if i == 0 { first } else { spread }, black, [walls, from[0], if i == 0 { black } else { from[1] }, from[2], from[3]], &to);
    }
    let post = target.post_process_write();
    draw(apply, post.source, [gv.light(), gv.colour(), black, black, black], &[post.destination]);
}

pub struct VegasGridPlugin;

impl Plugin for VegasGridPlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, SHADER, "vegas_grid.wesl", |s, _| Shader::from_wesl(s, "embedded://nvforever/vegas_grid.wesl"));
        app.add_plugins(ExtractComponentPlugin::<Grid>::default()).add_systems(PostUpdate, follow);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<GridUniform>()
            .add_systems(RenderStartup, init)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(Core3d, grid_pass.in_set(Core3dSystems::PostProcess).before(crate::vegas_light::light_pass));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grid_keeps_to_whole_cells_and_holds_the_eye() {
        let size = 200.0;
        for eye in [Vec3::new(10.0, 5.0, -30.0), Vec3::new(-70123.4, 9000.1, 55555.5)] {
            let c = corner(eye, size);
            assert_eq!(c, c.round());
            let inside = Vec3::new(eye.x, eye.z, eye.y) / size - c;
            assert!((inside - CELLS * 0.5).abs().max_element() <= 1.0, "{inside}");
        }
        assert!(!wanted(), "off to start with");
        assert_eq!(steps(), 8);
    }
}
