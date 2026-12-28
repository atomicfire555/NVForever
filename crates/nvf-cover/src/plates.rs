//! Things of many parts: a vehicle's panels between their rivet lines, a shack's sheets and
//! boards, a shelf, a door barricade. Each part has its own health; it is holed and dented
//! while that lasts, and comes off in one when it is gone. What the health is, what a round,
//! a swing and a blast take of it, and when the rest comes down are the mod's settings and
//! their comments [documented: settings file]; what holds up what is found from where the
//! parts touch [design].

use crate::cover::{best_frame, Cover, Done, Fallen, Side, FRAME, METRE, PATCH, PATCH_SHARE};
use crate::geom::{add, dot, hash, len, scale, sub, unit, Depth, Frame, V3};
use crate::kinds::{Kind, Stuff};
use crate::settings::Settings;
use std::sync::Arc;

/// About the side of a vehicle's panel ("a 3 square metre panel" [documented]) and of a
/// sheet, game units.
const PANEL: f32 = 122.0;
const SHEET: f32 = 170.0;
/// Narrower than this it is a board, never divided.
const BOARD: f32 = 45.0;
/// Two parts this near touch.
const NEAR: f32 = 11.0;
/// Longer than this it is no single barrel, game units.
const DRUM_MOST: f32 = 115.0;
/// A stretch of a frame: "sections of about 3 m" [documented].
const SECTION: f32 = 3.0 * METRE;

#[derive(Debug, Clone)]
struct Plate {
    side: usize,
    /// The patches it had at the start.
    patches: Vec<u32>,
    /// Damage so far.
    taken: f32,
    /// Square metres, and metres along its longer way.
    area: f32,
    long: f32,
    /// Its lowest and its middle, along the way up.
    low: f32,
    mid: f32,
    gone: bool,
    /// Something shot or struck it since it was last looked at.
    fresh: bool,
}

