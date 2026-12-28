//! One breakable object: what is left of it, and what a round, a blow or a blast does.
//!
//! Everything is kept in the object's own space (its model's, unscaled, below the root), so
//! a wall that stands turned or scaled in the world breaks the same way.
//!
//! A flat side ([`Side`]) is a grid of small patches with shared, slightly crooked corners.
//! Each patch has some strength left. A round leaves its hole ([`Hole`]) and takes strength
//! from the patch it meets and those about it; a patch with none left goes, and the opening
//! is really open, for eyes, rounds and bodies. What no longer reaches the ground through
//! patches that can carry it falls ([`Fallen`]). A solid thing ([`Form::Lump`]) takes
//! craters instead.
//!
//! What does what [documented: the mod's README, its settings file's comments and its
//! changelog]; how it is worked out here is our own [design], and the numbers are fitted to
//! the counts those give (a door barricade's board: 16 rounds of 9 mm, 3 of .50; a bus's
//! panel: 4 swings of a sledgehammer, 2 of a super sledge).

use crate::built::slabs;
use crate::geom::{self, add, dot, hash, scale, sub, unit, Boxed, Depth, Frame, Hole, Patch, Probe, Soup, V2, V3};
use crate::kinds::{self, Form, Kind, Make, Stuff};
use crate::plates::Plates;
use crate::settings::Settings;
use crate::tables::Round;
use std::sync::Arc;

/// Game units in a metre, and in a millimetre [documented: "70 units is about 1 metre"].
pub const METRE: f32 = 70.0;
pub(crate) const MM: f32 = 0.07;

/// The side of a patch, game units [design: 11 cm, a hand's breadth].
pub(crate) const PATCH: f32 = 8.0;
/// Patches of one side at most; a bigger side has bigger ones.
const PATCHES: f32 = 3600.0;
/// A patch's strength, of a board's 300: 9 mm rounds into one spot open it at the fourth
/// ("a few into one spot open it").
pub(crate) const PATCH_SHARE: f32 = 0.25;
/// Holes and craters kept on one object at most.
const HOLES: usize = 600;
const CRATERS: usize = 80;
/// Behind the first surface of a hollow side, how much goes with it.
const SKIN: f32 = 9.0;
/// How far over a sheet or a board of many, on both its faces, what is drawn of it may lie.
const OVER: f32 = 3.0;
/// Patches of all the parts of one put-together thing at most, about.
const PATCHES_BUILT: f32 = 24_000.0;

/// One flat side of an object.
#[derive(Debug, Clone)]
pub struct Side {
    pub frame: Frame,
    /// Corners across and up, one more than the patches.
    size: [u32; 2],
    corners: Arc<Vec<V2>>,
    /// What there is under a patch: its highest and lowest surface along n.
    span: Vec<Option<(f32, f32)>>,
    /// Strength left, 1 to 0; a patch with nothing in it is at 0 from the start.
    pub(crate) left: Vec<f32>,
    /// Patches something was in at the start.
    whole: u32,
    /// Patches gone.
    gone: u32,
    depth: Depth,
}

impl Side {
    /// A grid over everything `soup` has in `frame`; `depth`: how much goes with a patch;
    /// `over`: how far past its edge the outer patches reach.
    /// `None` when there is nothing.
    fn new(soup: &Soup, frame: Frame, patch: f32, depth: Depth, seed: u32, over: f32) -> Option<Side> {
        let (mut lo, mut hi) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
        for t in &soup.tris {
            for &i in t {
                let l = frame.local(soup.pos(i));
                for k in 0..2 {
                    lo[k] = lo[k].min(l[k]);
                    hi[k] = hi[k].max(l[k]);
                }
            }
        }
        let ext = [hi[0] - lo[0], hi[1] - lo[1]];
        if !(ext[0] > 0.1 && ext[1] > 0.1 && ext[0].is_finite() && ext[1].is_finite()) {
            return None;
        }
        let patch = patch.max((ext[0] * ext[1] / PATCHES).sqrt());
        let n = [0, 1].map(|k| ((ext[k] / patch).round() as u32).clamp(1, 400));
        let step = [ext[0] / n[0] as f32, ext[1] / n[1] as f32];
        let mut corners = Vec::with_capacity(((n[0] + 1) * (n[1] + 1)) as usize);
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                let at = |k: usize, i: u32| {
                    // Past the edge there is nothing: the outer corners stand clear of it.
                    if i == 0 {
                        return lo[k] - over;
                    }
                    if i == n[k] {
                        return hi[k] + over;
                    }
                    lo[k] + step[k] * i as f32
                };
                let mut c = [at(0, i), at(1, j)];
                for (k, (i, h)) in [(i, hash(seed, i, j)), (j, hash(seed ^ 0x5bd1, i, j))].into_iter().enumerate() {
                    if i > 0 && i < n[k] {
                        c[k] += (h - 0.5) * 0.52 * step[k];
                    }
                }
                corners.push(c);
            }
        }
        let probe = Probe::new(soup, &frame, lo, hi);
        let mut side = Side { frame, size: n, corners: Arc::new(corners), span: Vec::new(), left: Vec::new(), whole: 0, gone: 0, depth };
        for j in 0..n[1] {
            for i in 0..n[0] {
                let m = [lo[0] + step[0] * (i as f32 + 0.5), lo[1] + step[1] * (j as f32 + 0.5)];
                let s = [[0.0, 0.0], [-0.32, -0.32], [0.32, -0.32], [-0.32, 0.32], [0.32, 0.32]]
                    .into_iter()
                    .filter_map(|o| probe.span([m[0] + o[0] * step[0], m[1] + o[1] * step[1]]))
                    .reduce(|a, b| (a.0.max(b.0), a.1.min(b.1)));
                side.whole += u32::from(s.is_some());
                side.left.push(if s.is_some() { 1.0 } else { 0.0 });
                side.span.push(s);
            }
        }
        (side.whole > 0).then_some(side)
    }

    pub(crate) fn count(&self) -> u32 {
        self.size[0] * self.size[1]
    }

    /// Its rectangle in its frame.
    pub(crate) fn rect(&self) -> (V2, V2) {
        (self.corners[0], self.corners[self.corners.len() - 1])
    }

    /// All of it is gone.
    pub(crate) fn all_gone(&self) -> bool {
        self.gone >= self.whole
    }

    pub(crate) fn depth(&self) -> Depth {
        self.depth
    }

    /// Which of `n` strips each way a patch lies in.
    pub(crate) fn strip(&self, c: u32, n: [usize; 2]) -> [usize; 2] {
        let at = [c % self.size[0], c / self.size[0]];
        [0, 1].map(|k| (at[k] as usize * n[k] / self.size[k] as usize).min(n[k] - 1))
    }

    /// Straight edges between its strips: rivet lines, not cracks.
    fn straighten(&mut self, n: [usize; 2]) {
        let (lo, hi) = self.rect();
        let size = self.size;
        let corners = Arc::make_mut(&mut self.corners);
        for k in 0..2 {
            for b in 1..n[k] {
                let i = (b * size[k] as usize).div_ceil(n[k]) as u32;
                let at = lo[k] + (hi[k] - lo[k]) * i as f32 / size[k] as f32;
                for o in 0..=size[1 - k] {
                    let c = if k == 0 { o * (size[0] + 1) + i } else { i * (size[0] + 1) + o };
                    corners[c as usize][k] = at;
                }
            }
        }
    }

    /// It as one box in its frame, a little over what it is: one part among others.
    fn boxed(&self) -> Option<Boxed> {
        let Depth::Slab(a, b) = self.depth else { return None };
        let (lo, hi) = self.rect();
        Some((self.frame, [lo[0] - OVER, lo[1] - OVER, a - OVER], [hi[0] + OVER, hi[1] + OVER, b + OVER]))
    }

    /// Something is there and stands.
    pub(crate) fn stands(&self, c: u32) -> bool {
        self.left[c as usize] > 0.0
    }

    /// Something was there and is gone.
    fn open(&self, c: u32) -> bool {
        !self.stands(c) && self.span[c as usize].is_some()
    }

    /// The share of what was there that is gone.
    pub fn gone_share(&self) -> f32 {
        self.gone as f32 / self.whole.max(1) as f32
    }

    pub(crate) fn middle(&self, c: u32) -> V2 {
        let k = self.patch_corners(c).map(|k| self.corners[k as usize]);
        [k.iter().map(|p| p[0]).sum::<f32>() / 4.0, k.iter().map(|p| p[1]).sum::<f32>() / 4.0]
    }

    /// The middle of what a patch holds, in the object's space.
    pub(crate) fn place(&self, c: u32) -> V3 {
        let m = self.middle(c);
        let (a, b) = self.span[c as usize].unwrap_or((0.0, 0.0));
        let w = match self.depth {
            Depth::Through | Depth::Slab(..) => (a + b) / 2.0,
            Depth::Skin(_) => a,
        };
        self.frame.world([m[0], m[1], w])
    }

    /// Its corners, counter-clockwise.
    fn patch_corners(&self, c: u32) -> [u32; 4] {
        let (i, j, w) = (c % self.size[0], c / self.size[0], self.size[0] + 1);
        [j * w + i, j * w + i + 1, (j + 1) * w + i + 1, (j + 1) * w + i]
    }

    /// The patches beside one, in the order of its sides.
    pub(crate) fn beside(&self, c: u32) -> [Option<u32>; 4] {
        let (i, j) = (c % self.size[0], c / self.size[0]);
        let at = |i: u32, j: u32| (i < self.size[0] && j < self.size[1]).then(|| j * self.size[0] + i);
        [j.checked_sub(1).and_then(|j| at(i, j)), at(i + 1, j), at(i, j + 1), i.checked_sub(1).and_then(|i| at(i, j))]
    }

    /// The patch nearest to a place in the frame, among those that stand.
    pub(crate) fn patch_at(&self, p: V2, within: f32) -> Option<u32> {
        (0..self.count())
            .filter(|&c| self.stands(c))
            .map(|c| {
                let m = self.middle(c);
                (c, (m[0] - p[0]).hypot(m[1] - p[1]))
            })
            .filter(|&(_, d)| d <= within)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(c, _)| c)
    }

    /// Take `share` of a whole patch's strength from one; whether it went by it.
    pub(crate) fn wear(&mut self, c: u32, share: f32) -> bool {
        if !self.stands(c) || share <= 0.0 {
            return false;
        }
        let l = &mut self.left[c as usize];
        *l -= share;
        if *l > 1e-3 {
            return false;
        }
        *l = 0.0;
        self.gone += 1;
        true
    }

    /// The gone patches as openings, a wall where one stands against what is left.
    fn openings(&self) -> Vec<Patch> {
        if self.all_gone() && !matches!(self.depth, Depth::Skin(_)) {
            // All of it: one patch over it all.
            let (w, n) = (self.size[0], self.count() + self.size[0] + self.size[1] + 1);
            return vec![Patch { corners: [0, w, n - 1, n - 1 - w], open: [false; 4] }];
        }
        self.patches((0..self.count()).filter(|&c| self.open(c)), |b| self.stands(b))
    }

    fn patches(&self, of: impl Iterator<Item = u32>, wall: impl Fn(u32) -> bool) -> Vec<Patch> {
        of.map(|c| Patch { corners: self.patch_corners(c), open: self.beside(c).map(|b| b.is_some_and(&wall)) }).collect()
    }
}

