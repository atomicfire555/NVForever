//! What came off cover and lies about: boards and sheets that are shot and struck again, a
//! metal barrel knocked over in one, and what fell because it rested on something that
//! went (docs/design/breakable-cover.md §5a).
//!
//! The physics' rays pass these bodies (nothing walks or looks by them). A shot's and a
//! swing's do not: [`loose_ray`] is asked beside the physics (`crate::combat`), and what it
//! met is found again by the place it was met at ([`Struck::loose_at`]).

use super::*;
use fnv_phys::Key;
use nvf_cover::loose;

/// A loose part as a shot meets it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LooseBox {
    pub body: u64,
    at: V3,
    /// Its own directions in the world.
    axes: [V3; 3],
    half: V3,
    metal: bool,
}

impl LooseBox {
    fn local(&self, p: V3) -> V3 {
        let d = geom::sub(p, self.at);
        self.axes.map(|a| geom::dot(a, d))
    }
}

/// What reference rests on nothing any more and fell with what held it.
#[derive(Debug, Clone)]
pub struct Rider {
    pub reference: u32,
    /// What it rested on: whole again, so is this.
    pub owner: u32,
    pub body: u64,
    /// Where its body began: its place and turn (x, y, z, w), for whoever draws it.
    pub from: (V3, [f32; 4]),
}

/// The first loose part on the way from `from` to `to`, as the physics would tell of it.
pub(crate) fn loose_ray(of: &[LooseBox], from: V3, to: V3) -> Option<WorldHit> {
    let d = geom::sub(to, from);
    let long = geom::len(d);
    let mut best: Option<(f32, V3, bool)> = None;
    for b in of {
        let (o, r) = (b.local(from), b.axes.map(|a| geom::dot(a, d)));
        let (mut t0, mut t1, mut face) = (0.0f32, 1.0f32, None);
        for k in 0..3 {
            if r[k].abs() < 1e-6 {
                if o[k].abs() > b.half[k] {
                    t1 = -1.0;
                }
                continue;
            }
            let (a, c) = ((-b.half[k] - o[k]) / r[k], (b.half[k] - o[k]) / r[k]);
            if a.min(c) > t0 {
                (t0, face) = (a.min(c), Some((k, -r[k].signum())));
            }
            t1 = t1.min(a.max(c));
        }
        // One that starts inside it is flying out of it.
        let Some((k, sign)) = face.filter(|_| t0 <= t1) else { continue };
        if best.is_none_or(|x| t0 < x.0) {
            best = Some((t0, geom::scale(b.axes[k], sign), b.metal));
        }
    }
    let (t, normal, metal) = best?;
    // (Havok's codes for sheet metal and for wood.)
    let material = Some(if metal { 17 } else { 9 });
    Some(WorldHit { point: geom::add(from, geom::scale(d, t)), normal, distance: t * long, actor: None, part: None, object: None, small_transparent: false, material })
}

impl Struck {
    /// The loose part a place is on.
    pub(crate) fn loose_at(&self, p: V3) -> Option<u64> {
        let off = |b: &LooseBox| {
            let l = b.local(p);
            (0..3).map(|k| (l[k].abs() - b.half[k]).max(0.0)).fold(0.0, f32::max)
        };
        self.loose.iter().map(|b| (off(b), b.body)).filter(|x| x.0 < 0.6).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
}

/// A turn as its three columns.
pub(super) fn columns([x, y, z, w]: [f32; 4]) -> [V3; 3] {
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)],
        [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)],
        [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}

/// Where the object a loose part came off would stand for the part to be where it lies.
fn place_of(p: &Piece, (pos, q): (V3, [f32; 4])) -> Place {
    let world = columns(q);
    let own = [p.look.frame.u, p.look.frame.v, p.look.frame.n];
    // The object's directions through the part's: Σ worldₖ ownₖᵀ, row-major.
    let rot: [f32; 9] = std::array::from_fn(|i| (0..3).map(|k| world[k][i / 3] * own[k][i % 3]).sum());
    let mut place = Place { pos: [0.0; 3], rot, scale: p.scale };
    place.pos = geom::sub(pos, place.into_world(p.middle));
    place
}

