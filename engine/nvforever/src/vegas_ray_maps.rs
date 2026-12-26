//! Opacity micromaps for the fences, leaves and grass of the ray traced scene (UNOFFICIAL port of Vegas
//! Shaders' `[Main.Main.RayTracing] OpacityMicromaps`: NvrRtOmm.inl, RtOmm.comp; vegas_ray_maps.wgsl,
//! docs/design/vegas-shaders.md section 22). A ray that meets a cut-out stops there and asks the shader
//! whether it hit a hole. With a micromap the card knows by itself where most of a triangle is solid or
//! open, and only asks about the rest. The picture is the same; how much faster it is depends on how much
//! of what is met is cut out.
//!
//! Only cards whose driver has `VK_EXT_opacity_micromap` can do it, and only a device made with it: asked
//! for at the start ([`MicromapsInitPlugin`]), put to work by the engine's copy of wgpu-hal
//! (engine/vendor/wgpu-hal `nvf_micromap.rs`). Before any thing of the game gets one, rays are sent at
//! triangles whose micromaps are known ([`Maps::begin`]); after, a part of each new one is held against
//! the test the shaders make. One wrong answer and all of it stays off for the run.
use bevy::prelude::*;
use bevy::render::render_resource::binding_types::{sampler, storage_buffer_read_only_sized, storage_buffer_sized, texture_2d_array, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::raw_vulkan_init::{AdditionalVulkanFeatures, RawVulkanInitSettings};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use nvf_assets::vegas_values::P;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use wgpu::hal::api::Vulkan;
use wgpu::hal::vulkan::NvfMicromapAsk;

/// Micromaps begun in a frame, and the small triangles of all of them at the most.
const JOBS: usize = 8;
const SMALL_A_FRAME: u32 = 1 << 20;
/// One micromap's small triangles at the most, which says how finely its triangles are split.
const SMALL_EACH: u32 = 1 << 19;
/// The finest: about a texel each on a leaf's card.
const FINEST: u32 = 8;
/// The most memory they take together.
const MOST_BYTES: u64 = 384 << 20;
/// Places on each that are held against the shaders' own test.
const LOOKS: u32 = 16384;
/// Rays of the first trial, for each fineness.
const TRIAL: u32 = 65536;
/// Frames after which a run with them counts as one that works.
const WORKS: u32 = 240;

/// Whether the first trial counts whatever it says: in the tests alone, whose device has the extension by a
/// layer that only takes the calls.
const TRUST: bool = cfg!(test);

/// In NVForever's folder while micromaps are being tried: found at a start, the last run did not get
/// past them.
const FUSE: &str = "VegasShaders.micromaps-tried";

/// Whether this run's device was asked for with them, and whether the last run stopped on them.
static ASKED: AtomicBool = AtomicBool::new(false);
static BLOWN: AtomicBool = AtomicBool::new(false);
/// What the menu says of them.
static WORD: Mutex<String> = Mutex::new(String::new());

fn fuse() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    fnv_install::EngineHome::default_root().map(|h| h.join(FUSE))
}

fn put_out() {
    if let Some(f) = fuse() {
        let _ = std::fs::remove_file(f);
    }
}

fn say(what: impl Into<String>) {
    if let Ok(mut w) = WORD.lock() {
        *w = what.into();
    }
}

/// The menu's words on them, after those on the scene (vegas_rays.rs `word`).
pub(crate) fn word() -> String {
    if !P::RayMaps.on() {
        return String::new();
    }
    if BLOWN.load(Ordering::Relaxed) {
        return " Micromaps: left off, the game stopped the last time it tried them. To try once more, turn the switch off and on and start the game again.".into();
    }
    if !ASKED.load(Ordering::Relaxed) {
        return " Micromaps: from the next start of the game.".into();
    }
    WORD.lock().map(|w| format!(" Micromaps: {w}")).unwrap_or_default()
}

/// Whether a settings file asks for them: the switch, and rays indoors or outdoors.
pub fn asked(toml: &str) -> bool {
    let values = crate::vegas_settings::read(toml).unwrap_or_default();
    let on = |p: P| values.iter().any(|v| v.0 == p && v.2 > 0.5);
    on(P::RayMaps) && (on(P::RayIn) || on(P::RayOut))
}

/// Marks, in Bevy's `AdditionalVulkanFeatures`, a device made with them.
struct MicromapsEnabled;

