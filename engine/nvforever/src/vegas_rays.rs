//! The scene the rays of Vegas Shaders meet (UNOFFICIAL port of its ray tracing core,
//! `[Main.Main.RayTracing]`: RtCore, RtScenePick.h, RtHit.glsl; docs/design/vegas-shaders.md),
//! indoors and outdoors alike. Every solid or cut-out thing drawn within reach of the eye goes into
//! it as the engine draws it: a structure for each mesh, built once from the engine's own vertices,
//! and one a frame of where they stand. Beside them lies what a ray's end is lit by: nine words a
//! triangle (vegas_rays_feed.wgsl), a small picture of each texture and what each thing's material
//! says. Nothing of it is made without a graphics card that traces rays, and nothing before one
//! of the effects that ask for it is on ([`wanted`]). The effects' own files read it through
//! vegas_rays.wesl.
use crate::fly::FlyCam;
use bevy::asset::UntypedAssetId;
use bevy::camera::primitives::Aabb;
use bevy::core_pipeline::{Core3d, Core3dSystems};
use bevy::ecs::entity::EntityHashMap;
use bevy::ecs::message::{MessageCursor, Messages};
use bevy::light::{PointLight, SpotLight};
use bevy::math::{Affine2, Affine3A};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{MeshVertexAttribute, PrimitiveTopology};
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use bevy::render::mesh::allocator::{MeshAllocator, MeshAllocatorSettings};
use bevy::render::mesh::{RenderMesh, RenderMeshBufferInfo};
use bevy::render::render_asset::{ExtractedAssets, RenderAssets};
use bevy::render::render_resource::binding_types::{sampler, storage_buffer_read_only_sized, storage_buffer_sized, texture_2d, texture_2d_array, texture_cube, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::sync_world::RenderEntity;
use bevy::render::renderer::{RenderAdapterInfo, RenderContext, RenderDevice, RenderQueue};
use bevy::pbr::GlobalClusterableObjectMeta;
use bevy::render::texture::{FallbackImage, GpuImage};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use nvf_assets::vegas_values::P;
use nvf_assets::nif_surface_blend::NifBlendMaterial;
use nvf_assets::NifMaterial;
use crate::vegas_ray_maps::{Key, Maps};
use std::f32::consts::PI;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Words a triangle takes (vegas_rays_feed.wgsl).
const WORDS: u64 = 9;
/// Words a corner of someone posed takes (there, `pose`).
const POSED: u64 = 12;
/// No picture (vegas_rays.wesl).
const NONE: u32 = 0xffff;
/// How far the eye goes before the things within reach are chosen anew.
const STEP: f32 = 128.0;
/// The frames a thing not there yet is asked for in every one of; after them it is every so many
/// frames.
const WAITS: u32 = 30;
/// Triangles whose structures are built in one frame at the most (`BuildTrianglesPerFrame` for
/// fewer), and pictures copied.
const MOST_BUILT: u32 = 2_000_000;
const MOST_COPIED: usize = 48;
/// The most lamps the rays know of.
const LAMPS: usize = 256;

/// What an instance is, for the rays that leave some out (vegas_rays.wesl).
pub(crate) const SOLID: u8 = 0x01;
pub(crate) const CUT: u8 = 0x02;
/// A lamp's own model: no shadow ray to a lamp stops at one.
pub(crate) const LAMP: u8 = 0x08;
pub(crate) const DECAL: u8 = 0x40;
/// The distance.
const FAR: u8 = 0x80;

/// Whether an effect that traces rays is on (the light in the air only goes along with another:
/// vegas_ray_air.rs).
pub fn wanted() -> bool {
    nvf_assets::authored::physical_pbr() && (crate::vegas_ray_mirror::wanted() || crate::vegas_ray_mirror::round_wanted() || crate::vegas_ray_shade::wanted())
}

/// Whether the eye is indoors ([`follow`]).
static INDOORS: AtomicBool = AtomicBool::new(false);

/// Whether rays may be traced where the eye is (`RTInteriors`, `RTExteriors`): else each effect does
/// as without them.
pub fn here() -> bool {
    if INDOORS.load(Ordering::Relaxed) { P::RayIn.on() } else { P::RayOut.on() }
}

/// What the menu says of the rays: why there are none, or what they know of.
static WORD: Mutex<String> = Mutex::new(String::new());

pub fn word() -> String {
    if !(P::RayIn.on() || P::RayOut.on()) {
        return "Off, indoors and outdoors.".into();
    }
    if !nvf_assets::authored::physical_pbr() {
        return "Waits for Physical lighting (NVForever's Graphics settings).".into();
    }
    let said = WORD.lock().map(|w| w.clone()).unwrap_or_default();
    if said.ends_with('!') {
        // (Why there can be none.)
        return said;
    }
    if !here() {
        return if INDOORS.load(Ordering::Relaxed) { "Off indoors.".into() } else { "Off outdoors.".into() };
    }
    if !wanted() { "On. Turn on one of the parts below, and the page it goes with.".into() } else { said + &crate::vegas_ray_maps::word() }
}

fn say(what: String) {
    if let Ok(mut w) = WORD.lock() {
        *w = what;
    }
}

/// What a ray's end is lit by, of a material.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    /// Its colour times the picture's; w the share of the picture's alpha a cut-out is cut at (0:
    /// not cut).
    colour: Vec4,
    picture: Option<AssetId<Image>>,
    glow: Vec3,
    glow_picture: Option<AssetId<Image>>,
    uv: Affine2,
    /// Lit by nothing: shown as it is.
    unlit: bool,
    /// Its glow has its colour (nif_material.wesl: a NIF's emitted light is its surface's colour
    /// times it; one lit by nothing that has none shows the colour alone).
    tints: bool,
    decal: bool,
    /// Its cut-out is a plant's.
    leaf: bool,
    rough: f32,
    metal: f32,
    land: Option<Land>,
}

impl Look {
    /// Whether this differs from `old` in its colour, its glow, its roughness and its metal alone,
    /// so that the same structure, pictures and triangles stand for it ([`ThingData::numbers`]).
    fn numbers_alone(&self, old: &Look) -> bool {
        let lit = |l: &Look| l.glow.max_element() > 0.0;
        self.colour.w == old.colour.w
            && lit(self) == lit(old)
            && Look { colour: old.colour, glow: old.glow, rough: old.rough, metal: old.metal, ..self.clone() } == *old
    }
}

/// The land's layers over its base picture, how far one picture of them reaches, and whether the
/// mesh's coordinate carries the last two's shares.
#[derive(Clone, Debug, PartialEq)]
struct Land {
    layers: [Option<AssetId<Image>>; 6],
    repeat: f32,
    carried: bool,
}

impl Look {
    fn of(base: &StandardMaterial) -> Option<Look> {
        let cut = match base.alpha_mode {
            AlphaMode::Opaque => 0.0,
            AlphaMode::Mask(cut) => cut.max(1.0 / 255.0),
            AlphaMode::AlphaToCoverage => 0.5,
            _ => return None,
        };
        let (c, glow) = (base.base_color.to_linear(), base.emissive);
        // As the engine's shading takes it: some of it before the exposure, some after.
        let exposed = 1.0 + (bevy::camera::Exposure::default().exposure() - 1.0) * base.emissive_exposure_weight;
        Some(Look {
            colour: Vec4::new(c.red, c.green, c.blue, if c.alpha > 0.0 { (cut / c.alpha).min(1.0) } else { cut }),
            picture: base.base_color_texture.as_ref().map(Handle::id),
            glow: Vec3::new(glow.red, glow.green, glow.blue) * exposed,
            glow_picture: base.emissive_texture.as_ref().map(Handle::id),
            uv: base.uv_transform,
            unlit: base.unlit,
            tints: false,
            decal: false,
            leaf: false,
            rough: base.perceptual_roughness,
            metal: base.metallic,
            land: None,
        })
    }
}

/// A material whose things may go into the scene.
trait Drawn: Material {
    /// None for what rays do not meet.
    fn look(&self) -> Option<Look>;

    /// Whether its things turn to whoever looks, so that only what [`StandsAs`] says is met.
    const TURNS: bool = false;
}

impl Drawn for crate::tree::LeafMaterial {
    fn look(&self) -> Option<Look> {
        Some(Look { leaf: true, ..Look::of(&self.base)? })
    }

    const TURNS: bool = true;
}

impl Drawn for StandardMaterial {
    fn look(&self) -> Option<Look> {
        Look::of(self)
    }
}

impl Drawn for NifMaterial {
    fn look(&self) -> Option<Look> {
        let e = &self.extension;
        if e.first_person || e.refract || e.pipboy_screen {
            return None;
        }
        // The game's hair is drawn blended, and so are posters and signs that are cut-outs.
        let blended = !matches!(self.base.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_));
        let as_cut = if e.hair && P::RayHair.on() {
            Some(0.35)
        } else if e.decal && P::RayDecals.on() {
            Some(e.blended_cutout.unwrap_or(0.5))
        } else {
            e.blended_cutout
        };
        let mut look = match as_cut {
            Some(cut) if blended => Look::of(&StandardMaterial { alpha_mode: AlphaMode::Mask(cut), ..self.base.clone() })?,
            _ => Look::of(&self.base)?,
        };
        (look.decal, look.tints, look.leaf) = (e.decal, true, e.foliage);
        if let Some((metal, rough)) = nvf_assets::vegas_materials::all_metal(e.vegas_rule) {
            (look.metal, look.rough) = (metal, rough);
        }
        Some(look)
    }
}

impl Drawn for NifBlendMaterial {
    fn look(&self) -> Option<Look> {
        Some(Look { tints: true, ..Look::of(&self.base)? })
    }
}

impl Drawn for crate::tree::BarkMaterial {
    fn look(&self) -> Option<Look> {
        Look::of(&self.base)
    }
}

impl Drawn for crate::terrain::TerrainMaterial {
    fn look(&self) -> Option<Look> {
        let e = &self.extension;
        let layers = [&e.diffuse0, &e.diffuse1, &e.diffuse2, &e.diffuse3, &e.diffuse4, &e.diffuse5];
        let mut k = 0;
        let layers = layers.map(|l| {
            k += 1;
            l.as_ref().filter(|_| k <= e.count).map(Handle::id)
        });
        Some(Look { land: Some(Land { layers, repeat: e.texture_repeat.max(1.0), carried: e.tile > 0.0 }), ..Look::of(&self.base)? })
    }
}

/// A thing as it was drawn last.
#[derive(Clone, Debug)]
struct Thing {
    mesh: AssetId<Mesh>,
    look: UntypedAssetId,
    at: Affine3A,
    /// The middle and the size of the ball it lies in, in the world.
    middle: Vec3A,
    size: f32,
    lamp: bool,
    /// A piece of the distance.
    far: Option<crate::lod::Distant>,
    /// Its place in the scene.
    slot: Option<u32>,
}

/// What rays meet in the place of the mesh that is drawn.
#[derive(Component, Clone)]
struct StandsAs(Handle<Mesh>);

/// A grass type's tuft and where each near the eye stands (grass.rs `tufts_for_rays`).
#[derive(Clone)]
pub struct Tuft {
    mesh: Handle<Mesh>,
    look: Look,
    at: Vec<Affine3A>,
}

impl Tuft {
    pub fn new(mesh: Handle<Mesh>, base: &StandardMaterial, at: Vec<Affine3A>) -> Option<Tuft> {
        Some(Tuft { mesh, look: Look::of(base)?, at })
    }
}

