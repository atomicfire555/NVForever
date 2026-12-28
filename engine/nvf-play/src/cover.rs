//! Cover that breaks, for players who have the mod NV Destruction (Nexus Mods
//! `newvegas/mods/101160`) in their Data folder. The mod is an xNVSE plugin and nothing
//! else, and NVForever loads no plugin's code, so without this the mod did nothing. This is
//! our own build of it from its public description, its settings file and its ballistics
//! tables [documented: docs/spec-notes/nv-destruction.md; none of its code was read]; the
//! design is docs/design/breakable-cover.md.
//!
//! - **On** when the plugin (`NVSE\Plugins\NVDestruction.dll`) or its settings file is in
//!   Data and `bEnabled` is not 0: there is no row of ours, the mod's presence is the switch
//!   [design, as `crate::floating_subtitles`]. The file is read again whenever it changes.
//! - **What breaks**: placed statics outdoors whose model or collision material says wood,
//!   sheet metal, a vehicle, a crate, a barrel, concrete or rock (`nvf_cover::kinds`). Not
//!   what moves, what the game itself destroys (DEST), doors, containers, beds or trees.
//! - **What does it**: rounds of anybody ([`Struck::shot`]), explosions ([`Struck::blast`])
//!   and heavy melee: the player's ([`Struck::blow`]), and that of deathclaws and people who
//!   break through to their target ([`Struck::blow_by`], nvforever `cover_breakers.rs`),
//!   taken down while `crate::combat` works out the hits and dealt here right after
//!   ([`break_cover`]).
//! - **What comes of it**: the cover's state ([`Thing`]), its collision cut open
//!   (`PhysState::set_cut`: rounds, sight, V.A.T.S. and bodies all go by it), rounds that
//!   fly on behind it (`Combat::go_on`) and the parts that fall ([`Piece`]), which are heard
//!   as they land, throw up dust and shake the view a little ([`landings`]). Loose things
//!   that lay on it wake, and a shack comes down with the trailer under it. nvforever's
//!   `cover_draw.rs` draws it.
//! - **How long**: three game days after its place was last loaded; a loaded save has
//!   everything whole again [documented: the mod's README].
//!
//! In co-op each game breaks the cover its own shots hit; the others' stay whole [design].
//!
//! Log lines: `cover: on (…)`, `cover: off`; the first hit on each thing, and what it is or
//! why it does not break; each opening and fall. `[Log] bHits=1`: every hit.

use crate::combat::{Combat, ImpactFx, Round as Shot};
use crate::phys::{LoadCtx, PhysState};
use crate::script::ScriptState;
use crate::sfx::{PlaySound, Sfx};
use crate::shake::ViewShake;
use crate::sim::SimState;
use crate::PlayWorld;
use bevy::prelude::*;
use fnv_collide::{CollisionObject, Iso, Motion, Shape};
use fnv_combat::data::{ExplosionStats, WeaponStats};
use fnv_combat::projectile::WorldHit;
use fnv_game::mod_files::ModFiles;
use fnv_phys::{Filter, Owner};
use fnv_sim::FormId;
use nvf_assets::GameData;
use nvf_cover::cover::{best_size, Cover, Done, Fallen, SideLook, FRAME, METRE};
use nvf_cover::geom::{self, Hole, Soup, V3};
use nvf_cover::kinds::{make_of, Form, Kind, Make, Stuff};
use nvf_cover::loose::Loose;
use nvf_cover::settings::{asked_but_missing, Settings};
use nvf_cover::tables::{charge_of, round_of_damage, Round, Tables};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

mod loose;
pub use loose::Rider;
pub(crate) use loose::{loose_ray, LooseBox};

/// The plugin's file; its being there turns this on.
pub const PLUGIN: &str = "NVSE\\Plugins\\NVDestruction.dll";
/// Its settings file, and the folder of its tables.
pub const INI: &str = "NVSE\\Plugins\\NVDestruction.ini";
const TABLES: &str = "NVSE\\Plugins\\NVDestruction\\";

/// "for three in-game days after" [documented: README].
const LASTS_DAYS: f32 = 3.0;
/// How often old damage and fallen parts are looked over, seconds [design].
const LOOK_OVER_EVERY: f32 = 2.0;
/// A blast looks for cover no farther than this, game units [design].
const BLAST_MOST: f32 = 3000.0;
/// A model whose collision has more triangles, or is longer across at scale 1, is no cover
/// [design: over the settings file's longest, `fVehicleSheetMax` and `fRockMax`].
const BODY_MOST: (usize, f32) = (20_000, 4000.0);
/// Bullet holes a loose part keeps at most [design].
const HOLES_MOST: usize = 60;
/// A thing longer than this does not rest on cover, it stands beside it [design].
const RESTS_MOST: f32 = 260.0;
/// Objects broken at once at most; the ones hit longest ago become whole [design].
const THINGS_MOST: usize = 400;

/// What hit placed objects this frame, on [`Combat`]: written while the hits are worked
/// out, dealt by [`break_cover`].
#[derive(Default)]
pub struct Struck {
    /// Cover breaks: written by [`settings`]. Nothing is taken down while it is off.
    pub on: bool,
    hits: Vec<Hit>,
    blasts: Vec<Blast>,
    /// Marks of rounds that went on through what is no cover, shown with the next frame's.
    pub(crate) marks: Vec<crate::combat::ImpactFx>,
    /// What lies about, for the rays of shots and swings.
    pub(crate) loose: Arc<Vec<LooseBox>>,
}

struct Hit {
    /// The reference struck; with `loose`, none: a part that lies about.
    object: u32,
    loose: Option<u64>,
    at: V3,
    normal: V3,
    dir: V3,
    what: What,
}

enum What {
    Shot {
        weapon: FormId,
        ammo: Option<FormId>,
        /// Of one projectile.
        damage: f32,
        pellets: u32,
        burns: bool,
        round: Box<Shot>,
    },
    Blow { damage: f32, power: bool },
}

struct Blast {
    id: FormId,
    at: V3,
    damage: f32,
    radius: f32,
}

impl Struck {
    /// A round of `weapon` landed on `object`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn shot(&mut self, object: Option<u32>, at: V3, normal: V3, dir: V3, (weapon, ammo): (FormId, Option<FormId>), (w, pellets): (&WeaponStats, u32), round: Box<Shot>) {
        if !self.on {
            return;
        }
        let pellets = pellets.max(1);
        let loose = if object.is_none() { self.loose_at(at) } else { None };
        if object.is_none() && loose.is_none() {
            return;
        }
        let object = object.unwrap_or_default();
        let burns = w.resist.as_deref().is_some_and(|r| r.eq_ignore_ascii_case("Energy Resistance") || r.eq_ignore_ascii_case("Fire Resistance"));
        self.hits.push(Hit { object, loose, at, normal, dir, what: What::Shot { weapon, ammo, damage: w.base_damage as f32 / pellets as f32, pellets, burns, round } });
    }

    /// A blow of the player's with `w` met no actor but the world.
    pub(crate) fn blow(&mut self, h: &WorldHit, dir: V3, w: &WeaponStats, power: bool) {
        if !self.on || !heavy(w) {
            return;
        }
        let loose = if h.object.is_none() { self.loose_at(h.point) } else { None };
        if h.object.is_none() && loose.is_none() {
            return;
        }
        self.hits.push(Hit { object: h.object.unwrap_or_default() as u32, loose, at: h.point, normal: h.normal, dir, what: What::Blow { damage: w.base_damage as f32, power } });
    }

    /// A blow of somebody else's of `damage` lands on `object`.
    pub fn blow_by(&mut self, object: u32, at: V3, normal: V3, dir: V3, damage: f32) {
        if self.on {
            self.hits.push(Hit { object, loose: None, at, normal, dir, what: What::Blow { damage, power: false } });
        }
    }

    /// An explosion went off.
    pub(crate) fn blast(&mut self, id: FormId, at: V3, x: &ExplosionStats) {
        if self.on && x.damage > 0.0 && x.radius > 0.0 {
            self.blasts.push(Blast { id, at, damage: x.damage, radius: x.radius });
        }
    }
}

/// "Sledgehammers, power fists, super sledges and ballistic fists … Blades and fists don't"
/// [documented: README]. By the weapon's kind, its damage and what its editor ID calls it
/// [design: a fist is heavy from 30 damage on, a two-handed weapon from 15].
pub fn heavy(w: &WeaponStats) -> bool {
    const BLADES: [&str; 14] = ["blade", "sword", "katana", "machete", "knife", "spear", "axe", "chainsaw", "claw", "gladius", "cleaver", "razor", "lance", "shishkebab"];
    let name = w.edid.as_deref().unwrap_or_default().to_ascii_lowercase();
    let least = match w.anim_type.as_deref() {
        Some("Two Hand Melee") => 15,
        Some("Hand to Hand") => 30,
        _ => return false,
    };
    w.base_damage >= least && !BLADES.iter().any(|b| name.contains(b))
}

/// Where a reference stands: from its model's space to the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub pos: V3,
    /// Row-major.
    pub rot: [f32; 9],
    pub scale: f32,
}

impl Place {
    fn iso(&self) -> Iso {
        Iso { translation: self.pos, rotation: self.rot }
    }