/// Instead of a side's number: what is left of the whole thing between two places along it.
pub const FRAME: usize = usize::MAX;

/// A part that came off: patches of a side, no longer held.
#[derive(Debug, Clone, PartialEq)]
pub struct Fallen {
    /// The side it was of; [`FRAME`]: a stretch of a vehicle's frame.
    pub side: usize,
    pub patches: Vec<u32>,
    /// The box about it in its side's frame.
    pub lo: V3,
    pub hi: V3,
    /// The way it is pushed as it goes (in the object's space, unit) and how fast, game
    /// units a second.
    pub push: V3,
    pub speed: f32,
    /// It is metal (else wood).
    pub metal: bool,
    /// The frame `lo` and `hi` are in.
    pub frame: Frame,
}

/// What something did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Done {
    /// It is drawn differently now.
    pub drawn: bool,
    /// Its collision has changed.
    pub open: bool,
    pub fallen: Vec<Fallen>,
    /// It is knocked over in one (a metal barrel).
    pub knocked: bool,
}

impl Done {
    pub(crate) fn with(mut self, o: Done) -> Done {
        self.drawn |= o.drawn;
        self.open |= o.open;
        self.knocked |= o.knocked;
        self.fallen.extend(o.fallen);
        self
    }
}

/// Everything a mesh needs to be drawn as the object stands now: taken by a worker thread.
#[derive(Debug, Clone, Default)]
pub struct Look {
    /// Bullet holes and craters, the oldest first; only ever added to.
    pub holes: Arc<Vec<Hole>>,
    pub sides: Vec<SideLook>,
    /// Nothing of it is left.
    pub gone: bool,
}

#[derive(Debug, Clone)]
pub struct SideLook {
    pub frame: Frame,
    pub corners: Arc<Vec<V2>>,
    pub patches: Vec<Patch>,
    pub depth: Depth,
    pub sheet: f32,
    /// All of it goes: what lies wholly in this box goes with it in one.
    pub boxed: Option<Boxed>,
    /// Taken out before this is.
    pub after: Arc<Vec<SideLook>>,
}

impl SideLook {
    /// Cut (or `keep`: take out) its patches.
    pub fn cut(&self, parts: &[Soup], keep: bool) -> Vec<Soup> {
        if !self.after.is_empty() {
            let rest = without(&self.after, parts);
            return self.own(&rest, keep);
        }
        self.own(parts, keep)
    }

    fn own(&self, parts: &[Soup], keep: bool) -> Vec<Soup> {
        let plain = |parts: &[Soup]| geom::cut_patches(parts, &self.frame, &self.corners, &self.patches, self.depth, self.sheet, keep);
        let Some(b) = self.boxed.filter(|_| keep) else { return plain(parts) };
        // A sheet in one. Where it is no part of its own in the drawn mesh it is cut out.
        let (whole, all) = geom::take_boxed(parts, &[b], true);
        if all[0] {
            return whole;
        }
        let rest = plain(&geom::take_boxed(parts, &[b], false).0);
        whole.into_iter().zip(rest).map(|(a, b)| joined(a, &b)).collect()
    }
}

fn joined(mut a: Soup, b: &Soup) -> Soup {
    let from = a.vertex_count() as u32;
    a.verts.extend_from_slice(&b.verts);
    a.tris.extend(b.tris.iter().map(|t| t.map(|i| i + from)));
    a.tags.extend_from_slice(&b.tags);
    a
}

/// Meshes with these sides' patches cut out, one after another.
fn without(sides: &[SideLook], parts: &[Soup]) -> Vec<Soup> {
    let boxes: Vec<Boxed> = sides.iter().filter_map(|s| s.boxed).collect();
    let (mut out, all) = if boxes.is_empty() { (parts.to_vec(), Vec::new()) } else { geom::take_boxed(parts, &boxes, false) };
    let mut taken = all.into_iter();
    for s in sides {
        let done = s.boxed.is_some() && taken.next() == Some(true);
        if done || s.patches.is_empty() {
            continue;
        }
        if let Depth::Slab(..) = s.depth {
            geom::cut_out(&mut out, &s.frame, &s.corners, &s.patches, s.depth, s.sheet);
        } else {
            out = s.own(&out, false);
        }
    }
    out
}

impl Look {
    /// The meshes with the holes from number `from` on cut in.
    pub fn holed(&self, parts: &mut [Soup], from: usize) {
        for h in self.holes.iter().skip(from) {
            geom::cut_hole(parts, h);
        }
    }

    /// The holed meshes with the openings cut out.
    pub fn opened(&self, holed: &[Soup]) -> Vec<Soup> {
        if self.gone {
            return holed.iter().map(|p| Soup { stride: p.stride, layout: p.layout, ..Soup::default() }).collect();
        }
        without(&self.sides, holed)
    }
}