/// The grass near the eye.
#[derive(Resource, Default)]
pub struct Tufts {
    all: Vec<Tuft>,
    /// Which time it was chosen anew.
    turn: u32,
}

impl Tufts {
    pub fn set(&mut self, all: Vec<Tuft>) {
        (self.all, self.turn) = (all, self.turn.wrapping_add(1));
    }
}

/// Someone's skin, hair or clothes, bent by their bones.
struct Person {
    mesh: AssetId<Mesh>,
    look: UntypedAssetId,
    binds: AssetId<SkinnedMeshInverseBindposes>,
    joints: Vec<Entity>,
    /// Whether they are near enough to be met.
    near: bool,
}

/// What of the world is drawn, kept from frame to frame while rays are asked for.
#[derive(Resource, Default)]
struct Drawings {
    on: bool,
    /// All things are looked at this frame, not the changed ones alone.
    all: bool,
    things: EntityHashMap<Thing>,
    people: EntityHashMap<Person>,
    tufts: Vec<Tuft>,
    tufts_turn: u32,
    /// How those near stand now: whose, and where in `bones` the places of their joints start and
    /// how many they are. A joint takes a place of the mesh to one in the world.
    poses: Vec<(Entity, u32, u32)>,
    bones: Vec<Affine3A>,
    /// None: rays do not meet it.
    looks: HashMap<UntypedAssetId, Option<Look>>,
    /// The settings the looks were made with.
    made_with: [bool; 2],
    /// Something came, went or changed what it is; the ones that only moved; the looks that
    /// changed in their numbers alone ([`Look::numbers_alone`]).
    changed: bool,
    moved: Vec<Entity>,
    relit: HashSet<UntypedAssetId>,
}

/// The lights and the way things are seen this frame, for the shaders: vegas_rays.wesl `Rays`.
#[derive(Resource, Clone, Copy, Default, ShaderType)]
pub(crate) struct RaysFrame {
    /// Where the scene's own middle lies in the world; w the lamps there are.
    pub origin: Vec4,
    /// The way to the sun or the moon, w 1 while it lights; its light on a white surface.
    pub sun: Vec4,
    pub sun_light: Vec4,
    /// The light from round about where the engine has no cube of it; w how bright that is (0: none).
    pub ambient: Vec4,
    /// x a pixel's angle, y the frame's number, z 1 indoors, w which lamp is the player's flashlight,
    /// from 1.
    pub how: Vec4,
    /// How the engine's cube of the light round about is turned.
    pub turn: Vec4,
}

/// A lamp near the eye: where it is and how far it reaches; its light, w what a spot's cone is
/// scaled by (0: no spot); the spot's way, w what is added to its cone; and who it is.
#[derive(Clone, Copy, Default, ShaderType)]
pub(crate) struct Lamp {
    pub at: Vec4,
    pub light: Vec4,
    pub way: Vec4,
    /// Its own number while it is near (0: its shadow is not traced), how large it is, where it
    /// stands in the engine's list this frame (-1: nowhere).
    pub who: Vec4,
}

#[derive(Resource, Default)]
struct Lamps {
    /// The nearest first, in the world; in the render world by their own entities there.
    all: Vec<(Entity, Lamp)>,
    eye: Vec3,
    /// The engine's cube of the light from round about.
    around: Option<AssetId<Image>>,
}

/// The lamps' own numbers, each kept while its lamp is near.
#[derive(Default)]
struct Numbers {
    held: EntityHashMap<u16>,
    last: u16,
}

impl Numbers {
    const MOST: u16 = 1022;

    /// The numbers of `near`; those of lamps no longer near are free again, the longest free first.
    fn of(&mut self, near: impl Iterator<Item = Entity>) -> Vec<u16> {
        let near: Vec<Entity> = near.collect();
        let still: bevy::ecs::entity::EntityHashSet = near.iter().copied().collect();
        self.held.retain(|e, _| still.contains(e));
        let mut taken: HashSet<u16> = self.held.values().copied().collect();
        near.into_iter()
            .map(|e| {
                *self.held.entry(e).or_insert_with(|| {
                    while !taken.insert(self.last % Self::MOST + 1) {
                        self.last = self.last.wrapping_add(1) % Self::MOST;
                    }
                    let n = self.last % Self::MOST + 1;
                    self.last = (self.last + 1) % Self::MOST;
                    n
                })
            })
            .collect()
    }
}

/// How large a lamp is, for its shadow's soft edge (`PhysicalLampSize`): its own glowing part, or by
/// what kind of light it is.
fn lamp_size(bulb: f32, range: f32, unseen: bool) -> f32 {
    let plain = if unseen && P::RayLampUnseen.v() >= 0.0 { P::RayLampUnseen.v() } else { P::RayLampSize.v() };
    if !P::RayLampReal.on() {
        return plain;
    }
    if bulb > 0.0 {
        return (bulb * P::RayLampScale.v()).clamp(P::RayLampLeast.v(), P::RayLampLargest.v().max(P::RayLampLeast.v()));
    }
    let none = P::RayLampUnknown.v() + P::RayLampPerReach.v() * range;
    if none > 0.0 { none } else { plain }
}

/// A lamp's colour as the physical light loop lights a white surface with it
/// (lights/display_shader.rs `nvf_light_colour`, `PHYSICAL_LAMP_GAIN`).
fn lamp_light(colour: Color, intensity: f32) -> Vec3 {
    let c = colour.to_linear();
    let shown = Vec3::new(c.red, c.green, c.blue).max(Vec3::ZERO) * intensity * bevy::camera::Exposure::default().exposure() / (4.0 * PI * PI);
    crate::medium_air_local::srgb_to_linear_hdr(shown) * nvf_rtgi::PHYSICAL_LAMP_GAIN
}

type Seen<'a> = (&'a GlobalTransform, Option<&'a InheritedVisibility>);

/// The lights of this frame.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn follow(
    mut commands: Commands,
    mut numbers: Local<Numbers>,
    sky: Option<Res<crate::sky::SkyState>>,
    frames: Res<bevy::diagnostic::FrameCount>,
    suns: Query<(&GlobalTransform, &DirectionalLight), With<crate::sky::Sun>>,
    points: Query<(Entity, Seen, &PointLight)>,
    spots: Query<(Entity, Seen, &SpotLight)>,
    (torches, placed): (Query<(), With<crate::flashlight::PlayerFlashlight>>, Query<&crate::lights::SessionLight>),
    cams: Query<(&GlobalTransform, &Projection, &Camera, Option<&bevy::light::EnvironmentMapLight>), With<FlyCam>>,
) {
    INDOORS.store(sky.as_deref().is_some_and(|s| s.interior.is_some()), Ordering::Relaxed);
    let Some((gt, Projection::Perspective(p), camera, around)) = cams.iter().find(|c| c.2.is_active).filter(|_| wanted()) else {
        commands.remove_resource::<RaysFrame>();
        return;
    };
    let eye = gt.translation();
    let mut all = Vec::new();
    let mut add = |e: Entity, (at, seen): Seen, range: f32, light: Vec3, spot: Option<(f32, f32)>, bulb: f32| {
        let place = at.translation();
        if !(seen.is_none_or(|s| s.get()) && range > 0.0 && light.max_element() > 0.0 && place.distance(eye) - range < P::RayReach.v()) {
            return;
        }
        let (scale, way) = spot.map_or((0.0, Vec4::ZERO), |(inner, outer)| {
            let scale = 1.0 / (inner.cos() - outer.cos()).max(1e-4);
            (scale, Vec3::from(at.forward()).extend(-outer.cos() * scale))
        });
        // (A placed light whose model is none is one of the lights a room is filled with.)
        let unseen = placed.get(e).is_ok_and(|l| l.model_kind().is_none());
        all.push((e, Lamp { at: place.extend(range), light: light.extend(scale), way, who: Vec4::new(0.0, lamp_size(bulb, range, unseen), -1.0, 0.0) }));
    };
    for (e, seen, l) in &points {
        add(e, seen, l.range, lamp_light(l.color, l.intensity), None, l.radius);
    }
    for (e, seen, l) in &spots {
        add(e, seen, l.range, lamp_light(l.color, l.intensity), Some((l.inner_angle, l.outer_angle)), l.radius);
    }
    all.sort_by(|a, b| a.1.at.truncate().distance_squared(eye).total_cmp(&b.1.at.truncate().distance_squared(eye)));
    all.truncate(LAMPS);
    let torch = all.iter().position(|l| torches.contains(l.0)).map_or(0.0, |i| i as f32 + 1.0);
    let indoors = sky.as_deref().is_some_and(|s| s.interior.is_some());
    if P::RayLampOn.on() && (indoors || P::RayLampOut.on()) {
        let numbers = numbers.of(all.iter().map(|l| l.0));
        for (l, n) in all.iter_mut().zip(numbers).take(P::RayLampMost.v().max(0.0) as usize) {
            if P::RayLampTorch.on() || !torches.contains(l.0) {
                l.1.who.x = f32::from(n);
            }
        }
    }
    let high = camera.physical_target_size().map_or(1080.0, |s| s.y.max(1) as f32);
    let mut now = RaysFrame { how: Vec4::new(2.0 * (p.fov * 0.5).tan() / high, (frames.0 % 4096) as f32, f32::from(indoors), torch), ..default() };
    if let Some(sky) = sky.as_deref() {
        let ours = crate::vegas_level::ours(sky);
        let linear = |c: [f32; 3]| Vec3::from(c.map(|b| (b / 255.0).clamp(0.0, 1.0).powf(2.2))) * ours;
        use fnv_world::sky::ColorType;
        now.ambient = linear(sky.interior.as_ref().map_or_else(|| sky.color_bytes(ColorType::Ambient), |cell| cell.ambient.map(f32::from))).extend(0.0);
        if !indoors {
            if let Some((at, sun)) = suns.iter().next() {
                let c = sun.color.to_linear();
                let light = Vec3::new(c.red, c.green, c.blue) * sun.illuminance * bevy::camera::Exposure::default().exposure() / PI * crate::vegas_level::undimmed(sky, true);
                now.sun = Vec3::from(at.back()).extend(f32::from(light.max_element() > 0.0));
                now.sun_light = light.extend(0.0);
            }
        }
    }
    let around = around.map(|a| {
        now.ambient.w = a.intensity * bevy::camera::Exposure::default().exposure();
        now.turn = Vec4::from(a.rotation.inverse());
        a.diffuse_map.id()
    });
    commands.insert_resource(now);
    commands.insert_resource(LampsNow(Lamps { all, eye, around }));
}

/// How many cards a leaf stands as, and what each tree's leaves were made into, by where they are kept.
type Standing = (usize, HashMap<usize, (std::sync::Weak<Mesh>, Handle<Mesh>)>);