    pub fn into_world(&self, p: V3) -> V3 {
        self.iso().apply(geom::scale(p, self.scale))
    }

    pub fn out_of_world(&self, p: V3) -> V3 {
        geom::scale(self.iso().inverse().apply(p), 1.0 / self.scale)
    }

    fn dir_out(&self, d: V3) -> V3 {
        self.iso().inverse().rotate(d)
    }

    fn dir_into(&self, d: V3) -> V3 {
        self.iso().rotate(d)
    }
}

/// A model's collision as one mesh in the model's own space.
struct Body {
    soup: Arc<Soup>,
    /// Some of it is a box or a hull: nothing can start inside it.
    solid: bool,
    /// What the cut mesh takes its layer, friction and shell from.
    like: CollisionObject,
    /// Its extents at scale 1.
    size: V3,
}

/// A placed object that was hit.
pub struct Thing {
    /// Its model, as the archives name it.
    pub path: String,
    pub cover: Cover,
    pub place: Place,
    solid: bool,
    like: CollisionObject,
    /// Its collision was cut.
    cut: bool,
    /// It was knocked over in one: a loose body draws it, and `place` is where that lies.
    knocked: bool,
    /// The game day its place was last loaded, and when it was last hit (the game's
    /// seconds).
    day: f32,
    hit: f64,
}

impl Thing {
    /// How what stands of it is drawn.
    pub fn look(&self, s: &Settings) -> nvf_cover::cover::Look {
        let mut look = self.cover.look(s);
        look.gone |= self.knocked;
        look
    }
}

/// A part that came off, a body of the physics.
pub struct Piece {
    /// Its body (`PhysWorld::debris_pose`).
    pub body: u64,
    /// What it came off.
    pub reference: u32,
    pub path: String,
    /// Which of that one's meshes' faces it is, to be taken out of them holed so far.
    pub look: SideLook,
    pub holes: Arc<Vec<Hole>>,
    /// The body's middle, in the object's space and in its side's directions.
    pub middle: V3,
    pub scale: f32,
    /// Metal, else wood.
    metal: bool,
    /// Its weight about, kg.
    weight: f32,
    /// Where it was a frame ago, and the fastest it has been going down since it last
    /// landed.
    was: Option<V3>,
    fastest: f32,
    /// Half its body's extents.
    half: V3,
    /// All of the thing (a barrel knocked over), which goes on breaking as that.
    whole: bool,
    /// What it has left as a board or a sheet; `None`: it is not broken again.
    loose: Option<Loose>,
    tough: f32,
    /// Counts the changes to how it looks.
    pub revision: u32,
    /// Where its body began, as [`Rider::from`].
    pub from: (V3, [f32; 4]),
}

impl Piece {
    /// Whether something flat of `half` extents that faces `face`, its middle at `at`, was on
    /// this part's face when it came off: "graffiti, posters and flat signs on an RV, a bus or
    /// a metal wall fall with the panel they are on" [documented: settings file].
    pub fn carries(&self, at: V3, face: V3, half: f32) -> bool {
        if !self.metal || self.whole {
            return false;
        }
        let axes = loose::columns(self.from.1);
        let d = geom::sub(at, self.from.0);
        let l = axes.map(|a| geom::dot(a, d).abs());
        geom::dot(axes[2], face).abs() > 0.9 && l[0] <= self.half[0] + half * 0.25 && l[1] <= self.half[1] + half * 0.25 && l[2] <= self.half[2] + 7.0
    }

    /// Whether it landed in the `dt` seconds that brought it to `now`: it was falling and
    /// is all but stopped; and how fast it came, game units a second.
    fn lands(&mut self, now: V3, dt: f32) -> Option<f32> {
        let was = self.was.replace(now)?;
        if dt <= 0.0 {
            return None;
        }
        let down = (was[2] - now[2]) / dt;
        self.fastest = self.fastest.max(down);
        // Slower than a drop from a hand's height is no landing [design].
        if self.fastest > 110.0 && down < self.fastest * 0.35 {
            return Some(std::mem::take(&mut self.fastest));
        }
        None
    }
}

/// Breakable cover, while the mod is installed.
#[derive(Resource, Default)]
pub struct CoverState {
    settings: Option<Arc<Settings>>,
    tables: Arc<Tables>,
    stamp: Option<(u64, u64, u64)>,
    /// Which game this is: a loaded or new one has another.
    epoch: Option<(u64, u64)>,
    /// Objects hit, by reference.
    pub things: HashMap<u32, Thing>,
    pub pieces: Vec<Piece>,
    /// Placed things that fell because what they rested on went.
    pub riders: Vec<Rider>,
    bodies: HashMap<String, Option<Arc<Body>>>,
    /// References that do not break, told once.
    never: HashSet<u32>,
    waited: f32,
    /// Counts what came and went, and every change to a thing.
    pub revision: u64,
}

impl CoverState {
    pub fn settings(&self) -> Option<&Arc<Settings>> {
        self.settings.as_ref()
    }

    /// Whether reference `r` is cover that breaks, and that a blow opens (nvforever's
    /// `cover_breakers.rs`): not rock or concrete, which keep their core. It is looked at
    /// the first time it is asked.
    pub fn breaks(&mut self, phys: &PhysState, ctx: &LoadCtx, destructible: bool, r: u32) -> bool {
        let Some(s) = self.settings.clone() else { return false };
        find(self, phys, ctx, destructible, r, &s, false).is_some_and(|t| t.cover.make.form != Form::Lump)
    }
}

#[cfg(any(test, feature = "test-support"))]
impl CoverState {
    /// Test aid (nvforever's `cover_draw.rs`): `cover` as reference `r`, with the parts of
    /// it that fell as made-up bodies counted from `body`.
    pub fn put_for_test(&mut self, r: u32, path: &str, cover: Cover, fallen: &[Fallen], body: u64) {
        let s = self.settings.get_or_insert_with(Arc::default).clone();
        for (k, f) in fallen.iter().enumerate() {
            let look = cover.piece_look(f, &s);
            let middle = look.frame.world(geom::scale(geom::add(f.lo, f.hi), 0.5));
            self.pieces.push(Piece { body: body + k as u64, reference: r, path: path.into(), look, holes: cover.holes().clone(), middle, scale: 1.0, metal: f.metal, weight: 1.0, was: None, fastest: 0.0, half: [1.0; 3], whole: false, loose: None, tough: 1.0, revision: 0, from: ([0.0; 3], [0.0, 0.0, 0.0, 1.0]) });
        }
        let like = CollisionObject { node: None, node_block: 0, node_transform: Iso::IDENTITY, body_transform: Iso::IDENTITY, motion: Motion::Static, layer: 1, mass: 0.0, friction: 0.5, restitution: 0.0, shape: Arc::new(Shape::Sphere { radius: 1.0 }), shell: 0.0, material: None, wind: false };
        let place = Place { pos: [0.0; 3], rot: Iso::IDENTITY.rotation, scale: 1.0 };
        self.things.insert(r, Thing { path: path.into(), cover, place, solid: true, like, cut: true, knocked: false, day: 0.0, hit: 0.0 });
        self.revision += 1;
    }
}

#[cfg(any(test, feature = "test-support"))]
impl CoverState {
    /// Test aid: part number `k` is a box of `half` extents that began at `from`.
    pub fn box_for_test(&mut self, k: usize, half: V3, from: (V3, [f32; 4])) {
        (self.pieces[k].half, self.pieces[k].from) = (half, from);
    }
}

pub struct CoverPlugin;

impl Plugin for CoverPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CoverState>().add_message::<ImpactFx>().add_message::<PlaySound>().add_message::<ViewShake>().configure_sets(Update, BreakCover.after(crate::combat::CombatSteps).before(crate::falls::hurt)).add_systems(
            Update,
            (settings, break_cover, landings, look_over)
                .chain()
                .in_set(BreakCover)
                .in_set(crate::PlaySet::Activation)
                .run_if(resource_exists::<Combat>)
                .run_if(resource_exists::<PhysState>)
                .run_if(resource_exists::<PlayWorld>)
                .run_if(resource_exists::<SimState>),
        );
    }
}

/// The systems that break cover, after the hits of the frame are worked out.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct BreakCover;

/// The settings and tables of the mod in `files`; `None` when it is not there or switched
/// off in its own file.
fn installed(files: &ModFiles) -> Option<(Settings, Tables, Vec<String>)> {
    let ini = files.data_text(INI);
    if ini.is_none() && !fnv_game::mod_files::exists(PLUGIN) {
        return None;
    }
    let text = ini.unwrap_or_default();
    let s = Settings::parse(&text);
    if !s.enabled {
        return None;
    }
    let table = |name: &str| files.data_text(&format!("{TABLES}{name}.tsv"));
    let t = Tables::read(table("ammo").as_deref(), table("guns").as_deref(), table("explosions").as_deref());
    Some((s, t, asked_but_missing(&text)))
}