/// The boxes of what lies about, for the shots of the next frame.
pub(super) fn boxes(state: &CoverState, phys: &PhysState) -> Arc<Vec<LooseBox>> {
    let of = state.pieces.iter().filter(|p| p.whole || p.loose.is_some()).filter_map(|p| {
        let (at, q) = phys.world.debris_pose(p.body)?;
        Some(LooseBox { body: p.body, at, axes: columns(q), half: p.half, metal: p.metal })
    });
    Arc::new(of.collect())
}

/// What a hit did to a loose part: parts that fell off it, and where its round goes on.
type Dealt = (Vec<(u32, Fallen)>, Option<(V3, f32)>);

/// A round or a blow on the loose part `body`.
pub(super) fn strike(state: &mut CoverState, phys: &mut PhysState, body: u64, h: &Hit, s: &Settings, strength: impl Fn(&What) -> Option<Round>) -> Dealt {
    let none = (Vec::new(), None);
    let Some(i) = state.pieces.iter().position(|p| p.body == body) else { return none };
    let Some(pose) = phys.world.debris_pose(body) else { return none };
    let place = place_of(&state.pieces[i], pose);
    let Some(dir) = geom::unit(h.dir) else { return none };
    // Rounds nudge it, a blow sends it off.
    let kick = match &h.what {
        What::Shot { .. } => 0.4,
        What::Blow { damage, .. } => 1.0 + damage * 0.02,
    };
    if state.pieces[i].whole {
        let r = state.pieces[i].reference;
        let Some(t) = state.things.get_mut(&r) else { return none };
        t.place = place;
        let (done, on) = deal(t, h, s, strength);
        let fallen = after(state, phys, i, done, s);
        phys.world.push_debris(body, geom::scale(dir, kick * METRE));
        return (fallen, on);
    }
    let p = &mut state.pieces[i];
    let Some(mut l) = p.loose else { return none };
    let mut on = None;
    let damage = match h.what {
        What::Shot { .. } => {
            let Some(r) = strength(&h.what) else { return none };
            let seed = p.reference ^ (p.revision + 1).wrapping_mul(7919) ^ body as u32;
            if p.holes.len() < HOLES_MOST {
                Arc::make_mut(&mut p.holes).push(loose::hole(&p.look, &l, place.out_of_world(h.at), &r, p.scale, seed, s));
                p.revision += 1;
            }
            // As a sheet or a board that stands.
            let make = Make { kind: Kind::Shelf, stuff: if l.metal { Stuff::SheetMetal } else { Stuff::Wood }, form: Form::Built, tough: p.tough };
            let across = columns(pose.1).map(|a| geom::dot(a, dir).abs());
            let way = (0..3).map(|k| 2.0 * p.half[k] / across[k].max(1e-3)).fold(f32::INFINITY, f32::min);
            on = Cover::goes_through(&make, &r, way).filter(|_| s.rounds_go_on).map(|kept| (geom::add(h.at, geom::scale(dir, way + 0.75)), kept));
            loose::round_damage(&l, &r, s)
        }
        What::Blow { damage, power } => s.melee_damage * damage * if power { 1.5 } else { 1.0 },
    };
    let broke = l.hurt(damage);
    p.loose = Some(l);
    phys.world.push_debris(body, geom::scale(dir, kick * METRE));
    if broke {
        break_up(state, phys, i, place, s);
    }
    (Vec::new(), on)
}

/// An explosion of `charge` kg among what lies about.
pub(super) fn blast(state: &mut CoverState, phys: &mut PhysState, at: V3, charge: f32, radius: f32, s: &Settings) -> Vec<(u32, Fallen)> {
    let mut fell = Vec::new();
    let bodies: Vec<u64> = state.pieces.iter().filter(|p| p.whole || p.loose.is_some()).map(|p| p.body).collect();
    for body in bodies {
        let Some(i) = state.pieces.iter().position(|p| p.body == body) else { continue };
        let Some(pose) = phys.world.debris_pose(body) else { continue };
        let axes = columns(pose.1);
        let d = geom::sub(at, pose.0);
        let past: V3 = std::array::from_fn(|k| (geom::dot(axes[k], d).abs() - state.pieces[i].half[k]).max(0.0));
        let metres = geom::len(past) / METRE;
        if metres > 20.0 {
            continue;
        }
        let place = place_of(&state.pieces[i], pose);
        if state.pieces[i].whole {
            let r = state.pieces[i].reference;
            let Some(t) = state.things.get_mut(&r) else { continue };
            t.place = place;
            let done = t.cover.blast(place.out_of_world(at), charge, radius, s);
            fell.extend(after(state, phys, i, done, s));
            continue;
        }
        let p = &mut state.pieces[i];
        let Some(l) = p.loose.as_mut() else { continue };
        let damage = loose::blast_damage(l, charge, metres, s);
        if l.hurt(damage) {
            break_up(state, phys, i, place, s);
        }
    }
    fell
}