/// Leaf cards turn to whoever looks, and no ray meets one that does: the cards that stand still in
/// their place (tree.rs `standing_cards`), one mesh for each tree's leaves.
fn stand_leaves(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut made: Local<Standing>,
    leaves: Query<(Entity, &crate::tree::LeavesKept, Has<StandsAs>)>,
) {
    let sides = if wanted() && P::RayTested.on() { P::RayLeaves.v() as usize } else { 0 };
    let changed = sides != made.0;
    if sides == 0 && !changed {
        return;
    }
    if changed {
        *made = (sides, default());
    }
    for (e, kept, stands) in &leaves {
        if sides == 0 {
            commands.entity(e).remove::<StandsAs>();
        } else if changed || !stands {
            let key = std::sync::Arc::as_ptr(&kept.0) as usize;
            // (Another tree's leaves may have taken the place of ones that are gone.)
            if made.1.get(&key).is_none_or(|m| m.0.upgrade().is_none()) {
                let Some(mesh) = crate::tree::standing_cards(&kept.0, sides) else { continue };
                made.1.insert(key, (std::sync::Arc::downgrade(&kept.0), meshes.add(mesh)));
            }
            commands.entity(e).insert(StandsAs(made.1[&key].1.clone()));
        }
    }
}

/// [`Lamps`] in the main world, taken from there by [`take`].
#[derive(Resource, Default)]
struct LampsNow(Lamps);

/// The frame's lights into the render world, and what is gone out of [`Drawings`].
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn take(
    mut commands: Commands,
    frame: Extract<Option<Res<RaysFrame>>>,
    lamps: Extract<Option<Res<LampsNow>>>,
    there: Extract<Query<RenderEntity, Or<(With<PointLight>, With<SpotLight>)>>>,
    mut gone: Extract<RemovedComponents<Mesh3d>>,
    mut fell: Extract<RemovedComponents<StandsAs>>,
    tufts: Extract<Option<Res<Tufts>>>,
    mut drawings: ResMut<Drawings>,
) {
    let d = &mut *drawings;
    d.moved.clear();
    d.relit.clear();
    let gone: Vec<Entity> = gone.read().chain(fell.read()).collect();
    let Some(frame) = frame.as_deref() else {
        if d.on {
            *d = default();
        }
        commands.remove_resource::<RaysFrame>();
        return;
    };
    commands.insert_resource(*frame);
    let with = [P::RayHair.on(), P::RayDecals.on()];
    if d.made_with != with {
        *d = Drawings { made_with: with, ..default() };
    }
    if let Some(l) = lamps.as_deref() {
        commands.insert_resource(Lamps { all: l.0.all.iter().filter_map(|(e, l)| Some((there.get(*e).ok()?, *l))).collect(), eye: l.0.eye, around: l.0.around });
    }
    if let Some(t) = tufts.as_deref().filter(|t| t.turn != d.tufts_turn) {
        (d.tufts, d.tufts_turn, d.changed) = (t.all.clone(), t.turn, true);
    }
    d.all = !d.on;
    d.on = true;
    for e in gone {
        d.changed |= d.things.remove(&e).is_some() | d.people.remove(&e).is_some();
    }
}

type Shown<'a, M> = (
    Entity,
    &'a Mesh3d,
    &'a MeshMaterial3d<M>,
    &'a GlobalTransform,
    &'a InheritedVisibility,
    Option<&'a Aabb>,
    Option<&'a SkinnedMesh>,
    (Has<crate::vegas_lamps::LampPart>, Option<&'a StandsAs>, Option<&'a crate::lod::Distant>),
);

/// The things drawn with the material `M`, as they changed since the last frame.
#[allow(clippy::type_complexity)]
fn gather<M: Drawn>(
    every: Extract<Query<Shown<'static, M>, Without<crate::solid_cores::SolidCore>>>,
    new: Extract<
        Query<
            Shown<'static, M>,
            (Without<crate::solid_cores::SolidCore>, Or<(Changed<Mesh3d>, Changed<MeshMaterial3d<M>>, Changed<GlobalTransform>, Changed<InheritedVisibility>, Changed<Aabb>, Changed<SkinnedMesh>, Changed<StandsAs>)>),
        >,
    >,
    (materials, edits): (Extract<Option<Res<Assets<M>>>>, Extract<Option<Res<Messages<AssetEvent<M>>>>>),
    mut read: Local<MessageCursor<AssetEvent<M>>>,
    mut drawings: ResMut<Drawings>,
) {
    let d = &mut *drawings;
    let (Some(materials), Some(edits)) = (materials.as_deref(), edits.as_deref()) else { return };
    if !d.on {
        read.clear(edits);
        return;
    }
    let mut edited = HashSet::new();
    for edit in read.read(edits) {
        if let AssetEvent::Modified { id } | AssetEvent::Added { id } = edit {
            edited.insert(id.untyped());
        }
    }
    for id in &edited {
        // (One that nothing drawn has is read when something is.)
        if let Some(known) = d.looks.get(id) {
            let now = materials.get(id.typed::<M>()).and_then(Drawn::look);
            if now != *known {
                // (A lit window's colour goes on through the evening: what the scene is told of it
                // is changed where it stands.)
                match (&now, known) {
                    (Some(now), Some(old)) if now.numbers_alone(old) => {
                        d.relit.insert(*id);
                    }
                    _ => d.changed = true,
                }
                d.looks.insert(*id, now);
            }
        }
    }
    #[allow(clippy::type_complexity)]
    let mut put = |(e, mesh, material, at, seen, ball, posed, (lamp, stands, far)): (Entity, &Mesh3d, &MeshMaterial3d<M>, &GlobalTransform, &InheritedVisibility, Option<&Aabb>, Option<&SkinnedMesh>, (bool, Option<&StandsAs>, Option<&crate::lod::Distant>))| {
        let id = material.id().untyped();
        d.looks.entry(id).or_insert_with(|| materials.get(material.id()).and_then(Drawn::look));
        if let (Some(skin), true) = (posed, seen.get()) {
            d.changed |= d.things.remove(&e).is_some();
            let now = Person { mesh: mesh.id(), look: id, binds: skin.inverse_bindposes.id(), joints: skin.joints.clone(), near: false };
            match d.people.get_mut(&e) {
                Some(old) if old.mesh == now.mesh && old.look == now.look => (old.binds, old.joints) = (now.binds, now.joints),
                old => {
                    // (One who was near is chosen again as another.)
                    d.changed |= old.is_some_and(|o| o.near);
                    d.people.insert(e, now);
                }
            }
            return;
        }
        if !seen.get() || (M::TURNS && stands.is_none()) {
            d.changed |= d.things.remove(&e).is_some() | d.people.remove(&e).is_some_and(|p| p.near);
            return;
        }
        let place = at.affine();
        let (middle, size) = ball.map_or((place.translation, 0.0), |b| (place.transform_point3a(b.center), b.half_extents.length() * place.matrix3.x_axis.length().max(place.matrix3.y_axis.length()).max(place.matrix3.z_axis.length())));
        let thing = Thing { mesh: stands.map_or(mesh.id(), |s| s.0.id()), far: far.copied(), look: id, at: place, middle, size, lamp, slot: None };
        match d.things.get_mut(&e) {
            Some(old) if old.mesh == thing.mesh && old.look == thing.look && old.lamp == thing.lamp => {
                if old.at != place || old.size != size {
                    *old = Thing { slot: old.slot, ..thing };
                    d.moved.push(e);
                }
            }
            _ => {
                d.things.insert(e, thing);
                d.changed = true;
            }
        }
    };
    if d.all {
        every.iter().for_each(&mut put);
    } else {
        new.iter().for_each(&mut put);
    }
}

/// How the people near the eye stand this frame.
fn pose(
    places: Extract<Query<&GlobalTransform>>,
    binds: Extract<Option<Res<Assets<SkinnedMeshInverseBindposes>>>>,
    lamps: Extract<Option<Res<LampsNow>>>,
    mut drawings: ResMut<Drawings>,
) {
    let d = &mut *drawings;
    d.poses.clear();
    d.bones.clear();
    let (Some(binds), Some(lamps), true) = (binds.as_deref(), lamps.as_deref(), d.on) else { return };
    let (eye, far) = (lamps.0.eye, if P::RayActors.on() { P::RayActorsFar.v() } else { -1.0 });
    for (e, person) in &mut d.people {
        let first = d.bones.len();
        let near = (|| {
            let at = places.get(*person.joints.first()?).ok()?.translation();
            // (Along the ground, as the original has it.)
            if (at - eye).xz().length() > far {
                return None;
            }
            for (joint, bind) in person.joints.iter().zip(binds.get(person.binds)?.iter()) {
                d.bones.push(places.get(*joint).ok()?.affine() * Affine3A::from_mat4(*bind));
            }
            Some(())
        })()
        .is_some();
        if near {
            d.poses.push((*e, first as u32, (d.bones.len() - first) as u32));
        } else {
            d.bones.truncate(first);
        }
        d.changed |= person.near != near;
        person.near = near;
    }
}

/// Free runs of places in a buffer, by where they start.
#[derive(Default)]
struct Runs {
    free: Vec<(u32, u32)>,
    end: u32,
}

impl Runs {
    /// `n` places: from a gap that holds them, else after the last.
    fn take(&mut self, n: u32) -> u32 {
        if let Some(i) = self.free.iter().position(|r| r.1 >= n) {
            let (at, all) = self.free[i];
            if all == n {
                self.free.remove(i);
            } else {
                self.free[i] = (at + n, all - n);
            }
            return at;
        }
        self.end += n;
        self.end - n
    }

    fn give(&mut self, at: u32, n: u32) {
        let i = self.free.partition_point(|r| r.0 < at);
        self.free.insert(i, (at, n));
        if i + 1 < self.free.len() && at + n == self.free[i + 1].0 {
            self.free[i].1 += self.free.remove(i + 1).1;
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == at {
            self.free[i - 1].1 += self.free.remove(i).1;
        }
        if let Some(last) = self.free.last().copied().filter(|r| r.0 + r.1 == self.end) {
            self.free.pop();
            self.end = last.0;
        }
    }
}

/// Small pictures of the textures things are drawn with, a layer each.
struct Shelf {
    side: u32,
    format: TextureFormat,
    most: u32,
    layers: u32,
    texture: Option<(Texture, TextureView)>,
    /// Where each lies, whether it is drawn there yet, and when a thing in the scene last had it.
    held: HashMap<AssetId<Image>, (u32, bool, u32)>,
    free: Vec<u32>,
}

impl Shelf {
    fn new(side: u32, format: TextureFormat, most: u32) -> Shelf {
        Shelf { side, format, most, layers: 0, texture: None, held: default(), free: Vec::new() }
    }

    fn levels(&self) -> u32 {
        self.side.ilog2() + 1
    }

    /// The layer of `image`, given one if it has none; [`NONE`] where there is no room.
    fn want(&mut self, image: Option<AssetId<Image>>, now: u32) -> u32 {
        let Some(image) = image else { return NONE };
        if let Some(h) = self.held.get_mut(&image) {
            h.2 = now;
            return h.0;
        }
        let layer = self.free.pop().or_else(|| (self.held.len() < self.most as usize).then_some(self.held.len() as u32)).or_else(|| {
            // The one longest out of the scene goes.
            let old = self.held.iter().filter(|h| h.1 .2 != now).min_by_key(|h| h.1 .2).map(|h| *h.0)?;
            self.held.remove(&old).map(|h| h.0)
        });
        let Some(layer) = layer else { return NONE };
        self.held.insert(image, (layer, false, now));
        layer
    }