/// Read the settings again whenever a mod's file changed, and forget all damage when
/// another game was loaded or started.
fn settings(script: Option<Res<ScriptState>>, mut state: ResMut<CoverState>, mut c: ResMut<Combat>, mut phys: ResMut<PhysState>, d: Res<PlayWorld>, sim: Res<SimState>, data: Option<Res<GameData>>) {
    let Some(rt) = script.as_deref().and_then(|s| s.rt.as_ref()) else { return };
    let epoch = (sim.world.instance_id(), rt.session_epoch());
    if state.epoch != Some(epoch) {
        if state.epoch.is_some() && !(state.things.is_empty() && state.pieces.is_empty()) {
            info!("cover: another game: all {} broken things are whole", state.things.len());
            all_whole(&mut state, &mut phys, &LoadCtx { d: &d, sim: &sim, data: data.as_deref() });
        }
        state.epoch = Some(epoch);
    }
    let stamp = rt.game.mod_files.files_stamp();
    if state.stamp == Some(stamp) {
        return;
    }
    state.stamp = Some(stamp);
    let found = installed(&rt.game.mod_files);
    if found.as_ref().map(|f| (&f.0, &f.1)) == state.settings.as_deref().map(|s| (s, &*state.tables)) {
        return;
    }
    state.never.clear();
    match found {
        Some((s, t, missing)) => {
            info!(
                "cover: on (NV Destruction is installed; NVForever's own build of it): {} rounds, guns and blasts listed{}",
                t.len(),
                if t.is_empty() { ": strengths come from the game's own damage" } else { "" }
            );
            if !missing.is_empty() {
                info!("cover: not built yet, whatever its file says: {}", missing.join(", "));
            }
            (state.settings, state.tables, c.cover.on) = (Some(Arc::new(s)), Arc::new(t), true);
        }
        None => {
            info!("cover: off");
            all_whole(&mut state, &mut phys, &LoadCtx { d: &d, sim: &sim, data: data.as_deref() });
            state.settings = None;
            c.cover = Struck::default();
        }
    }
}

fn all_whole(state: &mut CoverState, phys: &mut PhysState, ctx: &LoadCtx) {
    for r in phys.cut_refs() {
        phys.set_cut(ctx, r, None);
    }
    for body in state.pieces.drain(..).map(|p| p.body).chain(state.riders.drain(..).map(|r| r.body)) {
        phys.world.remove_debris_body(body);
    }
    state.things.clear();
    state.never.clear();
    state.revision += 1;
}

/// A record by its plugin and local FormID, as the tables name it.
fn listed(plugins: &[fnv_esm::Plugin], id: FormId) -> Option<(String, u32)> {
    let p = plugins.get((id.0 >> 24) as usize)?;
    Some((p.name.to_ascii_lowercase(), id.0 & 0x00FF_FFFF))
}

/// A round's strength: its gun's row, its cartridge's, or an estimate from its damage; with
/// the share `power` it still has.
#[allow(clippy::too_many_arguments)]
fn strength(t: &Tables, plugins: &[fnv_esm::Plugin], weapon: FormId, ammo: Option<FormId>, damage: f32, pellets: u32, burns: bool, power: f32) -> Round {
    let row = listed(plugins, weapon).and_then(|k| t.guns.get(&k)).or_else(|| ammo.and_then(|a| listed(plugins, a)).and_then(|k| t.ammo.get(&k)));
    let mut r = row.copied().unwrap_or_else(|| round_of_damage(damage, pellets, burns));
    r.energy_j *= power;
    r
}

/// A model's collision as one mesh, or `None` when it has none that stands still or is far
/// too big to be cover.
fn body(objects: &[CollisionObject], fixed: bool) -> Option<Body> {
    let first = objects.first()?;
    if !fixed && objects.iter().any(|o| o.motion == Motion::Dynamic) {
        return None;
    }
    fn solid(s: &Shape) -> bool {
        match s {
            Shape::TriMesh { .. } => false,
            Shape::Compound { children } => children.iter().any(|c| solid(&c.1)),
            _ => true,
        }
    }
    let (mut v, mut t, mut m) = (Vec::new(), Vec::new(), Vec::new());
    for o in objects {
        fnv_phys::convert::surface(&o.shape, &o.node_transform.compose(&o.body_transform), o.material.unwrap_or(u32::MAX), &mut v, &mut t, &mut m);
    }
    let soup = Soup::positions(&v, &t, m);
    // A building or a cliff: nothing that size ever breaks, so it is not measured.
    let (lo, hi) = soup.bounds()?;
    if t.len() > BODY_MOST.0 || geom::len(geom::sub(hi, lo)) > BODY_MOST.1 {
        return None;
    }
    let size = best_size(&soup, 1.0)?;
    let like = CollisionObject { node_transform: Iso::IDENTITY, body_transform: Iso::IDENTITY, motion: Motion::Static, shape: Arc::new(Shape::Compound { children: Vec::new() }), ..first.clone() };
    Some(Body { soup: Arc::new(soup), solid: objects.iter().any(|o| solid(&o.shape)), like, size })
}

/// A collision object of a cut mesh.
fn cut_object(like: &CollisionObject, soup: Soup) -> Vec<CollisionObject> {
    if soup.tris.is_empty() {
        return Vec::new();
    }
    let vertices = (0..soup.vertex_count() as u32).map(|i| soup.pos(i)).collect();
    vec![CollisionObject { shape: Arc::new(Shape::TriMesh { vertices, triangles: soup.tris, materials: soup.tags }), ..like.clone() }]
}

/// What reference `r` is as cover, or why it never breaks.
fn look_at(state: &mut CoverState, phys: &PhysState, ctx: &LoadCtx, destructible: bool, r: u32, s: &Settings) -> Result<Thing, String> {
    if FormId(r).is_dynamic() || !phys.stands_still(r) {
        return Err("it is no placed thing that stands still".into());
    }
    let pl = phys.standing_place(ctx, r).ok_or("it has no placement")?;
    let (path, sig, objects) = phys.model_collision(ctx, &pl).ok_or("its model has no collision")?;
    if !matches!(&sig, b"STAT" | b"MSTT") {
        return Err(format!("a {} never breaks", String::from_utf8_lossy(&sig)));
    }
    if destructible {
        return Err("the game itself destroys it".into());
    }
    let path = path.to_ascii_lowercase();
    let b = state.bodies.entry(path.clone()).or_insert_with(|| body(&objects, &sig == b"STAT").map(Arc::new)).clone().ok_or_else(|| format!("{path}: its collision moves, is none or is a building's"))?;
    let make = make_of(&path, &b.soup, b.size.map(|v| v * pl.scale), s).map_err(|why| format!("{path}: {why}"))?;
    let place = Place { pos: pl.position, rot: fnv_world::transform::ref_rotation(pl.rotation), scale: pl.scale };
    let cover = Cover::new(make, b.soup.clone(), pl.scale, place.dir_out([0.0, 0.0, -1.0]), r).ok_or_else(|| format!("{path}: no shape to break"))?;
    info!("cover: {r:08X} {path}: {}", told(&make));
    Ok(Thing { path, cover, place, solid: b.solid, like: b.like.clone(), cut: false, knocked: false, day: 0.0, hit: 0.0 })
}

fn told(m: &Make) -> String {
    let how = match m.form {
        Form::Panel => "a wall",
        Form::Shell => "hollow",
        Form::Lump => "solid",
        Form::Built => "of sheets and boards",
    };
    format!("{:?} of {:?}, {how}, toughness {}", m.kind, m.stuff, m.tough)
}

/// What one frame's hits have done to one thing.
fn deal(t: &mut Thing, h: &Hit, s: &Settings, strength: impl Fn(&What) -> Option<Round>) -> (Done, Option<(V3, f32)>) {
    let (at, n, dir) = (t.place.out_of_world(h.at), t.place.dir_out(h.normal), t.place.dir_out(h.dir));
    let Some(dir) = geom::unit(dir) else { return (Done::default(), None) };
    if let What::Blow { damage, power } = h.what {
        return (t.cover.blow(at, n, dir, damage, power, s), None);
    }
    let Some(r) = strength(&h.what) else { return (Done::default(), None) };
    let solid = t.solid && !t.cut;
    let (out, thick) = t.cover.way(at, dir, solid);
    let make = t.cover.make_at(at, n);
    let kept = Cover::goes_through(&make, &r, thick * t.place.scale).filter(|_| s.rounds_go_on);
    let mut done = t.cover.round(at, n, dir, &r, kept.is_some(), s);
    let Some(kept) = kept else { return (done, None) };
    let exit = geom::add(at, geom::scale(dir, out));
    if make.form == Form::Shell && solid && out * t.place.scale > 12.0 {
        // Out at its far side at once: there is no inside to fly in.
        done = merged(done, t.cover.round(exit, dir, dir, &Round { energy_j: r.energy_j * kept, ..r }, true, s));
    }
    let behind = geom::add(t.place.into_world(exit), geom::scale(geom::unit(h.dir).unwrap_or(h.dir), 0.75));
    (done, Some((behind, kept)))
}

fn merged(mut a: Done, b: Done) -> Done {
    a.drawn |= b.drawn;
    a.open |= b.open;
    a.fallen.extend(b.fallen);
    a
}