/// An object that has been hit.
#[derive(Debug, Clone)]
pub struct Cover {
    pub make: Make,
    /// The reference's scale: game units to one of the object's own.
    pub(crate) scale: f32,
    /// The way down, in the object's space.
    pub(crate) down: V3,
    pub sides: Vec<Side>,
    holes: Arc<Vec<Hole>>,
    craters: usize,
    pub gone: bool,
    /// The collision it was made with.
    pub(crate) soup: Arc<Soup>,
    pub(crate) seed: u32,
    /// Its sheets, boards or panels, each with its own health; none for a plain wall or a
    /// crate.
    pub(crate) plates: Plates,
    /// By side, the triangles of the collision that are its alone (a put-together thing).
    tris: Vec<Vec<u32>>,
    /// Counts every change, for whoever draws it.
    pub changes: u32,
}

/// The frame a flat thing lies flattest in: n across it, and its extents (u, v, n).
pub fn best_frame(soup: &Soup) -> Option<(Frame, V3)> {
    let (lo, hi) = soup.bounds()?;
    let origin = scale(add(lo, hi), 0.5);
    let pts: Vec<V3> = soup.tris.iter().flatten().map(|&i| soup.pos(i)).collect();
    let ext = |f: &Frame| {
        let (mut a, mut b) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for p in &pts {
            let l = f.local(*p);
            for k in 0..3 {
                a[k] = a[k].min(l[k]);
                b[k] = b[k].max(l[k]);
            }
        }
        sub(b, a)
    };
    let up = [0.0, 0.0, 1.0];
    let turned = |deg: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        Frame::facing(origin, [s, -c, 0.0], up)
    };
    let mut best = Frame::facing(origin, up, [0.0, 1.0, 0.0]).map(|f| (f, ext(&f), f32::NAN))?;
    for k in 0..36 {
        let f = turned(k as f32 * 5.0)?;
        let e = ext(&f);
        // By a hair better is not better: a thing as built stands along its axes.
        if e[2] < best.1[2] - 0.05 {
            best = (f, e, k as f32 * 5.0);
        }
    }
    if best.2.is_finite() {
        for k in -4..=4 {
            let f = turned(best.2 + k as f32)?;
            let e = ext(&f);
            if e[2] < best.1[2] - 0.05 {
                best = (f, e, best.2);
            }
        }
    }
    Some((best.0, best.1))
}

/// Its extents in the world in that frame, the longest first.
pub fn best_size(soup: &Soup, scale: f32) -> Option<V3> {
    let (_, mut e) = best_frame(soup)?;
    e.sort_by(|a, b| b.total_cmp(a));
    Some(e.map(|v| v * scale))
}

impl Cover {
    /// `soup`: its collision in its own space, a material code per triangle; `down`: the
    /// way down there.
    pub fn new(make: Make, soup: Arc<Soup>, scale: f32, down: V3, seed: u32) -> Option<Cover> {
        let down = unit(down)?;
        if !(scale.is_finite() && scale > 1e-3) {
            return None;
        }
        let patch = PATCH / scale;
        let (frame, ext) = best_frame(&soup)?;
        let mut sides = Vec::new();
        let (mut wood, mut tris) = (Vec::new(), Vec::new());
        match make.form {
            Form::Panel => sides.push(Side::new(&soup, frame, patch, Depth::Through, seed, 2.0)?),
            Form::Shell => {
                // Along its flattest way, its four sides and its top and bottom.
                let upright = frame.n[2].abs() < 0.5;
                let n = if upright { frame.n } else { [0.0, -1.0, 0.0] };
                let across = geom::cross([0.0, 0.0, 1.0], n);
                let skin = Depth::Skin((SKIN / scale).min(ext[2] * 0.3));
                for (k, d) in [n, scale3(n), across, scale3(across), [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]].into_iter().enumerate() {
                    let up = if d[2].abs() > 0.5 { n } else { [0.0, 0.0, 1.0] };
                    if let Some(s) = Frame::facing(frame.origin, d, up).and_then(|f| Side::new(&soup, f, patch, skin, seed.wrapping_add(k as u32 * 7919), 2.0)) {
                        sides.push(s);
                    }
                }
                if sides.is_empty() {
                    return None;
                }
            }
            Form::Built => {
                let parts = slabs(&soup, 1.0 / scale);
                let area: f32 = parts.iter().map(|p| p.size[0] * p.size[1]).sum();
                let patch = patch.max((area / PATCHES_BUILT).sqrt());
                for (k, p) in parts.into_iter().enumerate() {
                    let over = OVER / scale;
                    let depth = Depth::Slab(-p.size[2] * 0.5 - over, p.size[2] * 0.5 + over);
                    if let Some(s) = Side::new(&soup.only(&p.tris), p.frame, patch, depth, seed.wrapping_add(k as u32 * 7919), 0.6 / scale) {
                        sides.push(s);
                        wood.push(kinds::wooden(p.tag) || (make.stuff == Stuff::Wood && !kinds::metal(p.tag)));
                        tris.push(p.tris);
                    }
                }
                if sides.is_empty() {
                    return None;
                }
            }
            Form::Lump => {}
        }
        let mut c = Cover { make, scale, down, sides, holes: Arc::default(), craters: 0, gone: false, soup, seed, plates: Plates::default(), tris, changes: 0 };
        if make.form == Form::Built || matches!(make.kind, Kind::Rv | Kind::Crate | Kind::Barrel) {
            wood.resize(c.sides.len(), make.stuff == Stuff::Wood);
            for (s, wood) in c.sides.iter_mut().zip(&wood) {
                let (lo, hi) = s.rect();
                s.straighten(crate::plates::divided(make.kind, *wood, dot(s.frame.n, down).abs() > 0.7, [0, 1].map(|k| (hi[k] - lo[k]) * scale)));
            }
            c.plates = Plates::of(&c, &wood);
        }
        Some(c)
    }

    /// Its bullet holes and craters so far, the oldest first.
    pub fn holes(&self) -> &Arc<Vec<Hole>> {
        &self.holes
    }

    /// The collision it had whole.
    pub fn whole(&self) -> &Soup {
        &self.soup
    }

    /// Anything done to it that shows.
    pub fn touched(&self) -> bool {
        self.changes > 0
    }

    /// It is drawn anew: it left its place.
    pub fn moved(&mut self) {
        self.changes = self.changes.wrapping_add(1).max(1);
    }

    pub fn look(&self, s: &Settings) -> Look {
        Look { holes: self.holes.clone(), sides: self.opened_sides(s), gone: self.gone }
    }

    /// Its sides with something gone from them.
    fn opened_sides(&self, s: &Settings) -> Vec<SideLook> {
        let sheet = self.sheet(s);
        self.sides
            .iter()
            .filter(|x| x.gone > 0)
            .map(|x| SideLook { frame: x.frame, corners: x.corners.clone(), patches: x.openings(), depth: x.depth, sheet, boxed: x.boxed().filter(|_| x.all_gone()), after: Arc::default() })
            .collect()
    }

    /// The edge a sheet with no back shows.
    fn sheet(&self, s: &Settings) -> f32 {
        match self.make.stuff {
            _ if !s.rims => 0.0,
            _ if matches!(self.make.kind, Kind::Shack | Kind::Shelf) => s.shack_edge_cm.clamp(0.0, 20.0) * 0.7 / self.scale,
            Stuff::SheetMetal => s.edge_cm.clamp(0.0, 20.0) * 0.7 / self.scale,
            Stuff::ChainLink => 0.0,
            _ => 1.5 / self.scale,
        }
    }

