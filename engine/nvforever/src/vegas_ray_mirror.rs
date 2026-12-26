//! Vegas Shaders' ray traced reflections (UNOFFICIAL port of `[Shaders.Reflections.RT]`;
//! vegas_ray_mirror.wesl): in place of the first steps of the page Reflections (vegas_light.rs), where
//! the scene of vegas_rays.rs is there to be traced. Three passes at the reflections' size: the rays,
//! the frames before, and a blur as wide as the surface's own.
use crate::vegas_light::LightPipelines;
use crate::vegas_rays::{RayPipelines, Scene};
use bevy::diagnostic::FrameCount;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::binding_types::{texture_2d, texture_storage_2d};
use bevy::render::render_resource::*;
use bevy::render::renderer::RenderDevice;
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::ViewTarget;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;

const FORMAT: TextureFormat = TextureFormat::Rgba16Float;

/// Whether reflections are traced.
pub fn wanted() -> bool {
    P::RayMirrorOn.on() && P::MirrorOn.on() && crate::vegas_rays::here()
}

/// Whether the occlusion or the bounce light is traced.
pub fn round_wanted() -> bool {
    (P::RayOpenOn.on() || P::RayBounceOn.on()) && crate::vegas_rays::here()
}

/// Which light the passes work out.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum What {
    Mirrors,
    /// The occlusion and the bounce light.
    Round,
}

#[derive(Resource)]
pub(crate) struct Pipelines {
    clean: BindGroupLayoutDescriptor,
    /// Where the rays write.
    out: BindGroupLayoutDescriptor,
    ids: HashMap<(bool, What), Ids>,
}

