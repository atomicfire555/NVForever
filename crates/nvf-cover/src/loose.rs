//! A board or a sheet that fell, struck again: "a board or sheet that fell stays wood or
//! metal: rounds hole it and go through its holes, rounds, swings and blasts take its
//! health, and once that runs out it breaks apart along its length (parts under 25 cm are
//! splinters)" [documented: settings file].

use crate::cover::{Fallen, SideLook, FRAME, METRE, MM};
use crate::geom::{Frame, Hole, Patch, V3};
use crate::settings::Settings;
use crate::tables::Round;

/// Parts shorter than this are splinters, metres [documented].
const SPLINTER: f32 = 0.25;

/// What a fallen part has left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loose {
    pub metal: bool,
    /// The box about it in its look's frame.
    pub lo: V3,
    pub hi: V3,
    /// Damage it still takes.
    pub health: f32,
}

impl Loose {
    /// `scale`: game units to one of the object's own; `tough`: the thing's. `None`: a
    /// stretch of a frame, which is not broken any more.
    pub fn of(f: &Fallen, scale: f32, tough: f32, s: &Settings) -> Option<Loose> {
        (s.loose && f.side != FRAME).then(|| Loose::sized(f.metal, f.lo, f.hi, scale, tough, s))
    }

    fn sized(metal: bool, lo: V3, hi: V3, scale: f32, tough: f32, s: &Settings) -> Loose {
        let e = [0, 1].map(|k| (hi[k] - lo[k]) * scale / METRE);
        // As those that stand have it, by length and by area.
        let health = if metal { s.sheet_health * (e[0] * e[1] / 4.0).clamp(0.2, 1.0) } else { s.board_health * (e[0].max(e[1]) / 2.6).clamp(0.1, 1.0) };
        Loose { metal, lo, hi, health: health.max(1.0) * tough }
    }

    /// It takes `damage`; whether it breaks.
    pub fn hurt(&mut self, damage: f32) -> bool {
        self.health -= damage.max(0.0);
        self.health <= 0.0
    }

    /// The two it breaks into along its length; those too short are splinters.
    pub fn broken(&self, look: &SideLook, scale: f32, tough: f32, s: &Settings) -> Vec<(SideLook, Loose)> {
        let k = usize::from(self.hi[1] - self.lo[1] > self.hi[0] - self.lo[0]);
        let cut = (self.lo[k] + self.hi[k]) * 0.5;
        let mut out = Vec::new();
        for low in [true, false] {
            let middle = |p: &Patch| p.corners.iter().map(|&c| look.corners[c as usize][k]).sum::<f32>() / 4.0;
            let of: Vec<Patch> = look.patches.iter().copied().filter(|p| (middle(p) < cut) == low).collect();
            let (mut lo, mut hi) = (self.lo, self.hi);
            for a in 0..2 {
                (lo[a], hi[a]) = of.iter().flat_map(|p| p.corners).map(|c| look.corners[c as usize][a]).fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
                // (The outer corners stand clear of its edge.)
                (lo[a], hi[a]) = (lo[a].max(self.lo[a]), hi[a].min(self.hi[a]));
            }
            if of.is_empty() || (hi[k] - lo[k]) * scale < SPLINTER * METRE {
                continue;
            }
            let look = SideLook { patches: walled(of), boxed: None, ..look.clone() };
            out.push((look, Loose::sized(self.metal, lo, hi, scale, tough, s)));
        }
        out
    }
}

/// Patches with a wall wherever none of them is beside.
fn walled(mut of: Vec<Patch>) -> Vec<Patch> {
    let edges: std::collections::HashSet<(u32, u32)> = of.iter().flat_map(|p| (0..4).map(|k| (p.corners[k], p.corners[(k + 1) % 4]))).collect();
    for p in &mut of {
        for k in 0..4 {
            p.open[k] = !edges.contains(&(p.corners[(k + 1) % 4], p.corners[k]));
        }
    }
    of
}