/// Asks for the extension when Bevy makes the Vulkan device, where the settings want it. Added before
/// `DefaultPlugins`: Bevy reads the callbacks when it makes the renderer.
pub struct MicromapsInitPlugin {
    pub asked: bool,
}

impl Plugin for MicromapsInitPlugin {
    fn build(&self, app: &mut App) {
        if !self.asked {
            return;
        }
        if fuse().is_some_and(|f| f.is_file()) {
            warn!("Vegas Shaders: opacity micromaps left off: the last run stopped while it tried them");
            BLOWN.store(true, Ordering::Relaxed);
            return;
        }
        ASKED.store(true, Ordering::Relaxed);
        say("this card or its driver has none.");
        let mut settings = app.world_mut().get_resource_or_init::<RawVulkanInitSettings>();
        // SAFETY: the callback adds an extension and its feature only where the adapter offers both, and
        // removes nothing.
        unsafe { settings.add_create_device_callback(ask) };
    }
}

fn ask(args: &mut wgpu::hal::vulkan::CreateDeviceCallbackArgs<'_, '_, '_>, adapter: &wgpu::hal::vulkan::Adapter, features: &mut AdditionalVulkanFeatures) {
    use ash::{ext, khr, vk};
    let has = |name| adapter.physical_device_capabilities().supports_extension(name);
    let rays = args.extensions.contains(&khr::ray_query::NAME);
    if !rays || !has(ext::opacity_micromap::NAME) || !has(khr::synchronization2::NAME) {
        return;
    }
    let mut maps = vk::PhysicalDeviceOpacityMicromapFeaturesEXT::default();
    let mut all = vk::PhysicalDeviceFeatures2::default().push_next(&mut maps);
    // SAFETY: the chain holds one structure of an extension the device offers.
    unsafe { adapter.shared_instance().raw_instance().get_physical_device_features2(adapter.raw_physical_device(), &mut all) };
    if maps.micromap != vk::TRUE {
        return;
    }
    for name in [khr::synchronization2::NAME, ext::opacity_micromap::NAME] {
        if !args.extensions.contains(&name) {
            args.extensions.push(name);
        }
    }
    // Must outlive the device's making, which only the callback's caller sees the end of: one small
    // allocation is kept for each device made.
    let chained = Box::leak(Box::new(vk::PhysicalDeviceOpacityMicromapFeaturesEXT { p_next: args.create_info.p_next.cast_mut(), micromap: vk::TRUE, ..Default::default() }));
    args.create_info.p_next = std::ptr::from_ref(chained).cast();
    features.insert::<MicromapsEnabled>();
}

/// What a micromap was made of: another picture, cut or way of laying it needs another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Key {
    pub picture: AssetId<Image>,
    cut: u32,
    uv: [u32; 6],
    /// Whether they are a tree's leaves, and what is said of them for that ([`says`]).
    leaf: bool,
    says: u32,
}

impl Key {
    pub(crate) fn new(picture: AssetId<Image>, cut: f32, uv: &bevy::math::Affine2, leaf: bool) -> Key {
        Key { picture, cut: cut.to_bits(), uv: uv.to_cols_array().map(f32::to_bits), leaf, says: says(leaf) }
    }

    /// Whether it was made under the settings of now.
    pub(crate) fn holds(&self) -> bool {
        self.says == says(self.leaf)
    }
}

/// What a micromap may say (vegas_ray_maps.wgsl `Job.says`).
///
/// 1: holes are open. Not while corners are traced as if cut-outs had none, whose rays would see them all
/// the same (a place that is open is passed before the ray's own flags are asked).
///
/// 2: the rest is solid. Not on leaves while they let some of the sun through: the shader is not asked
/// about what is solid, and could not let it by.
fn may_say(leaf: bool, whole: bool, through: bool) -> u32 {
    u32::from(!whole) | u32::from(!(leaf && through)) << 1
}

/// [`may_say`] under the settings of now.
fn says(leaf: bool) -> u32 {
    may_say(leaf, P::RayOpenOn.on() && P::RayOpenCuts.v() > 0.5 && P::RayOpenCuts.v() < 1.5, P::RaySunLeaves.v() > 0.0)
}