/// The rays' pass, and the two after it.
type Ids = (CachedComputePipelineId, [CachedRenderPipelineId; 2]);
pub(crate) type Ready<'a> = (&'a ComputePipeline, [&'a RenderPipeline; 2]);

/// The passes' pictures on a view, for the reflections and the light from round about.
#[derive(Component, Default)]
pub(crate) struct RayMirrorView([Option<Pictures>; 2]);

pub(crate) struct Pictures {
    clean: bool,
    ids: Ids,
    fresh: [CachedTexture; 2],
    /// Last frame's and this one's: the light, and how it came by.
    kept: [[CachedTexture; 2]; 2],
}

fn init(mut commands: Commands) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    commands.insert_resource(Pipelines {
        clean: BindGroupLayoutDescriptor::new("vegas_ray_mirror_layout", &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (picture(), picture(), picture(), picture()))),
        out: BindGroupLayoutDescriptor::new("vegas_ray_mirror_out_layout", &BindGroupLayoutEntries::sequential(ShaderStages::COMPUTE, (texture_storage_2d(FORMAT, StorageTextureAccess::WriteOnly), texture_storage_2d(FORMAT, StorageTextureAccess::WriteOnly)))),
        ids: default(),
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    assets: Res<AssetServer>,
    (light, rays, scene): (Res<LightPipelines>, Option<Res<RayPipelines>>, Option<Res<Scene>>),
    mut pipelines: ResMut<Pipelines>,
    mut textures: ResMut<TextureCache>,
    frames: Res<FrameCount>,
    views: Query<(Entity, &ViewTarget, &Msaa), With<crate::vegas_light::VegasLight>>,
    stale: Query<Entity, With<RayMirrorView>>,
) {
    let there = scene.is_some_and(|s| s.group().is_some());
    let (Some(rays), true) = (rays, (wanted() || round_wanted()) && there) else {
        for e in &stale {
            commands.entity(e).remove::<RayMirrorView>();
        }
        return;
    };
    for (entity, target, msaa) in &views {
        let multi = msaa.samples() > 1;
        let mut all = RayMirrorView::default();
        for (k, what, on, clean_it) in [(0, What::Mirrors, wanted(), P::RayMirrorClean.on()), (1, What::Round, round_wanted(), P::RayRoundClean.on())] {
            if !on {
                continue;
            }
            let (clean, out) = (pipelines.clean.clone(), pipelines.out.clone());
            let ids = *pipelines.ids.entry((multi, what)).or_insert_with(|| {
                let (layouts, base, _) = light.shared();
                let shader: Handle<Shader> = assets.load("embedded://nvforever/vegas_ray_mirror.wesl");
                let defs = |def: &'static str| {
                    let mut defs = base.fragment.as_ref().map_or_else(Vec::new, |f| f.shader_defs.clone());
                    defs.extend(["MIRROR".into(), def.into()]);
                    if what == What::Round {
                        defs.push("ROUND".into());
                    }
                    if multi {
                        defs.push("MULTISAMPLED".into());
                    }
                    defs
                };
                let shared = &layouts[usize::from(multi)];
                let trace = cache.queue_compute_pipeline(ComputePipelineDescriptor {
                    label: Some("vegas_ray_mirror_trace".into()),
                    layout: vec![shared.clone(), light.mirrors().clone(), rays.scene().clone(), out],
                    shader: shader.clone(),
                    shader_defs: defs("TRACE"),
                    entry_point: Some("ray_pass".into()),
                    ..default()
                });
                let rest = [("CLEAN", 2), ("WIDEN", 1)].map(|(def, targets)| {
                    let mut d = base.clone();
                    d.label = Some("vegas_ray_mirror".into());
                    d.layout = vec![shared.clone(), clean.clone()];
                    if let Some(f) = d.fragment.as_mut() {
                        f.shader = shader.clone();
                        f.entry_point = Some("ray_pass".into());
                        f.shader_defs = defs(def);
                        f.targets = vec![Some(ColorTargetState { format: FORMAT, blend: None, write_mask: ColorWrites::ALL }); targets];
                    }
                    cache.queue_render_pipeline(d)
                });
                (trace, rest)
            });
            let full = target.main_texture_other().size();
            let small = if P::FullSize.on() { 1 } else { 2 };
            let mut half = |label| {
                textures.get(
                    &device,
                    TextureDescriptor {
                        label: Some(label),
                        size: Extent3d { width: full.width.div_ceil(small), height: full.height.div_ceil(small), depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format: FORMAT,
                        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
                        view_formats: &[],
                    },
                )
            };
            let labels = match what {
                What::Mirrors => [["vegas_ray_mirror_a", "vegas_ray_mirror_b"], ["vegas_ray_mirror_a0", "vegas_ray_mirror_b0"], ["vegas_ray_mirror_a1", "vegas_ray_mirror_b1"]],
                What::Round => [["vegas_ray_round_a", "vegas_ray_round_b"], ["vegas_ray_round_a0", "vegas_ray_round_b0"], ["vegas_ray_round_a1", "vegas_ray_round_b1"]],
            };
            let [fresh, a, b] = labels.map(|l| l.map(&mut half));
            // (One frame turns to the next: this frame's of the last is last frame's now.)
            let kept = if frames.0 & 1 == 0 { [a, b] } else { [b, a] };
            all.0[k] = Some(Pictures { clean: clean_it, ids, fresh, kept });
        }
        commands.entity(entity).insert(all);
    }
}

impl RayMirrorView {
    pub(crate) fn of(&self, what: What) -> Option<&Pictures> {
        self.0[usize::from(what == What::Round)].as_ref()
    }
}

impl Pictures {
    /// The passes, once every one can be drawn.
    pub(crate) fn ready<'a>(&self, cache: &'a PipelineCache) -> Option<Ready<'a>> {
        let [Some(clean), Some(widen)] = self.ids.1.map(|id| cache.get_render_pipeline(id)) else { return None };
        Some((cache.get_compute_pipeline(self.ids.0)?, [clean, widen]))
    }

    /// The traced reflections, in the place of what the page's own first passes work out from the
    /// screen: into `to`, or where it says. `shared`: the light passes' first bind group; `mirrors`:
    /// the reflections' second.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw<'a>(
        &'a self,
        (trace, [clean, widen]): Ready,
        encoder: &mut CommandEncoder,
        device: &RenderDevice,
        cache: &PipelineCache,
        pipelines: &Pipelines,
        scene: &BindGroup,
        (shared, at): (&BindGroup, u32),
        mirrors: &BindGroup,
        to: &'a TextureView,
    ) -> &'a TextureView {
        let [a, b] = [&self.fresh[0].default_view, &self.fresh[1].default_view];
        let out = device.create_bind_group("vegas_ray_mirror_out", &cache.get_bind_group_layout(&pipelines.out), &BindGroupEntries::sequential((a, b)));
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("vegas_ray_mirror_trace"), timestamp_writes: None });
            pass.set_pipeline(trace);
            pass.set_bind_group(0, &**shared, &[at]);
            for (i, group) in [mirrors, scene, &out].into_iter().enumerate() {
                pass.set_bind_group(i as u32 + 1, &**group, &[]);
            }
            let size = self.fresh[0].texture.size();
            pass.dispatch_workgroups(size.width.div_ceil(8), size.height.div_ceil(8), 1);
        }
        if !self.clean {
            return a;
        }
        let layout = cache.get_bind_group_layout(&pipelines.clean);
        let [old, new] = self.kept.each_ref().map(|k| [&k[0].default_view, &k[1].default_view]);
        for (pipeline, reads, to) in [(clean, [a, b, old[0], old[1]], &new[..]), (widen, [new[0], new[1], old[0], old[1]], &[to][..])] {
            let group = device.create_bind_group("vegas_ray_mirror", &layout, &BindGroupEntries::sequential((reads[0], reads[1], reads[2], reads[3])));
            let to: Vec<_> = to.iter().map(|view| Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations::default() })).collect();
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("vegas_ray_mirror_pass"),
                color_attachments: &to,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &**shared, &[at]);
            pass.set_bind_group(1, &*group, &[]);
            pass.draw(0..3, 0..1);
        }
        to
    }
}

pub struct VegasRayMirrorPlugin;

impl Plugin for VegasRayMirrorPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_ray_mirror.wesl");
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.add_systems(RenderStartup, init).add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups));
    }
}