/// The hole a round leaves in a fallen part, at `at` in the object's space.
pub fn hole(look: &SideLook, l: &Loose, at: V3, r: &Round, scale: f32, seed: u32, s: &Settings) -> Hole {
    let ragged = !l.metal && s.ragged;
    let radius = (r.width_mm * MM * 0.9).clamp(0.4, 2.2) * if ragged { 1.25 } else { 1.0 };
    Hole { frame: Frame { origin: at, ..look.frame }, radius: radius / scale, ragged: if ragged { 1.0 } else { 0.35 }, seed, deep: None, sheet: look.sheet * 0.4, reach: 9.0 / scale, dent: false }
}

/// What a round takes of its health.
pub fn round_damage(l: &Loose, r: &Round, s: &Settings) -> f32 {
    s.round_damage * r.energy_j.max(0.0).sqrt() * if l.metal { s.sheet_round_mul } else { 1.0 }
}

/// What a blast of `charge` kg of TNT takes of it `metres` away.
pub fn blast_damage(l: &Loose, charge: f32, metres: f32, s: &Settings) -> f32 {
    let m = metres.max(0.15);
    let power = if l.metal { s.sheet_blast_damage } else { s.wood_blast_damage };
    power * charge / (m * m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::Cover;
    use crate::geom::{box_mesh, Soup};
    use crate::kinds::{Form, Kind, Make, Stuff};
    use std::sync::Arc;

    #[test]
    fn a_fallen_board_breaks_in_two_and_its_halves_make_it_up() {
        let s = Settings::default();
        let (v, t) = box_mesh([90.0, 2.0, 9.0]);
        let soup = Arc::new(Soup::positions(&v, &t, vec![9; t.len()]));
        let mut c = Cover::new(Make { kind: Kind::Barricade, stuff: Stuff::Wood, form: Form::Built, tough: 1.0 }, soup.clone(), 1.0, [0.0, 0.0, -1.0], 1).unwrap();
        let d = c.blow([0.0, -2.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 200.0, false, &s);
        let f = d.fallen.iter().max_by_key(|f| f.patches.len()).unwrap();
        let look = c.piece_look(f, &s);
        let mut l = Loose::of(f, 1.0, 1.0, &s).unwrap();
        assert!(!l.metal && !l.hurt(l.health * 0.6) && l.hurt(l.health * 1.1));
        let whole = look.cut(&[(*soup).clone()], true)[0].volume();
        let halves = l.broken(&look, 1.0, 1.0, &s);
        let sum: f32 = halves.iter().map(|h| h.0.cut(&[(*soup).clone()], true)[0].volume()).sum();
        assert!(halves.len() == 2 && whole > 100.0 && (sum - whole).abs() < whole * 0.02, "{} {whole} {sum}", halves.len());
        assert!(halves.iter().all(|h| h.1.health < 300.0 && h.1.hi[0] - h.1.lo[0] < (f.hi[0] - f.lo[0]) * 0.7));
        // A round goes in where it lands, and takes the more the harder it is.
        let r = Round { energy_j: 1770.0, width_mm: 5.6, class: 3, heat: false };
        let at = look.frame.world([f.lo[0] * 0.75 + f.hi[0] * 0.25, (f.lo[1] + f.hi[1]) * 0.5, 0.0]);
        let mut parts = look.cut(&[(*soup).clone()], true);
        crate::geom::cut_hole(&mut parts, &hole(&look, &l, at, &r, 1.0, 1, &s));
        assert!(parts[0].volume() < whole - 1.0);
        assert!(round_damage(&l, &r, &s) > 30.0 && blast_damage(&l, 0.25, 0.5, &s) > 500.0);
        // The halves of halves are splinters in the end.
        let mut n = 0;
        let mut todo = halves;
        while let Some((look, l)) = todo.pop() {
            todo.extend(l.broken(&look, 1.0, 1.0, &s));
            n += 1;
        }
        assert!((2..20).contains(&n), "{n}");
        // Switched off, or a frame, it is not broken again.
        assert!(Loose::of(f, 1.0, 1.0, &Settings { loose: false, ..s.clone() }).is_none());
        assert!(Loose::of(&Fallen { side: FRAME, ..f.clone() }, 1.0, 1.0, &s).is_none());
    }
}