/// vegas_ray_maps.wgsl `Job`.
#[derive(Clone, Copy, Default, ShaderType)]
struct JobData {
    first: u32,
    count: u32,
    level: u32,
    layer: u32,
    uv: Vec4,
    shift: Vec2,
    cut: f32,
    says: u32,
    states: u32,
    list: u32,
    numbers: u32,
    counts: u32,
    looks: u32,
    seed: u32,
    spare: UVec2,
}

/// vegas_ray_maps_probe.wgsl `Probe`.
#[derive(Clone, Copy, Default, ShaderType)]
struct ProbeData {
    level: u32,
    count: u32,
    looks: u32,
    seed: u32,
}

/// A micromap to be worked out this frame.
struct Job {
    data: JobData,
    work: Buffer,
}

/// Where the parts of a micromap's buffer lie, in bytes: Vulkan wants most of them at a multiple of 256.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Parts {
    states: u64,
    list: u64,
    numbers: u64,
    counts: u64,
    scratch: u64,
    end: u64,
}

impl Parts {
    /// For `count` triangles split `4 ^ level` times, with `scratch` bytes to work in, in a buffer that
    /// lies at `at` on the GPU.
    fn new(count: u32, level: u32, scratch: u64, at: u64) -> Parts {
        let up = |v: u64| (at + v).next_multiple_of(256) - at;
        let states = up(0);
        let list = up(states + states_bytes(count, level));
        let numbers = list + 8 * u64::from(count);
        let counts = numbers + 4 * u64::from(count);
        let work = up(counts + 16);
        Parts { states, list, numbers, counts, scratch: work, end: work + scratch.next_multiple_of(4) }
    }
}

/// The bytes the states of `count` triangles take: two bits each, a triangle's from a whole byte on.
fn states_bytes(count: u32, level: u32) -> u64 {
    (u64::from(count) * (2u64 << (2 * level)).max(8) / 8).next_multiple_of(4)
}

/// How often the triangles of a mesh of `count` are split, up to `finest`; None where even one time is
/// too much.
fn level_of(count: u32, finest: u32) -> Option<u32> {
    (1..=finest.min(FINEST)).rev().find(|l| u64::from(count) << (2 * l) <= u64::from(SMALL_EACH))
}

/// What is asked of the card and not read yet.
struct Reading {
    buffer: Buffer,
    /// How many answers of four numbers.
    count: usize,
    trial: bool,
    /// 0 not asked for, 1 asked for, 2 there, 3 lost.
    stage: Arc<AtomicU8>,
    /// Kept until then: what the trial's structures were made from, which wgpu does not know of.
    _kept: Vec<Buffer>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// This device has none.
    None,
    Untried,
    Trying,
    Good,
    /// Wrong, for the rest of the run.
    Bad,
}

/// The micromaps, in the render world.
#[derive(Resource)]
pub(crate) struct Maps {
    state: State,
    finest: u32,
    layout: BindGroupLayoutDescriptor,
    probe: BindGroupLayoutDescriptor,
    /// `list`, `states`, `check`; `ask`.
    ids: Option<([CachedComputePipelineId; 3], CachedComputePipelineId)>,
    jobs: Vec<Job>,
    small: u32,
    uniforms: DynamicUniformBuffer<JobData>,
    groups: Vec<(BindGroup, u32, u32)>,
    out: Option<Buffer>,
    readings: Vec<Reading>,
    /// Whether things were traced through them, and what they said, when the scene was last chosen.
    were: (bool, [u32; 2]),
    frames: u32,
    /// Made, and of their small triangles how many are known.
    made: u32,
    known: [u64; 2],
}

/// The engine's own wgpu device, where it is a Vulkan one.
fn hal<R>(device: &RenderDevice, f: impl FnOnce(&wgpu::hal::vulkan::Device) -> R) -> Option<R> {
    // SAFETY: nothing is destroyed through it.
    let d = unsafe { device.wgpu_device().as_hal::<Vulkan>() }?;
    Some(f(&d))
}

fn address(device: &RenderDevice, buffer: &Buffer) -> Option<u64> {
    // SAFETY: as in `hal`.
    let b = unsafe { buffer.as_hal::<Vulkan>() }?;
    hal(device, |d| d.nvf_buffer_address(&b)).filter(|a| *a != 0)
}