/// A barrel that lies about was hit: what shows of it, and what came off it.
fn after(state: &mut CoverState, phys: &mut PhysState, i: usize, done: Done, s: &Settings) -> Vec<(u32, Fallen)> {
    if done == Done::default() {
        return Vec::new();
    }
    let r = state.pieces[i].reference;
    let Some(t) = state.things.get(&r) else { return Vec::new() };
    if t.cover.gone {
        let body = state.pieces.remove(i).body;
        phys.world.remove_debris_body(body);
        info!("cover: {r:08X} {}: comes apart where it lies", t.path);
    } else if let Some(f) = t.cover.whole_part() {
        let p = &mut state.pieces[i];
        (p.look, p.holes) = (t.cover.piece_look(&f, s), t.cover.holes().clone());
        p.revision += 1;
    }
    done.fallen.into_iter().map(|f| (r, f)).collect()
}

/// A loose part with no health left breaks along its length.
fn break_up(state: &mut CoverState, phys: &mut PhysState, i: usize, place: Place, s: &Settings) {
    let old = state.pieces.swap_remove(i);
    phys.world.remove_debris_body(old.body);
    let Some(l) = old.loose else { return };
    debug!("cover: a loose part of {:08X} breaks", old.reference);
    for (look, l) in l.broken(&old.look, old.scale, old.tough, s) {
        let axes = [look.frame.u, look.frame.v, look.frame.n].map(|a| place.dir_into(a));
        let own = Part { reference: old.reference, path: old.path.clone(), look, holes: old.holes.clone(), lo: l.lo, hi: l.hi, metal: old.metal, frame: false, round: false, loose: Some(l), tough: old.tough };
        // Up a little and apart.
        spawn(state, phys, place, own, geom::scale(axes[0], 0.4 * METRE), [0.0; 3]);
    }
}

/// "Metal barrels … get knocked over" [documented]: it leaves its place as one body.
pub(super) fn knock_over(state: &mut CoverState, phys: &mut PhysState, ctx: &LoadCtx, r: u32, push: V3, speed: f32, s: &Settings) {
    let Some(t) = state.things.get_mut(&r).filter(|t| !t.knocked && !t.cover.gone) else { return };
    let Some(f) = t.cover.whole_part() else { return };
    (t.knocked, t.cut) = (true, true);
    t.cover.moved();
    info!("cover: {r:08X} {} is knocked over", t.path);
    let (place, look) = (t.place, t.cover.piece_look(&f, s));
    let part = Part { reference: r, path: t.path.clone(), look, holes: t.cover.holes().clone(), lo: f.lo, hi: f.hi, metal: true, frame: true, round: true, loose: None, tough: t.cover.make.tough };
    phys.set_cut(ctx, r, Some(Vec::new()));
    let push = geom::unit([push[0], push[1], push[2].max(0.15)]).unwrap_or([1.0, 0.0, 0.0]);
    // Pushed at its top: it tips the way it is pushed.
    let spin = geom::scale(geom::cross([0.0, 0.0, 1.0], push), speed * 1.6);
    if let Some(i) = spawn(state, phys, place, part, geom::scale(push, speed * METRE), spin) {
        state.pieces[i].whole = true;
    }
}