    /// Room for every layer given; what to copy from the smaller one that was.
    fn grow(&mut self, device: &RenderDevice) -> Option<(Texture, u32)> {
        let need = self.held.values().map(|h| h.0 + 1).max().unwrap_or(0);
        if need <= self.layers && self.texture.is_some() {
            return None;
        }
        let was = self.layers;
        self.layers = need.max(2).next_power_of_two().max(64).min(self.most);
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("vegas_rays_pictures"),
            size: Extent3d { width: self.side, height: self.side, depth_or_array_layers: self.layers },
            mip_level_count: self.levels(),
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
        self.texture.replace((texture, view)).map(|old| (old.0, was))
    }
}

/// vegas_rays.wesl `Thing`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
struct ThingData {
    first: u32,
    /// 1 cut out, 2 land, 4 lit by nothing, 8 a lamp's model, 16 its glow has its colour,
    /// 32 a plant's.
    flags: u32,
    picture: u32,
    cut_picture: u32,
    colour: Vec4,
    glow: Vec4,
    uv: Vec4,
    shift: Vec2,
    glow_picture: u32,
    shine: u32,
    /// Two of the land's layers to a number; w how far one picture reaches.
    land: UVec4,
}

impl ThingData {
    /// What of a look is numbers alone ([`Look::numbers_alone`]).
    fn numbers(&mut self, look: &Look) {
        let unit = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        (self.colour, self.glow, self.shine) = (look.colour, look.glow.extend(0.0), unit(look.rough) | unit(look.metal) << 8);
    }
}

/// The numbers of a mesh's feeding (vegas_rays_feed.wgsl `Feed`).
#[derive(Clone, Copy, Default, ShaderType)]
struct Feed {
    vertices: u32,
    stride: u32,
    normal: u32,
    uv: u32,
    colour: u32,
    uv_b: u32,
    tangent: u32,
    indices: u32,
    wide: u32,
    first: u32,
    count: u32,
    land: u32,
}

/// A mesh in the scene: where its triangles' words start and how many it has; its structures, solid
/// and cut out; the last time it was in the scene.
struct Shape {
    first: u32,
    count: u32,
    blas: [Option<Blas>; 2],
    /// The cut-out one with a micromap (vegas_ray_maps.rs), what that was made of and its bytes; and what
    /// none can be made of.
    mapped: Option<(Key, Blas, u64)>,
    unmapped: Option<Key>,
    used: u32,
}

impl Shape {
    /// The structure that a thing of this shape is met by.
    fn structure(&self, cut: bool, mapped: bool) -> &Blas {
        match &self.mapped {
            Some(m) if mapped => &m.1,
            _ => self.blas[usize::from(cut)].as_ref().expect("made for it"),
        }
    }
}

/// Someone in the scene: as a [`Shape`], but for them alone, and for how they stood when it was made.
struct Body {
    mesh: AssetId<Mesh>,
    look: UntypedAssetId,
    first: u32,
    count: u32,
    /// Where their corners lie in [`Scene::posed`], and how many.
    corners: (u32, u32),
    cut: bool,
    blas: Blas,
    slot: u32,
    /// The scene's middle then, and their joints (empty: not posed yet).
    origin: Vec3,
    bones: Vec<Affine3A>,
}

/// Whose structure one is.
enum Whose {
    Mesh(AssetId<Mesh>),
    /// The mesh's cut-out one with a micromap.
    Mapped(AssetId<Mesh>),
    Person(Entity),
}

/// A structure to be built this frame.
struct Build {
    whose: Whose,
    cut: bool,
    size: BlasTriangleGeometrySizeDescriptor,
    vertices: Buffer,
    first_vertex: u32,
    stride: u64,
    indices: Option<(Buffer, u32)>,
}

/// What is to be drawn into the scene's buffers this frame, by [`build`].
#[derive(Default)]
struct Work {
    grown: Vec<(Texture, Texture, u32, u32)>,
    grown_triangles: Option<(Buffer, u64)>,
    /// The feeds as they are chosen, before their numbers are written; the poses' before them.
    raw: Vec<(Feed, Buffer, Buffer)>,
    raw_poses: Vec<(Feed, Buffer)>,
    feeds: Vec<(BindGroup, u32, u32)>,
    poses: Vec<(BindGroup, u32, u32)>,
    builds: Vec<Build>,
    copies: Vec<(BindGroup, Vec<TextureView>, bool)>,
    places: bool,
}

/// The scene.
#[derive(Resource)]
pub(crate) struct Scene {
    shapes: HashMap<AssetId<Mesh>, Shape>,
    bodies: EntityHashMap<Body>,
    runs: Runs,
    /// The corners of the people as they stand, twelve words each: the place, the normal, the
    /// texture's, the colour.
    posed: Option<(Buffer, u32)>,
    posed_runs: Runs,
    bones: StorageBuffer<Vec<[Vec4; 3]>>,
    triangles: Option<(Buffer, u32)>,
    tlas: Option<(Tlas, u32)>,
    /// How many things stand in it, and where its middle lies.
    count: u32,
    origin: Vec3,
    /// Where the eye was when they were chosen.
    chosen: Option<Vec3>,
    pictures: Shelf,
    cuts: Shelf,
    things: StorageBuffer<Vec<ThingData>>,
    lamps: StorageBuffer<Vec<Lamp>>,
    frame: UniformBuffer<RaysFrame>,
    feeds: DynamicUniformBuffer<Feed>,
    work: Work,
    now: u32,
    /// Things left for a later frame, or pictures not loaded yet; whether some were made ready
    /// when they were last chosen; and for how many frames it has waited.
    waiting: bool,
    busy: bool,
    waited: u32,
    group: Option<BindGroup>,
    said: u32,
}

#[derive(Resource)]
pub(crate) struct RayPipelines {
    /// Said once: no rays on this card.
    refused: Option<String>,
    scene: BindGroupLayoutDescriptor,
    feed: BindGroupLayoutDescriptor,
    copy: BindGroupLayoutDescriptor,
    ids: Option<([CachedComputePipelineId; 2], [CachedRenderPipelineId; 2])>,
    /// The pictures' own, and the one they are drawn with.
    tiled: Sampler,
}

impl RayPipelines {
    /// The layout of [`Scene::group`], group 2 of a pass that traces.
    pub(crate) fn scene(&self) -> &BindGroupLayoutDescriptor {
        &self.scene
    }
}

const FEED: &str = "embedded://nvforever/vegas_rays_feed.wgsl";

fn init(mut commands: Commands, device: Res<RenderDevice>, info: Res<RenderAdapterInfo>, assets: Res<AssetServer>, cache: Res<PipelineCache>, mut allocator: ResMut<MeshAllocatorSettings>) {
    let limits = device.limits();
    let refused = if !crate::rt_settings::has_ray_queries(device.wgpu_device()) {
        Some("This graphics card or its driver does not trace rays!".to_string())
    } else if crate::rtgi_volume::driver_rule(&info) == crate::rtgi_volume::DriverRule::KnownCrash {
        Some("This graphics driver is known to crash while it traces rays!".to_string())
    } else if !allocator.extra_buffer_usages.contains(BufferUsages::BLAS_INPUT | BufferUsages::STORAGE) {
        Some("Start the game once more: its memory has to be made ready for rays!".to_string())
    } else {
        None
    };
    say(refused.clone().unwrap_or_else(|| "On.".into()));
    let stages = ShaderStages::FRAGMENT | ShaderStages::COMPUTE;
    let scene = BindGroupLayoutDescriptor::new(
        "vegas_rays_layout",
        &BindGroupLayoutEntries::sequential(
            stages,
            (
                BindingType::AccelerationStructure { vertex_return: false }.into_bind_group_layout_entry_builder(),
                storage_buffer_read_only_sized(false, None),
                storage_buffer_read_only_sized(false, None),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                uniform_buffer::<RaysFrame>(false),
                storage_buffer_read_only_sized(false, None),
                texture_cube(TextureSampleType::Float { filterable: true }),
            ),
        ),
    );
    let feed = BindGroupLayoutDescriptor::new(
        "vegas_rays_feed_layout",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (uniform_buffer::<Feed>(true), storage_buffer_read_only_sized(false, None), storage_buffer_read_only_sized(false, None), storage_buffer_sized(false, None)),
        ),
    );
    let copy = BindGroupLayoutDescriptor::new(
        "vegas_rays_copy_layout",
        &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering))),
    );
    let ids = refused.is_none().then(|| {
        let shader: Handle<Shader> = assets.load(FEED);
        let draws = |entry: &'static str, format| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("vegas_rays_copy".into()),
                layout: vec![copy.clone()],
                vertex: VertexState { shader: shader.clone(), entry_point: Some("whole".into()), ..default() },
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    entry_point: Some(entry.into()),
                    targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                    ..default()
                }),
                ..default()
            })
        };
        let copies = [draws("copy", TextureFormat::Rgba8UnormSrgb), draws("copy_cut", TextureFormat::R8Unorm)];
        let feeds = ["feed", "pose"].map(|entry| cache.queue_compute_pipeline(ComputePipelineDescriptor { label: Some("vegas_rays_feed".into()), layout: vec![feed.clone()], shader: shader.clone(), entry_point: Some(entry.into()), ..default() }));
        (feeds, copies)
    });
    let tiled = device.create_sampler(&SamplerDescriptor {
        address_mode_u: AddressMode::Repeat,
        address_mode_v: AddressMode::Repeat,
        mag_filter: FilterMode::Linear,
        min_filter: FilterMode::Linear,
        mipmap_filter: MipmapFilterMode::Linear,
        ..default()
    });
    let most = limits.max_texture_array_layers.min(1024);
    let side = |p: P| (p.v().clamp(32.0, 512.0) as u32).next_power_of_two();
    commands.insert_resource(Scene {
        shapes: default(),
        bodies: default(),
        runs: default(),
        posed: None,
        posed_runs: default(),
        bones: default(),
        triangles: None,
        tlas: None,
        count: 0,
        origin: Vec3::ZERO,
        chosen: None,
        pictures: Shelf::new(side(P::RayPictures), TextureFormat::Rgba8UnormSrgb, most),
        cuts: Shelf::new(side(P::RayCuts), TextureFormat::R8Unorm, most),
        things: default(),
        lamps: default(),
        frame: default(),
        feeds: default(),
        work: default(),
        now: 0,
        waiting: false,
        busy: false,
        waited: 0,
        group: None,
        said: 0,
    });
    allocator.set_changed();
    commands.insert_resource(Maps::new(&device, &assets, &cache, refused.is_none()));
    commands.insert_resource(RayPipelines { refused, scene, feed, copy, ids, tiled });
}

/// A mesh as its triangles are read: what of it stands where, or none where rays cannot take it.
fn layout(mesh: &RenderMesh) -> Option<Feed> {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList {
        return None;
    }
    let layout = &mesh.layout.0;
    let of = |id: MeshVertexAttribute, format: VertexFormat| {
        let k = layout.attribute_ids().iter().position(|a| *a == id.id)?;
        let a = &layout.layout().attributes[k];
        (a.format == format && a.offset.is_multiple_of(4)).then_some((a.offset / 4) as u32)
    };
    let stride = layout.layout().array_stride;
    if of(Mesh::ATTRIBUTE_POSITION, VertexFormat::Float32x3) != Some(0) || !stride.is_multiple_of(4) {
        return None;
    }
    let or = |k: Option<u32>| k.unwrap_or(u32::MAX);
    Some(Feed {
        stride: (stride / 4) as u32,
        normal: or(of(Mesh::ATTRIBUTE_NORMAL, VertexFormat::Float32x3)),
        uv: or(of(Mesh::ATTRIBUTE_UV_0, VertexFormat::Float32x2)),
        colour: or(of(Mesh::ATTRIBUTE_COLOR, VertexFormat::Float32x4)),
        uv_b: or(of(Mesh::ATTRIBUTE_UV_1, VertexFormat::Float32x2)),
        tangent: or(of(Mesh::ATTRIBUTE_TANGENT, VertexFormat::Float32x4)),
        ..default()
    })
}