    /// The pieces of it that a fallen part is made of, to be taken out of the meshes.
    pub fn piece_look(&self, f: &Fallen, s: &Settings) -> SideLook {
        if f.side == FRAME {
            // As far as the thing goes across, and from here to there along it.
            const FAR: f32 = 1e5;
            let corners = vec![[f.lo[0], -FAR], [f.hi[0], -FAR], [f.hi[0], FAR], [f.lo[0], FAR]];
            let after = Arc::new(self.opened_sides(s));
            return SideLook { frame: f.frame, corners: Arc::new(corners), patches: vec![Patch { corners: [0, 1, 2, 3], open: [false; 4] }], depth: Depth::Through, sheet: 0.0, boxed: None, after };
        }
        let side = &self.sides[f.side];
        let of: std::collections::HashSet<u32> = f.patches.iter().copied().collect();
        SideLook { frame: side.frame, corners: side.corners.clone(), patches: side.patches(f.patches.iter().copied(), |b| !of.contains(&b)), depth: side.depth, sheet: self.sheet(s), boxed: side.boxed().filter(|_| of.len() as u32 == side.whole), after: Arc::default() }
    }

    /// Its collision as it stands now; `None` while it is as it was, empty when nothing is
    /// left.
    pub fn collision(&self) -> Option<Soup> {
        if self.gone {
            return Some(Soup { stride: 3, ..Soup::default() });
        }
        if self.sides.iter().all(|s| s.gone == 0) {
            return None;
        }
        // A sheet or a board all gone takes its own triangles along; the others are cut.
        let mut left = vec![true; self.soup.tris.len()];
        for t in self.sides.iter().zip(&self.tris).filter(|(s, _)| s.all_gone()).flat_map(|(_, t)| t) {
            left[*t as usize] = false;
        }
        let mut parts = vec![if self.tris.is_empty() { (*self.soup).clone() } else { self.soup.only(&(0..left.len() as u32).filter(|&t| left[t as usize]).collect::<Vec<_>>()) }];
        for s in self.sides.iter().filter(|s| s.gone > 0 && (self.tris.is_empty() || !s.all_gone())) {
            if let Depth::Slab(..) = s.depth {
                geom::cut_out(&mut parts, &s.frame, &s.corners, &s.openings(), s.depth, 0.0);
                continue;
            }
            // Round the opening the solid is closed with walls of its own.
            parts = geom::cut_patches(&parts, &s.frame, &s.corners, &s.openings(), s.depth, 0.0, false);
        }
        let mut out = parts.pop()?;
        out.compact();
        Some(out)
    }