/// Deal the frame's hits to what they struck.
#[allow(clippy::too_many_arguments)]
fn break_cover(mut state: ResMut<CoverState>, mut c: ResMut<Combat>, mut phys: ResMut<PhysState>, (d, sim): (Res<PlayWorld>, Res<SimState>), data: Option<Res<GameData>>, script: Option<Res<ScriptState>>, time: Res<Time>) {
    if c.cover.hits.is_empty() && c.cover.blasts.is_empty() {
        return;
    }
    // "Breakable open-air cover" [documented: README].
    if phys.location().interior.is_some() {
        c.cover.blasts.clear();
        for h in std::mem::take(&mut c.cover.hits) {
            no_cover(&mut c, h);
        }
        return;
    }
    let ctx = LoadCtx { d: &d, sim: &sim, data: data.as_deref() };
    let destructible = |r: u32| script.as_deref().and_then(|s| s.rt.as_ref()).is_some_and(|rt| rt.game.is_destructible(FormId(r)));
    let today = sim.world.calendar().map_or(0.0, |c| c.days_passed);
    deal_all(&mut state, &mut c, &mut phys, &ctx, &destructible, (today, time.elapsed_secs_f64()));
}

/// What a hit struck never breaks: its round is another mod's to send on.
fn no_cover(c: &mut Combat, h: Hit) {
    if let What::Shot { round, .. } = h.what {
        c.go_on_otherwise(*round);
    }
}

/// [`break_cover`] with all it needs: `now`: the game's day and the seconds played.
fn deal_all(state: &mut CoverState, c: &mut Combat, phys: &mut PhysState, ctx: &LoadCtx, destructible: &dyn Fn(u32) -> bool, (today, now): (f32, f64)) {
    let hits = std::mem::take(&mut c.cover.hits);
    let blasts = std::mem::take(&mut c.cover.blasts);
    let Some(s) = state.settings.clone() else { return };
    let tables = state.tables.clone();
    let mut open: Vec<u32> = Vec::new();
    let mut fell: Vec<(u32, Fallen)> = Vec::new();
    let mut knocked: Vec<(u32, V3, f32)> = Vec::new();
    for h in hits {
        if matches!(h.what, What::Blow { .. }) && !s.melee {
            continue;
        }
        let strong = |w: &What| match *w {
            What::Shot { weapon, ammo, damage, pellets, burns, ref round } => Some(strength(&tables, ctx.d.lo.plugins, weapon, ammo, damage, pellets, burns, round.power())),
            What::Blow { .. } => None,
        };
        if let Some(body) = h.loose {
            let (parts, on) = loose::strike(state, phys, body, &h, &s, strong);
            if let (Some((from, kept)), What::Shot { round, .. }) = (on, h.what) {
                c.go_on(*round, from, h.dir, kept);
            }
            fell.extend(parts);
            continue;
        }
        let Some(t) = find(state, phys, ctx, destructible(h.object), h.object, &s, true).filter(|t| !t.knocked) else {
            no_cover(c, h);
            continue;
        };
        (t.day, t.hit) = (today, now);
        let (done, on) = deal(t, &h, &s, strong);
        if done.knocked {
            // A sledge sends it a metre or two, a super sledge farther.
            let speed = if let What::Blow { damage, .. } = h.what { 1.2 + damage * 0.03 } else { 1.0 };
            knocked.push((h.object, h.dir, speed.min(5.0)));
        }
        if s.hits {
            info!("cover: {:08X} {} hit at ({:.0}, {:.0}, {:.0}): {:.0} % gone{}{}", h.object, t.path, h.at[0], h.at[1], h.at[2], t.cover.gone_share() * 100.0, if done.open { ", opened" } else { "" }, if on.is_some() { ", through" } else { "" });
        }
        if let (Some((from, kept)), What::Shot { round, .. }) = (on, h.what) {
            c.go_on(*round, from, h.dir, kept);
        }
        note(&mut open, &mut fell, h.object, done);
    }
    for b in blasts {
        let charge = listed(ctx.d.lo.plugins, b.id).and_then(|k| tables.blasts.get(&k).copied()).unwrap_or_else(|| charge_of(b.damage, b.radius));
        for r in near_blast(phys, &b, charge, &s) {
            let Some(t) = find(state, phys, ctx, destructible(r), r, &s, false).filter(|t| !t.knocked) else { continue };
            if !reached(phys, t, r, b.at) {
                continue;
            }
            let at = t.place.out_of_world(b.at);
            let done = t.cover.blast(at, charge, b.radius, &s);
            if done == Done::default() {
                if !t.cover.touched() {
                    state.things.remove(&r);
                }
                continue;
            }
            (t.day, t.hit) = (today, now);
            if done.knocked {
                let away = geom::sub(t.place.pos, b.at);
                let metres = (geom::len(away) / METRE).max(0.5);
                knocked.push((r, away, (6.0 * charge.max(0.0).sqrt() / metres).clamp(0.8, 9.0)));
            }
            info!("cover: {r:08X} {}: a blast of {charge:.2} kg leaves {:.0} % of it", t.path, 100.0 - t.cover.gone_share() * 100.0);
            note(&mut open, &mut fell, r, done);
        }
        fell.extend(loose::blast(state, phys, b.at, charge, b.radius, &s));
        if s.blast_push {
            shove(state, phys, b.at, charge);
        }
    }
    state.revision += 1;
    if s.rest_falls {
        // A shack stands on its trailers.
        let fallen: Vec<u32> = open.iter().copied().filter(|r| state.things.get(r).is_some_and(|t| t.cover.gone && t.cover.make.kind == Kind::Rv)).collect();
        for r in fallen {
            for up in on_top(phys, &state.things[&r], r) {
                let Some(t) = find(state, phys, ctx, destructible(up), up, &s, false) else { continue };
                if t.cover.make.kind == Kind::Shack {
                    (t.day, t.hit) = (today, now);
                    info!("cover: {up:08X} {}: what it stood on is gone", t.path);
                    let done = t.cover.undermined(&s);
                    note(&mut open, &mut fell, up, done);
                } else if !t.cover.touched() {
                    state.things.remove(&up);
                }
            }
        }
    }
    for (r, push, speed) in knocked {
        loose::knock_over(state, phys, ctx, r, push, speed, &s);
        if !open.contains(&r) {
            open.push(r);
        }
    }
    for &r in &open {
        let Some(t) = state.things.get_mut(&r).filter(|t| !t.knocked) else { continue };
        // "[Rules] bVehicleOpenings": without it a vehicle's openings are only seen.
        if !s.vehicle_openings && matches!(t.cover.make.kind, Kind::Rv | Kind::Car) && !t.cover.gone {
            continue;
        }
        let Some(soup) = t.cover.collision() else { continue };
        if !t.cut {
            info!("cover: {r:08X} {} is open", t.path);
        }
        t.cut = true;
        phys.set_cut(ctx, r, Some(cut_object(&t.like, soup)));
        if t.cover.gone {
            info!("cover: {r:08X} {}: nothing of it is left", t.path);
        }
    }
    if s.rest_falls {
        for &r in &open {
            if let Some(t) = state.things.get(&r) {
                for loose in on_top(phys, t, r) {
                    phys.world.wake_ref(loose);
                }
            }
            loose::let_fall(state, phys, ctx, r);
        }
    }
    if s.pieces {
        for (r, f) in fell {
            fall(state, phys, r, &f, &s);
        }
        thin_out(state, phys, s.max_pieces);
    }
}

fn note(open: &mut Vec<u32>, fell: &mut Vec<(u32, Fallen)>, r: u32, done: Done) {
    if done.open && !open.contains(&r) {
        open.push(r);
    }
    fell.extend(done.fallen.into_iter().map(|f| (r, f)));
}

/// The thing reference `r` is, looked at the first time it is hit; `None` for what never
/// breaks. `tell`: say why, once.
fn find<'a>(state: &'a mut CoverState, phys: &PhysState, ctx: &LoadCtx, destructible: bool, r: u32, s: &Settings, tell: bool) -> Option<&'a mut Thing> {
    if !state.things.contains_key(&r) {
        if state.never.contains(&r) || state.riders.iter().any(|x| x.reference == r) {
            return None;
        }
        match look_at(state, phys, ctx, destructible, r, s) {
            Ok(t) => {
                state.things.insert(r, t);
            }
            Err(why) => {
                if tell {
                    info!("cover: {r:08X} does not break: {why}");
                }
                state.never.insert(r);
                return None;
            }
        }
    }
    state.things.get_mut(&r)
}