/// What holds what, found the first time it is asked.
#[derive(Debug)]
struct Hold {
    /// By part: the parts it touches.
    touch: Vec<Vec<u16>>,
    /// It stands on the ground.
    base: Vec<bool>,
    /// It is the ground the others stand on, and never breaks.
    deck: Vec<bool>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Plates {
    list: Vec<Plate>,
    /// By side and patch: the part, or [`NONE`].
    of: Vec<Vec<u16>>,
    /// By side: it is wood, else metal.
    wood: Vec<bool>,
    kind: Option<Kind>,
    hold: Option<Arc<Hold>>,
}

const NONE: u16 = u16::MAX;

/// About the breadth of a crate's slat and of a barrel's stave, game units.
const SLAT: f32 = 12.0;
const STAVE: f32 = 14.0;

/// A crate or a barrel: a hollow thing of slats, staves or strips.
fn small(kind: Kind) -> bool {
    matches!(kind, Kind::Crate | Kind::Barrel)
}

/// Into how many parts a side of this breadth goes, each way; `end`: it is a top or a
/// bottom. "Crates come apart into slats and wooden barrels into staves" [documented].
pub(crate) fn divided(kind: Kind, wood: bool, end: bool, ext: [f32; 2]) -> [usize; 2] {
    match (kind, wood) {
        (Kind::Crate, true) => return [1, ((ext[1] / SLAT).round() as usize).clamp(1, 14)],
        (Kind::Barrel, true) if !end => return [((ext[0] / STAVE).round() as usize).clamp(1, 8), 1],
        (Kind::Crate | Kind::Barrel, _) => return [1, 1],
        _ => {}
    }
    if ext[0].min(ext[1]) < BOARD {
        return [1, 1];
    }
    let one = if kind == Kind::Rv { PANEL } else { SHEET };
    ext.map(|e| ((e / one).round() as usize).clamp(1, 40))
}

impl Plates {
    /// The parts of a thing's sides: a side that is one sheet or board is one part, a bigger
    /// one several.
    pub fn of(c: &Cover, wood: &[bool]) -> Plates {
        let up = |p: V3| -dot(p, c.down) * c.scale;
        let mut out = Plates { wood: wood.to_vec(), kind: Some(c.make.kind), ..Plates::default() };
        for (i, side) in c.sides.iter().enumerate() {
            let (lo, hi) = side.rect();
            let ext = [0, 1].map(|k| (hi[k] - lo[k]) * c.scale);
            let end = dot(side.frame.n, c.down).abs() > 0.7;
            let n = divided(c.make.kind, wood.get(i).copied().unwrap_or_default(), end, ext);
            let first = out.list.len();
            let mut of = vec![NONE; side.count() as usize];
            for k in 0..n[0] * n[1] {
                out.list.push(Plate {
                    side: i,
                    patches: Vec::new(),
                    taken: 0.0,
                    // A metal barrel's lids weigh next to nothing beside its strips.
                    area: ext[0] * ext[1] / (n[0] * n[1]) as f32 / (METRE * METRE) * if end && c.make.kind == Kind::Barrel { 1e-3 } else { 1.0 },
                    long: (ext[0] / n[0] as f32).max(ext[1] / n[1] as f32) / METRE,
                    low: f32::INFINITY,
                    mid: 0.0,
                    gone: k + first >= NONE as usize,
                    fresh: false,
                });
            }
            for p in 0..side.count() {
                if !side.stands(p) {
                    continue;
                }
                let [x, y] = side.strip(p, n);
                let k = first + y * n[0] + x;
                of[p as usize] = k as u16;
                let h = up(side.place(p));
                let x = &mut out.list[k];
                x.patches.push(p);
                x.low = x.low.min(h);
                x.mid += h;
            }
            for x in &mut out.list[first..] {
                x.mid /= x.patches.len().max(1) as f32;
                x.gone |= x.patches.is_empty();
            }
            out.of.push(of);
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn wood(&self, side: usize) -> bool {
        self.wood.get(side).copied().unwrap_or_default()
    }

    fn at(&self, side: usize, patch: u32) -> Option<usize> {
        self.of.get(side)?.get(patch as usize).filter(|p| **p != NONE).map(|p| *p as usize)
    }

    fn is_deck(&self, p: usize) -> bool {
        self.hold.as_ref().is_some_and(|h| h.deck[p])
    }

    /// The health a part has whole.
    fn health(&self, p: usize, s: &Settings) -> f32 {
        let x = &self.list[p];
        // "a 2.6 m board's health (shorter boards … have less, by length)"; "(by length, up
        // to 1.5 times)"; "a 3 square metre panel's health (smaller panels down to 0.9 of
        // it)"; "a 4 square metre sheet's health (smaller sheets less, by area)".
        let by_length = (x.long / 2.6).clamp(0.2, 1.5);
        let h = match self.kind {
            Some(Kind::Barricade) => s.board_health * by_length.min(1.0),
            Some(Kind::Rv) => s.rv_health * (x.area / 3.0).clamp(0.9, 1.0),
            // "a milk crate's slat (bigger crates' more, by size)" [documented].
            Some(Kind::Crate) if self.wood(x.side) => s.slat_health * (x.long / 0.35).clamp(1.0, 3.0),
            Some(Kind::Barrel) if self.wood(x.side) => s.stave_health,
            Some(Kind::Crate | Kind::Barrel) => s.drum_health,
            _ if self.wood(x.side) => s.shack_board_health * by_length,
            _ => s.sheet_health * (x.area / 4.0).clamp(0.2, 1.0),
        };
        h.max(1.0)
    }

    /// The health of the part a patch is of.
    pub fn whole_health(&self, side: usize, patch: u32, s: &Settings) -> f32 {
        self.at(side, patch).map_or(s.board_health.max(1.0), |p| self.health(p, s))
    }

    /// A part takes `damage` (its toughness already counted); whether it has to be looked at.
    pub fn hit(&mut self, side: usize, patch: u32, damage: f32, s: &Settings) -> bool {
        let Some(p) = self.at(side, patch).filter(|&p| !self.is_deck(p)) else { return false };
        self.list[p].taken += damage.max(0.0);
        // The wood about it may have given way too, on the part beside.
        self.list.iter_mut().filter(|x| x.side == side).for_each(|x| x.fresh = true);
        !self.list[p].gone && self.list[p].taken >= self.health(p, s)
    }

    /// The share of its weight that is down, the deck left out.
    fn down_share(&self) -> f32 {
        let sum = |f: &dyn Fn(&Plate) -> bool| (0..self.list.len()).filter(|&p| !self.list[p].patches.is_empty() && !self.is_deck(p) && f(&self.list[p])).map(|p| self.list[p].area).sum::<f32>();
        sum(&|p| p.gone) / sum(&|_| true).max(1e-6)
    }
}

/// The overpressure of `charge` kg of TNT in the open air `metres` away, kPa [documented:
/// Kinney and Graham, Explosive Shocks in Air, 1985].
pub fn overpressure(charge: f32, metres: f32) -> f32 {
    if charge <= 0.0 {
        return 0.0;
    }
    let z = metres.max(0.05) / charge.cbrt();
    let r = |a: f32| 1.0 + (z / a) * (z / a);
    101.3 * 808.0 * r(4.5) / (r(0.048).sqrt() * r(0.32).sqrt() * r(1.35).sqrt())
}

impl Cover {
    /// Find what holds what, once.
    fn hold(&mut self, s: &Settings) {
        if self.plates.hold.is_some() || self.plates.is_empty() {
            return;
        }
        let pl = &self.plates.list;
        let one = 1.0 / self.scale;
        let ground = s.ground_cm.clamp(1.0, 200.0) * 0.7;
        let level = |p: &Plate| dot(self.sides[p.side].frame.n, self.down).abs() > 0.9;
        let of = pl.iter().filter(|p| !p.patches.is_empty());
        let lowest = of.clone().map(|p| p.low).fold(f32::INFINITY, f32::min);
        let lowest_wood = of.filter(|p| self.plates.wood(p.side)).map(|p| p.low).fold(f32::INFINITY, f32::min);
        let shack = self.make.kind == Kind::Shack;
        let deck: Vec<bool> = pl.iter().map(|p| shack && self.plates.wood(p.side) && level(p) && p.area > 0.2 && p.low <= lowest_wood + ground).collect();
        let base: Vec<bool> = pl.iter().zip(&deck).map(|(p, d)| *d || p.low <= lowest + ground).collect();
        let mut touch = vec![Vec::new(); pl.len()];
        if matches!(self.make.kind, Kind::Shack | Kind::Shelf | Kind::Barricade) {
            let places: Vec<Vec<V3>> = pl.iter().map(|p| p.patches.iter().map(|&c| self.sides[p.side].place(c)).collect()).collect();
            let boxes: Vec<(V3, V3)> = places.iter().map(|v| v.iter().fold(([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]), |(a, b), q| (std::array::from_fn(|k| a[k].min(q[k])), std::array::from_fn(|k| b[k].max(q[k]))))).collect();
            let near = NEAR * one;
            for i in 0..pl.len() {
                for j in i + 1..pl.len() {
                    if (0..3).any(|k| boxes[i].0[k] > boxes[j].1[k] + near * 2.0 || boxes[j].0[k] > boxes[i].1[k] + near * 2.0) {
                        continue;
                    }
                    let on = |a: usize, b: usize| {
                        let side = &self.sides[pl[b].side];
                        let (lo, hi) = side.rect();
                        let (dl, dh) = if let Depth::Slab(l, h) = side.depth() { (l, h) } else { (-near, near) };
                        places[a].iter().any(|q| {
                            let l = side.frame.local(*q);
                            (0..2).all(|k| l[k] >= lo[k] - near && l[k] <= hi[k] + near) && l[2] >= dl - near * 0.6 && l[2] <= dh + near * 0.6
                        })
                    };
                    if on(i, j) || on(j, i) {
                        touch[i].push(j as u16);
                        touch[j].push(i as u16);
                    }
                }
            }
        }
        self.plates.hold = Some(Arc::new(Hold { touch, base, deck }));
    }

    /// Whether the part under a patch is the deck, which nothing breaks.
    pub(crate) fn on_deck(&mut self, side: usize, patch: u32, s: &Settings) -> bool {
        self.hold(s);
        self.plates.at(side, patch).is_some_and(|p| self.plates.is_deck(p))
    }

    /// A swing of `damage` at `at` on side `i`: wood breaks where it is struck, metal is
    /// pushed in there until its part comes off.
    pub(crate) fn blow_plates(&mut self, i: usize, at: V3, dir: V3, damage: f32, bite: f32, s: &Settings) -> Done {
        self.hold(s);
        let hard = s.melee_damage * damage / self.make.tough;
        let mut struck = vec![(i, at)];
        // "a two-handed weapon of at least fFollowDamage … follows through into the
        // iFollowBoards boards nearest the hit" [documented].
        if self.make.kind == Kind::Barricade && damage >= s.follow_damage {
            let near: Vec<(f32, usize, V3)> = (0..self.plates.list.len())
                .filter(|&p| !self.plates.list[p].gone && self.plates.list[p].side != i)
                .filter_map(|p| {
                    let (d, q) = self.nearest_of(p, at)?;
                    (d * self.scale <= s.follow_cm * 0.7).then_some((d, self.plates.list[p].side, q))
                })
                .collect();
            let mut near = near;
            near.sort_by(|a, b| a.0.total_cmp(&b.0));
            struck.extend(near.into_iter().take(s.follow_boards).map(|n| (n.1, n.2)));
        }
        let (mut open, mut drawn) = (false, false);
        for (i, at) in struck {
            let l = self.sides[i].frame.local(at);
            let Some(patch) = self.sides[i].patch_at([l[0], l[1]], 3.0 * PATCH / self.scale) else { continue };
            if self.on_deck(i, patch, s) {
                continue;
            }
            let out = self.plates.hit(i, patch, hard, s);
            if self.plates.wood(i) {
                let share = hard / (self.plates.whole_health(i, patch, s) * PATCH_SHARE);
                open |= self.wear_about(i, [l[0], l[1]], bite / self.scale, share);
            } else if !out {
                drawn |= self.dent(i, at, dir, bite * 1.25, 1.5 + damage * 0.045, s);
            }
            open |= out;
        }
        let done = self.settle(open, dir, s, false);
        let knocked = self.topples();
        self.mark(Done { drawn: drawn || open, open, knocked, ..Done::default() }.with(done))
    }

    /// How far a part's nearest standing patch is from a place, and where it is.
    fn nearest_of(&self, p: usize, at: V3) -> Option<(f32, V3)> {
        let x = &self.plates.list[p];
        let side = &self.sides[x.side];
        x.patches.iter().filter(|&&c| side.stands(c)).map(|&c| side.place(c)).map(|q| (len(sub(q, at)), q)).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    pub(crate) fn blast_plates(&mut self, at: V3, away: V3, charge: f32, s: &Settings) -> Done {
        self.hold(s);
        let tough = self.make.tough;
        let power = match self.make.kind {
            Kind::Rv => s.rv_blast_damage,
            Kind::Barricade => s.wood_blast_damage,
            Kind::Crate | Kind::Barrel if self.make.stuff == Stuff::Wood => s.wood_blast_damage * s.wood_blast_reach.max(0.1).powi(2),
            Kind::Crate | Kind::Barrel => s.metal_blast,
            _ => s.sheet_blast_damage,
        } / tough;
        let (mut hard, mut stood, mut reached, mut open) = (0, 0, false, false);
        let mut dents = Vec::new();
        for p in 0..self.plates.list.len() {
            if self.plates.list[p].gone || self.plates.is_deck(p) {
                continue;
            }
            let Some((d, q)) = self.nearest_of(p, at) else { continue };
            let i = self.plates.list[p].side;
            // A hollow thing's far sides are behind its near ones.
            let hidden = matches!(self.sides[i].depth(), Depth::Skin(_)) && dot(sub(at, self.sides[i].frame.origin), self.sides[i].frame.n) < 0.0;
            let m = (d * self.scale / METRE).max(0.15) * if hidden { 2.0 } else { 1.0 };
            let health = self.plates.health(p, s);
            let damage = power * charge / (m * m) * (0.9 + 0.2 * hash(self.seed, p as u32, self.changes));
            stood += 1;
            hard += usize::from(damage >= health * s.wipe_pressure.max(1.0));
            reached |= damage > health * 0.1;
            let x = &mut self.plates.list[p];
            if damage > health * 0.02 {
                (x.taken, x.fresh) = (x.taken + damage, true);
            }
            if s.obliterate_kpa > 0.0 && overpressure(charge, m) >= s.obliterate_kpa * tough {
                // "leaves nothing of it" [documented].
                x.gone = true;
                for &c in &x.patches {
                    self.sides[i].wear(c, 2.0);
                }
                open = true;
            } else if x.taken >= health {
                open = true;
            } else if damage > health * 0.2 && !self.plates.wood(i) {
                dents.push((i, q, damage / health));
            }
        }
        let vehicle = self.make.kind == Kind::Rv;
        let wiped = vehicle && s.vehicle_wipe && reached && (hard as f32 >= s.wipe_share.max(0.05) * stood.max(1) as f32 || self.plates.down_share() >= s.wipe_open);
        if wiped {
            self.gone = true;
        }
        let mut drawn = false;
        for (i, q, share) in dents {
            let dir = unit(sub(q, at)).unwrap_or(away);
            drawn |= !wiped && self.dent(i, q, dir, 26.0, 2.0 + 6.0 * share, s);
        }
        let speed = s.blow_speed.max(0.0) * METRE;
        let out = if wiped || !open { Done::default() } else { self.come_off(away, Some(at), speed, s) };
        let knocked = reached && self.topples();
        self.mark(Done { drawn: drawn || open || wiped, open: open || wiped, knocked, ..Done::default() }.with(out))
    }

    /// A metal barrel that still stands, and that a heavy blow or a blast knocks over
    /// ("metal barrels dent, take holes and get knocked over" [documented]); not a pile.
    fn topples(&self) -> bool {
        !self.gone && self.make.kind == Kind::Barrel && self.make.stuff == Stuff::SheetMetal && self.size().iter().all(|e| *e < DRUM_MOST)
    }

    pub(crate) fn settle_plates(&mut self, push: V3, speed: f32, s: &Settings) -> Done {
        self.come_off(push, None, speed, s)
    }

    /// Whatever has no health left, was cut off, or is held by nothing comes off, and the
    /// rest once enough is down. `from`: a blast's place, to be pushed away from.
    fn come_off(&mut self, push: V3, from: Option<V3>, speed: f32, s: &Settings) -> Done {
        self.hold(s);
        let mut done = Done::default();
        for p in 0..self.plates.list.len() {
            let x = &self.plates.list[p];
            if x.gone || !x.fresh || self.plates.is_deck(p) {
                continue;
            }
            let i = x.side;
            let standing: Vec<u32> = x.patches.iter().copied().filter(|&c| self.sides[i].stands(c)).collect();
            let few = standing.len() * 10 < x.patches.len() * 3;
            let all = few || x.taken >= self.plates.health(p, s);
            let way = from.and_then(|f| unit(sub(self.nearest_of(p, f)?.1, f))).unwrap_or(push);
            self.plates.list[p].fresh = false;
            if all {
                self.plates.list[p].gone = true;
                done.fallen.extend(self.part(i, standing, way, speed));
                done.open = true;
                continue;
            }
            // "a part cut free all round falls off"; a board "snaps where its holes cut it
            // through" [documented]: the biggest stretch stays.
            let mut parts = apart(&self.sides[i], &standing);
            if parts.len() > 1 {
                parts.sort_by_key(|p| std::cmp::Reverse(p.len()));
                for f in parts.drain(1..) {
                    done.fallen.extend(self.part(i, f, way, speed));
                }
                done.open = true;
            }
        }
        // What nothing holds comes down by itself.
        let holds = match self.make.kind {
            Kind::Shack | Kind::Shelf => true,
            Kind::Barricade => s.plank_collapse,
            _ => false,
        };
        let sink = |v: V3| unit(add(scale(v, 0.3), self.down)).unwrap_or(self.down);
        let sink = sink(push);
        if holds {
            for p in self.unheld() {
                self.drop_plate(p, sink, speed * 0.2, &mut done);
            }
        }
        let most = match self.make.kind {
            Kind::Shack => s.shack_collapse,
            Kind::Rv => s.rv_collapse,
            // "once this share of one's weight is off, the rest of it comes apart"
            // [documented].
            Kind::Crate | Kind::Barrel if self.make.stuff == Stuff::Wood => s.wood_share.min(s.crate_break),
            Kind::Crate | Kind::Barrel => s.metal_share,
            _ => 0.0,
        };
        let mut down = self.plates.down_share();
        // "… or this share of any one face" [documented].
        if self.make.kind == Kind::Crate && self.make.stuff == Stuff::Wood && self.sides.iter().any(|x| x.gone_share() >= s.crate_face_break) {
            down = 1.0;
        }
        if done.open && most > 0.0 && down >= most {
            self.bring_down(sink, speed * 0.25, s, &mut done);
        } else if done.open && self.make.kind == Kind::Rv && s.vehicle_wipe && down >= s.wipe_skin_gone {
            // "no bare frame left in the air" [documented].
            self.gone = true;
        }
        done.drawn = done.open;
        done
    }

    /// Its extents in the world in its best frame.
    pub fn size(&self) -> V3 {
        best_frame(&self.soup).map_or([0.0; 3], |f| f.1.map(|e| e * self.scale))
    }

    /// All of it as it stands, as one part to fall (a barrel knocked over): its frame's v is
    /// up along it.
    pub fn whole_part(&self) -> Option<Fallen> {
        let up = scale(self.down, -1.0);
        let n = if up[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let f = Frame::facing(best_frame(&self.soup)?.0.origin, unit(sub(n, scale(up, dot(n, up))))?, up)?;
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for &i in self.soup.tris.iter().flatten() {
            for (k, v) in f.local(self.soup.pos(i)).into_iter().enumerate() {
                (lo[k], hi[k]) = (lo[k].min(v), hi[k].max(v));
            }
        }
        lo[0].is_finite().then(|| Fallen { side: FRAME, patches: vec![0], lo: [lo[0] - 1.0, lo[1], lo[2]], hi: [hi[0] + 1.0, hi[1], hi[2]], push: self.down, speed: 0.0, metal: true, frame: f })
    }

    fn drop_plate(&mut self, p: usize, push: V3, speed: f32, done: &mut Done) {
        let x = &mut self.plates.list[p];
        if x.gone {
            return;
        }
        x.gone = true;
        let i = x.side;
        let standing: Vec<u32> = x.patches.iter().copied().filter(|&c| self.sides[i].stands(c)).collect();
        done.fallen.extend(self.part(i, standing, push, speed));
        done.open = true;
    }

    /// All of it but its deck comes down, a vehicle with its frame.
    fn bring_down(&mut self, push: V3, speed: f32, s: &Settings, done: &mut Done) {
        for p in 0..self.plates.list.len() {
            if !self.plates.is_deck(p) {
                // A crate and a barrel burst outwards.
                let out = self.sides[self.plates.list[p].side].frame.n;
                let push = if small(self.make.kind) { unit(add(out, scale(push, 0.6))).unwrap_or(push) } else { push };
                self.drop_plate(p, push, speed, done);
            }
        }
        self.gone |= small(self.make.kind);
        if self.make.kind == Kind::Rv && s.rv_frames {
            done.fallen.extend(self.sections(speed));
            self.gone = true;
        }
    }

    /// The ground went from under it (the trailers a shack stands on): all of it falls.
    /// "A shack comes down when the RVs under it do" [documented].
    pub fn undermined(&mut self, s: &Settings) -> Done {
        if self.gone || self.plates.is_empty() {
            return Done::default();
        }
        self.hold(s);
        let mut done = Done::default();
        for p in 0..self.plates.list.len() {
            self.drop_plate(p, self.down, METRE * 0.3, &mut done);
        }
        self.gone = true;
        (done.open, done.drawn) = (true, true);
        self.mark(done)
    }

    /// The parts nothing standing leads to from the ground.
    fn unheld(&self) -> Vec<usize> {
        let Some(h) = &self.plates.hold else { return Vec::new() };
        let pl = &self.plates.list;
        let mut held: Vec<bool> = pl.iter().zip(&h.base).map(|(p, b)| *b && !p.gone).collect();
        let mut todo: Vec<usize> = (0..pl.len()).filter(|&p| held[p]).collect();
        while let Some(q) = todo.pop() {
            for &p in &h.touch[q] {
                let p = p as usize;
                // It rests on what is lower, not on what hangs beside it higher up.
                let under = pl[q].low <= pl[p].low + 12.0 || pl[q].mid <= pl[p].mid;
                if !held[p] && !pl[p].gone && under {
                    held[p] = true;
                    todo.push(p);
                }
            }
        }
        (0..pl.len()).filter(|&p| !pl[p].gone && !held[p]).collect()
    }

    /// What is left of a vehicle without its panels, in stretches along it.
    fn sections(&self, speed: f32) -> Vec<Fallen> {
        let Some(rest) = self.collision().filter(|s| !s.tris.is_empty()) else { return Vec::new() };
        let Some((f, _)) = best_frame(&self.soup) else { return Vec::new() };
        let mut ext = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let grow = |e: &mut (V3, V3), l: V3| {
            for (k, v) in l.into_iter().enumerate() {
                (e.0[k], e.1[k]) = (e.0[k].min(v), e.1[k].max(v));
            }
        };
        let long = |f: &Frame, e: &mut (V3, V3)| self.soup.tris.iter().flatten().for_each(|&i| grow(e, f.local(self.soup.pos(i))));
        long(&f, &mut ext);
        // Along its u.
        let f = if ext.1[1] - ext.0[1] > ext.1[0] - ext.0[0] { Frame { u: f.v, v: scale(f.u, -1.0), ..f } } else { f };
        ext = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        long(&f, &mut ext);
        let all = ext.1[0] - ext.0[0];
        let n = ((all * self.scale / SECTION).round() as usize).clamp(1, 8);
        (0..n)
            .filter_map(|k| {
                let (a, b) = (ext.0[0] + all * k as f32 / n as f32, ext.0[0] + all * (k + 1) as f32 / n as f32);
                let mut e = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                for t in &rest.tris {
                    let l = t.map(|i| f.local(rest.pos(i)));
                    if l.iter().any(|p| p[0] > a) && l.iter().any(|p| p[0] < b) {
                        l.into_iter().for_each(|p| grow(&mut e, p));
                    }
                }
                e.0[0].is_finite().then(|| Fallen { side: FRAME, patches: vec![k as u32], lo: [a, e.0[1], e.0[2]], hi: [b, e.1[1], e.1[2]], push: self.down, speed, metal: true, frame: f })
            })
            .collect()
    }
}

/// Patches of a side by the stretches they hang together in.
fn apart(side: &Side, of: &[u32]) -> Vec<Vec<u32>> {
    let mut left: std::collections::HashSet<u32> = of.iter().copied().collect();
    let mut out = Vec::new();
    for &c in of {
        if !left.remove(&c) {
            continue;
        }
        let (mut part, mut i) = (vec![c], 0);
        while i < part.len() {
            part.extend(side.beside(part[i]).into_iter().flatten().filter(|b| left.remove(b)));
            i += 1;
        }
        out.push(part);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::built::tests::boxes;
    use crate::geom::{box_mesh, ray_all, Soup};
    use crate::kinds::{Form, Make, Stuff};
    use crate::tables::Round;

    const DOWN: V3 = [0.0, 0.0, -1.0];
    const IN: V3 = [0.0, 1.0, 0.0];
    const NINE: Round = Round { energy_j: 550.0, width_mm: 9.0, class: 1, heat: false };
    const FIFTY: Round = Round { energy_j: 16_600.0, width_mm: 12.7, class: 5, heat: false };
    const FRAG: f32 = 0.25;

    fn made(kind: Kind, stuff: Stuff, form: Form, soup: Soup) -> Cover {
        Cover::new(Make { kind, stuff, form, tough: 1.0 }, Arc::new(soup), 1.0, DOWN, 7).unwrap()
    }

    fn bus() -> Cover {
        let (v, t) = box_mesh([366.0, 61.0, 61.0]);
        made(Kind::Rv, Stuff::SheetMetal, Form::Shell, Soup::positions(&v, &t, vec![17; t.len()]))
    }

    /// A made-up shack: a plank deck, four posts, two walls of sheet metal nailed to them,
    /// and a roof on top.
    fn shack() -> Cover {
        let post = |x: f32, y: f32| ([x, y, 68.0], [4.0, 4.0, 66.0], 0.0, 9);
        made(
            Kind::Shack,
            Stuff::SheetMetal,
            Form::Built,
            boxes(&[
                ([0.0, 0.0, 0.0], [110.0, 90.0, 2.0], 0.0, 9),
                post(-95.0, -75.0),
                post(95.0, -75.0),
                post(-95.0, 75.0),
                post(95.0, 75.0),
                ([0.0, -80.0, 70.0], [100.0, 1.0, 62.0], 0.0, 17),
                ([0.0, 80.0, 70.0], [100.0, 1.0, 62.0], 0.0, 17),
                ([0.0, 0.0, 136.0], [105.0, 85.0, 1.0], 0.0, 17),
            ]),
        )
    }

    fn clear(c: &Cover, from: V3, dir: V3, most: f32) -> bool {
        c.collision().is_some_and(|s| ray_all(&s, from, dir, most).is_empty())
    }

    #[test]
    fn a_panel_is_dented_by_a_sledgehammer_and_comes_off_whole_at_the_fourth_swing() {
        let s = Settings::default();
        let mut c = bus();
        let swing = |c: &mut Cover, dmg: f32| c.blow([20.0, -61.0, 0.0], [0.0, -1.0, 0.0], IN, dmg, false, &s);
        for n in 1..=3 {
            let d = swing(&mut c, 26.0);
            assert!(d.drawn && !d.open && d.fallen.is_empty(), "swing {n}");
        }
        assert!(c.holes().len() == 3 && c.holes().iter().all(|h| h.dent) && c.collision().is_none());
        let d = swing(&mut c, 26.0);
        assert!(d.open && d.fallen.len() == 1 && d.fallen[0].metal);
        let f = &d.fallen[0];
        // A panel of its own size, and the ones beside it still on.
        assert!((f.hi[0] - f.lo[0] - 122.0).abs() < 12.0 && f.hi[1] - f.lo[1] > 110.0, "{f:?}");
        assert!(clear(&c, [20.0, -100.0, 0.0], IN, 60.0) && !clear(&c, [190.0, -100.0, 0.0], IN, 60.0));
        // A super sledge takes two; without dents nothing shows until it falls.
        let mut c = bus();
        assert!(!swing(&mut c, 70.0).open && swing(&mut c, 70.0).open);
        let plain = Settings { metal_dents: false, ..Settings::default() };
        assert_eq!(bus().blow([20.0, -61.0, 0.0], [0.0, -1.0, 0.0], IN, 26.0, false, &plain), Done::default());
    }

    #[test]
    fn a_frag_beside_a_bus_blows_a_panel_off_and_a_big_charge_wipes_it_out() {
        let s = Settings::default();
        let mut c = bus();
        let d = c.blast([0.0, -61.0 - 80.0, 0.0], FRAG, 450.0, &s);
        assert!(!d.fallen.is_empty() && d.fallen.len() < 5 && !c.gone, "{}", d.fallen.len());
        assert_eq!(bus().blast([0.0, -61.0 - 240.0, 0.0], FRAG, 450.0, &s).fallen, []);
        let mut c = bus();
        let d = c.blast([0.0, -200.0, 0.0], 60.0, 2000.0, &s);
        assert!(c.gone && d.open && d.fallen.is_empty());
        // One that is right on a panel leaves nothing of it to fall.
        let mut c = bus();
        let d = c.blast([0.0, -65.0, 0.0], 2.0, 450.0, &s);
        let (_, big) = (c.collision(), d.fallen.len());
        assert!(d.open && c.plates.list.iter().filter(|p| p.gone).count() > big);
    }

    #[test]
    fn with_most_of_its_metal_down_the_rest_and_the_frame_come_down() {
        let s = Settings::default();
        let mut c = bus();
        let mut fell = Vec::new();
        for (y, n) in [(-61.0, -1.0), (61.0, 1.0)] {
            for k in 0..6 {
                for _ in 0..2 {
                    fell.push(c.blow([-305.0 + 122.0 * k as f32, y, 0.0], [0.0, n, 0.0], [0.0, -n, 0.0], 70.0, false, &s));
                }
            }
        }
        for k in 0..6 {
            for _ in 0..2 {
                fell.push(c.blow([-305.0 + 122.0 * k as f32, 0.0, 61.0], [0.0, 0.0, 1.0], DOWN, 70.0, false, &s));
            }
        }
        assert!(!c.gone, "{}", c.plates.down_share());
        for _ in 0..2 {
            fell.push(c.blow([-366.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], 70.0, false, &s));
        }
        assert!(c.gone && c.collision().unwrap().tris.is_empty());
        let frames: Vec<&Fallen> = fell.iter().flat_map(|d| &d.fallen).filter(|f| f.side == FRAME).collect();
        assert!(frames.len() == 3, "{}", frames.len());
        // Never, when its own file says so.
        let s = Settings { rv_collapse: 0.0, ..s };
        let mut c = bus();
        for k in 0..12 {
            c.blow([-305.0 + 122.0 * (k % 6) as f32, 0.0, 61.0], [0.0, 0.0, 1.0], DOWN, 70.0, false, &s);
        }
        assert!(!c.gone);
    }

    #[test]
    fn a_shacks_wall_falls_alone_and_its_roof_with_the_last_that_held_it() {
        let s = Settings::default();
        let mut c = shack();
        assert_eq!(c.plates.list.iter().filter(|p| !p.gone).count(), c.sides.len());
        // A sheet: two swings of a sledgehammer, one of a super sledge.
        let wall = |c: &mut Cover, dmg: f32| c.blow([0.0, -81.0, 70.0], [0.0, -1.0, 0.0], IN, dmg, false, &s);
        assert!(!wall(&mut c, 26.0).open);
        let d = wall(&mut c, 26.0);
        assert_eq!(d.fallen.len(), 1);
        assert!(clear(&c, [0.0, -100.0, 70.0], IN, 50.0) && !clear(&c, [0.0, 0.0, 70.0], [0.0, 0.0, 1.0], 200.0), "the roof stays on its posts");
        assert_eq!(wall(&mut shack(), 70.0).fallen.len(), 1);
        // Its deck is the ground.
        assert_eq!(c.blow([0.0, 0.0, 2.0], [0.0, 0.0, 1.0], DOWN, 70.0, false, &s).fallen, []);
        assert!(!clear(&c, [0.0, 0.0, 30.0], DOWN, 100.0));
        // All of what holds the roof gone but one post and wall: still up only while its
        // share is; then it is down, and the deck stands.
        let mut fell = 0;
        for (x, y) in [(-95.0, -79.0), (95.0, -79.0), (-95.0, 79.0), (95.0, 79.0)] {
            let n = if y < 0.0 { -1.0 } else { 1.0 };
            fell += c.blow([x, y, 30.0], [0.0, n, 0.0], [0.0, -n, 0.0], 70.0, false, &s).fallen.len();
        }
        fell += c.blow([0.0, 81.0, 70.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], 70.0, false, &s).fallen.len();
        assert!(fell >= 5, "{fell}");
        assert!(clear(&c, [0.0, 0.0, 70.0], [0.0, 0.0, 1.0], 200.0), "the roof is down");
        assert!(!c.gone && !clear(&c, [0.0, 0.0, 30.0], DOWN, 100.0));
        // The trailers go from under it: the deck too.
        assert!(!c.undermined(&s).fallen.is_empty() && c.gone);
    }

    #[test]
    fn a_shot_through_post_snaps_and_drops_what_only_it_held() {
        let s = Settings::default();
        let mut c = made(Kind::Shelf, Stuff::Wood, Form::Built, boxes(&[([0.0, 0.0, 60.0], [4.0, 4.0, 60.0], 0.0, 9), ([30.0, 0.0, 110.0], [30.0, 10.0, 1.0], 0.0, 9)]));
        let mut fell = Vec::new();
        for _ in 0..3 {
            fell.extend(c.round([0.0, -4.0, 40.0], [0.0, -1.0, 0.0], IN, &FIFTY, true, &s).fallen);
        }
        assert!(fell.iter().any(|f| f.side != fell[0].side), "{fell:?}");
        assert!(clear(&c, [30.0, 0.0, 200.0], DOWN, 300.0));
    }

    #[test]
    fn a_barricades_boards_go_one_by_one_as_the_guide_counts_them() {
        let s = Settings::default();
        let board = |z: f32| ([0.0, 0.0, z], [91.0, 1.5, 9.0], 0.0, 9);
        let nailed = || made(Kind::Barricade, Stuff::Wood, Form::Built, boxes(&[board(12.0), board(36.0), board(60.0), board(84.0)]));
        // Rounds spread along one: 16 of 9 mm, 3 of .50.
        let count = |r: &Round| {
            let mut c = nailed();
            (0..40).find(|k| !c.round([-80.0 + (k % 9) as f32 * 20.0, -1.5, 36.0], [0.0, -1.0, 0.0], IN, r, false, &Settings { splinter: 1.0, ..Settings::default() }).fallen.is_empty()).map(|k| k + 1)
        };
        assert!(count(&NINE).is_some_and(|n| (14..=17).contains(&n)), "{:?}", count(&NINE));
        assert_eq!(count(&FIFTY), Some(3));
        // Rounds pass between two boards from the start.
        assert!(ray_all(&nailed().soup, [0.0, -50.0, 48.0], IN, 100.0).is_empty());
        // The sledge opens the one it hits, the super sledge the two beside it as well.
        let hit = |dmg: f32| {
            let mut c = nailed();
            c.blow([0.0, -1.5, 36.0], [0.0, -1.0, 0.0], IN, dmg, false, &s);
            [12.0, 36.0, 60.0, 84.0].map(|z| clear(&c, [0.0, -50.0, z], IN, 100.0))
        };
        assert_eq!(hit(26.0), [false, true, false, false]);
        assert_eq!(hit(70.0), [true, true, true, false]);
        // The others stay nailed on, unless its own file has them hold each other.
        let mut c = nailed();
        c.blast([0.0, -40.0, 12.0], FRAG, 450.0, &s);
        assert!(!clear(&c, [0.0, -50.0, 84.0], IN, 100.0));
    }

    #[test]
    fn a_blasts_pressure_is_the_books() {
        // One kilogram: about 1000 kPa at a metre, about 200 at two, 10 at ten.
        assert!((overpressure(1.0, 1.0) - 1000.0).abs() < 250.0, "{}", overpressure(1.0, 1.0));
        assert!((overpressure(1.0, 2.0) - 220.0).abs() < 60.0, "{}", overpressure(1.0, 2.0));
        assert!((overpressure(1.0, 10.0) - 12.0).abs() < 4.0, "{}", overpressure(1.0, 10.0));
        assert_eq!(overpressure(0.0, 1.0), 0.0);
    }

    #[test]
    fn what_is_drawn_of_a_shack_loses_the_sheet_that_fell_and_the_sheet_is_whole() {
        let s = Settings::default();
        let mut c = shack();
        let d = c.blow([0.0, -81.0, 70.0], [0.0, -1.0, 0.0], IN, 70.0, false, &s);
        // Drawn with a rivet strip on the sheet that no collision has.
        let drawn = vec![boxes(&[([0.0, -80.0, 70.0], [100.0, 0.6, 62.0], 0.0, 0), ([0.0, -81.5, 70.0], [98.0, 0.3, 2.0], 0.0, 0), ([-95.0, -75.0, 68.0], [4.0, 4.0, 66.0], 0.0, 0), ([0.0, 0.0, 136.0], [105.0, 85.0, 1.0], 0.0, 0)])];
        let look = c.look(&s);
        let left = look.opened(&drawn);
        assert!(ray_all(&left[0], [0.0, -100.0, 70.0], IN, 60.0).is_empty());
        let piece = c.piece_look(&d.fallen[0], &s).cut(&drawn, true);
        assert!(piece[0].tris.len() >= 24);
        let whole = |z: f32| ray_all(&piece[0], [0.0, -100.0, z], IN, 60.0).len();
        assert_eq!((whole(70.0), whole(100.0)), (4, 2));
        // Both together are what there was.
        assert!((left[0].volume() + piece[0].volume() - drawn[0].volume()).abs() < drawn[0].volume() * 0.02);
    }

    #[test]
    fn a_dent_bends_a_sheet_and_opens_no_crack() {
        let s = Settings::default();
        let mut c = bus();
        c.blow([20.0, -61.0, 0.0], [0.0, -1.0, 0.0], IN, 40.0, false, &s);
        let mut drawn = vec![(*c.soup).clone()];
        c.look(&s).holed(&mut drawn, 0);
        assert!(drawn[0].tris.len() > 40 && drawn[0].tris.len() < 1500, "{}", drawn[0].tris.len());
        let at = |x: f32| ray_all(&drawn[0], [x, -100.0, 0.0], IN, 100.0)[0];
        assert!(at(20.0) > 41.0 && at(20.0) < 46.0, "{}", at(20.0));
        assert!((at(80.0) - 39.0).abs() < 0.01);
        assert!(len(drawn[0].open_area()) < 1.0, "{:?}", drawn[0].open_area());
        // Edge by edge: every one has a face on both its sides.
        let mut edges: std::collections::HashMap<[[i32; 3]; 2], i32> = std::collections::HashMap::new();
        let k = |i: u32| drawn[0].pos(i).map(|v| (v * 200.0).round() as i32);
        for t in &drawn[0].tris {
            for j in 0..3 {
                let (a, b) = (k(t[j]), k(t[(j + 1) % 3]));
                *edges.entry(if a < b { [a, b] } else { [b, a] }).or_default() += if a < b { 1 } else { -1 };
            }
        }
        assert!(edges.values().all(|n| *n == 0));
    }
}