/// Where a skinned mesh keeps a corner's joints and how much of each, or none where it is not kept as
/// the engine's own skinning has it.
fn limbs(mesh: &RenderMesh) -> Option<[u32; 2]> {
    let layout = &mesh.layout.0;
    let of = |id: MeshVertexAttribute, format: VertexFormat| {
        let k = layout.attribute_ids().iter().position(|a| *a == id.id)?;
        let a = &layout.layout().attributes[k];
        (a.format == format && a.offset.is_multiple_of(4)).then_some((a.offset / 4) as u32)
    };
    Some([of(Mesh::ATTRIBUTE_JOINT_INDEX, VertexFormat::Uint16x4)?, of(Mesh::ATTRIBUTE_JOINT_WEIGHT, VertexFormat::Float32x4)?])
}

/// Whether no joint went or turned further than `most` game units (at a limb's length).
fn still(now: &[Affine3A], then: &[Affine3A], most: f32) -> bool {
    now.len() == then.len()
        && now.iter().zip(then).all(|(a, b)| {
            let turned = a.matrix3 - b.matrix3;
            a.translation.distance(b.translation) <= most && [turned.x_axis, turned.y_axis, turned.z_axis].iter().all(|v| v.length() * 32.0 <= most)
        })
}

/// The twelve numbers of a place, rows first, seen from `origin`.
fn placed(at: &Affine3A, origin: Vec3) -> [f32; 12] {
    let (m, t) = (at.matrix3, at.translation - Vec3A::from(origin));
    [m.x_axis.x, m.y_axis.x, m.z_axis.x, t.x, m.x_axis.y, m.y_axis.y, m.z_axis.y, t.y, m.x_axis.z, m.y_axis.z, m.z_axis.z, t.z]
}

/// The scene as it is to be this frame: what stands in it, what is built, drawn and fed for it.
#[allow(clippy::too_many_arguments)]
fn prepare(
    mut scene: ResMut<Scene>,
    (mut drawings, mut maps): (ResMut<Drawings>, ResMut<Maps>),
    pipelines: Res<RayPipelines>,
    frame: Option<Res<RaysFrame>>,
    lamps: Option<Res<Lamps>>,
    cache: Res<PipelineCache>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    (meshes, allocator, edits): (Res<RenderAssets<RenderMesh>>, Res<MeshAllocator>, Res<ExtractedAssets<RenderMesh>>),
    (images, blank, clusters): (Res<RenderAssets<GpuImage>>, Res<FallbackImage>, Res<GlobalClusterableObjectMeta>),
) {
    let s = &mut *scene;
    let d = &mut *drawings;
    s.work = default();
    let (Some(frame), Some(lamps), Some((feed, copies)), None) = (frame, lamps, &pipelines.ids, &pipelines.refused) else {
        if s.group.is_some() || !s.shapes.is_empty() {
            // All of it goes with the last effect that asks for it.
            let sides = (s.pictures.side, s.cuts.side, s.pictures.most);
            (s.shapes, s.runs, s.triangles, s.tlas, s.group, s.chosen, s.count) = (default(), default(), None, None, None, None, 0);
            (s.bodies, s.posed, s.posed_runs) = (default(), None, default());
            s.pictures = Shelf::new(sides.0, TextureFormat::Rgba8UnormSrgb, sides.2);
            s.cuts = Shelf::new(sides.1, TextureFormat::R8Unorm, sides.2);
        }
        return;
    };
    if feed.iter().any(|id| cache.get_compute_pipeline(*id).is_none()) || copies.iter().any(|id| cache.get_render_pipeline(*id).is_none()) {
        return;
    }
    s.now = s.now.wrapping_add(1);
    let now = s.now;
    // A mesh whose corners changed is built anew.
    for id in edits.modified.iter().chain(&edits.removed) {
        if let Some(old) = s.shapes.remove(id) {
            s.runs.give(old.first, old.count);
            d.changed = true;
        }
        let theirs: Vec<Entity> = s.bodies.iter().filter(|b| b.1.mesh == *id).map(|b| *b.0).collect();
        for e in theirs {
            s.forget(e);
            d.changed = true;
        }
    }
    let eye = lamps.eye;
    let other_maps = maps.begin(&device, &queue, &cache);
    // (What is not there for long, such as a mesh that never comes, is asked for now and then.)
    s.waited = if s.waiting && !d.changed { s.waited.saturating_add(1) } else { 0 };
    let waiting = s.waiting && (s.busy || s.waited <= WAITS || s.waited.is_multiple_of(WAITS));
    let choose = d.changed || waiting || other_maps || s.chosen.is_none_or(|c| c.distance_squared(eye) > STEP * STEP);
    let limits = device.limits();
    let mut relit = false;
    if choose {
        choose_things(s, d, &mut maps, eye, now, &device, &limits, &meshes, &allocator);
    } else {
        // What only moved.
        let origin = s.origin;
        let mut moved = false;
        for e in &d.moved {
            let Some(thing) = d.things.get(e) else { continue };
            if let (Some(slot), Some((tlas, _))) = (thing.slot, &mut s.tlas) {
                if let Some(Some(place)) = tlas.get_mut_single(slot as usize) {
                    place.transform = placed(&thing.at, origin);
                    moved = true;
                }
            }
        }
        s.work.places = moved;
        relit = relight(s, d);
    }
    pose_people(s, d, now, &device, &queue, &meshes, &allocator);
    // The pictures that are loaded and not drawn yet.
    let copy_layout = cache.get_bind_group_layout(&pipelines.copy);
    for (shelf, cut) in [(&mut s.pictures, false), (&mut s.cuts, true)] {
        if let Some((old, layers)) = shelf.grow(&device) {
            let new = shelf.texture.as_ref().expect("just made").0.clone();
            s.work.grown.push((old, new, layers, shelf.side));
        }
        let Some((texture, _)) = &shelf.texture else { continue };
        let levels = if cut { 1 } else { shelf.levels() };
        let mut left = MOST_COPIED;
        for (image, (layer, drawn, _)) in shelf.held.iter_mut().filter(|h| !h.1 .1) {
            let Some(image) = images.get(*image) else { continue };
            *drawn = true;
            let what = &image.texture_descriptor;
            if what.dimension != TextureDimension::D2 || what.size.depth_or_array_layers != 1 || what.sample_count != 1 || !matches!(what.format.sample_type(None, Some(device.features())), Some(TextureSampleType::Float { filterable: true })) {
                continue;
            }
            let group = device.create_bind_group("vegas_rays_copy", &copy_layout, &BindGroupEntries::sequential((&image.texture_view, &pipelines.tiled)));
            let views = (0..levels)
                .map(|level| {
                    texture.create_view(&TextureViewDescriptor {
                        dimension: Some(TextureViewDimension::D2),
                        base_mip_level: level,
                        mip_level_count: Some(1),
                        base_array_layer: *layer,
                        array_layer_count: Some(1),
                        ..default()
                    })
                })
                .collect();
            s.work.copies.push((group, views, cut));
            left -= 1;
            if left == 0 {
                break;
            }
        }
    }
    // The lights, seen from the scene's middle.
    let mut frame = *frame;
    let mut near: Vec<Lamp> = lamps
        .all
        .iter()
        .map(|(e, l)| {
            let place = clusters.entity_to_index.get(e).map_or(-1.0, |i| *i as f32);
            Lamp { at: (l.at.truncate() - s.origin).extend(l.at.w), who: Vec4::new(l.who.x, l.who.y, place, 0.0), ..*l }
        })
        .collect();
    frame.origin = s.origin.extend(near.len() as f32);
    if near.is_empty() {
        near.push(default());
    }
    *s.lamps.get_mut() = near;
    s.lamps.write_buffer(&device, &queue);
    let around = lamps.around.and_then(|a| images.get(a)).filter(|a| a.texture_descriptor.size.depth_or_array_layers == 6);
    if around.is_none() {
        frame.ambient.w = 0.0;
    }
    s.frame.set(frame);
    s.frame.write_buffer(&device, &queue);
    if choose || relit {
        s.things.write_buffer(&device, &queue);
    }
    feed_shapes(s, &pipelines, &cache, &device, &queue);
    maps.lay_out(&device, &queue, &cache, s.triangles.as_ref().map(|t| &t.0), s.cuts.texture.as_ref().map(|t| &t.1), &pipelines.tiled);
    s.group = (|| {
        let (tlas, _) = s.tlas.as_ref()?;
        Some(device.create_bind_group(
            "vegas_rays",
            &cache.get_bind_group_layout(&pipelines.scene),
            &[
                BindGroupEntry { binding: 0, resource: BindingResource::AccelerationStructure(tlas) },
                BindGroupEntry { binding: 1, resource: s.things.binding()? },
                BindGroupEntry { binding: 2, resource: s.triangles.as_ref()?.0.as_entire_binding() },
                BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&s.pictures.texture.as_ref()?.1) },
                BindGroupEntry { binding: 4, resource: BindingResource::TextureView(&s.cuts.texture.as_ref()?.1) },
                BindGroupEntry { binding: 5, resource: BindingResource::Sampler(&pipelines.tiled) },
                BindGroupEntry { binding: 6, resource: s.frame.binding()? },
                BindGroupEntry { binding: 7, resource: s.lamps.binding()? },
                BindGroupEntry { binding: 8, resource: BindingResource::TextureView(around.map_or(&blank.cube.texture_view, |a| &a.texture_view)) },
            ],
        ))
    })();
}

/// The looks that changed in their numbers alone, told to the things that have them: whether any
/// stands in the scene.
fn relight(s: &mut Scene, d: &Drawings) -> bool {
    if d.relit.is_empty() {
        return false;
    }
    let things = d.things.values().filter(|t| d.relit.contains(&t.look)).filter_map(|t| Some((t.slot?, t.look)));
    let people = d.people.iter().filter(|p| d.relit.contains(&p.1.look)).filter_map(|(e, p)| Some((s.bodies.get(e)?.slot, p.look)));
    let told = s.things.get_mut();
    let mut any = false;
    for (slot, look) in things.chain(people) {
        let (Some(Some(look)), Some(thing)) = (d.looks.get(&look), told.get_mut(slot as usize)) else { continue };
        thing.numbers(look);
        any = true;
    }
    any
}

/// What a ray's end on a thing is told: its look, its pictures given their layers.
fn what_is(pictures: &mut Shelf, cuts: &mut Shelf, look: &Look, first: u32, cut: bool, lamp: bool, now: u32) -> ThingData {
    let m = look.uv.matrix2;
    let mut layers = [NONE; 6];
    let mut land = UVec4::ZERO;
    if let Some(l) = &look.land {
        for (k, layer) in l.layers.iter().enumerate() {
            layers[k] = pictures.want(*layer, now);
        }
        land = UVec4::new(layers[0] | layers[1] << 16, layers[2] | layers[3] << 16, layers[4] | layers[5] << 16, l.repeat.to_bits());
    }
    let mut thing = ThingData {
        first,
        flags: u32::from(cut) | u32::from(look.land.is_some()) << 1 | u32::from(look.unlit) << 2 | u32::from(lamp) << 3 | u32::from(look.tints) << 4 | u32::from(look.leaf) << 5,
        picture: pictures.want(look.picture, now),
        cut_picture: if cut { cuts.want(look.picture, now) } else { NONE },
        uv: Vec4::new(m.x_axis.x, m.x_axis.y, m.y_axis.x, m.y_axis.y),
        shift: look.uv.translation,
        glow_picture: if look.glow.max_element() > 0.0 && P::RayGlows.on() { pictures.want(look.glow_picture, now) } else { NONE },
        land,
        ..default()
    };
    thing.numbers(look);
    thing
}

