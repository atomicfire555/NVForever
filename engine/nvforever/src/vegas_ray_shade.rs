//! Vegas Shaders' ray traced shadows of the sun and the lamps (UNOFFICIAL port of
//! `[Shaders.ShadowsExteriors.RT]` and `[Shaders.ShadowsInteriors.RT]`; vegas_ray_shade.wesl,
//! vegas_ray_shadows.wesl). Three passes between the depth and the world's own drawing: the rays, the
//! frames before, and a blur as wide as each soft edge. The engine's light loops read them (NVF_RT_VEGAS)
//! through the bindings it keeps for ray traced effects (`NvfRtEffectsBindings`), whose own lamp
//! shadows Physical lighting never draws.
use crate::vegas_light::{LightPipelines, VegasLight};
use crate::vegas_rays::{Made, RayPipelines, RaysFrame, Scene};
use bevy::camera::MainPassResolutionOverride;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::diagnostic::FrameCount;
use bevy::pbr::NvfRtEffectsBindings;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex};
use bevy::render::globals::GlobalsBuffer;
use bevy::render::render_resource::binding_types::{texture_2d, texture_storage_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::sync_world::RenderEntity;
use bevy::render::texture::{CachedTexture, FallbackImageZero, TextureCache};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;
use std::sync::Arc;

/// Whether the sun's or the lamps' shadows are traced.
pub fn wanted() -> bool {
    (P::RaySunOn.on() || P::RayLampOn.on()) && crate::vegas_rays::here()
}

/// vegas_ray_shade.wesl `Shade`.
#[derive(Clone, Copy, Default, ShaderType)]
struct Shade {
    size: Vec2,
    wide: f32,
    kept: f32,
    sun: Vec2,
    lamps: Vec2,
    off: Vec2,
    short: f32,
    skip: f32,
}

/// vegas_ray_shadows.wesl `RayShadows`.
#[derive(Clone, Copy, Default, ShaderType)]
struct RayShadows {
    size: Vec4,
    sun: Vec4,
    way: Vec4,
}

type Ids = [CachedComputePipelineId; 3];
/// What a pixel keeps: four pictures (vegas_ray_shade.wesl `t_a` to `t_d`).
type Kept = [CachedTexture; 4];
const KEPT: [TextureFormat; 4] = [TextureFormat::Rgba16Float, TextureFormat::Rgba16Float, TextureFormat::Rgba16Float, TextureFormat::Rgba16Uint];

#[derive(Resource)]
struct ShadePipelines {
    reads: BindGroupLayoutDescriptor,
    writes: BindGroupLayoutDescriptor,
    answers: BindGroupLayoutDescriptor,
    ids: HashMap<bool, Ids>,
}

/// What the light loops are given: made once, and there from the frame it is asked for.
#[derive(Resource)]
struct Given {
    /// The view's bindings ask for a scene, which nothing in the loops traces: an empty one.
    empty: Arc<Tlas>,
    built: bool,
    uniform: UniformBuffer<RayShadows>,
    blank: TextureView,
}

/// The passes' pictures on the view.
#[derive(Component)]
struct ShadeView {
    ids: Ids,
    multi: bool,
    fresh: Kept,
    kept: [Kept; 2],
    out: [CachedTexture; 2],
    how: UniformBuffer<Shade>,
    clean: bool,
}

/// On the view whose bindings are given here, not by the engine's own.
#[derive(Component)]
struct Ours;

fn init(mut commands: Commands) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let numbers = || texture_2d(TextureSampleType::Uint);
    let write = |f| texture_storage_2d(f, StorageTextureAccess::WriteOnly);
    let stage = ShaderStages::COMPUTE;
    commands.insert_resource(ShadePipelines {
        reads: BindGroupLayoutDescriptor::new(
            "vegas_ray_shade_reads",
            &BindGroupLayoutEntries::sequential(stage, (picture(), picture(), picture(), numbers(), picture(), picture(), picture(), numbers())),
        ),
        writes: BindGroupLayoutDescriptor::new(
            "vegas_ray_shade_writes",
            &BindGroupLayoutEntries::with_indices(stage, ((0, write(KEPT[0])), (1, write(KEPT[1])), (2, write(KEPT[2])), (3, write(KEPT[3])), (4, uniform_buffer::<Shade>(false)))),
        ),
        answers: BindGroupLayoutDescriptor::new(
            "vegas_ray_shade_answers",
            &BindGroupLayoutEntries::with_indices(stage, ((0, write(TextureFormat::Rgba32Float)), (1, write(TextureFormat::Rg32Float)), (4, uniform_buffer::<Shade>(false)))),
        ),
        ids: default(),
    });
}