/// "What rests on something that goes falls with it" [documented: README]: a small placed
/// thing that touched `owner` and has nothing under it now becomes a body. Only plain
/// statics: a container, a bed or a door stays where it can be used [design].
pub(super) fn let_fall(state: &mut CoverState, phys: &mut PhysState, ctx: &LoadCtx, owner: u32) {
    let Some(t) = state.things.get(&owner) else { return };
    for r in on_top(phys, t, owner) {
        if FormId(r).is_dynamic() || !phys.stands_still(r) || state.things.get(&r).is_some_and(|t| t.cut) || state.riders.iter().any(|x| x.reference == r) {
            continue;
        }
        let Some(pl) = phys.standing_place(ctx, r) else { continue };
        let Some((path, sig, objects)) = phys.model_collision(ctx, &pl) else { continue };
        if &sig != b"STAT" {
            continue;
        }
        let path = path.to_ascii_lowercase();
        let Some(b) = state.bodies.entry(path.clone()).or_insert_with(|| body(&objects, true).map(Arc::new)).clone() else { continue };
        let Some((lo, hi)) = b.soup.bounds() else { continue };
        let half: V3 = std::array::from_fn(|k| (hi[k] - lo[k]) * 0.5 * pl.scale);
        if half.iter().any(|h| *h > RESTS_MOST * 0.5) {
            continue;
        }
        let place = Place { pos: pl.position, rot: fnv_world::transform::ref_rotation(pl.rotation), scale: pl.scale };
        let mid = place.into_world(geom::scale(geom::add(lo, hi), 0.5));
        if held(phys, r, &place, mid, half) {
            continue;
        }
        let Some(body) = phys.world.spawn_debris_part(mid, &place.rot, half.map(|h| (h * 0.96).max(0.7)), [0.0; 3], [0.0; 3], 350.0, false) else { continue };
        info!("cover: {r:08X} {path} falls with {owner:08X}, which held it");
        phys.set_cut(ctx, r, Some(Vec::new()));
        let from = phys.world.debris_pose(body).unwrap_or((mid, [0.0, 0.0, 0.0, 1.0]));
        state.things.remove(&r);
        state.riders.push(Rider { reference: r, owner, body, from });
    }
}

/// Whether something still holds a placed thing: something under it, or, for a flat one (a
/// sign), anything it touches.
fn held(phys: &mut PhysState, r: u32, place: &Place, mid: V3, half: V3) -> bool {
    let flat = half.iter().any(|h| *h < 5.0);
    let (at, half) = if flat {
        (Iso { translation: mid, rotation: place.rot }, half.map(|h| h + 2.0))
    } else {
        // Its box about the world's axes, and a thin slab under that.
        let wide: V3 = std::array::from_fn(|k| (0..3).map(|j| place.rot[k * 3 + j].abs() * half[j]).sum());
        (Iso { translation: [mid[0], mid[1], mid[2] - wide[2] - 1.5], rotation: Iso::IDENTITY.rotation }, [wide[0] * 0.8, wide[1] * 0.8, 3.0])
    };
    let filter = Filter { no_dynamic: true, no_actors: true, exclude: vec![Key::Ref(r)], ..Filter::default() };
    phys.world.queries_no_hitvol().overlap(&Shape::Box { half_extents: half }, &at, &filter).is_ok_and(|o| !o.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(at: V3) -> LooseBox {
        LooseBox { body: 5, at, axes: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], half: [40.0, 8.0, 2.0], metal: false }
    }

    #[test]
    fn a_ray_meets_the_nearest_loose_part_on_its_near_face() {
        let of = [board([0.0, 0.0, 10.0]), LooseBox { body: 6, metal: true, ..board([0.0, 0.0, 30.0]) }];
        let h = loose_ray(&of, [5.0, 0.0, 100.0], [5.0, 0.0, 0.0]).unwrap();
        assert!((h.point[2] - 32.0).abs() < 1e-3 && h.normal == [0.0, 0.0, 1.0] && (h.distance - 68.0).abs() < 1e-3 && h.material == Some(17));
        assert!(loose_ray(&of, [50.0, 0.0, 100.0], [50.0, 0.0, 0.0]).is_none());
        assert!(loose_ray(&of, [5.0, 0.0, 100.0], [5.0, 0.0, 40.0]).is_none());
        let c = Struck { loose: Arc::new(of.to_vec()), ..Struck::default() };
        assert_eq!((c.loose_at(h.point), c.loose_at([5.0, 0.0, 12.0]), c.loose_at([5.0, 0.0, 60.0])), (Some(6), Some(5), None));
    }

    #[test]
    fn a_turn_is_its_columns() {
        // A quarter about z: x to y.
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let c = columns([0.0, 0.0, h, h]);
        for (a, b) in c.into_iter().zip([[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]) {
            assert!(geom::len(geom::sub(a, b)) < 1e-5, "{c:?}");
        }
    }
}