/// A bottom level structure of `size` whose triangles carry the micromap that `parts` of `work` say.
fn blas_with(device: &RenderDevice, work: &Buffer, parts: &Parts, (count, level): (u32, u32), size: &BlasTriangleGeometrySizeDescriptor, flags: AccelerationStructureFlags) -> Option<Blas> {
    let at = address(device, work)?;
    let ask = NvfMicromapAsk { triangles: count, level, states: at + parts.states, array: at + parts.list, index: at + parts.numbers, scratch: at + parts.scratch };
    // SAFETY: the parts lie in `work`, which the passes that fill it keep until the frame is done.
    if !hal(device, |d| unsafe { d.nvf_next_blas(ask) })? {
        return None;
    }
    let blas = device.wgpu_device().create_blas(
        &CreateBlasDescriptor { label: Some("vegas_rays_mapped"), flags, update_mode: AccelerationStructureUpdateMode::Build },
        BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] },
    );
    hal(device, |d| d.nvf_next_blas_done())?.then_some(blas)
}

const SHADER: &str = "embedded://nvforever/vegas_ray_maps.wgsl";
const PROBE: &str = "embedded://nvforever/vegas_ray_maps_probe.wgsl";

impl Maps {
    pub(crate) fn new(device: &RenderDevice, assets: &AssetServer, cache: &PipelineCache, rays: bool) -> Maps {
        let finest = if rays { hal(device, |d| d.nvf_micromap_most_level()).unwrap_or(0) } else { 0 };
        let layout = BindGroupLayoutDescriptor::new(
            "vegas_ray_maps_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::COMPUTE,
                (
                    uniform_buffer::<JobData>(true),
                    storage_buffer_read_only_sized(false, None),
                    texture_2d_array(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    storage_buffer_sized(false, None),
                ),
            ),
        );
        let probe = BindGroupLayoutDescriptor::new(
            "vegas_ray_maps_probe_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::COMPUTE,
                (
                    uniform_buffer::<ProbeData>(false),
                    BindingType::AccelerationStructure { vertex_return: false }.into_bind_group_layout_entry_builder(),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_read_only_sized(false, None),
                    storage_buffer_sized(false, None),
                ),
            ),
        );
        let ids = (finest > 0 || cfg!(test) && rays).then(|| {
            let queue = |shader: &'static str, layout: &BindGroupLayoutDescriptor, entry: &'static str| {
                cache.queue_compute_pipeline(ComputePipelineDescriptor { label: Some("vegas_ray_maps".into()), layout: vec![layout.clone()], shader: assets.load(shader), entry_point: Some(entry.into()), ..default() })
            };
            (["list", "states", "check"].map(|e| queue(SHADER, &layout, e)), queue(PROBE, &probe, "ask"))
        });
        if finest > 0 {
            info!("Vegas Shaders: this card has opacity micromaps, a triangle split up to {finest} times");
            say("being tried.");
        }
        Maps {
            state: if finest > 0 { State::Untried } else { State::None },
            finest,
            layout,
            probe,
            ids,
            jobs: Vec::new(),
            small: 0,
            uniforms: default(),
            groups: Vec::new(),
            out: None,
            readings: Vec::new(),
            were: (false, [0; 2]),
            frames: 0,
            made: 0,
            known: [0; 2],
        }
    }

    /// Whether things are traced through them.
    pub(crate) fn on(&self) -> bool {
        self.state == State::Good && P::RayMaps.on()
    }

    fn bad(&mut self, why: String) {
        error!("Vegas Shaders: opacity micromaps are off for this run: {why}");
        say("off, they did not match on this card.");
        self.state = State::Bad;
        self.jobs.clear();
        put_out();
    }

    /// A frame begins: what the card answered is read, the first trial made. Whether the scene has to be
    /// chosen again, for the things that are now to be traced through them or no longer.
    pub(crate) fn begin(&mut self, device: &RenderDevice, queue: &RenderQueue, cache: &PipelineCache) -> bool {
        self.jobs.clear();
        self.groups.clear();
        self.small = 0;
        self.read();
        if self.state == State::Untried && P::RayMaps.on() && self.ready(cache) {
            if let Some(ask) = self.ids.and_then(|ids| cache.get_compute_pipeline(ids.1)) {
                if let Some(Err(e)) = fuse().map(|f| std::fs::write(f, "NVForever tries opacity micromaps. If this file is here at the start, the last try stopped the game, and they stay off.\n")) {
                    warn!("Vegas Shaders: the note that micromaps are being tried was not written: {e}");
                }
                match trial(device, queue, cache, &self.probe, ask, self.finest) {
                    Some(reading) => {
                        self.readings.push(reading);
                        self.state = State::Trying;
                    }
                    None => self.bad("the first trial could not be made".into()),
                }
            }
        }
        if self.on() && self.frames < WORKS {
            self.frames += 1;
            if self.frames == WORKS {
                put_out();
            }
        }
        let now = (self.on(), [says(false), says(true)]);
        let changed = now.0 != self.were.0 || (now.0 && now.1 != self.were.1);
        self.were = now;
        changed
    }

    fn read(&mut self) {
        let mut wrong = None;
        for r in &mut self.readings {
            match r.stage.load(Ordering::Acquire) {
                0 => {
                    // (Asked for a frame after its command was given.)
                    r.stage.store(1, Ordering::Release);
                    let stage = r.stage.clone();
                    r.buffer.slice(..).map_async(MapMode::Read, move |done| stage.store(if done.is_ok() { 2 } else { 3 }, Ordering::Release));
                }
                2 => {
                    let answers = r.buffer.slice(..(16 * r.count) as u64).get_mapped_range().map(|bytes| fours(&bytes)).unwrap_or_default();
                    if answers.len() != r.count {
                        wrong = Some("its answer could not be read".into());
                    }
                    r.buffer.unmap();
                    r.stage.store(4, Ordering::Release);
                    for a in answers {
                        if r.trial && TRUST {
                            info!("Vegas Shaders: opacity micromaps: the first trial's answers, not held against it: {a:?}");
                        } else if r.trial {
                            if a[0] < TRIAL / 4 || a[1..] != [0; 3] {
                                wrong = Some(format!("of {} rays at triangles that are known, {} met the solid wrongly, {} the open and {} the rest", a[0], a[1], a[2], a[3]));
                            }
                        } else {
                            self.known[0] += u64::from(a[0]) + u64::from(a[1]);
                            if a[3] > 0 {
                                wrong = Some(format!("{} of {} places on a cut-out are not as its picture has them", a[3], a[2]));
                            }
                        }
                    }
                    if r.trial && wrong.is_none() {
                        info!("Vegas Shaders: opacity micromaps: every ray of the first trial met what it should");
                        self.state = State::Good;
                    }
                }
                3 => wrong = Some("its answer was lost".into()),
                _ => {}
            }
        }
        self.readings.retain(|r| r.stage.load(Ordering::Acquire) < 3);
        if let Some(why) = wrong {
            self.bad(why);
        }
        if self.on() {
            let share = 100.0 * self.known[0] as f64 / self.known[1].max(1) as f64;
            say(if self.made == 0 { "on.".to_string() } else { format!("on for {} kinds of cut-outs, {share:.0} % of them known to the card.", self.made) });
        }
    }

    /// A structure for a cut-out mesh with a micromap of its own, worked out in this frame's
    /// [`Self::draw`]; None where there is no room for one now (`wait`: ask again) or at all.
    /// `first`: its triangles' words; `layer`: its picture's; `held`: the bytes of all there are.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make(&mut self, device: &RenderDevice, (first, count): (u32, u32), layer: u32, key: &Key, uv: &bevy::math::Affine2, size: &BlasTriangleGeometrySizeDescriptor, held: u64, wait: &mut bool) -> Option<(Blas, u64)> {
        let level = level_of(count, self.finest).filter(|_| key.says != 0)?;
        let small = count << (2 * level);
        if self.jobs.len() >= JOBS || (self.small > 0 && self.small + small > SMALL_A_FRAME) {
            *wait = true;
            return None;
        }
        let (bytes, scratch) = hal(device, |d| d.nvf_micromap_sizes(count, level))?;
        if bytes == 0 || held + bytes > MOST_BYTES {
            return None;
        }
        let work = device.create_buffer(&BufferDescriptor {
            label: Some("vegas_ray_maps_work"),
            // (Room to begin at a multiple of 256, wherever it lies.)
            size: Parts::new(count, level, scratch, 0).end + 1024,
            usage: BufferUsages::STORAGE | BufferUsages::BLAS_INPUT | BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let parts = Parts::new(count, level, scratch, address(device, &work)?);
        let blas = blas_with(device, &work, &parts, (count, level), size, AccelerationStructureFlags::PREFER_FAST_TRACE)?;
        let m = uv.matrix2;
        let word = |at: u64| (at / 4) as u32;
        self.jobs.push(Job {
            data: JobData {
                first,
                count,
                level,
                layer,
                uv: Vec4::new(m.x_axis.x, m.x_axis.y, m.y_axis.x, m.y_axis.y),
                shift: uv.translation,
                cut: f32::from_bits(key.cut),
                says: key.says,
                states: word(parts.states),
                list: word(parts.list),
                numbers: word(parts.numbers),
                counts: word(parts.counts),
                looks: LOOKS,
                seed: self.made,
                spare: UVec2::ZERO,
            },
            work,
        });
        self.small += small;
        self.made += 1;
        self.known[1] += u64::from(small);
        Some((blas, bytes))
    }

    /// The frame's jobs made ready, once the scene's own buffers and pictures are.
    pub(crate) fn lay_out(&mut self, device: &RenderDevice, queue: &RenderQueue, cache: &PipelineCache, triangles: Option<&Buffer>, cuts: Option<&TextureView>, tiled: &Sampler) {
        if self.jobs.is_empty() {
            return;
        }
        self.uniforms.clear();
        let at: Vec<u32> = self.jobs.iter().map(|j| self.uniforms.push(&j.data)).collect();
        self.uniforms.write_buffer(device, queue);
        let (Some(uniform), Some(triangles), Some(cuts)) = (self.uniforms.binding(), triangles, cuts) else { return };
        let layout = cache.get_bind_group_layout(&self.layout);
        for (job, at) in self.jobs.iter().zip(at) {
            let group = device.create_bind_group("vegas_ray_maps", &layout, &BindGroupEntries::sequential((uniform.clone(), triangles.as_entire_binding(), cuts, tiled, job.work.as_entire_binding())));
            self.groups.push((group, at, job.data.count << (2 * job.data.level)));
        }
        self.out = Some(device.create_buffer(&BufferDescriptor { label: Some("vegas_ray_maps_counts"), size: (16 * JOBS) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false }));
    }

    /// Works out the frame's micromaps, before the structures that carry them are built.
    pub(crate) fn draw(&mut self, encoder: &mut CommandEncoder, cache: &PipelineCache) {
        let jobs = std::mem::take(&mut self.jobs);
        let Some((ids, _)) = self.ids.filter(|_| !self.groups.is_empty()) else { return };
        let [Some(list), Some(states), Some(check)] = ids.map(|id| cache.get_compute_pipeline(id)) else { return };
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("vegas_ray_maps"), timestamp_writes: None });
            for (k, pipeline) in [list, states, check].into_iter().enumerate() {
                pass.set_pipeline(pipeline);
                for ((group, at, small), job) in self.groups.iter().zip(&jobs) {
                    let threads = [job.data.count, 2 * small, LOOKS][k];
                    pass.set_bind_group(0, &**group, &[*at]);
                    pass.dispatch_workgroups(threads.div_ceil(64), 1, 1);
                }
            }
        }
        let Some(out) = self.out.take() else { return };
        for (k, job) in jobs.iter().enumerate() {
            encoder.copy_buffer_to_buffer(&job.work, 4 * u64::from(job.data.counts), &out, 16 * k as u64, 16);
        }
        self.readings.push(Reading { buffer: out, count: jobs.len(), trial: false, stage: default(), _kept: Vec::new() });
    }

    /// Whether the pipelines that work them out are there.
    fn ready(&self, cache: &PipelineCache) -> bool {
        self.ids.is_some_and(|ids| ids.0.iter().all(|id| cache.get_compute_pipeline(*id).is_some()))
    }
}