/// Sees to it that the scene has the mesh `id`, cut out or solid: whether it can be stood in it
/// now. `far`: how far from the eye the first of it stands; `budget`: the triangles that may be made
/// ready in a frame, and that there is room for.
#[allow(clippy::too_many_arguments)]
fn shape_for(s: &mut Scene, id: AssetId<Mesh>, look: &Look, cut: bool, far: f32, built: &mut u32, (budget, most): (u32, u32), now: u32, (device, limits): (&RenderDevice, &WgpuLimits), (meshes, allocator): (&RenderAssets<RenderMesh>, &MeshAllocator)) -> bool {
    let known = s.shapes.get(&id);
    if known.is_none_or(|k| k.blas[usize::from(cut)].is_none()) {
        let (Some(mesh), Some(vertices)) = (meshes.get(id), allocator.mesh_vertex_slice(&id)) else {
            s.waiting = true;
            return false;
        };
        let Some(mut feed) = layout(mesh) else { return false };
        let (corners, wide, indices) = match &mesh.buffer_info {
            RenderMeshBufferInfo::Indexed { count, index_format } => {
                let Some(slice) = allocator.mesh_index_slice(&id) else {
                    s.waiting = true;
                    return false;
                };
                (*count, Some(*index_format), Some((slice.buffer.clone(), slice.range.start)))
            }
            RenderMeshBufferInfo::NonIndexed => (mesh.vertex_count, None, None),
        };
        let count = corners / 3;
        if count == 0 || count > limits.max_blas_primitive_count || vertices.buffer.size().max(indices.as_ref().map_or(0, |i| i.0.size())) > limits.max_storage_buffer_binding_size {
            return false;
        }
        if *built > 0 && *built + count > budget && far > if P::RayBudget.v() > 0.0 { P::RayBudgetNear.v() } else { 0.0 } {
            s.waiting = true;
            return false;
        }
        *built += count;
        let shape = match s.shapes.entry(id) {
            bevy::platform::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
            bevy::platform::collections::hash_map::Entry::Vacant(v) => {
                let first = s.runs.take(count);
                if s.runs.end > most {
                    s.runs.give(first, count);
                    return false;
                }
                feed.vertices = vertices.range.start * feed.stride;
                feed.indices = indices.as_ref().map_or(0, |i| i.1);
                feed.wide = match wide {
                    None => 0,
                    Some(IndexFormat::Uint16) => 1,
                    Some(IndexFormat::Uint32) => 2,
                };
                (feed.first, feed.count) = (first, count);
                if let Some(land) = &look.land {
                    feed.land = 1;
                    if !land.carried {
                        feed.uv = u32::MAX;
                    }
                }
                let index_buffer = indices.as_ref().map_or_else(|| vertices.buffer.clone(), |i| i.0.clone());
                s.work.raw.push((feed, vertices.buffer.clone(), index_buffer));
                v.insert(Shape { first, count, blas: [None, None], mapped: None, unmapped: None, used: now })
            }
        };
        let size = size_of_shape(mesh, count, cut);
        shape.blas[usize::from(cut)] = Some(device.wgpu_device().create_blas(
            &CreateBlasDescriptor { label: Some("vegas_rays_shape"), flags: AccelerationStructureFlags::PREFER_FAST_TRACE, update_mode: AccelerationStructureUpdateMode::Build },
            BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
        ));
        s.work.builds.push(Build {
            whose: Whose::Mesh(id),
            cut,
            size,
            vertices: vertices.buffer.clone(),
            first_vertex: vertices.range.start,
            stride: u64::from(feed.stride) * 4,
            indices,
        });
    }
    true
}