/// Gives the view the engine's bindings for ray traced effects, or takes them away: only here,
/// before anything reads which it has.
#[allow(clippy::type_complexity)]
fn give(
    mut commands: Commands,
    device: Res<RenderDevice>,
    (scene, mut given): (Option<Res<Scene>>, Option<ResMut<Given>>),
    cams: Extract<Query<(RenderEntity, &Camera), With<crate::fly::FlyCam>>>,
    has: Query<(Entity, Option<&Ours>), With<NvfRtEffectsBindings>>,
) {
    let on = wanted() && nvf_assets::authored::physical_pbr() && scene.is_some_and(|s| s.group().is_some());
    let view = cams.iter().find(|c| c.1.is_active).map(|c| c.0).filter(|_| on);
    let mut there = false;
    for (e, ours) in &has {
        if Some(e) == view {
            // (The engine's own, if it is there, stays.)
            there = true;
        } else if ours.is_some() {
            commands.entity(e).remove::<(NvfRtEffectsBindings, Ours)>();
        }
    }
    let (Some(view), false) = (view, there) else { return };
    let new = given.is_none().then(|| {
        let blank = device.create_texture(&TextureDescriptor {
            label: Some("vegas_ray_shade_blank"),
            size: Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba32Float,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut uniform = UniformBuffer::from(RayShadows::default());
        uniform.set_label(Some("vegas_ray_shadows"));
        uniform.add_usages(BufferUsages::COPY_DST);
        Given {
            empty: Arc::new(device.wgpu_device().create_tlas(&CreateTlasDescriptor {
                label: Some("vegas_ray_shade_empty"),
                max_instances: 1,
                flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: AccelerationStructureUpdateMode::Build,
            })),
            built: false,
            uniform,
            blank: blank.create_view(&default()),
        }
    });
    if let Some(new) = new {
        // (Its buffer is there from the next frame on: the bindings then.)
        commands.insert_resource(new);
        return;
    }
    let Some(given) = given.as_mut() else { return };
    let Some(uniform) = given.uniform.buffer() else { return };
    bevy::pbr::NVF_RAY_SHADOWS.store(true, std::sync::atomic::Ordering::Relaxed);
    commands.entity(view).insert((
        NvfRtEffectsBindings { tlas: given.empty.clone(), uniform: uniform.clone(), visibility: given.blank.clone(), depth: given.blank.clone() },
        Ours,
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    assets: Res<AssetServer>,
    (light, rays, scene, frame): (Res<LightPipelines>, Option<Res<RayPipelines>>, Option<Res<Scene>>, Option<Res<RaysFrame>>),
    mut pipelines: ResMut<ShadePipelines>,
    mut given: Option<ResMut<Given>>,
    mut textures: ResMut<TextureCache>,
    (frames, mut last): (Res<FrameCount>, Local<Option<(u32, UVec2)>>),
    mut views: Query<(Entity, &ExtractedCamera, &Msaa, Option<&MainPassResolutionOverride>, &mut NvfRtEffectsBindings), (With<Ours>, With<VegasLight>)>,
    stale: Query<Entity, With<ShadeView>>,
) {
    let Some(given) = given.as_mut() else { return };
    let mut shown = RayShadows::default();
    let ready = rays.zip(scene.filter(|s| s.group().is_some())).zip(frame);
    let view = views.iter_mut().next();
    let mut kept_now = None;
    if let (Some(((rays, _), frame)), Some((entity, camera, msaa, smaller, mut bound))) = (ready, view) {
        if let Some(full) = smaller.map(|o| o.0).or(camera.physical_viewport_size) {
            let multi = msaa.samples() > 1;
            let sun = P::RaySunOn.on() && frame.sun.w > 0.5;
            let (indoors, lamps) = (frame.how.z > 0.5, P::RayLampOn.on() && frame.origin.w >= 0.0);
            let wide = if P::RaySunHalf.on() && sun { 2 } else { 1 };
            let size = UVec2::new(full.x.div_ceil(wide), full.y.div_ceil(wide)).max(UVec2::ONE);
            let layouts = [pipelines.reads.clone(), pipelines.writes.clone(), pipelines.answers.clone()];
            let ids = *pipelines.ids.entry(multi).or_insert_with(|| {
                let (shared, base, _) = light.shared();
                let shader: Handle<Shader> = assets.load("embedded://nvforever/vegas_ray_shade.wesl");
                [("SEND", None, 1), ("CLEAN", Some(0), 1), ("WIDEN", Some(0), 2)].map(|(def, reads, writes)| {
                    let mut defs = base.fragment.as_ref().map_or_else(Vec::new, |f| f.shader_defs.clone());
                    defs.push(def.into());
                    if multi {
                        defs.push("MULTISAMPLED".into());
                    }
                    cache.queue_compute_pipeline(ComputePipelineDescriptor {
                        label: Some("vegas_ray_shade".into()),
                        layout: vec![
                            shared[usize::from(multi)].clone(),
                            reads.map_or_else(|| BindGroupLayoutDescriptor::new("vegas_ray_shade_none", &[]), |i: usize| layouts[i].clone()),
                            rays.scene().clone(),
                            layouts[writes].clone(),
                        ],
                        shader: shader.clone(),
                        shader_defs: defs,
                        entry_point: Some("shade_pass".into()),
                        ..default()
                    })
                })
            });
            let mut picture = |label, format| {
                textures.get(
                    &device,
                    TextureDescriptor {
                        label: Some(label),
                        size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format,
                        usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    },
                )
            };
            let mut four = |labels: [&'static str; 4]| {
                let mut k = 0;
                labels.map(|l| {
                    k += 1;
                    picture(l, KEPT[k - 1])
                })
            };
            let fresh = four(["vegas_ray_shade_a", "vegas_ray_shade_b", "vegas_ray_shade_c", "vegas_ray_shade_d"]);
            let one = four(["vegas_ray_shade_a0", "vegas_ray_shade_b0", "vegas_ray_shade_c0", "vegas_ray_shade_d0"]);
            let two = four(["vegas_ray_shade_a1", "vegas_ray_shade_b1", "vegas_ray_shade_c1", "vegas_ray_shade_d1"]);
            let kept = if frames.0 & 1 == 0 { [one, two] } else { [two, one] };
            let out = [picture("vegas_ray_shade_lamps", TextureFormat::Rgba32Float), picture("vegas_ray_shade_sun", TextureFormat::Rg32Float)];
            (bound.visibility, bound.depth) = (out[0].default_view.clone(), out[1].default_view.clone());
            let soft_sun = P::RaySunClean.on() || P::RaySunPenumbra.on() || P::RaySunDisc.v() > 0.0;
            let disc = if soft_sun { if P::RaySunDisc.v() > 0.0 { P::RaySunDisc.v() } else { 0.53 } } else { 0.0 };
            let clean = P::RaySunClean.on() || P::RaySunPenumbra.on() || P::RayLampClean.on();
            let followed = last.is_some_and(|(f, s)| f.wrapping_add(1) == frames.0 && s == size);
            let mut how = UniformBuffer::from(Shade {
                size: full.as_vec2(),
                wide: wide as f32,
                kept: if !clean { -1.0 } else if followed { 1.0 } else { 0.0 },
                sun: Vec2::new((0.5 * disc).to_radians().tan(), f32::from(sun)),
                lamps: if lamps { Vec2::new(P::RayLampEach.v().clamp(1.0, 3.0).floor(), P::RayLampRest.v()) } else { Vec2::ZERO },
                off: Vec2::new(P::RayLampOff.v(), P::RayLampOffFar.v()),
                short: if indoors { P::RayLampShort.v() } else { P::RayLampShortOut.v() },
                skip: P::RayLampSkip.v(),
            });
            how.write_buffer(&device, &queue);
            shown = RayShadows {
                size: Vec4::new(size.x as f32, size.y as f32, wide as f32, P::RaySunSame.v().max(0.002)),
                sun: Vec4::new(f32::from(sun), P::RaySunFar.v(), 0.15 * P::RaySunFar.v(), if P::RaySunInstead.on() { 0.0 } else { P::RaySunMuch.v() }),
                way: frame.sun.truncate().extend(P::RayLampSame.v()),
            };
            commands.entity(entity).insert(ShadeView { ids, multi, fresh, kept, out, how, clean });
            // (Not drawn before every pass can be: the maps stand meanwhile.)
            if ids.iter().any(|id| cache.get_compute_pipeline(*id).is_none()) {
                shown = default();
            } else {
                kept_now = Some((frames.0, size));
            }
        }
    } else {
        for e in &stale {
            commands.entity(e).remove::<ShadeView>();
        }
    }
    *last = kept_now;
    given.uniform.set(shown);
    given.uniform.write_buffer(&device, &queue);
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn shade_pass(
    view: ViewQuery<(&ShadeView, &DynamicUniformIndex<VegasLight>, &ViewPrepassTextures)>,
    pipelines: Res<ShadePipelines>,
    light: Res<LightPipelines>,
    scene: Option<Res<Scene>>,
    cache: Res<PipelineCache>,
    (uniforms, globals, black): (Res<ComponentUniforms<VegasLight>>, Res<GlobalsBuffer>, Res<FallbackImageZero>),
    device: Res<RenderDevice>,
    mut ctx: RenderContext,
) {
    let (sv, index, prepass) = view.into_inner();
    let ready = sv.ids.map(|id| cache.get_compute_pipeline(id));
    let ([Some(send), Some(clean), Some(widen)], Some(scene)) = (ready, scene.as_deref().and_then(Scene::group)) else { return };
    let (Some(depth), Some(binding), Some(globals), Some(how)) = (prepass.depth_only_view(), uniforms.uniforms().binding(), globals.buffer.binding(), sv.how.binding()) else { return };
    let (layouts, _, sampler) = light.shared();
    let black = &black.texture_view;
    let shared = device.create_bind_group("vegas_ray_shade_shared", &cache.get_bind_group_layout(&layouts[usize::from(sv.multi)]), &BindGroupEntries::sequential((black, sampler, black, depth, globals, binding)));
    let none = device.create_bind_group("vegas_ray_shade_none", &cache.get_bind_group_layout(&BindGroupLayoutDescriptor::new("vegas_ray_shade_none", &[])), &[]);
    let reads = |now: &Kept, old: &Kept| {
        device.create_bind_group(
            "vegas_ray_shade_reads",
            &cache.get_bind_group_layout(&pipelines.reads),
            &BindGroupEntries::sequential((
                &now[0].default_view,
                &now[1].default_view,
                &now[2].default_view,
                &now[3].default_view,
                &old[0].default_view,
                &old[1].default_view,
                &old[2].default_view,
                &old[3].default_view,
            )),
        )
    };
    let writes = |to: &Kept| {
        device.create_bind_group(
            "vegas_ray_shade_writes",
            &cache.get_bind_group_layout(&pipelines.writes),
            &BindGroupEntries::with_indices(((0, &to[0].default_view), (1, &to[1].default_view), (2, &to[2].default_view), (3, &to[3].default_view), (4, how.clone()))),
        )
    };
    let answers = device.create_bind_group(
        "vegas_ray_shade_answers",
        &cache.get_bind_group_layout(&pipelines.answers),
        &BindGroupEntries::with_indices(((0, &sv.out[0].default_view), (1, &sv.out[1].default_view), (4, how.clone()))),
    );
    let size = sv.out[0].texture.size();
    let [old, new] = &sv.kept;
    let mut steps = vec![(send, none, writes(&sv.fresh))];
    if sv.clean {
        steps.push((clean, reads(&sv.fresh, old), writes(new)));
        steps.push((widen, reads(new, old), answers));
    } else {
        steps.push((widen, reads(&sv.fresh, old), answers));
    }
    for (pipeline, reads, writes) in &steps {
        let mut pass = ctx.command_encoder().begin_compute_pass(&ComputePassDescriptor { label: Some("vegas_ray_shade"), timestamp_writes: None });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &*shared, &[index.index()]);
        pass.set_bind_group(1, &**reads, &[]);
        pass.set_bind_group(2, &**scene, &[]);
        pass.set_bind_group(3, &**writes, &[]);
        pass.dispatch_workgroups(size.width.div_ceil(8), size.height.div_ceil(8), 1);
    }
}

/// The empty scene of the bindings, built once.
fn build(given: Option<ResMut<Given>>, mut ctx: RenderContext) {
    let Some(mut given) = given.filter(|g| !g.built) else { return };
    ctx.command_encoder().build_acceleration_structures(std::iter::empty(), std::iter::once(&*given.empty));
    given.built = true;
}

pub struct VegasRayShadePlugin;

impl Plugin for VegasRayShadePlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_ray_shade.wesl");
        // (The light loops import it by name whether it is on or not.)
        bevy::shader::load_shader_library!(app, "vegas_ray_shadows.wesl");
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .add_systems(RenderStartup, init)
            .add_systems(ExtractSchedule, give)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources).after(Made))
            .add_systems(Core3d, (build.before(Core3dSystems::Prepass), shade_pass.after(Core3dSystems::Prepass).before(Core3dSystems::MainPass)));
    }
}