fn fours(bytes: &[u8]) -> Vec<[u32; 4]> {
    bytes.as_chunks::<16>().0.iter().map(|c| std::array::from_fn(|k| u32::from_le_bytes([c[4 * k], c[4 * k + 1], c[4 * k + 2], c[4 * k + 3]]))).collect()
}

/// The states of the first trial: every kind, in no order.
fn trial_states(count: u32, level: u32) -> Vec<u32> {
    let mut out = vec![0u32; (states_bytes(count, level) / 4) as usize];
    for t in 0..count {
        for i in 0..1u32 << (2 * level) {
            let mut x = t.wrapping_mul(0x9E37_79B9) ^ i.wrapping_mul(0x85EB_CA6B) ^ level.wrapping_mul(0xC2B2_AE35);
            x ^= x >> 15;
            x = x.wrapping_mul(0x2C1B_3C6D);
            x ^= x >> 12;
            let bit = t as usize * ((2usize << (2 * level)).max(8)) + 2 * i as usize;
            out[bit / 32] |= [0, 1, 3][((x >> 7) % 3) as usize] << (bit % 32);
        }
    }
    out
}

/// Triangles whose micromaps are known, with rays sent at them, for three finenesses. Given to the card
/// at once, by itself.
fn trial(device: &RenderDevice, queue: &RenderQueue, cache: &PipelineCache, layout: &BindGroupLayoutDescriptor, ask: &ComputePipeline, finest: u32) -> Option<Reading> {
    // Three triangles of different shapes, side by side.
    const PLACES: [f32; 27] = [
        0.0, 0.0, 0.0, 100.0, 0.0, 0.0, 100.0, 100.0, 0.0, //
        0.0, 0.0, 0.0, 100.0, 100.0, 0.0, 0.0, 100.0, 0.0, //
        200.0, 0.0, 0.0, 330.0, 40.0, 0.0, 250.0, 120.0, 0.0,
    ];
    const COUNT: u32 = 3;
    let finest = finest.min(FINEST);
    let mut levels = vec![1, finest.min(3), finest];
    levels.dedup();
    let input = BufferUsages::STORAGE | BufferUsages::BLAS_INPUT;
    let bytes = |v: &[u32]| v.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    let places = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("vegas_ray_maps_places"), contents: &PLACES.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>(), usage: input });
    let answers = device.create_buffer(&BufferDescriptor { label: Some("vegas_ray_maps_answers"), size: 16 * levels.len() as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
    let bind = cache.get_bind_group_layout(layout);
    let size = BlasTriangleGeometrySizeDescriptor { vertex_format: VertexFormat::Float32x3, vertex_count: 3 * COUNT, index_format: None, index_count: None, flags: AccelerationStructureGeometryFlags::empty() };
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: Some("vegas_ray_maps_trial") });
    let mut kept = vec![places.clone()];
    for (n, level) in levels.iter().copied().enumerate() {
        let (_, scratch) = hal(device, |d| d.nvf_micromap_sizes(COUNT, level))?;
        let work = device.create_buffer(&BufferDescriptor {
            label: Some("vegas_ray_maps_trial_work"),
            size: Parts::new(COUNT, level, scratch, 0).end + 1024,
            usage: input | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let parts = Parts::new(COUNT, level, scratch, address(device, &work)?);
        let states = trial_states(COUNT, level);
        let each = ((2u32 << (2 * level)) / 8).max(1);
        queue.write_buffer(&work, parts.states, &bytes(&states));
        queue.write_buffer(&work, parts.list, &bytes(&(0..COUNT).flat_map(|t| [t * each, level | 2 << 16]).collect::<Vec<u32>>()));
        queue.write_buffer(&work, parts.numbers, &bytes(&(0..COUNT).collect::<Vec<u32>>()));
        let blas = blas_with(device, &work, &parts, (COUNT, level), &size, AccelerationStructureFlags::PREFER_FAST_TRACE)?;
        let mut tlas = device.wgpu_device().create_tlas(&CreateTlasDescriptor {
            label: Some("vegas_ray_maps_trial"),
            max_instances: 1,
            flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: AccelerationStructureUpdateMode::Build,
        });
        tlas[0] = Some(TlasInstance::new(&blas, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], 0, 0xff));
        let known = device.create_buffer_with_data(&BufferInitDescriptor { label: Some("vegas_ray_maps_known"), contents: &bytes(&states), usage: BufferUsages::STORAGE });
        let out = device.create_buffer(&BufferDescriptor { label: Some("vegas_ray_maps_out"), size: 16, usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC, mapped_at_creation: false });
        let mut uniform = UniformBuffer::from(ProbeData { level, count: COUNT, looks: TRIAL, seed: 12345 + level });
        uniform.write_buffer(device, queue);
        let group = device.create_bind_group(
            "vegas_ray_maps_trial",
            &bind,
            &[
                BindGroupEntry { binding: 0, resource: uniform.binding()? },
                BindGroupEntry { binding: 1, resource: BindingResource::AccelerationStructure(&tlas) },
                BindGroupEntry { binding: 2, resource: places.as_entire_binding() },
                BindGroupEntry { binding: 3, resource: known.as_entire_binding() },
                BindGroupEntry { binding: 4, resource: out.as_entire_binding() },
            ],
        );
        let geometry = BlasTriangleGeometry { size: &size, vertex_buffer: &places, first_vertex: 0, vertex_stride: 12, index_buffer: None, first_index: None, transform_buffer: None, transform_buffer_offset: None };
        encoder.build_acceleration_structures([&BlasBuildEntry { blas: &blas, geometry: BlasGeometries::TriangleGeometries(vec![geometry]) }], [&tlas]);
        {
            let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor { label: Some("vegas_ray_maps_trial"), timestamp_writes: None });
            pass.set_pipeline(ask);
            pass.set_bind_group(0, &*group, &[]);
            pass.dispatch_workgroups(TRIAL.div_ceil(64), 1, 1);
        }
        encoder.copy_buffer_to_buffer(&out, 0, &answers, 16 * n as u64, 16);
        kept.push(work);
    }
    queue.submit([encoder.finish()]);
    Some(Reading { buffer: answers, count: levels.len(), trial: true, stage: default(), _kept: kept })
}