/// Chooses what stands in the scene round `eye`, gives each its structure and says what it is.
#[allow(clippy::too_many_arguments)]
fn choose_things(s: &mut Scene, d: &mut Drawings, maps: &mut Maps, eye: Vec3, now: u32, device: &RenderDevice, limits: &WgpuLimits, meshes: &RenderAssets<RenderMesh>, allocator: &MeshAllocator) {
    d.changed = false;
    (s.chosen, s.waiting) = (Some(eye), false);
    s.origin = (eye / 1024.0).round() * 1024.0;
    let (reach, small) = (P::RayReach.v(), P::RaySmall.v());
    let from = Vec3A::from(eye);
    // How far the distance is met, its land and what stands there.
    let far_land = if P::RayFarLand.on() { P::RayFar.v().max(reach) } else { reach };
    let far_things = if P::RayFarThings.on() { P::RayFar.v().max(reach) } else { reach };
    let mut near: Vec<(f32, Entity)> = Vec::new();
    for (e, t) in &mut d.things {
        t.slot = None;
        let far = (t.middle.distance(from) - t.size).max(0.0);
        let within = match t.far {
            None => reach,
            Some(crate::lod::Distant::Land) => far_land,
            Some(crate::lod::Distant::Things) => far_things,
        };
        if far <= within && (t.size == 0.0 || t.size >= small * far) {
            near.push((far, *e));
        }
    }
    near.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(limits.max_tlas_instance_count.min(1 << 20) as usize);
    let budget = if P::RayBudget.v() > 0.0 { P::RayBudget.v() as u32 } else { MOST_BUILT };
    let most = (limits.max_storage_buffer_binding_size.min(limits.max_buffer_size) / (4 * WORDS)).min(u64::from(u32::MAX) / WORDS) as u32;
    let mut built = 0;
    let mut stands: Vec<(Entity, ThingData, u8, bool, bool)> = Vec::with_capacity(near.len());
    for (far, e) in near {
        let t = &d.things[&e];
        let Some(Some(look)) = d.looks.get(&t.look) else { continue };
        let cut = look.colour.w > 0.0 && look.picture.is_some() && P::RayTested.on();
        if look.colour.w > 0.0 && !cut {
            continue;
        }
        if !shape_for(s, t.mesh, look, cut, far, &mut built, (budget, most), now, (device, limits), (meshes, allocator)) {
            continue;
        }
        let shape = s.shapes.get_mut(&t.mesh).expect("made just above");
        shape.used = now;
        let first = shape.first;
        let data = what_is(&mut s.pictures, &mut s.cuts, look, first, cut, t.lamp, now);
        let mask = if t.far.is_some() { FAR } else if t.lamp { LAMP } else if look.decal { DECAL } else if cut { CUT } else { SOLID };
        let mapped = cut && mapped_for(s, maps, t.mesh, look, now, device, meshes, allocator);
        stands.push((e, data, mask, cut, mapped));
    }
    let things = stands.len() as u32;
    let mut people: Vec<(Entity, ThingData, u8)> = Vec::new();
    // Those no longer near go first: their room is another's.
    let gone: Vec<Entity> = s.bodies.iter().filter(|(e, b)| d.people.get(*e).is_none_or(|p| !p.near || p.mesh != b.mesh || p.look != b.look)).map(|b| *b.0).collect();
    for e in gone {
        s.forget(e);
    }
    for (e, p) in d.people.iter().filter(|p| p.1.near) {
        if things as usize + people.len() >= limits.max_tlas_instance_count.min(1 << 20) as usize {
            break;
        }
        let Some(Some(look)) = d.looks.get(&p.look) else { continue };
        let cut = look.colour.w > 0.0 && look.picture.is_some() && P::RayTested.on();
        if look.colour.w > 0.0 && !cut {
            continue;
        }
        if s.bodies.get(e).is_some_and(|b| b.cut != cut) {
            s.forget(*e);
        }
        if !s.bodies.contains_key(e) {
            let Some(mesh) = meshes.get(p.mesh) else {
                s.waiting = true;
                continue;
            };
            let count = match &mesh.buffer_info {
                RenderMeshBufferInfo::Indexed { count, .. } => *count,
                RenderMeshBufferInfo::NonIndexed => mesh.vertex_count,
            } / 3;
            if layout(mesh).is_none() || limbs(mesh).is_none() || count == 0 || count > limits.max_blas_primitive_count {
                continue;
            }
            let first = s.runs.take(count);
            if s.runs.end > most {
                s.runs.give(first, count);
                continue;
            }
            let blas = device.wgpu_device().create_blas(
                &CreateBlasDescriptor { label: Some("vegas_rays_person"), flags: AccelerationStructureFlags::PREFER_FAST_BUILD, update_mode: AccelerationStructureUpdateMode::Build },
                BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size_of_shape(mesh, count, cut)] },
            );
            let corners = (s.posed_runs.take(mesh.vertex_count), mesh.vertex_count);
            s.bodies.insert(*e, Body { mesh: p.mesh, look: p.look, first, count, corners, cut, blas, slot: 0, origin: s.origin, bones: Vec::new() });
        }
        let data = what_is(&mut s.pictures, &mut s.cuts, look, s.bodies[e].first, cut, false, now);
        people.push((*e, data, if cut { CUT } else { SOLID }));
    }
    // The grass: a type's tuft once, as many times as it stands there.
    let mut tufts: Vec<(ThingData, AssetId<Mesh>, bool, &[Affine3A])> = Vec::new();
    let mut count = things + people.len() as u32;
    for t in &d.tufts {
        let id = t.mesh.id();
        if t.at.is_empty() || !shape_for(s, id, &t.look, true, 0.0, &mut built, (budget, most), now, (device, limits), (meshes, allocator)) {
            continue;
        }
        let shape = s.shapes.get_mut(&id).expect("made just above");
        shape.used = now;
        let first = shape.first;
        let data = what_is(&mut s.pictures, &mut s.cuts, &t.look, first, true, false, now);
        let room = limits.max_tlas_instance_count.min(1 << 20).saturating_sub(count);
        let at = &t.at[..t.at.len().min(room as usize)];
        count += at.len() as u32;
        let mapped = mapped_for(s, maps, id, &t.look, now, device, meshes, allocator);
        tufts.push((data, id, mapped, at));
    }
    if s.tlas.as_ref().is_none_or(|t| t.1 < count) {
        let room = count.max(1).next_power_of_two().max(1024).min(limits.max_tlas_instance_count);
        let tlas = device.wgpu_device().create_tlas(&CreateTlasDescriptor {
            label: Some("vegas_rays_scene"),
            max_instances: room,
            flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        (s.tlas, s.count) = (Some((tlas, room)), 0);
    }
    let (tlas, _) = s.tlas.as_mut().expect("made just above");
    let mut data = Vec::with_capacity(stands.len().max(1));
    for (i, (e, thing, mask, cut, mapped)) in stands.into_iter().enumerate() {
        let t = d.things.get_mut(&e).expect("chosen from there");
        t.slot = Some(i as u32);
        let blas = s.shapes[&t.mesh].structure(cut, mapped);
        tlas[i] = Some(TlasInstance::new(blas, placed(&t.at, s.origin), i as u32, mask));
        data.push(thing);
    }
    let n_people = people.len();
    for (i, (e, thing, mask)) in (things..).zip(people) {
        let body = s.bodies.get_mut(&e).expect("made just above");
        body.slot = i;
        tlas[i as usize] = Some(TlasInstance::new(&body.blas, placed(&Affine3A::from_translation(body.origin), s.origin), i, mask));
        data.push(thing);
    }
    let mut i = things as usize + n_people;
    for (thing, id, mapped, at) in tufts {
        let blas = s.shapes[&id].structure(true, mapped);
        for place in at {
            tlas[i] = Some(TlasInstance::new(blas, placed(place, s.origin), data.len() as u32, CUT));
            i += 1;
        }
        data.push(thing);
    }
    for i in count..s.count {
        tlas[i as usize] = None;
    }
    s.count = count;
    if data.is_empty() {
        data.push(default());
    }
    *s.things.get_mut() = data;
    s.work.places = true;
    s.busy = built > 0 || !s.work.builds.is_empty();
    // Meshes long out of it go, once the last build that had them is done.
    let old: Vec<AssetId<Mesh>> = s.shapes.iter().filter(|(_, k)| now.wrapping_sub(k.used) > 600).map(|(id, _)| *id).collect();
    for id in old {
        if let Some(k) = s.shapes.remove(&id) {
            s.runs.give(k.first, k.count);
        }
    }
    say(format!("On: {} things of {} kinds round you, {} triangles.{}", count, s.shapes.len() + s.bodies.len(), s.runs.end, if s.waiting { " Still taking some in." } else { "" }));
    if s.said == 0 && count > 0 && !s.waiting {
        s.said = 1;
        info!("vegas rays: {count} things of {} meshes, {} triangles, round the eye", s.shapes.len(), s.runs.end);
    }
}

/// Whether things of the cut-out mesh `id` that look like `look` are traced through a micromap, which is
/// made now if there is none and room for one.
#[allow(clippy::too_many_arguments)]
fn mapped_for(s: &mut Scene, maps: &mut Maps, id: AssetId<Mesh>, look: &Look, now: u32, device: &RenderDevice, meshes: &RenderAssets<RenderMesh>, allocator: &MeshAllocator) -> bool {
    let (Some(picture), true) = (look.picture, maps.on()) else { return false };
    let key = Key::new(picture, look.colour.w, &look.uv, look.leaf);
    let layer = s.cuts.want(Some(picture), now);
    let Some(shape) = s.shapes.get(&id) else { return false };
    match &shape.mapped {
        Some(m) if m.0 == key => return true,
        // (Another look of the same mesh has it: this one goes without.)
        Some(m) if m.0.holds() => return false,
        _ => {}
    }
    if layer == NONE || shape.unmapped == Some(key) {
        return false;
    }
    if !s.cuts.held.get(&picture).is_some_and(|h| h.1) {
        // Its picture is drawn first.
        s.waiting = true;
        return false;
    }
    let (Some(mesh), Some(vertices)) = (meshes.get(id), allocator.mesh_vertex_slice(&id)) else { return false };
    let Some(feed) = layout(mesh) else { return false };
    let indices = match &mesh.buffer_info {
        RenderMeshBufferInfo::Indexed { .. } => {
            let Some(slice) = allocator.mesh_index_slice(&id) else { return false };
            Some((slice.buffer.clone(), slice.range.start))
        }
        RenderMeshBufferInfo::NonIndexed => None,
    };
    let (run, size) = ((shape.first, shape.count), size_of_shape(mesh, shape.count, true));
    let held = s.shapes.values().filter_map(|k| k.mapped.as_ref()).map(|m| m.2).sum();
    let mut wait = false;
    let made = maps.make(device, run, layer, &key, &look.uv, &size, held, &mut wait);
    s.waiting |= wait;
    let shape = s.shapes.get_mut(&id).expect("seen just above");
    let Some((blas, bytes)) = made else {
        if !wait {
            shape.unmapped = Some(key);
        }
        return false;
    };
    shape.mapped = Some((key, blas, bytes));
    s.work.builds.push(Build { whose: Whose::Mapped(id), cut: true, size, vertices: vertices.buffer.clone(), first_vertex: vertices.range.start, stride: u64::from(feed.stride) * 4, indices });
    true
}

/// What a structure of `count` triangles of `mesh` is to hold.
fn size_of_shape(mesh: &RenderMesh, count: u32, cut: bool) -> BlasTriangleGeometrySizeDescriptor {
    let wide = match &mesh.buffer_info {
        RenderMeshBufferInfo::Indexed { index_format, .. } => Some(*index_format),
        RenderMeshBufferInfo::NonIndexed => None,
    };
    BlasTriangleGeometrySizeDescriptor {
        vertex_format: VertexFormat::Float32x3,
        vertex_count: mesh.vertex_count,
        index_format: wide,
        index_count: wide.map(|_| count * 3),
        flags: if cut { AccelerationStructureGeometryFlags::empty() } else { AccelerationStructureGeometryFlags::OPAQUE },
    }
}

/// The people in the scene as they stand now: their corners, their triangles and their structures,
/// all made anew. (The original keeps a structure and moves it for some frames; the engine's
/// graphics library only makes them anew.)
fn pose_people(s: &mut Scene, d: &Drawings, now: u32, device: &RenderDevice, queue: &RenderQueue, meshes: &RenderAssets<RenderMesh>, allocator: &MeshAllocator) {
    let need = s.posed_runs.end;
    if need == 0 {
        s.posed = None;
        return;
    }
    if s.posed.as_ref().is_none_or(|p| p.1 < need) {
        let room = need.next_power_of_two().max(1 << 14);
        // (What was in the smaller one is in the structures made from it.)
        let posed = device.create_buffer(&BufferDescriptor {
            label: Some("vegas_rays_posed"),
            size: u64::from(room) * POSED * 4,
            usage: BufferUsages::STORAGE | BufferUsages::BLAS_INPUT,
            mapped_at_creation: false,
        });
        s.posed = Some((posed, room));
    }
    let posed = s.posed.as_ref().expect("made just above").0.clone();
    let every = P::RayActorsEach.v().max(1.0) as u32;
    let stir = if P::RayActorsStill.on() { P::RayActorsStir.v() } else { -1.0 };
    let mut bones: Vec<[Vec4; 3]> = Vec::new();
    for (n, (e, first, count)) in d.poses.iter().enumerate() {
        let Some(body) = s.bodies.get_mut(e) else { continue };
        let theirs = &d.bones[*first as usize..(*first + *count) as usize];
        if !body.bones.is_empty() && (!(now.wrapping_add(n as u32)).is_multiple_of(every) || still(theirs, &body.bones, stir)) {
            continue;
        }
        let (Some(mesh), Some(vertices)) = (meshes.get(body.mesh), allocator.mesh_vertex_slice(&body.mesh)) else { continue };
        let (Some(from), Some([joints, shares])) = (layout(mesh), limbs(mesh)) else { continue };
        let (wide, indices) = match &mesh.buffer_info {
            RenderMeshBufferInfo::Indexed { index_format, .. } => {
                let Some(slice) = allocator.mesh_index_slice(&body.mesh) else { continue };
                (if *index_format == IndexFormat::Uint16 { 1 } else { 2 }, Some((slice.buffer.clone(), slice.range.start)))
            }
            RenderMeshBufferInfo::NonIndexed => (0, None),
        };
        // `pose` reads a [`Feed`] its own way (vegas_rays_feed.wgsl).
        s.work.raw_poses.push((
            Feed { vertices: vertices.range.start * from.stride, uv_b: joints, tangent: shares, indices: bones.len() as u32, wide: *count, first: body.corners.0, count: body.corners.1, land: 0, ..from },
            vertices.buffer.clone(),
        ));
        bones.extend(theirs.iter().map(|m| {
            let (m, t) = (m.matrix3, m.translation - Vec3A::from(s.origin));
            [Vec4::new(m.x_axis.x, m.y_axis.x, m.z_axis.x, t.x), Vec4::new(m.x_axis.y, m.y_axis.y, m.z_axis.y, t.y), Vec4::new(m.x_axis.z, m.y_axis.z, m.z_axis.z, t.z)]
        }));
        let has = |k: u32, at: u32| if k == u32::MAX { u32::MAX } else { at };
        s.work.raw.push((
            Feed {
                vertices: body.corners.0 * POSED as u32,
                stride: POSED as u32,
                normal: has(from.normal, 3),
                uv: has(from.uv, 6),
                colour: has(from.colour, 8),
                uv_b: u32::MAX,
                tangent: u32::MAX,
                indices: indices.as_ref().map_or(0, |i| i.1),
                wide,
                first: body.first,
                count: body.count,
                land: 0,
            },
            posed.clone(),
            indices.as_ref().map_or_else(|| posed.clone(), |i| i.0.clone()),
        ));
        s.work.builds.push(Build {
            whose: Whose::Person(*e),
            cut: body.cut,
            size: size_of_shape(mesh, body.count, body.cut),
            vertices: posed.clone(),
            first_vertex: body.corners.0,
            stride: POSED * 4,
            indices,
        });
        (body.origin, body.bones) = (s.origin, theirs.to_vec());
        if let Some(Some(place)) = s.tlas.as_mut().and_then(|t| t.0.get_mut_single(body.slot as usize)) {
            place.transform = placed(&Affine3A::from_translation(body.origin), s.origin);
        }
        s.work.places = true;
    }
    if !bones.is_empty() {
        *s.bones.get_mut() = bones;
        s.bones.write_buffer(device, queue);
    }
}

/// The new meshes' triangles: room for them and what feeds them.
fn feed_shapes(s: &mut Scene, pipelines: &RayPipelines, cache: &PipelineCache, device: &RenderDevice, queue: &RenderQueue) {
    let need = s.runs.end.max(1);
    if s.triangles.as_ref().is_none_or(|t| t.1 < need) {
        let limits = device.limits();
        let most = (limits.max_storage_buffer_binding_size.min(limits.max_buffer_size) / (4 * WORDS)) as u32;
        let room = need.next_power_of_two().max(1 << 16).min(most).max(need);
        let new = device.create_buffer(&BufferDescriptor {
            label: Some("vegas_rays_triangles"),
            size: u64::from(room) * WORDS * 4,
            usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        s.work.grown_triangles = s.triangles.replace((new, room)).map(|(old, n)| (old, u64::from(n) * WORDS * 4));
    }
    let (raw, poses) = (std::mem::take(&mut s.work.raw), std::mem::take(&mut s.work.raw_poses));
    if raw.is_empty() {
        return;
    }
    s.feeds.clear();
    let at: Vec<u32> = raw.iter().map(|(feed, ..)| s.feeds.push(feed)).collect();
    let at_poses: Vec<u32> = poses.iter().map(|(feed, _)| s.feeds.push(feed)).collect();
    s.feeds.write_buffer(device, queue);
    let layout = cache.get_bind_group_layout(&pipelines.feed);
    let mut groups: HashMap<BufferId, BindGroup> = default();
    for ((feed, vertices), at) in poses.into_iter().zip(at_poses) {
        let (Some(uniform), Some(bones), Some((posed, _))) = (s.feeds.binding(), s.bones.binding(), &s.posed) else { return };
        let group = groups.entry(vertices.id()).or_insert_with(|| device.create_bind_group("vegas_rays_pose", &layout, &BindGroupEntries::sequential((uniform, vertices.as_entire_binding(), bones, posed.as_entire_binding()))));
        s.work.poses.push((group.clone(), at, feed.count.div_ceil(64)));
    }
    let out = &s.triangles.as_ref().expect("made just above").0;
    let mut groups: HashMap<(BufferId, BufferId), BindGroup> = default();
    for ((feed, vertices, indices), at) in raw.into_iter().zip(at) {
        let Some(uniform) = s.feeds.binding() else { return };
        let group = groups.entry((vertices.id(), indices.id())).or_insert_with(|| {
            device.create_bind_group("vegas_rays_feed", &layout, &BindGroupEntries::sequential((uniform, vertices.as_entire_binding(), indices.as_entire_binding(), out.as_entire_binding())))
        });
        s.work.feeds.push((group.clone(), at, feed.count.div_ceil(64)));
    }
}

/// Builds and draws what [`prepare`] laid out, before anything of the frame traces.
pub(crate) fn build(scene: Option<ResMut<Scene>>, maps: Option<ResMut<Maps>>, pipelines: Option<Res<RayPipelines>>, cache: Res<PipelineCache>, mut ctx: RenderContext) {
    let (Some(mut scene), Some(mut maps), Some(pipelines)) = (scene, maps, pipelines) else { return };
    let Some((feed, copies)) = &pipelines.ids else { return };
    let work = std::mem::take(&mut scene.work);
    let (Some(feed), Some(pose), Some(copy), Some(copy_cut)) = (cache.get_compute_pipeline(feed[0]), cache.get_compute_pipeline(feed[1]), cache.get_render_pipeline(copies[0]), cache.get_render_pipeline(copies[1])) else { return };
    let encoder = ctx.command_encoder();
    for (old, new, layers, side) in &work.grown {
        for level in 0..old.mip_level_count() {
            encoder.copy_texture_to_texture(
                TexelCopyTextureInfo { texture: old, mip_level: level, origin: Origin3d::ZERO, aspect: TextureAspect::All },
                TexelCopyTextureInfo { texture: new, mip_level: level, origin: Origin3d::ZERO, aspect: TextureAspect::All },
                Extent3d { width: (side >> level).max(1), height: (side >> level).max(1), depth_or_array_layers: *layers },
            );
        }
    }
    if let (Some((old, bytes)), Some((new, _))) = (&work.grown_triangles, &scene.triangles) {
        encoder.copy_buffer_to_buffer(old, 0, new, 0, *bytes);
    }
    if !work.feeds.is_empty() {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("vegas_rays_feed"), timestamp_writes: None });
        // (People's corners as they stand, then every triangle's.)
        for (pipeline, all) in [(pose, &work.poses), (feed, &work.feeds)] {
            pass.set_pipeline(pipeline);
            for (group, at, groups) in all {
                pass.set_bind_group(0, &**group, &[*at]);
                pass.dispatch_workgroups(*groups, 1, 1);
            }
        }
    }
    for (group, views, cut) in &work.copies {
        for view in views {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("vegas_rays_copy"),
                color_attachments: &[Some(RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: Operations::default() })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(if *cut { copy_cut } else { copy });
            pass.set_bind_group(0, &**group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    if !work.places && work.builds.is_empty() {
        return;
    }
    maps.draw(encoder, &cache);
    let scene = &*scene;
    let entries: Vec<BlasBuildEntry> = work
        .builds
        .iter()
        .filter_map(|b| {
            let blas = match &b.whose {
                Whose::Mesh(mesh) => scene.shapes.get(mesh)?.blas[usize::from(b.cut)].as_ref()?,
                Whose::Mapped(mesh) => &scene.shapes.get(mesh)?.mapped.as_ref()?.1,
                Whose::Person(e) => &scene.bodies.get(e)?.blas,
            };
            let geometry = BlasTriangleGeometry {
                size: &b.size,
                vertex_buffer: &b.vertices,
                first_vertex: b.first_vertex,
                vertex_stride: b.stride,
                index_buffer: b.indices.as_ref().map(|i| &*i.0),
                first_index: b.indices.as_ref().map(|i| i.1),
                transform_buffer: None,
                transform_buffer_offset: None,
            };
            Some(BlasBuildEntry { blas, geometry: BlasGeometries::TriangleGeometries(vec![geometry]) })
        })
        .collect();
    encoder.build_acceleration_structures(entries.iter(), scene.tlas.iter().map(|t| &t.0));
}

impl Scene {
    /// Someone leaves the scene.
    fn forget(&mut self, e: Entity) {
        if let Some(b) = self.bodies.remove(&e) {
            self.runs.give(b.first, b.count);
            self.posed_runs.give(b.corners.0, b.corners.1);
        }
    }

    /// The scene as group 2 of a pass that traces, once there is one.
    pub(crate) fn group(&self) -> Option<&BindGroup> {
        self.group.as_ref()
    }
}

/// The scene's preparation, before those of the passes that trace it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Made;

pub struct VegasRaysPlugin;

impl Plugin for VegasRaysPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_rays_feed.wgsl");
        bevy::shader::load_shader_library!(app, "vegas_rays.wesl");
        app.add_plugins((crate::vegas_ray_mirror::VegasRayMirrorPlugin, crate::vegas_ray_shade::VegasRayShadePlugin, crate::vegas_ray_maps::VegasRayMapsPlugin));
        app.init_resource::<Tufts>().add_systems(Update, stand_leaves);
        app.add_systems(PostUpdate, follow.after(bevy::transform::TransformSystems::Propagate));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app
            .init_resource::<Drawings>()
            .add_systems(RenderStartup, init)
            .add_systems(
                ExtractSchedule,
                (take, gather::<NifMaterial>, gather::<NifBlendMaterial>, gather::<crate::terrain::TerrainMaterial>, gather::<crate::tree::BarkMaterial>, gather::<crate::tree::LeafMaterial>, gather::<StandardMaterial>, pose).chain(),
            )
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources).in_set(Made))
            .add_systems(Core3d, build.before(Core3dSystems::Prepass));
    }

    /// The structures are built from the engine's own vertices, whose memory has to be made for it
    /// (at RenderStartup, once the card is known): only where rays are asked for and can be traced.
    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        let can = render_app.world().get_resource::<RenderDevice>().is_some_and(|d| crate::rt_settings::has_ray_queries(d.wgpu_device()));
        if can && (P::RayIn.on() || P::RayOut.on()) {
            render_app.world_mut().get_resource_or_init::<MeshAllocatorSettings>().extra_buffer_usages |= BufferUsages::BLAS_INPUT | BufferUsages::STORAGE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_are_given_back_and_taken_again() {
        let mut r = Runs::default();
        let at = [r.take(10), r.take(20), r.take(30)];
        assert_eq!((at, r.end), ([0, 10, 30], 60));
        r.give(0, 10);
        r.give(10, 20);
        assert_eq!(r.free, [(0, 30)]);
        assert_eq!(r.take(25), 0);
        r.give(30, 30);
        assert_eq!((r.free.clone(), r.end), (vec![], 25), "the end moves back over what is free");
    }

    /// A window that lights up at dusk changes what the things are told of it and nothing else.
    #[test]
    fn a_look_that_changed_in_its_numbers_is_told_where_it_stands() {
        let look = |glow: f32, w: f32| Look {
            colour: Vec4::new(0.5, 0.5, 0.5, w),
            picture: None,
            glow: Vec3::splat(glow),
            glow_picture: None,
            uv: Affine2::IDENTITY,
            unlit: false,
            tints: true,
            decal: false,
            leaf: false,
            rough: 0.5,
            metal: 0.0,
            land: None,
        };
        assert!(look(0.4, 0.0).numbers_alone(&look(0.2, 0.0)));
        assert!(!look(0.4, 0.0).numbers_alone(&look(0.0, 0.0)), "its glow's picture is asked for");
        assert!(!look(0.2, 0.5).numbers_alone(&look(0.2, 0.0)), "it is cut out now");
        assert!(!Look { decal: true, ..look(0.4, 0.0) }.numbers_alone(&look(0.4, 0.0)));
        // Told in place, it is what it would be told anew.
        let (mut pictures, mut cuts) = (Shelf::new(16, TextureFormat::Rgba8UnormSrgb, 4), Shelf::new(16, TextureFormat::R8Unorm, 4));
        let mut told = what_is(&mut pictures, &mut cuts, &look(0.2, 0.0), 7, false, false, 1);
        let anew = Look { rough: 0.9, metal: 1.0, colour: Vec4::new(0.1, 0.2, 0.3, 0.0), ..look(0.4, 0.0) };
        told.numbers(&anew);
        assert_eq!(told, what_is(&mut pictures, &mut cuts, &anew, 7, false, false, 2));
    }

    #[test]
    fn a_lamp_keeps_its_number_while_it_is_near() {
        let e = |n: u32| Entity::from_raw_u32(n).unwrap();
        let mut n = Numbers::default();
        assert_eq!(n.of([e(1), e(2), e(3)].into_iter()), [1, 2, 3]);
        assert_eq!(n.of([e(3), e(4), e(1)].into_iter()), [3, 4, 1], "2's is not given again at once");
        for i in 5..3000 {
            assert!(n.of([e(1), e(i)].into_iter()).iter().all(|k| (1..=Numbers::MOST).contains(k)));
        }
        assert_eq!(n.of([e(1)].into_iter()), [1]);
    }

    #[test]
    fn who_stands_still_is_told_by_every_joint() {
        let at = |x: f32, turn: f32| Affine3A::from_rotation_translation(Quat::from_rotation_y(turn), Vec3::new(x, 0.0, 0.0));
        let then = [at(0.0, 0.0), at(10.0, 0.0)];
        assert!(still(&then, &then, 0.0) && still(&[at(0.0, 0.0), at(10.04, 0.0)], &then, 0.05));
        assert!(!still(&[at(0.0, 0.0), at(10.06, 0.0)], &then, 0.05) && !still(&[at(0.0, 0.1), at(10.0, 0.0)], &then, 0.05));
        assert!(!still(&then, &then[..1], 1.0) && !still(&then, &then, -1.0), "off: never still");
    }

    #[test]
    fn a_picture_long_unused_gives_its_layer_up() {
        let mut s = Shelf::new(64, TextureFormat::R8Unorm, 2);
        let id = |n: u128| Some(AssetId::<Image>::Uuid { uuid: bevy::asset::uuid::Uuid::from_u128(n) });
        assert_eq!((s.want(id(1), 1), s.want(id(2), 1), s.want(None, 1)), (0, 1, NONE));
        assert_eq!(s.want(id(3), 1), NONE, "both are in the scene");
        assert_eq!((s.want(id(2), 2), s.want(id(3), 2)), (1, 0));
    }

    #[test]
    fn a_blended_thing_is_not_met_unless_it_is_a_cut_out() {
        let blended = StandardMaterial { alpha_mode: AlphaMode::Blend, ..default() };
        assert!(Look::of(&blended).is_none());
        assert_eq!(Look::of(&StandardMaterial { alpha_mode: AlphaMode::Mask(0.5), ..default() }).expect("cut").colour.w, 0.5);
        let mut nif = NifMaterial { base: blended, ..default() };
        assert!(nif.look().is_none());
        nif.extension.blended_cutout = Some(0.25);
        assert_eq!(nif.look().expect("a cut-out").colour.w, 0.25);
        nif.extension.first_person = true;
        assert!(nif.look().is_none(), "the gun in your hands");
    }
}