    /// The side a surface at `at` with this normal (either way: a round inside a hollow
    /// thing meets a side from behind) belongs to: the nearest that lies along it.
    pub(crate) fn side_of(&self, at: V3, normal: V3) -> Option<usize> {
        let one = self.sides.len() == 1;
        let far = 3.0 * PATCH / self.scale;
        (0..self.sides.len())
            .filter_map(|i| {
                let s = &self.sides[i];
                let l = s.frame.local(at);
                // A board or a post among others is met on its narrow sides too.
                let along = dot(s.frame.n, normal).abs() > 0.3;
                let inside = matches!(s.depth, Depth::Slab(a, b) if l[2] >= a && l[2] <= b);
                if !one && !along && !inside {
                    return None;
                }
                let (lo, hi) = s.rect();
                if (0..2).any(|k| l[k] < lo[k] - far || l[k] > hi[k] + far) {
                    return None;
                }
                let past = (0..2).map(|k| (lo[k] - l[k]).max(l[k] - hi[k]).max(0.0)).sum::<f32>();
                let c = s.patch_at([l[0], l[1]], far)?;
                let (a, b) = s.span[c as usize]?;
                // A part of many is met on either face.
                Some((i, if let Depth::Slab(..) = s.depth { (l[2] - a).max(b - l[2]).abs() + past + if along { 0.0 } else { 2.0 / self.scale } } else { (l[2] - a).abs() }))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// The way a round flying along `dir` (unit) has through it from `at`, on its surface:
    /// how far on it is out of what it struck, and how much of the object it met on the way,
    /// in the object's own units. `solid`: its collision has an inside of its own (boxes and
    /// hulls), so nothing can start in it.
    pub fn way(&self, at: V3, dir: V3, solid: bool) -> (f32, f32) {
        // Two surfaces nearer than this are one wall's.
        let gap = match self.make.form {
            Form::Panel => 48.0,
            // One sheet or board, not the next behind it.
            Form::Built => 16.0,
            Form::Shell if solid => f32::INFINITY,
            Form::Shell => 12.0,
            Form::Lump => f32::INFINITY,
        } / self.scale;
        let back = 0.5 / self.scale;
        let mut hits: Vec<f32> = geom::ray_all(&self.soup, sub(at, scale(dir, back)), dir, 6000.0 / self.scale).into_iter().map(|t| t - back).filter(|t| *t > -back).collect();
        hits.sort_by(f32::total_cmp);
        hits.dedup_by(|a, b| *a - *b < 1e-3);
        let mut out = 0.0f32;
        let mut n = 0;
        for t in &hits {
            if n > 0 && t - out > gap {
                break;
            }
            out = out.max(*t);
            n += 1;
        }
        let met = &hits[..n];
        let thick = if n % 2 == 0 { met.chunks(2).map(|p| p[1] - p[0]).sum() } else { 0.0 };
        (out, thick)
    }

    /// What it is where something meets it: a shack's sheets are metal and its boards wood.
    pub fn make_at(&self, at: V3, normal: V3) -> Make {
        let side = if self.make.form == Form::Built { unit(normal).and_then(|n| self.side_of(at, n)) } else { None };
        side.map_or(self.make, |i| Make { stuff: if self.plates.wood(i) { Stuff::Wood } else { Stuff::SheetMetal }, ..self.make })
    }

    /// How deep a round goes and what is left of it: `None` when it stops. `thick`: how much
    /// of the object lies on its line, game units. The share of its energy it keeps.
    pub fn goes_through(make: &Make, r: &Round, thick: f32) -> Option<f32> {
        if r.heat {
            return (make.stuff == Stuff::ChainLink).then_some(1.0);
        }
        // "A 5.56 goes through a plank wall and keeps flying. A 9mm stops in the wood";
        // vehicles: "rifle rounds go through, pistol rounds leave holes"; sheet metal takes
        // any round but the weakest [documented: README; design: the depths].
        let (class, most, loss) = match (make.stuff, make.form) {
            (Stuff::ChainLink, _) => return Some(1.0),
            (Stuff::Wood, Form::Lump) => (5, 45.0, 60.0),
            (Stuff::Wood, _) => (3, 12.0 + 9.0 * r.class as f32, 50.0),
            (Stuff::SheetMetal, Form::Panel | Form::Built) => (1, 40.0, 8.0),
            (Stuff::SheetMetal, _) => (3, 6000.0, 2.0),
            (Stuff::Concrete | Stuff::Rock, _) => return None,
        };
        if r.class < class || thick > most {
            return None;
        }
        // A hollow thing is a sheet, air and a sheet, each met by itself.
        let cost = match make.form {
            Form::Shell => 150.0,
            _ => 40.0 + loss * thick,
        } * make.tough.sqrt().min(4.0);
        let kept = 1.0 - cost / r.energy_j.max(1.0);
        (kept > 0.1).then_some(kept)
    }

    /// A round lands at `at` (its own space) on a surface facing `normal`, flying along
    /// `dir`; `through`: it goes on behind.
    pub fn round(&mut self, at: V3, normal: V3, dir: V3, r: &Round, through: bool, s: &Settings) -> Done {
        if self.gone || self.make.stuff == Stuff::ChainLink {
            return Done::default();
        }
        let Some(n) = unit(normal) else { return Done::default() };
        if self.make.form == Form::Lump {
            return self.chip(at, n, r, s);
        }
        let Some(i) = self.side_of(at, n) else { return Done::default() };
        let tough = self.make.tough;
        let metal = if self.plates.is_empty() { self.make.stuff == Stuff::SheetMetal } else { !self.plates.wood(i) };
        let k = self.scale;
        let side = &self.sides[i];
        let l = side.frame.local(at);
        let Some(hit) = side.patch_at([l[0], l[1]], 3.0 * PATCH / k) else { return Done::default() };
        // The hole itself, drawn nearly twice the bullet's width so that it is seen
        // [design]; splinters make wood's ragged.
        let radius = (r.width_mm * MM * 0.9).clamp(0.4, 2.2) * if metal || !s.ragged { 1.0 } else { 1.25 };
        let mut done = Done::default();
        let frame = if dot(side.frame.n, n).abs() > 0.5 { Frame { origin: at, ..side.frame } } else { Frame::facing(at, n, side.frame.v).unwrap_or(side.frame) };
        let deep = (!through && !metal).then_some(1.6 / k);
        if let Some(hole) = self.add_hole(frame, radius / k, deep, if metal || !s.ragged { 0.35 } else { 1.0 }, s) {
            done.drawn = hole;
        }
        // "a round's damage to a board, per square root of its energy … per pellet"
        // [documented]; metal takes a share of it.
        let mul = match self.make.kind {
            Kind::Rv | Kind::Car if metal => s.rv_round_mul,
            Kind::Barrel if metal => s.metal_round_mul,
            _ if metal => s.sheet_round_mul,
            _ => 1.0,
        };
        let damage = s.round_damage * r.energy_j.max(0.0).sqrt() * mul / tough;
        let deck = !self.plates.is_empty() && self.on_deck(i, hit, s);
        let damage = if deck { 0.0 } else { damage };
        let share = damage / (if self.plates.is_empty() { s.board_health.max(1.0) } else { self.plates.whole_health(i, hit, s) } * PATCH_SHARE);
        let reach = (s.splinter * radius * 2.0 + PATCH * 0.75) / k;
        let side = &mut self.sides[i];
        let c = side.middle(hit);
        let mut open = side.wear(hit, share);
        if !metal {
            // The wood about a hole splinters: weaker the nearer.
            for b in 0..side.count() {
                let m = side.middle(b);
                let d = (m[0] - c[0]).hypot(m[1] - c[1]);
                if b != hit && d < reach {
                    open |= side.wear(b, share * 0.45 * (1.0 - d / reach));
                }
            }
        }
        done.open = open;
        let open = open | self.plates.hit(i, hit, damage, s);
        let out = self.settle(open, dir, s, false);
        self.mark(done.with(out))
    }

    /// A hole or a pit put on the list; `Some(true)` when it is new to see.
    fn add_hole(&mut self, frame: Frame, radius: f32, deep: Option<f32>, ragged: f32, s: &Settings) -> Option<bool> {
        if self.holes.len() >= HOLES {
            return None;
        }
        let seed = self.seed.wrapping_add(self.holes.len() as u32 * 104_729);
        let hole = Hole { frame, radius, ragged, seed, deep, sheet: if s.rims { self.sheet(s) * 0.4 } else { 0.0 }, reach: if self.make.form == Form::Built { 9.0 } else { 22.0 } / self.scale, dent: false };
        Arc::make_mut(&mut self.holes).push(hole);
        Some(true)
    }

    /// Metal pushed in round a place on side `i`, `deep` game units at its middle: "a swing
    /// at a shack's sheet or an RV's panel dents it inward where it lands, deeper with each
    /// swing" [documented: settings file].
    pub(crate) fn dent(&mut self, i: usize, at: V3, dir: V3, radius: f32, deep: f32, s: &Settings) -> bool {
        if !s.metal_dents || self.holes.len() >= HOLES || deep < 0.2 {
            return false;
        }
        let mut frame = Frame { origin: at, ..self.sides[i].frame };
        // Away from where it came from, whichever face that is.
        if dot(frame.n, dir) > 0.0 {
            let Some(f) = Frame::facing(at, scale(frame.n, -1.0), frame.v) else { return false };
            frame = f;
        }
        // The same spot gives way only so far.
        let sunk: f32 = self.holes.iter().filter(|h| h.dent && geom::len(sub(h.frame.origin, at)) < radius / self.scale * 0.6).filter_map(|h| h.deep).sum();
        let deep = (deep / self.scale).min(radius * 0.7 / self.scale - sunk);
        if deep * self.scale < 0.2 {
            return false;
        }
        let seed = self.seed.wrapping_add(self.holes.len() as u32 * 104_729);
        Arc::make_mut(&mut self.holes).push(Hole { frame, radius: radius / self.scale, ragged: 0.0, seed, deep: Some(deep), sheet: 0.0, reach: 9.0 / self.scale, dent: true });
        true
    }

    /// A round on something solid. "Concrete barriers and rocks take chips from rifles and
    /// chunks from the .45-70, .50, Gauss and explosives, but always keep their core"; "a
    /// pistol never chips a rock"; solid wood "takes chunks from .50 and Gauss rounds"
    /// [documented].
    fn chip(&mut self, at: V3, n: V3, r: &Round, s: &Settings) -> Done {
        let strong = r.class >= 5 || (r.energy_j >= 5000.0 && r.class >= 3);
        let e = (r.energy_j / 16_600.0).max(0.0).cbrt();
        let radius = match self.make.stuff {
            _ if strong => 6.5 * e,
            Stuff::Wood => 0.9,
            _ if r.class >= 3 && !r.heat => 2.6 * e,
            _ => return Done::default(),
        } / self.make.tough.sqrt();
        self.crater(at, n, radius, 0.55, s)
    }

    /// A crater of `radius` game units, `deep` of that deep. The same spot gives way only
    /// so often: behind it is the core.
    fn crater(&mut self, at: V3, n: V3, radius: f32, deep: f32, s: &Settings) -> Done {
        if radius < 0.5 || self.craters >= CRATERS {
            return Done::default();
        }
        let r = radius / self.scale;
        let here = self.holes.iter().filter(|h| h.radius > r * 0.5 && geom::len(sub(h.frame.origin, at)) < h.radius * 0.8).count();
        if here >= 4 {
            return Done::default();
        }
        let Some(frame) = Frame::facing(at, n, scale(self.down, -1.0)) else { return Done::default() };
        if self.add_hole(frame, r, Some(r * deep), if s.ragged { 1.0 } else { 0.2 }, s).is_none() {
            return Done::default();
        }
        self.craters += 1;
        self.mark(Done { drawn: true, ..Done::default() })
    }

    /// A swing of a heavy weapon of `damage` lands at `at`. "A sledgehammer … opens about
    /// 30 cm in a plank wall, a super sledge or ballistic fist about 50 cm (set by the
    /// weapon's own damage)" [documented].
    pub fn blow(&mut self, at: V3, normal: V3, dir: V3, damage: f32, power: bool, s: &Settings) -> Done {
        let Some(n) = unit(normal).filter(|_| !self.gone) else { return Done::default() };
        let damage = damage * if power { 1.5 } else { 1.0 };
        let bite = (6.3 + 0.16 * damage).clamp(8.0, 24.0);
        if self.make.form == Form::Lump {
            let soft = self.make.stuff == Stuff::Wood;
            return if damage >= 60.0 || soft { self.crater(at, n, bite * 0.45 / self.make.tough.sqrt(), 0.4, s) } else { Done::default() };
        }
        let Some(i) = self.side_of(at, n) else { return Done::default() };
        if !self.plates.is_empty() {
            return self.blow_plates(i, at, dir, damage, bite, s);
        }
        // Wood goes where it is struck; metal takes swings: "a bus panel, sledgehammer 4,
        // super sledge 2; a shack's wall sheet 2 and 1" [documented].
        let health = match (self.make.kind, self.make.stuff) {
            (_, Stuff::Wood) => s.board_health * PATCH_SHARE,
            (Kind::Rv | Kind::Car | Kind::Barrel, _) => s.rv_health,
            _ => s.sheet_health,
        };
        let share = s.melee_damage * damage / (health.max(1.0) * self.make.tough);
        let l = self.sides[i].frame.local(at);
        let done = self.bite(i, [l[0], l[1]], bite / self.scale, share, dir, s);
        if !done.open && self.make.stuff == Stuff::SheetMetal && self.dent(i, at, dir, bite * 1.2, 1.5 + damage * 0.04, s) {
            return self.mark(Done { drawn: true, ..done });
        }
        done
    }

    /// Wear the patches within `radius` of a place on a side, and half as much those just
    /// outside.
    pub(crate) fn bite(&mut self, i: usize, p: V2, radius: f32, share: f32, dir: V3, s: &Settings) -> Done {
        let open = self.wear_about(i, p, radius, share);
        let out = self.settle(open, dir, s, false);
        self.mark(Done { drawn: open, open, ..Done::default() }.with(out))
    }

    pub(crate) fn wear_about(&mut self, i: usize, p: V2, radius: f32, share: f32) -> bool {
        let side = &mut self.sides[i];
        let hit = side.patch_at(p, 3.0 * PATCH / self.scale);
        let mut open = false;
        for c in 0..side.count() {
            let m = side.middle(c);
            let d = (m[0] - p[0]).hypot(m[1] - p[1]);
            if d <= radius || Some(c) == hit {
                open |= side.wear(c, share);
            } else if d <= radius * 1.45 {
                open |= side.wear(c, (share * 0.5).min(0.7));
            }
        }
        open
    }

    /// An explosion of `charge` kg of TNT and `radius` game units at `at` (its own space).
    pub fn blast(&mut self, at: V3, charge: f32, radius: f32, s: &Settings) -> Done {
        if self.gone {
            return Done::default();
        }
        let k = self.scale;
        let tough = self.make.tough;
        let Some((near, n)) = geom::nearest(&self.soup, at) else { return Done::default() };
        let metres = |d: f32| (d * k / METRE).max(0.15);
        let away = unit(sub(near, at)).unwrap_or(scale(n, -1.0));
        if self.make.form == Form::Lump {
            // "Sandbags and cinder block need the charge against them" [documented]; how
            // near and how big goes by the charge's cube root [design].
            let c = (charge / tough).cbrt();
            let m = metres(geom::len(sub(near, at)));
            if charge < 0.01 || m > 1.1 * c {
                return Done::default();
            }
            return self.crater(near, n, (24.0 * c * (1.0 - 0.6 * m / (1.1 * c))).clamp(1.5, 70.0), 0.55, s);
        }
        if !self.plates.is_empty() {
            return self.blast_plates(at, away, charge, s);
        }
        let wood = self.make.stuff == Stuff::Wood;
        // Wood goes within a share of the game's own radius; and everything by the charge
        // over the square of the distance [documented].
        let sure = if wood { s.wood_blast_radius * radius / k / tough.sqrt() } else { 0.0 };
        let (power, health) = match (self.make.kind, self.make.stuff) {
            (_, Stuff::Wood) => (s.wood_blast_damage * s.wood_blast_reach.max(0.1).powi(2), s.board_health),
            (Kind::Barrel, _) => (s.metal_blast, s.rv_health),
            _ => (s.rv_blast_damage, s.rv_health),
        };
        let mut open = false;
        let (mut hard, mut stood) = (0u32, 0u32);
        let seed = self.seed ^ self.changes.wrapping_mul(31);
        for (i, side) in self.sides.iter_mut().enumerate() {
            // A hollow thing's far sides are behind its near ones.
            let hidden = matches!(side.depth, Depth::Skin(_)) && dot(sub(at, side.frame.origin), side.frame.n) < 0.0;
            for c in 0..side.count() {
                if !side.stands(c) {
                    continue;
                }
                let d = geom::len(sub(side.place(c), at)) * if hidden { 2.0 } else { 1.0 };
                let rough = 0.85 + 0.3 * hash(seed, i as u32, c);
                let m = metres(d * rough);
                let mut share = power * charge / (m * m) / (health.max(1.0) * tough);
                stood += 1;
                hard += u32::from(share >= s.wipe_pressure.max(1.0));
                if d * rough <= sure {
                    share = 1.0;
                } else if d * rough <= sure * 1.35 {
                    // Round the gap the wood is cracked.
                    share = share.max(0.5);
                }
                // "Blasts don't add up on fences and panels: one that is too weak … stays
                // too weak" [documented]: a weak one leaves no more than a crack.
                if share < 1.0 {
                    share = if wood { share.min(side.left[c as usize] - 0.3).max(0.0) } else { 0.0 };
                }
                open |= side.wear(c, share);
            }
        }
        // "a vehicle is wiped out by a blast that puts fWipePressure times its material's
        // threshold over fWipeShare of it …, or once fWipeOpen of its skin is gone"
        // [documented].
        let wiped = self.make.form == Form::Shell && s.vehicle_wipe && (self.gone_share() >= s.wipe_open || (self.make.kind == Kind::Car && hard as f32 >= s.wipe_share.max(0.05) * stood.max(1) as f32));
        if wiped {
            self.gone = true;
        }
        let out = self.settle(open, away, s, true);
        self.mark(Done { drawn: open, open: open || wiped, ..Done::default() }.with(out))
    }

    pub(crate) fn mark(&mut self, d: Done) -> Done {
        if d.drawn || d.open || !d.fallen.is_empty() {
            self.changes = self.changes.wrapping_add(1).max(1);
        }
        d
    }

    /// The share of all it was that is gone.
    pub fn gone_share(&self) -> f32 {
        if self.gone {
            return 1.0;
        }
        let whole: u32 = self.sides.iter().map(|s| s.whole).sum();
        self.sides.iter().map(|s| s.gone).sum::<u32>() as f32 / whole.max(1) as f32
    }

    /// After patches went: what no longer holds comes off. `dir`: the way it is pushed.
    pub(crate) fn settle(&mut self, opened: bool, dir: V3, s: &Settings, blast: bool) -> Done {
        let mut done = Done::default();
        if !opened || self.gone {
            return done;
        }
        let push = unit(dir).unwrap_or(self.down);
        // Metres a second in the settings.
        let speed = s.blow_speed.max(0.0) * METRE * if blast { 1.0 } else { 0.35 };
        if !self.plates.is_empty() {
            return self.settle_plates(push, speed, s);
        }
        if self.make.form == Form::Panel {
            // "a wooden or sheet-metal wall with this share of itself shot away is
            // wrecked and loses its collision" [documented].
            let wrecked = self.sides[0].gone_share() >= s.wrecked;
            for patches in loose(&self.sides[0], self.down, wrecked) {
                done.fallen.extend(self.part(0, patches, push, speed));
            }
            if self.sides[0].gone == self.sides[0].whole {
                self.gone = true;
            }
        }
        done.drawn = !done.fallen.is_empty() || self.gone;
        done.open = done.drawn;
        done
    }

    /// Take patches off a side as one part; one of no size is only gone.
    pub(crate) fn part(&mut self, i: usize, patches: Vec<u32>, push: V3, speed: f32) -> Option<Fallen> {
        let metal = if self.plates.is_empty() { self.make.stuff == Stuff::SheetMetal } else { !self.plates.wood(i) };
        let side = &mut self.sides[i];
        let frame = side.frame;
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for &c in &patches {
            for k in side.patch_corners(c) {
                let p = side.corners[k as usize];
                for a in 0..2 {
                    lo[a] = lo[a].min(p[a]);
                    hi[a] = hi[a].max(p[a]);
                }
            }
            if let Some((a, b)) = side.span[c as usize] {
                hi[2] = hi[2].max(a);
                lo[2] = lo[2].min(match side.depth {
                    Depth::Through | Depth::Slab(..) => b,
                    Depth::Skin(t) => a - t * 0.5,
                });
            }
            side.wear(c, 2.0);
        }
        // One patch alone is splinters.
        (patches.len() >= 2 && lo[0].is_finite() && lo[2].is_finite()).then_some(Fallen { side: i, patches, lo, hi, push, speed, metal, frame })
    }
}

fn scale3(v: V3) -> V3 {
    scale(v, -1.0)
}

/// The parts of a side that nothing carries: patches that no longer reach the bottom row
/// through ones strong enough to carry. `all`: it is wrecked, and every part comes down.
fn loose(side: &Side, down: V3, all: bool) -> Vec<Vec<u32>> {
    const CARRIES: f32 = 0.35;
    let n = side.count() as usize;
    let low = |c: u32| dot(side.place(c), down);
    // The lowest there was at the start, not the lowest left.
    let bottom = (0..n as u32).filter(|&c| side.span[c as usize].is_some()).map(low).fold(f32::NEG_INFINITY, f32::max);
    let high = geom::len(sub(side.place(0), side.place((side.size[0] * (side.size[1] - 1)).min(side.count() - 1))));
    let row = (high / (side.size[1].max(2) - 1) as f32).max(1.0) * 1.6;
    let mut held = vec![false; n];
    let mut todo: Vec<u32> = Vec::new();
    if !all {
        for c in 0..n as u32 {
            if side.stands(c) && low(c) >= bottom - row {
                held[c as usize] = true;
                todo.push(c);
            }
        }
        while let Some(c) = todo.pop() {
            if side.left[c as usize] < CARRIES {
                continue;
            }
            for b in side.beside(c).into_iter().flatten() {
                if side.stands(b) && !held[b as usize] {
                    held[b as usize] = true;
                    todo.push(b);
                }
            }
        }
    }
    let mut parts = Vec::new();
    for c in 0..n as u32 {
        if !side.stands(c) || held[c as usize] {
            continue;
        }
        held[c as usize] = true;
        let (mut part, mut i) = (vec![c], 0);
        while i < part.len() {
            for b in side.beside(part[i]).into_iter().flatten() {
                if side.stands(b) && !held[b as usize] {
                    held[b as usize] = true;
                    part.push(b);
                }
            }
            i += 1;
        }
        parts.push(part);
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{box_mesh, ray_all};

    const DOWN: V3 = [0.0, 0.0, -1.0];
    const NINE: Round = Round { energy_j: 550.0, width_mm: 9.0, class: 1, heat: false };
    const RIFLE: Round = Round { energy_j: 1770.0, width_mm: 5.6, class: 3, heat: false };
    const FIFTY: Round = Round { energy_j: 16_600.0, width_mm: 12.7, class: 5, heat: false };

    fn make(kind: Kind, stuff: Stuff, form: Form) -> Make {
        Make { kind, stuff, form, tough: 1.0 }
    }

    fn cover(half: V3, m: Make) -> Cover {
        let (v, t) = box_mesh(half);
        Cover::new(m, Arc::new(Soup::positions(&v, &t, vec![9; t.len()])), 1.0, DOWN, 7).unwrap()
    }

    fn fence() -> Cover {
        cover([100.0, 4.0, 60.0], make(Kind::Wood, Stuff::Wood, Form::Panel))
    }

    fn shoot(c: &mut Cover, x: f32, z: f32, r: &Round) -> Done {
        let y = c.soup.bounds().unwrap().0[1];
        c.round([x, y, z], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], r, false, &Settings::default())
    }

    /// Rounds into one spot until it is open.
    fn to_open(c: &mut Cover, r: &Round) -> u32 {
        (1..200).find(|_| shoot(c, 10.0, 5.0, r).open).unwrap()
    }

    fn clear(c: &Cover, x: f32, z: f32) -> bool {
        c.collision().is_some_and(|s| ray_all(&s, [x, -500.0, z], [0.0, 1.0, 0.0], 1000.0).is_empty())
    }

    #[test]
    fn a_few_pistol_rounds_into_one_spot_open_wood_and_the_opening_is_real() {
        let mut c = fence();
        assert_eq!(to_open(&mut c, &NINE), 4);
        assert!(clear(&c, 10.0, 5.0) && !clear(&c, 60.0, 5.0));
        assert_eq!(to_open(&mut fence(), &RIFLE), 3);
        assert_eq!(to_open(&mut fence(), &FIFTY), 1);
        // A hole for each round all the same.
        assert_eq!(c.look(&Settings::default()).holes.len(), 4);
    }

    #[test]
    fn toughness_is_rounds() {
        let mut m = make(Kind::Wood, Stuff::Wood, Form::Panel);
        m.tough = 2.0;
        assert_eq!(to_open(&mut cover([100.0, 4.0, 60.0], m), &NINE), 8);
    }

    #[test]
    fn a_rifle_round_goes_on_behind_wood_and_a_pistols_stops() {
        let m = make(Kind::Wood, Stuff::Wood, Form::Panel);
        assert_eq!(Cover::goes_through(&m, &NINE, 8.0), None);
        let kept = Cover::goes_through(&m, &RIFLE, 8.0).unwrap();
        assert!(kept > 0.5 && kept < 1.0 && Cover::goes_through(&m, &FIFTY, 8.0).unwrap() > kept);
        assert_eq!(Cover::goes_through(&m, &RIFLE, 80.0), None);
        let car = make(Kind::Car, Stuff::SheetMetal, Form::Shell);
        assert!(Cover::goes_through(&car, &RIFLE, 150.0).is_some() && Cover::goes_through(&car, &NINE, 150.0).is_none());
        let rock = make(Kind::Rock, Stuff::Rock, Form::Lump);
        assert!(Cover::goes_through(&rock, &FIFTY, 5.0).is_none());
    }

    #[test]
    fn the_way_through_a_wall_ends_behind_it_and_through_a_hollow_things_side_inside_it() {
        // A wall eight units thick, met at a slant.
        let d = unit([1.0, 1.0, 0.0]).unwrap();
        let (out, thick) = fence().way([0.0, -4.0, 0.0], d, false);
        assert!((out - 8.0 * 2f32.sqrt()).abs() < 0.05 && (thick - out).abs() < 0.05, "{out} {thick}");
        // A car's body: a box of one sheet, open inside; as a solid, its far side.
        let c = cover([100.0, 50.0, 40.0], make(Kind::Car, Stuff::SheetMetal, Form::Shell));
        let y = [0.0, 1.0, 0.0];
        assert!(c.way([0.0, -50.0, 0.0], y, false).0.abs() < 0.01);
        assert!((c.way([0.0, -50.0, 0.0], y, true).0 - 100.0).abs() < 0.01);
    }

    #[test]
    fn from_inside_a_car_a_round_holes_the_side_it_meets() {
        let s = Settings::default();
        let mut c = cover([100.0, 50.0, 40.0], make(Kind::Car, Stuff::SheetMetal, Form::Shell));
        // Its far side met from behind: the physics gives the face towards the round.
        assert!(c.round([10.0, 50.0, 5.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], &RIFLE, true, &s).drawn);
        assert!(c.holes[0].frame.n[1] > 0.9 && c.holes[0].frame.origin[1] == 50.0);
    }

    #[test]
    fn shot_through_at_its_foot_a_fence_comes_down_in_one() {
        let mut c = fence();
        let mut fell = Vec::new();
        // A burst along the wall, a hand above the ground.
        for k in 0..400 {
            let x = -99.0 + (k % 50) as f32 * 4.0;
            fell.extend(shoot(&mut c, x, -38.0, &RIFLE).fallen);
            if !fell.is_empty() {
                break;
            }
        }
        let big = fell.iter().max_by_key(|f| f.patches.len()).expect("it came down");
        assert!(big.patches.len() > 200, "{}", big.patches.len());
        assert!(big.hi[0] - big.lo[0] > 180.0);
        assert!(clear(&c, 0.0, 30.0), "what fell stands in nobody's way");
        assert!(!clear(&c, 0.0, -55.0), "its foot stands");
    }

    #[test]
    fn a_frag_blows_a_gap_in_a_fence_and_leaves_the_far_end() {
        let mut c = cover([250.0, 4.0, 60.0], make(Kind::Wood, Stuff::Wood, Form::Panel));
        let d = c.blast([0.0, -40.0, -40.0], 0.25, 450.0, &Settings::default());
        assert!(d.open && d.drawn);
        assert!(clear(&c, 0.0, -10.0) && !clear(&c, 230.0, 0.0));
        // Far off it does nothing.
        assert_eq!(fence().blast([0.0, -900.0, 0.0], 0.25, 450.0, &Settings::default()), Done::default());
    }

    #[test]
    fn a_sledgehammer_opens_wood_at_once_and_a_bus_at_the_fourth_swing() {
        let s = Settings::default();
        let swing = |c: &mut Cover, dmg: f32| (1..20).find(|_| {
            let y = c.soup.bounds().unwrap().0[1];
            c.blow([10.0, y, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], dmg, false, &s).open
        });
        assert_eq!(swing(&mut fence(), 26.0), Some(1));
        let bus = || cover([300.0, 60.0, 70.0], make(Kind::Rv, Stuff::SheetMetal, Form::Shell));
        assert_eq!(swing(&mut bus(), 26.0), Some(4));
        assert_eq!(swing(&mut bus(), 70.0), Some(2));
    }

    #[test]
    fn a_bus_opens_on_the_side_that_was_hit() {
        let mut c = cover([300.0, 60.0, 70.0], make(Kind::Rv, Stuff::SheetMetal, Form::Shell));
        for _ in 0..4 {
            c.blow([10.0, -60.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 40.0, false, &Settings::default());
        }
        let hits = ray_all(&c.collision().unwrap(), [10.0, -500.0, 0.0], [0.0, 1.0, 0.0], 1000.0);
        assert!(hits.len() == 1 && (hits[0] - 560.0).abs() < 0.1, "{hits:?}");
    }

    #[test]
    fn a_crate_falls_apart_into_its_slats_and_a_barrel_into_its_staves() {
        let s = Settings::default();
        let mut c = cover([30.0, 30.0, 30.0], make(Kind::Crate, Stuff::Wood, Form::Shell));
        let y = [0.0, 1.0, 0.0];
        // A milk crate's slat takes two pistol rounds.
        let d = c.round([0.0, -30.0, 0.0], [0.0, -1.0, 0.0], y, &NINE, false, &s);
        assert!(d.drawn && d.fallen.is_empty());
        // A sledgehammer takes out two of a side's five: over fCrateFaceBreak of it.
        let d = c.blow([-10.0, -30.0, 12.0], [0.0, -1.0, 0.0], y, 26.0, false, &s);
        assert!(c.gone && (20..=36).contains(&d.fallen.len()), "{}", d.fallen.len());
        assert!(d.fallen.iter().all(|f| !f.metal && (f.hi[1] - f.lo[1] < 18.0 || f.hi[0] - f.lo[0] < 18.0)), "{:?}", d.fallen.iter().map(|f| [f.hi[0] - f.lo[0], f.hi[1] - f.lo[1]]).collect::<Vec<_>>());
        assert!(c.collision().unwrap().tris.is_empty());
        assert!(c.look(&s).gone);
        let mut b = cover([20.0, 20.0, 34.0], make(Kind::Barrel, Stuff::Wood, Form::Shell));
        let mut fell = Vec::new();
        for _ in 0..4 {
            fell.extend(b.blow([0.0, -20.0, 0.0], [0.0, -1.0, 0.0], y, 26.0, false, &s).fallen);
        }
        assert!(b.gone && fell.iter().filter(|f| f.hi[1] - f.lo[1] > 50.0 && f.hi[0] - f.lo[0] < 18.0).count() >= 8, "{}", fell.len());
    }

    #[test]
    fn a_metal_barrel_is_knocked_over_and_torn_apart_as_the_guide_counts() {
        // "a metal barrel torn apart, super sledge blows that land: 4, 6, 10" at toughness
        // 0.5, 1 and 2 [documented: README].
        for (tough, blows) in [(0.5, 4), (1.0, 6), (2.0, 10)] {
            let mut m = make(Kind::Barrel, Stuff::SheetMetal, Form::Shell);
            m.tough = tough;
            let s = Settings::default();
            let mut c = cover([22.0, 22.0, 34.0], m);
            let sides = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
            let mut n = 0;
            while !c.gone && n < 40 {
                // On what still stands.
                let face = sides.into_iter().find(|f| !clear_from(&c, *f)).unwrap();
                let d = c.blow(scale(face, 22.0), face, scale(face, -1.0), 70.0, false, &s);
                assert_eq!(d.knocked, !c.gone);
                n += 1;
            }
            assert_eq!(n, blows, "toughness {tough}");
        }
        // Rounds hole it and knock nothing over; a pile of barrels stays put.
        let m = make(Kind::Barrel, Stuff::SheetMetal, Form::Shell);
        let mut c = cover([22.0, 22.0, 34.0], m);
        assert!(!c.round([0.0, -22.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], &RIFLE, true, &Settings::default()).knocked);
        let whole = c.whole_part().unwrap();
        assert!(whole.frame.v[2] > 0.99 && (whole.hi[1] - whole.lo[1] - 68.0).abs() < 0.1);
        assert!(!cover([90.0, 60.0, 34.0], m).blow([0.0, -60.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 70.0, false, &Settings::default()).knocked);
    }

    /// The side facing `f` is gone.
    fn clear_from(c: &Cover, f: V3) -> bool {
        c.collision().is_some_and(|s| ray_all(&s, scale(f, 100.0), scale(f, -1.0), 90.0).is_empty())
    }

    #[test]
    fn rock_takes_chunks_from_strong_rounds_only_and_keeps_its_core() {
        let mut c = cover([80.0, 60.0, 50.0], make(Kind::Rock, Stuff::Rock, Form::Lump));
        assert_eq!(shoot(&mut c, 0.0, 0.0, &NINE), Done::default());
        for _ in 0..50 {
            shoot(&mut c, 0.0, 0.0, &FIFTY);
        }
        let l = c.look(&Settings::default());
        assert_eq!(l.holes.len(), 4);
        assert!(c.collision().is_none());
        let (v, t) = box_mesh([80.0, 60.0, 50.0]);
        let mut parts = vec![Soup::positions(&v, &t, vec![0; t.len()])];
        l.holed(&mut parts, 0);
        let d = ray_all(&parts[0], [0.0, -500.0, 0.0], [0.0, 1.0, 0.0], 1000.0);
        assert!(d.len() == 2 && d[0] > 441.0 && d[0] < 475.0, "{d:?}");
        // The charge against it bites; a little way off it does not.
        assert!(c.blast([40.0, -65.0, 0.0], 0.25, 450.0, &Settings::default()).drawn);
        assert!(!c.blast([40.0, -200.0, 0.0], 0.25, 450.0, &Settings::default()).drawn);
    }

    #[test]
    fn a_turned_fence_is_found_flat() {
        let (v, t) = box_mesh([100.0, 4.0, 60.0]);
        let (s, c) = 33.0f32.to_radians().sin_cos();
        let v: Vec<V3> = v.iter().map(|p| [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]).collect();
        let soup = Soup::positions(&v, &t, vec![9; t.len()]);
        let size = best_size(&soup, 2.0).unwrap();
        assert!((size[2] - 16.0).abs() < 0.5 && (size[0] - 400.0).abs() < 0.5, "{size:?}");
    }

    #[test]
    fn what_is_drawn_is_cut_where_the_collision_is_and_what_fell_is_the_rest() {
        let mut c = fence();
        let s = Settings::default();
        for _ in 0..3 {
            shoot(&mut c, 10.0, 5.0, &FIFTY);
        }
        let (v, t) = box_mesh([100.0, 5.0, 60.0]);
        let parts = vec![Soup::positions(&v, &t, vec![0; t.len()])];
        let look = c.look(&s);
        let mut holed = parts.clone();
        look.holed(&mut holed, 0);
        let drawn = look.opened(&holed);
        assert!(ray_all(&drawn[0], [10.0, -500.0, 5.0], [0.0, 1.0, 0.0], 1000.0).is_empty());
        let vol = drawn[0].volume();
        assert!(vol < parts[0].volume() - 500.0 && vol > parts[0].volume() * 0.9);
        assert!(geom::len(drawn[0].open_area()) < 2.0, "{:?}", drawn[0].open_area());
    }

    #[test]
    fn cutting_stays_quick_with_a_wall_full_of_holes() {
        let mut c = cover([250.0, 4.0, 150.0], make(Kind::Wood, Stuff::Wood, Form::Panel));
        for k in 0..300u32 {
            shoot(&mut c, hash(1, k, 0) * 480.0 - 240.0, hash(2, k, 0) * 280.0 - 140.0, &NINE);
        }
        c.blast([0.0, -30.0, 0.0], 0.25, 450.0, &Settings::default());
        let t = std::time::Instant::now();
        let s = c.collision().unwrap();
        assert!(s.tris.len() < 20_000, "{}", s.tris.len());
        assert!(t.elapsed().as_secs() < 5);
    }
}