/// The switch turned off after a run that stopped on them: they may be tried again.
fn forgive() {
    if BLOWN.load(Ordering::Relaxed) && !P::RayMaps.on() {
        BLOWN.store(false, Ordering::Relaxed);
        put_out();
    }
}

pub struct VegasRayMapsPlugin;

impl Plugin for VegasRayMapsPlugin {
    fn build(&self, app: &mut App) {
        bevy::asset::embedded_asset!(app, "vegas_ray_maps.wgsl");
        bevy::asset::embedded_asset!(app, "vegas_ray_maps_probe.wgsl");
        app.add_systems(Update, forgive);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mesh_is_split_as_finely_as_its_triangles_allow() {
        assert_eq!((level_of(2, 12), level_of(2, 4)), (Some(8), Some(4)));
        assert_eq!(level_of(8000, 12), Some(3));
        assert_eq!((level_of(131_072, 12), level_of(131_073, 12)), (Some(1), None));
        assert_eq!(level_of(2, 0), None);
    }

    #[test]
    fn the_parts_of_a_buffer_lie_where_vulkan_wants_them() {
        for at in [0u64, 16, 4096 + 240, 1 << 32 | 48] {
            for (count, level) in [(1, 1), (3, 3), (8000, 3), (2, 8)] {
                let p = Parts::new(count, level, 1000, at);
                for start in [p.states, p.list, p.scratch] {
                    assert_eq!((at + start) % 256, 0, "{p:?}");
                }
                assert!(p.states + states_bytes(count, level) <= p.list && p.list + 8 * u64::from(count) == p.numbers && p.counts + 16 <= p.scratch);
                assert!(p.end <= Parts::new(count, level, 1000, 0).end + 1024, "the room it is given holds it wherever it lies");
            }
        }
        assert_eq!((states_bytes(3, 1), states_bytes(2, 3), states_bytes(2, 8)), (4, 32, 32768));
    }

    #[test]
    fn a_settings_file_asks_for_them_with_rays_alone() {
        let file = |maps: &str, rays: &str| format!("[_Main.Main.RayTracing]\nOpacityMicromaps = {maps}\nRTInteriors = {rays}\nRTExteriors = false\n");
        assert!(asked(&file("true", "true")) && asked(&file("1.0", "1")));
        assert!(!asked(&file("true", "false")) && !asked(&file("false", "true")) && !asked(""));
    }

    #[test]
    fn what_a_shader_has_to_weigh_is_not_said() {
        assert_eq!((may_say(false, false, true), may_say(true, false, false)), (3, 3));
        assert_eq!(may_say(true, false, true), 1, "leaves that let light through");
        assert_eq!((may_say(false, true, true), may_say(true, true, true)), (2, 0), "corners as if nothing had holes");
    }

    #[test]
    fn the_first_trial_has_every_state() {
        let states = trial_states(3, 3);
        let mut seen = [0; 4];
        (0..3 * 64).for_each(|i| seen[(states[i / 16] >> (2 * (i % 16)) & 3) as usize] += 1);
        assert!(seen[2] == 0 && [seen[0], seen[1], seen[3]].iter().all(|n| *n > 30), "{seen:?}");
    }
}