/// The references a blast may reach.
fn near_blast(phys: &mut PhysState, b: &Blast, charge: f32, s: &Settings) -> Vec<u32> {
    // As far as the weakest thing there is could still give way.
    let far = |damage: f32, health: f32| (damage * charge / (health.max(1.0) * 0.1)).max(0.0).sqrt() * METRE;
    let least = s.tough_all.min(1.0);
    let reach = far(s.wood_blast_damage * s.wood_blast_reach.powi(2), s.board_health * least).max(far(s.rv_blast_damage, s.rv_health * least)).max(far(s.sheet_blast_damage, s.sheet_health * least));
    let reach = reach.min(b.radius * 1.5).max(b.radius).min(BLAST_MOST);
    let filter = Filter { no_terrain: true, no_dynamic: true, no_actors: true, ..Filter::default() };
    let at = Iso { translation: b.at, rotation: Iso::IDENTITY.rotation };
    let mut out: Vec<u32> = phys
        .world
        .queries_no_hitvol()
        .overlap(&Shape::Sphere { radius: reach }, &at, &filter)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|o| match o {
            Owner::Ref { form_id, .. } => Some(form_id),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether a blast at `at` reaches a thing: nothing else stands between it and the nearest
/// of the thing, or between it and the thing's middle [design].
fn reached(phys: &mut PhysState, t: &Thing, r: u32, at: V3) -> bool {
    let soup = t.cover.whole();
    let near = geom::nearest(soup, t.place.out_of_world(at)).map(|n| t.place.into_world(n.0));
    let middle = soup.bounds().map(|(a, b)| t.place.into_world(geom::scale(geom::add(a, b), 0.5)));
    let filter = Filter { exclude: vec![fnv_phys::Key::Ref(r)], no_dynamic: true, no_actors: true, ..Filter::default() };
    // From a little over where it went off: on the ground, the ground is in the way.
    let from = geom::add(at, [0.0, 0.0, 6.0]);
    let q = phys.world.queries_no_hitvol();
    [near, middle].into_iter().flatten().any(|p| {
        let d = geom::sub(p, from);
        let l = geom::len(d);
        l < 8.0 || q.ray(from, d, l - 4.0, &filter).is_none()
    })
}

/// The references that touch a thing or lie on it.
fn on_top(phys: &mut PhysState, t: &Thing, r: u32) -> Vec<u32> {
    let Some((a, b)) = t.cover.whole().bounds() else { return Vec::new() };
    let half: V3 = std::array::from_fn(|k| (b[k] - a[k]) * 0.5 * t.place.scale + 6.0);
    let mid = geom::add(t.place.into_world(geom::scale(geom::add(a, b), 0.5)), [0.0, 0.0, 6.0]);
    let at = Iso { translation: mid, rotation: t.place.rot };
    let filter = Filter { no_terrain: true, no_actors: true, exclude: vec![fnv_phys::Key::Ref(r)], ..Filter::default() };
    let mut out: Vec<u32> = phys
        .world
        .queries_no_hitvol()
        .overlap(&Shape::Box { half_extents: half }, &at, &filter)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|o| match o {
            Owner::Ref { form_id, .. } => Some(form_id),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// "explosions shove fallen pieces" [documented: settings file]: away from it, a metre or
/// two a second for each root kilogram at a metre [design].
fn shove(state: &CoverState, phys: &mut PhysState, at: V3, charge: f32) {
    for p in &state.pieces {
        let Some((pos, _)) = phys.world.debris_pose(p.body) else { continue };
        let d = geom::sub(pos, at);
        let m = (geom::len(d) / METRE).max(0.5);
        let v = 6.0 * charge.max(0.0).sqrt() / m;
        if v > 0.3 {
            let way = geom::unit(geom::add(geom::unit(d).unwrap_or([0.0, 0.0, 1.0]), [0.0, 0.0, 0.4])).unwrap_or([0.0, 0.0, 1.0]);
            phys.world.push_debris(p.body, geom::scale(way, v.min(12.0) * METRE));
        }
    }
}

/// Make a fallen part a body where it stood.
fn fall(state: &mut CoverState, phys: &mut PhysState, r: u32, f: &Fallen, s: &Settings) {
    let Some(t) = state.things.get(&r) else { return };
    let (place, tough) = (t.place, t.cover.make.tough);
    let push = place.dir_into(f.push);
    // It tips over the way it is pushed.
    let spin = geom::scale(geom::cross([0.0, 0.0, 1.0], push), 0.8);
    let part = Part { reference: r, path: t.path.clone(), look: t.cover.piece_look(f, s), holes: t.cover.holes().clone(), lo: f.lo, hi: f.hi, metal: f.metal, frame: f.side == FRAME, round: false, loose: Loose::of(f, place.scale, tough, s), tough };
    debug!("cover: {r:08X}: a part of {} patches falls", f.patches.len());
    spawn(state, phys, place, part, geom::scale(push, f.speed), spin);
}

/// A part about to be a body of its own.
struct Part {
    reference: u32,
    path: String,
    look: SideLook,
    holes: Arc<Vec<Hole>>,
    /// The box about it in its look's frame.
    lo: V3,
    hi: V3,
    metal: bool,
    /// Mostly air.
    frame: bool,
    /// A drum along its frame's v.
    round: bool,
    loose: Option<Loose>,
    tough: f32,
}

/// Its body, and its place on the list.
fn spawn(state: &mut CoverState, phys: &mut PhysState, place: Place, p: Part, linvel: V3, spin: V3) -> Option<usize> {
    let k = place.scale;
    let half: V3 = std::array::from_fn(|i| ((p.hi[i] - p.lo[i]) * 0.5 * k * 0.92).max(0.7));
    let middle = p.look.frame.world(geom::scale(geom::add(p.lo, p.hi), 0.5));
    let axes = [p.look.frame.u, p.look.frame.v, p.look.frame.n].map(|a| place.dir_into(a));
    // Its side's directions as columns: u × v = n, so this is a turn.
    let rot: [f32; 9] = std::array::from_fn(|i| axes[i % 3][i / 3]);
    let density = if p.frame { 120.0 } else if p.metal { 900.0 } else { 500.0 };
    let weight = half.iter().map(|h| h * 2.0 / METRE).product::<f32>() * density;
    let body = phys.world.spawn_debris_part(place.into_world(middle), &rot, half, linvel, spin, density, p.round)?;
    let from = phys.world.debris_pose(body).unwrap_or((place.into_world(middle), [0.0, 0.0, 0.0, 1.0]));
    state.pieces.push(Piece { body, reference: p.reference, path: p.path, look: p.look, holes: p.holes, middle, scale: k, metal: p.metal, weight, was: None, fastest: 0.0, half, whole: false, loose: p.loose, tough: p.tough, revision: 0, from });
    Some(state.pieces.len() - 1)
}

/// Landings heard in one frame at most.
const LANDINGS_MOST: usize = 4;

/// The parts that landed this frame: each sounds and throws up dust as a heavy blow of the
/// weapon the settings name (`[Creatures] iWeapon`, the super sledge) would on what it is
/// made of and on the ground there, from that weapon's own impact data set [design]; and
/// "a falling piece shakes your view a little: more for heavier pieces and nearer ones,
/// nothing far away" [documented: settings file].
#[allow(clippy::too_many_arguments)]
fn landings(mut state: ResMut<CoverState>, mut c: ResMut<Combat>, phys: Res<PhysState>, sfx: Option<Res<Sfx>>, time: Res<Time>, mut impacts: MessageWriter<ImpactFx>, mut sounds: MessageWriter<PlaySound>, mut shakes: MessageWriter<ViewShake>) {
    if state.pieces.is_empty() {
        if !c.cover.loose.is_empty() {
            c.cover.loose = Arc::default();
        }
        return;
    }
    let Some(s) = state.settings.clone() else { return };
    c.cover.loose = loose::boxes(&state, &phys);
    let dt = time.delta_secs();
    let mut landed: Vec<(V3, f32, f32, bool)> = Vec::new();
    for p in &mut state.pieces {
        let Some((at, _)) = phys.world.debris_pose(p.body) else { continue };
        if let Some(speed) = p.lands(at, dt) {
            landed.push((at, speed, p.weight, p.metal));
        }
    }
    if landed.is_empty() {
        return;
    }
    landed.sort_by(|a, b| (b.1 * b.2).total_cmp(&(a.1 * a.2)));
    let set = sfx.as_ref().and_then(|x| x.forms.weapons.get(&FormId(s.claw_weapon.0))).and_then(|w| w.impact_dataset);
    if let (Some(x), Some(set)) = (sfx.as_deref(), set) {
        for &(at, _, _, metal) in landed.iter().take(LANDINGS_MOST) {
            for (n, material) in [if metal { "hollow_metal" } else { "wood" }, "dirt"].into_iter().enumerate() {
                let Some(impact) = x.forms.impact_id(set, material) else { continue };
                impacts.write(ImpactFx { impact, shooter: FormId(0), point: at, normal: [0.0, 0.0, 1.0], dir: [0.0, 0.0, -1.0], actor: None, no_spray: false, no_decal: true, splatter: false, shot: None, stump: None });
                // Heard as what it is made of; of the ground only the dust.
                if let (0, Some(i)) = (n, x.forms.impacts.get(&impact)) {
                    for sound in i.sound_1.into_iter().chain(i.sound_2) {
                        sounds.write(PlaySound { sound, at: Some(at) });
                    }
                }
            }
        }
    }
    if s.collapse_shake {
        if let Some(you) = phys.player.as_ref().map(|p| p.feet) {
            let strong = landed.iter().map(|&(at, speed, weight, _)| shake(geom::len(geom::sub(at, you)), speed, weight)).fold(0.0, f32::max);
            if strong > 0.02 {
                shakes.write(ViewShake { strong, secs: 0.2 + 0.3 * strong });
            }
        }
    }
}

/// How strongly a part of `weight` kg that lands at `speed` shakes the view `away` units
/// off: a sheet beside you a little, a frame's stretch about half of what a blast does,
/// nothing past 15 m [design].
fn shake(away: f32, speed: f32, weight: f32) -> f32 {
    let near = (1.0 - away / (15.0 * METRE)).clamp(0.0, 1.0);
    let blow = weight * (speed / METRE);
    (0.03 * blow.max(0.0).sqrt()).min(0.5) * near
}

/// "how many pieces lie about at most; the farthest from you go first" [documented:
/// settings file].
fn thin_out(state: &mut CoverState, phys: &mut PhysState, most: usize) {
    if state.pieces.len() <= most {
        return;
    }
    let you = phys.player.as_ref().map_or([0.0; 3], |p| p.feet);
    let far = |p: &Piece| phys.world.debris_pose(p.body).map_or(f32::INFINITY, |(at, _)| geom::len(geom::sub(at, you)));
    let mut by: Vec<(f32, u64)> = state.pieces.iter().map(|p| (far(p), p.body)).collect();
    by.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, body) in by.into_iter().take(state.pieces.len() - most) {
        phys.world.remove_debris_body(body);
        state.pieces.retain(|p| p.body != body);
    }
}

/// Now and then: forget damage older than its three days, and parts whose place is gone.
fn look_over(mut state: ResMut<CoverState>, mut phys: ResMut<PhysState>, d: Res<PlayWorld>, sim: Res<SimState>, data: Option<Res<GameData>>, time: Res<Time>) {
    state.waited += time.delta_secs();
    if state.waited < LOOK_OVER_EVERY || (state.things.is_empty() && state.pieces.is_empty()) {
        return;
    }
    state.waited = 0.0;
    let today = sim.world.calendar().map_or(0.0, |c| c.days_passed);
    let before = state.pieces.len();
    state.pieces.retain(|p| phys.world.debris_pose(p.body).is_some());
    let mut old: Vec<u32> = Vec::new();
    for (&r, t) in &mut state.things {
        if phys.stands_still(r) {
            t.day = today;
        } else if today - t.day > LASTS_DAYS {
            old.push(r);
        }
    }
    // A thing that is loaded is never past its days, but there is a most of them.
    if state.things.len() - old.len() > THINGS_MOST {
        let mut by: Vec<(f64, u32)> = state.things.iter().filter(|(r, _)| !old.contains(r)).map(|(r, t)| (t.hit, *r)).collect();
        by.sort_by(|a, b| a.0.total_cmp(&b.0));
        old.extend(by.iter().take(by.len() - THINGS_MOST).map(|b| b.1));
    }
    // What fell with a thing is back in its place with it, or once its own place is gone.
    let gone: Vec<u32> = state.riders.iter().filter(|r| old.contains(&r.owner) || !state.things.contains_key(&r.owner)).map(|r| r.reference).collect();
    if old.is_empty() && gone.is_empty() && state.pieces.len() == before {
        return;
    }
    let ctx = LoadCtx { d: &d, sim: &sim, data: data.as_deref() };
    for r in old {
        let was = state.things.remove(&r);
        phys.set_cut(&ctx, r, None);
        // (Some were only looked at.)
        if was.is_some_and(|t| t.cover.touched()) {
            info!("cover: {r:08X} is whole again");
        }
    }
    for r in gone {
        if let Some(i) = state.riders.iter().position(|x| x.reference == r) {
            phys.world.remove_debris_body(state.riders.swap_remove(i).body);
        }
        phys.set_cut(&ctx, r, None);
    }
    state.revision += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phys::tests::{cut_ctx, wall_state, WALL};
    use fnv_combat::projectile::WorldHit;

    fn wood(half: V3) -> CollisionObject {
        CollisionObject {
            node: None,
            node_block: 0,
            node_transform: Iso::IDENTITY,
            body_transform: Iso::IDENTITY,
            motion: Motion::Static,
            layer: fnv_phys::layers::STATIC,
            mass: 0.0,
            friction: 0.5,
            restitution: 0.0,
            shape: Shape::Box { half_extents: half }.into(),
            shell: 0.0,
            material: Some(9),
            wind: false,
        }
    }

    /// A made-up plank wall as reference [`WALL`] of a loaded square, standing turned, and
    /// what breaks it.
    fn stand() -> (CoverState, Combat, PhysState) {
        let (phys, place) = wall_state(wood([100.0, 4.0, 60.0]));
        let b = body(&[wood([100.0, 4.0, 60.0])], true).unwrap();
        let s = Settings::default();
        let make = make_of("meshes\\made\\up.nif", &b.soup, b.size, &s).unwrap();
        assert_eq!((make.stuff, make.form), (Stuff::Wood, Form::Panel));
        let place = Place { pos: place.0, rot: fnv_world::transform::ref_rotation(place.1), scale: 1.0 };
        let cover = Cover::new(make, b.soup.clone(), 1.0, place.dir_out([0.0, 0.0, -1.0]), 1).unwrap();
        let mut state = CoverState { settings: Some(Arc::new(s)), ..Default::default() };
        state.things.insert(WALL, Thing { path: "made up".into(), cover, place, solid: b.solid, like: b.like, cut: false, knocked: false, day: 0.0, hit: 0.0 });
        let mut c = Combat::for_test_sighted_gun(FormId(1), 0.0);
        c.cover.on = true;
        (state, c, phys)
    }

    /// The wall's near face at a place on it, and the way straight at it.
    fn aim(state: &CoverState, x: f32, z: f32) -> (V3, V3) {
        let p = state.things[&WALL].place;
        (p.into_world([x, -4.0, z]), p.dir_into([0.0, 1.0, 0.0]))
    }

    fn shoot(c: &mut Combat, (at, dir): (V3, V3), damage: i32) {
        let w = WeaponStats { base_damage: damage, ..Default::default() };
        let round = crate::combat::Round::for_test(geom::sub(at, geom::scale(dir, 100.0)), dir);
        c.cover.shot(Some(WALL), at, geom::scale(dir, -1.0), dir, (FormId(1), None), (&w, 1), round);
    }

    fn run(state: &mut CoverState, c: &mut Combat, phys: &mut PhysState) {
        cut_ctx(|ctx| deal_all(state, c, phys, ctx, &|_| false, (1.0, 1.0)));
    }

    /// Whether a ray along the aim passes the wall.
    fn clear(phys: &mut PhysState, (at, dir): (V3, V3)) -> bool {
        phys.world.queries().ray(geom::sub(at, geom::scale(dir, 50.0)), dir, 100.0, &Filter { no_terrain: true, ..Filter::default() }).is_none()
    }

    /// With Penetrate and Ricochet in too, a round goes on once: by it where nothing breaks, by
    /// the cover's own rules where it does.
    #[test]
    fn a_round_goes_on_once_with_both_mods() {
        let (mut state, mut c, mut phys) = stand();
        let (at, dir) = aim(&state, 20.0, 10.0);
        let w = WeaponStats { base_damage: 16, ..Default::default() };
        for (object, flying) in [(WALL, 0), (WALL + 1, 1)] {
            let mut round = crate::combat::Round::for_test(geom::sub(at, geom::scale(dir, 100.0)), dir);
            Combat::test_otherwise(&mut round, 0.4);
            c.cover.shot(Some(object), at, geom::scale(dir, -1.0), dir, (FormId(1), None), (&w, 1), round);
            run(&mut state, &mut c, &mut phys);
            assert_eq!(c.in_flight(), flying, "{object:08X}");
        }
        assert_eq!(c.test_flying().next().map(|f| f.1), Some(0.4));
    }

    #[test]
    fn pistol_rounds_stop_in_a_wall_until_it_is_open_and_then_the_way_is_free() {
        let (mut state, mut c, mut phys) = stand();
        let a = aim(&state, 20.0, 10.0);
        assert!(!clear(&mut phys, a));
        for n in 1..=4 {
            shoot(&mut c, a, 16);
            run(&mut state, &mut c, &mut phys);
            assert_eq!(c.in_flight(), 0, "a pistol's round goes no farther");
            assert_eq!(clear(&mut phys, a), n == 4, "round {n}");
        }
        assert!(!clear(&mut phys, aim(&state, -60.0, 10.0)), "the rest stands");
        assert_eq!(phys.cut_refs(), [WALL]);
        // Another game: whole again.
        cut_ctx(|ctx| all_whole(&mut state, &mut phys, ctx));
        assert!(!clear(&mut phys, a) && phys.cut_refs().is_empty() && state.things.is_empty());
    }

    #[test]
    fn a_rifles_round_flies_on_behind_the_wall_weaker() {
        let (mut state, mut c, mut phys) = stand();
        let (at, dir) = aim(&state, 20.0, 10.0);
        shoot(&mut c, (at, dir), 45);
        run(&mut state, &mut c, &mut phys);
        assert_eq!(c.in_flight(), 1);
        let (pos, power) = c.test_flying().next().unwrap();
        // Out of the far face, eight units on.
        let through = geom::dot(geom::sub(pos, at), dir);
        assert!((through - 8.75).abs() < 0.1, "{through}");
        assert!(power > 0.5 && power < 1.0, "{power}");
        // Not while the mod's own file says otherwise.
        state.settings = Some(Arc::new(Settings { rounds_go_on: false, ..Settings::default() }));
        shoot(&mut c, (at, dir), 45);
        run(&mut state, &mut c, &mut phys);
        assert_eq!(c.in_flight(), 1);
    }

    #[test]
    fn a_blast_beside_a_wall_opens_it_and_what_nothing_holds_falls_as_bodies() {
        let (mut state, mut c, mut phys) = stand();
        let (at, dir) = aim(&state, 0.0, -30.0);
        c.cover.blast(FormId(5), geom::sub(at, geom::scale(dir, 20.0)), &ExplosionStats { damage: 100.0, radius: 100.0, ..Default::default() });
        run(&mut state, &mut c, &mut phys);
        assert!(clear(&mut phys, (at, dir)));
        // Shot through along its foot the rest comes down.
        for k in 0..300 {
            let p = aim(&state, -99.0 + (k % 50) as f32 * 4.0, -38.0);
            shoot(&mut c, p, 60);
        }
        run(&mut state, &mut c, &mut phys);
        assert!(!state.pieces.is_empty());
        let body = state.pieces[0].body;
        let before = phys.world.debris_pose(body).unwrap().0;
        for _ in 0..30 {
            phys.world.step();
        }
        let after = phys.world.debris_pose(body).unwrap().0;
        assert!(after[2] < before[2] - 5.0, "it falls: {before:?} {after:?}");
        thin_out(&mut state, &mut phys, 0);
        assert!(state.pieces.is_empty() && phys.world.debris_pose(body).is_none());
    }

    /// The same place with a made-up thing of many parts on it instead of the wall.
    fn of_parts(kind: Kind, form: Form, boxes: &[(V3, V3, u32)]) -> (CoverState, Combat, PhysState) {
        let (mut state, c, phys) = stand();
        let (mut v, mut t, mut m) = (Vec::new(), Vec::new(), Vec::new());
        for (at, half, code) in boxes {
            let (bv, bt) = geom::box_mesh(*half);
            let from = v.len() as u32;
            v.extend(bv.iter().map(|p| geom::add(*at, *p)));
            t.extend(bt.iter().map(|x| x.map(|i| i + from)));
            m.extend(std::iter::repeat_n(*code, bt.len()));
        }
        let make = Make { kind, stuff: Stuff::SheetMetal, form, tough: 1.0 };
        let thing = state.things.get_mut(&WALL).unwrap();
        thing.cover = Cover::new(make, Arc::new(Soup::positions(&v, &t, m)), 1.0, thing.place.dir_out([0.0, 0.0, -1.0]), 1).unwrap();
        (state, c, phys)
    }

    fn swing(state: &CoverState, c: &mut Combat, at: V3, normal: V3, damage: f32) {
        let p = state.things[&WALL].place;
        c.cover.blow_by(WALL, p.into_world(at), p.dir_into(normal), p.dir_into(geom::scale(normal, -1.0)), damage);
    }

    #[test]
    fn a_shacks_sheet_falls_as_metal_and_lands_with_a_thud() {
        let shack = [([0.0, 0.0, 2.0], [110.0, 82.0, 2.0], 9), ([-95.0, -78.0, 68.0], [4.0, 4.0, 64.0], 9), ([95.0, -78.0, 68.0], [4.0, 4.0, 64.0], 9), ([0.0, -84.0, 70.0], [100.0, 1.0, 60.0], 17)];
        let (mut state, mut c, mut phys) = of_parts(Kind::Shack, Form::Built, &shack);
        // One sheet is most of so small a shack: it comes down for that only by the share.
        state.settings = Some(Arc::new(Settings { shack_collapse: 1.0, ..Settings::default() }));
        // From inside, so that it goes outwards, clear of the deck.
        swing(&state, &mut c, [0.0, -83.0, 70.0], [0.0, 1.0, 0.0], 70.0);
        run(&mut state, &mut c, &mut phys);
        assert_eq!(state.pieces.len(), 1);
        assert!(state.pieces[0].metal && state.pieces[0].weight > 5.0);
        // The ground a metre and a half below: it lands once, and lies there.
        let body = state.pieces[0].body;
        let from = phys.world.debris_pose(body).unwrap().0;
        phys.world.add_static_box(0x78, [from[0], from[1], from[2] - 160.0], [2000.0, 2000.0, 10.0]);
        let mut landed = Vec::new();
        for _ in 0..400 {
            phys.world.step();
            let at = phys.world.debris_pose(body).unwrap().0;
            landed.extend(state.pieces[0].lands(at, 1.0 / 60.0));
        }
        assert!((1..=3).contains(&landed.len()) && landed[0] > 150.0, "{landed:?}");
    }

    #[test]
    fn a_vehicle_that_comes_down_leaves_its_frame_in_stretches() {
        let (mut state, mut c, mut phys) = of_parts(Kind::Rv, Form::Shell, &[([0.0, 0.0, 65.0], [366.0, 61.0, 61.0], 17)]);
        state.settings = Some(Arc::new(Settings { rv_collapse: 0.05, ..Settings::default() }));
        for x in [-300.0, -180.0] {
            for _ in 0..2 {
                swing(&state, &mut c, [x, -61.0, 65.0], [0.0, -1.0, 0.0], 70.0);
            }
        }
        run(&mut state, &mut c, &mut phys);
        assert!(state.things[&WALL].cover.gone && phys.cut_refs() == [WALL]);
        // Each falling part is a body with a look of its own; the frame's are cut out of what
        // the panels leave.
        let frames: Vec<&Piece> = state.pieces.iter().filter(|p| !p.look.after.is_empty()).collect();
        assert_eq!(frames.len(), 3);
        assert!(state.pieces.len() > 20 && frames.iter().all(|p| phys.world.debris_pose(p.body).is_some()));
    }

    /// The frame's end: what lies about as the next frame's shots meet it.
    fn next(state: &CoverState, c: &mut Combat, phys: &mut PhysState, steps: u32) {
        for _ in 0..steps {
            phys.world.step();
        }
        c.cover.loose = loose::boxes(state, phys);
    }

    #[test]
    fn a_metal_barrel_goes_over_lies_and_is_torn_apart_there() {
        let (mut state, mut c, mut phys) = of_parts(Kind::Barrel, Form::Shell, &[([0.0, 0.0, 0.0], [22.0, 22.0, 34.0], 17)]);
        swing(&state, &mut c, [0.0, -22.0, 10.0], [0.0, -1.0, 0.0], 70.0);
        run(&mut state, &mut c, &mut phys);
        assert!(state.things[&WALL].knocked && state.pieces.len() == 1 && state.pieces[0].whole);
        assert!(state.things[&WALL].look(&Settings::default()).gone, "nothing is drawn in its place");
        assert_eq!(phys.cut_refs(), [WALL]);
        let body = state.pieces[0].body;
        let from = phys.world.debris_pose(body).unwrap().0;
        phys.world.add_static_box(0x78, [from[0], from[1], from[2] - 60.0], [4000.0, 4000.0, 10.0]);
        next(&state, &mut c, &mut phys, 240);
        let (at, q) = phys.world.debris_pose(body).unwrap();
        assert!(geom::len(geom::sub(at, from)) > 20.0, "it was sent off");
        assert!(loose::columns(q)[1][2].abs() < 0.8, "it lies: {q:?}");
        // More blows from above where it lies.
        let mut n = 1;
        while state.things[&WALL].cover.make.kind == Kind::Barrel && !state.things[&WALL].cover.gone && n < 25 {
            let at = phys.world.debris_pose(body).unwrap().0;
            let h = loose_ray(&c.cover.loose, geom::add(at, [0.0, 0.0, 200.0]), geom::sub(at, [0.0, 0.0, 50.0])).expect("it is met");
            let w = WeaponStats { base_damage: 70, anim_type: Some("Two Hand Melee".into()), ..Default::default() };
            c.cover.blow(&h, [0.0, 0.0, -1.0], &w, false);
            run(&mut state, &mut c, &mut phys);
            next(&state, &mut c, &mut phys, 60);
            n += 1;
        }
        assert!(state.things[&WALL].cover.gone && (5..=12).contains(&n), "{n}");
        // Its strips lie about, and the barrel is no more.
        assert!(phys.world.debris_pose(body).is_none() && state.pieces.len() >= 3 && state.pieces.iter().all(|p| !p.whole));
    }

    #[test]
    fn a_fallen_board_is_holed_and_breaks_in_two() {
        let boards = [([0.0, 0.0, 0.0], [90.0, 2.0, 9.0], 9), ([0.0, 6.0, 30.0], [90.0, 2.0, 9.0], 9), ([0.0, 0.0, 60.0], [90.0, 2.0, 9.0], 9)];
        let (mut state, mut c, mut phys) = of_parts(Kind::Barricade, Form::Built, &boards);
        swing(&state, &mut c, [0.0, -2.0, 60.0], [0.0, -1.0, 0.0], 90.0);
        run(&mut state, &mut c, &mut phys);
        let from = state.pieces.iter().map(|p| phys.world.debris_pose(p.body).unwrap().0[2]).fold(f32::INFINITY, f32::min);
        let place = state.things[&WALL].place.pos;
        phys.world.add_static_box(0x78, [place[0], place[1], from - 130.0], [4000.0, 4000.0, 10.0]);
        next(&state, &mut c, &mut phys, 300);
        // The one on top where the longest of them lies: others may lie across it.
        let long = state.pieces.iter().max_by(|a, b| a.half[0].max(a.half[1]).total_cmp(&b.half[0].max(b.half[1]))).unwrap();
        let at = phys.world.debris_pose(long.body).unwrap().0;
        let top = loose_ray(&c.cover.loose, geom::add(at, [0.0, 0.0, 200.0]), geom::sub(at, [0.0, 0.0, 50.0])).unwrap().point;
        let (body, last) = (c.cover.loose_at(top).unwrap(), state.pieces.iter().map(|p| p.body).max().unwrap());
        let holes = state.pieces.iter().find(|p| p.body == body).unwrap().holes.len();
        let shoot = |state: &mut CoverState, c: &mut Combat, phys: &mut PhysState, damage: i32| {
            let h = loose_ray(&c.cover.loose, geom::add(at, [0.0, 0.0, 200.0]), geom::sub(at, [0.0, 0.0, 50.0])).unwrap();
            let w = WeaponStats { base_damage: damage, ..Default::default() };
            let round = crate::combat::Round::for_test(geom::add(at, [0.0, 0.0, 200.0]), [0.0, 0.0, -1.0]);
            c.cover.shot(None, h.point, h.normal, [0.0, 0.0, -1.0], (FormId(1), None), (&w, 1), round);
            run(state, c, phys);
        };
        shoot(&mut state, &mut c, &mut phys, 16);
        let p = state.pieces.iter().find(|p| p.body == body).unwrap();
        assert!(p.holes.len() == holes + 1 && p.revision == 1);
        // A blast beside it breaks it up.
        c.cover.blast(FormId(5), geom::add(top, [0.0, 0.0, 6.0]), &ExplosionStats { damage: 100.0, radius: 100.0, ..Default::default() });
        run(&mut state, &mut c, &mut phys);
        assert!(state.pieces.iter().all(|p| p.body != body) && state.pieces.iter().any(|p| p.body > last), "{}", state.pieces.len());
        // Nothing there: nothing taken down.
        next(&state, &mut c, &mut phys, 1);
        let w = WeaponStats { base_damage: 16, ..Default::default() };
        c.cover.shot(None, [0.0, 0.0, 9000.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0], (FormId(1), None), (&w, 1), crate::combat::Round::for_test([0.0; 3], [0.0, 0.0, -1.0]));
        assert!(c.cover.hits.is_empty());
    }

    #[test]
    fn a_sign_goes_with_the_panel_it_is_on_and_not_with_one_beside() {
        let mut state = CoverState::default();
        let bus = |half: V3| {
            let (v, t) = geom::box_mesh(half);
            Cover::new(Make { kind: Kind::Rv, stuff: Stuff::SheetMetal, form: Form::Shell, tough: 1.0 }, Arc::new(Soup::positions(&v, &t, vec![17; t.len()])), 1.0, [0.0, 0.0, -1.0], 1).unwrap()
        };
        state.put_for_test(7, "bus.nif", bus([366.0, 61.0, 61.0]), &[], 1);
        let p = Piece { half: [60.0, 60.0, 4.0], from: ([100.0, 0.0, 50.0], [0.0, 0.0, 0.0, 1.0]), ..piece_for_test(&state) };
        let up = [0.0, 0.0, 1.0];
        assert!(p.carries([110.0, 10.0, 55.0], up, 20.0) && p.carries([110.0, 10.0, 45.0], [0.0, 0.0, -1.0], 20.0));
        assert!(!p.carries([190.0, 10.0, 55.0], up, 20.0), "beside it");
        assert!(!p.carries([110.0, 10.0, 80.0], up, 20.0), "before it");
        assert!(!p.carries([110.0, 10.0, 55.0], [1.0, 0.0, 0.0], 20.0), "standing on it");
    }

    fn piece_for_test(state: &CoverState) -> Piece {
        let t = &state.things[&7];
        let f = t.cover.whole_part().unwrap();
        Piece { body: 1, reference: 7, path: String::new(), look: t.cover.piece_look(&f, &Settings::default()), holes: Arc::default(), middle: [0.0; 3], scale: 1.0, metal: true, weight: 1.0, was: None, fastest: 0.0, half: [1.0; 3], whole: false, loose: None, tough: 1.0, revision: 0, from: ([0.0; 3], [0.0, 0.0, 0.0, 1.0]) }
    }

    #[test]
    fn heavier_and_nearer_shakes_the_view_more_and_far_away_nothing_does() {
        assert!(shake(100.0, 300.0, 200.0) > shake(100.0, 300.0, 20.0));
        assert!(shake(100.0, 300.0, 200.0) > shake(600.0, 300.0, 200.0));
        assert_eq!(shake(16.0 * METRE, 900.0, 5000.0), 0.0);
        assert!(shake(0.0, 1e4, 1e6) <= 0.5);
    }

    #[test]
    fn a_wall_in_the_way_shields_another_from_a_blast() {
        let (state, _, mut phys) = stand();
        let t = &state.things[&WALL];
        let (at, dir) = aim(&state, 0.0, 0.0);
        let near = geom::sub(at, geom::scale(dir, 60.0));
        assert!(reached(&mut phys, t, WALL, near));
        phys.world.add_static_box(0x77, geom::sub(at, geom::scale(dir, 30.0)), [4000.0, 1.0, 4000.0]);
        let blocked = reached(&mut phys, t, WALL, near);
        assert!(!blocked);
    }

    #[test]
    fn heavy_weapons_are_heavy_and_blades_are_not() {
        let w = |anim: &str, edid: &str, base_damage: i32| WeaponStats { anim_type: Some(anim.into()), edid: Some(edid.into()), base_damage, ..Default::default() };
        assert!(heavy(&w("Two Hand Melee", "MadeUpHammer", 24)) && heavy(&w("Hand to Hand", "MadeUpPowerGlove", 40)));
        assert!(!heavy(&w("Two Hand Melee", "MadeUpBladeBig", 60)) && !heavy(&w("Hand to Hand", "Fists", 1)) && !heavy(&w("One Hand Melee", "MadeUpBaton", 40)));
        let mut s = Struck { on: true, ..Default::default() };
        let h = WorldHit { point: [0.0; 3], normal: [0.0, 0.0, 1.0], distance: 1.0, actor: None, part: None, object: Some(5), small_transparent: false, material: None };
        s.blow(&h, [0.0, 0.0, -1.0], &w("Two Hand Melee", "MadeUpHammer", 24), true);
        s.blow(&WorldHit { object: None, ..h }, [0.0, 0.0, -1.0], &w("Two Hand Melee", "MadeUpHammer", 24), true);
        assert_eq!(s.hits.len(), 1);
    }

    #[test]
    fn a_round_is_its_guns_row_then_its_cartridges_then_its_damage() {
        let header = || fnv_esm::PluginHeader { flags: 0, form_version: 15, version: 1.34, num_records: 0, next_object_id: 0x800, author: None, description: None, masters: Vec::new(), overridden_forms: Vec::new(), other: Vec::new() };
        let plugin = |name: &str| fnv_esm::Plugin { name: name.into(), nodes: Vec::new(), header: header(), file_size: 0 };
        let plugins = [plugin("Made.esm"), plugin("Up.esp")];
        let row = |energy_j: f32| Round { energy_j, width_mm: 5.0, class: 2, heat: false };
        let t = Tables { ammo: HashMap::from([(("made.esm".into(), 0x10), row(1000.0))]), guns: HashMap::from([(("up.esp".into(), 0x20), row(7000.0))]), ..Default::default() };
        let of = |w: u32, a: u32| strength(&t, &plugins, FormId(w), Some(FormId(a)), 16.0, 1, false, 0.5).energy_j;
        assert_eq!((of(0x0100_0020, 0x10), of(0x0100_0021, 0x10)), (3500.0, 500.0));
        assert!((of(0x21, 0x11) - 275.0).abs() < 30.0);
    }

    #[test]
    fn a_models_collision_is_one_mesh_with_its_materials() {
        let b = body(&[wood([10.0, 2.0, 5.0]), CollisionObject { node_transform: Iso { translation: [0.0, 0.0, 10.0], ..Iso::IDENTITY }, ..wood([1.0; 3]) }], true).unwrap();
        assert_eq!(b.soup.tris.len(), 24);
        assert!(b.solid && b.soup.tags.iter().all(|&m| m == 9));
        assert!(b.size[0] >= 20.0 - 0.01);
        assert!(body(&[CollisionObject { motion: Motion::Dynamic, ..wood([1.0; 3]) }], false).is_none());
        assert!(body(&[], true).is_none() && body(&[wood([3000.0, 2.0, 5.0])], true).is_none());
        let o = cut_object(&b.like, (*b.soup).clone());
        assert!(matches!(&*o[0].shape, Shape::TriMesh { triangles, materials, .. } if triangles.len() == 24 && materials.len() == 24));
        assert!(cut_object(&b.like, Soup::default()).is_empty());
    }
}
